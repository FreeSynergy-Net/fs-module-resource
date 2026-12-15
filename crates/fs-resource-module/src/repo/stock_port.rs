//! `ResourceRepo` as the provider of the port [`Stock`].
//!
//! Pattern: Adapter + Optimistic verify - a hold is a confirmed reservation whose subject is `stock:<key>`; it is made under the write
//! lock of this repo and then checked again after it is written, so two service processes on one store (two locks) cannot both keep
//! the last unit: a writer who sees the stock overbooked after its own write withdraws it (the answer is `NotEnough`).
//!
//! INTERIM compare-and-set (write-then-verify, until fs-objects has a conditional put or one write transaction, card in CHECKLIST.md):
//! it never oversells; when two writers race for the last unit it may answer a FALSE `NotEnough` to both (each sees the other's write).
//! The same key written by two processes is verified too: the oldest hold under a key stays, the others withdraw and answer `Held(oldest)`.
//! Every hold ends at its window, also on material: a hold nobody released expires. Expiry is swept with the repo clock, never with the
//! start of the window asked for (a future window must not end holds that are still valid now).

use async_trait::async_trait;
use fs_kernel_types::{BasicValue, KindName, Reference, SpecificationRef, UnitRef};
use fs_objects::{Query, Timestamp};

use super::handle::ResourceRepo;
use crate::error::{Error, Result};
use crate::model::{
    Held, HoldKey, HoldVerdict, HoldWindow, Released, Reservation, ReservationState, Resource,
    Shortage, StockAmount, StockItem, free_measure,
};
use crate::state::Step;
use crate::sweep::STOCK_SUBJECT;
use crate::traits::Stock;

fn subject(key: &HoldKey) -> String {
    format!("{STOCK_SUBJECT}{key}")
}

/// The unit a resource counts in: its unit text read as a unit reference; an EMPTY text is the legacy count of pieces. Any other text
/// that is no unit reference (a bare `kg`) is refused, never counted as pieces (card: move legacy units to typed ones).
fn unit_of(resource: &Resource) -> Result<UnitRef> {
    if resource.unit.trim().is_empty() {
        return UnitRef::ucum("{piece}")
            .map_err(|_| Error::Invalid("the unit of the stock is not readable"));
    }
    UnitRef::parse(&resource.unit)
        .map_err(|_| Error::Invalid("the unit of the stock is a legacy text, not a unit reference"))
}

impl ResourceRepo {
    /// The hold a confirmed reservation is, its amount counted in the unit of the stocked resource, its item read again from the
    /// reference and its typed `item_kind` (a hold written before that member existed is a resource specification).
    async fn held_of(&self, r: &Reservation) -> Result<Held> {
        let unit = unit_of(&self.base_resource(r.resource).await?)?;
        let kind = r
            .item_kind
            .clone()
            .unwrap_or_else(KindName::resource_specification);
        let target = Reference::parse(&format!("urn:uuid:{}", r.resource))
            .map_err(|_| Error::Invalid("the resource has no reference"))?;
        let spec = SpecificationRef::from_reference(target, kind, self.kinds.as_ref())
            .map_err(|_| Error::Invalid("the item of a hold is no specification"))?;
        Ok(Held {
            key: HoldKey::parse(r.subject.trim_start_matches(STOCK_SUBJECT))?,
            item: StockItem::of(spec)?,
            amount: StockAmount::counted(r.quantity, unit)?,
            window: HoldWindow::new(r.from, r.to)?,
        })
    }

    /// Every confirmed hold under `key`, the oldest first (ids are time-ordered).
    async fn holds_under(&self, key: &HoldKey) -> Result<Vec<Reservation>> {
        let q = Query::new().with_index("subject", subject(key));
        let mut found: Vec<Reservation> = self
            .find::<Reservation>(q)
            .await?
            .into_iter()
            .filter(|r| r.state == ReservationState::Confirmed)
            .collect();
        found.sort_by_key(|r| r.id);
        Ok(found)
    }

    /// The confirmed hold under `key` that counts: the oldest.
    async fn hold_under(&self, key: &HoldKey) -> Result<Option<Reservation>> {
        Ok(self.holds_under(key).await?.into_iter().next())
    }

    /// The answer for a key whose oldest hold is `oldest` and not ours: the same thing is `Held(oldest)`, once `oldest` is read again
    /// and still confirmed; something else is a conflict; an oldest that is gone meanwhile means nothing is held (`NotEnough`).
    async fn twin_answer(
        &self,
        oldest: &Reservation,
        item: StockItem,
        amount: StockAmount,
    ) -> Result<HoldVerdict> {
        if oldest.resource != item.resource() || oldest.quantity != amount.units() {
            return Err(Error::Conflict("this key already holds something else"));
        }
        match self.require_reservation(oldest.id).await {
            Ok(now) if now.state == ReservationState::Confirmed => {
                Ok(HoldVerdict::Held(self.held_of(&now).await?))
            }
            Ok(_) | Err(Error::Unknown(_)) => Ok(HoldVerdict::NotEnough(
                self.shortage(0, amount.measure().unit.clone()),
            )),
            Err(e) => Err(e),
        }
    }

    fn shortage(&self, free: u32, unit: UnitRef) -> Shortage {
        if self.stock_shown {
            Shortage::shown(free_measure(free, unit))
        } else {
            Shortage::hidden()
        }
    }

    /// Withdraw a hold that did not fit; what is left of it must not stay held.
    async fn withdraw(&self, r: &Reservation) -> Result<()> {
        self.end_request(r.id, Step::Cancel).await.map(drop)
    }

    async fn sweep_locked(&self, now: Timestamp) -> Result<usize> {
        let q = Query::new().with_index("state", "confirmed");
        let mut gone = 0;
        for r in self.find::<Reservation>(q).await? {
            if r.subject.starts_with(STOCK_SUBJECT) && r.to <= now {
                self.withdraw(&r).await?;
                gone += 1;
            }
        }
        Ok(gone)
    }
}

#[async_trait]
impl Stock for ResourceRepo {
    async fn hold(
        &self,
        key: &HoldKey,
        item: StockItem,
        amount: StockAmount,
        window: HoldWindow,
    ) -> Result<HoldVerdict> {
        let _write = self.lock.lock().await;
        self.sweep_locked((self.clock)()).await?;
        // The unit comes first: a replay in another unit than the stock is no replay (the twin paths below ask the same resource).
        let stocked = unit_of(&self.base_resource(item.resource()).await?)?;
        if stocked != amount.measure().unit {
            return Err(Error::Invalid(
                "the amount is in another unit than the stock",
            ));
        }
        if let Some(r) = self.hold_under(key).await? {
            let same = r.resource == item.resource() && r.quantity == amount.units();
            return if same {
                Ok(HoldVerdict::Held(self.held_of(&r).await?))
            } else {
                Err(Error::Conflict("this key already holds something else"))
            };
        }
        let r = self
            .new_request(
                item.resource(),
                amount.units(),
                window.from(),
                window.until(),
                &self.actor,
                &subject(key),
                "",
                Some(item.specification().kind().clone()),
            )
            .await?;
        let r = match self.confirm_request(r.id).await {
            Ok(r) => r,
            Err(Error::NotFree { free, .. }) => {
                self.withdraw(&r).await?;
                // A twin of this key (another process) may be what filled the stock: then the key is held.
                if let Some(twin) = self.hold_under(key).await? {
                    return self.twin_answer(&twin, item, amount).await;
                }
                return Ok(HoldVerdict::NotEnough(
                    self.shortage(free, amount.measure().unit.clone()),
                ));
            }
            Err(e) => return Err(e),
        };
        // Written: look again, because another process with its own lock may have written at the same time.
        // First the key: the oldest hold under it stays, a younger twin withdraws and answers with the oldest.
        if let Some(oldest) = self.hold_under(key).await?
            && oldest.id != r.id
        {
            self.withdraw(&r).await?;
            return self.twin_answer(&oldest, item, amount).await;
        }
        let resource = self.require_resource(r.resource).await?;
        if let Err(Error::NotFree { free, .. }) = self.ensure_fits(&resource, &r).await {
            self.withdraw(&r).await?;
            return Ok(HoldVerdict::NotEnough(
                self.shortage(free, amount.measure().unit.clone()),
            ));
        }
        Ok(HoldVerdict::Held(self.held_of(&r).await?))
    }

    async fn release(&self, key: &HoldKey) -> Result<Released> {
        let _write = self.lock.lock().await;
        match self.hold_under(key).await? {
            Some(r) => {
                self.withdraw(&r).await?;
                Ok(Released::Released)
            }
            None => Ok(Released::NothingHeld),
        }
    }

    async fn held(&self, key: &HoldKey) -> Result<Option<Held>> {
        match self.hold_under(key).await? {
            Some(r) => Ok(Some(self.held_of(&r).await?)),
            None => Ok(None),
        }
    }

    async fn sweep(&self, now: Timestamp) -> Result<usize> {
        let _write = self.lock.lock().await;
        self.sweep_locked(now).await
    }
}
