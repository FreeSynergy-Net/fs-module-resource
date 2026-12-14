//! `ResourceRepo` as the provider of the port [`Stock`].
//!
//! Pattern: Adapter + Optimistic verify - a hold is a confirmed reservation whose subject is `stock:<key>`; it is made under the write
//! lock of this repo and then checked again after it is written, so two service processes on one store (two locks) cannot both keep
//! the last unit: a writer who sees the stock overbooked after its own write withdraws it (the answer is `NotEnough`).

use async_trait::async_trait;
use fs_objects::{Query, Timestamp};

use super::handle::ResourceRepo;
use crate::error::{Error, Result};
use crate::model::{
    Held, HoldKey, HoldVerdict, HoldWindow, Released, Reservation, ReservationState, Shortage,
    StockAmount, StockItem,
};
use crate::state::Step;
use crate::traits::Stock;

const SUBJECT: &str = "stock:";

fn subject(key: &HoldKey) -> String {
    format!("{SUBJECT}{key}")
}

fn held_of(r: &Reservation) -> Result<Held> {
    let key = HoldKey::parse(r.subject.trim_start_matches(SUBJECT))?;
    Ok(Held {
        key,
        item: StockItem::of(r.resource),
        amount: StockAmount::new(r.quantity)?,
        window: HoldWindow::new(r.from, r.to)?,
    })
}

impl ResourceRepo {
    /// The confirmed hold under `key`, if any.
    async fn hold_under(&self, key: &HoldKey) -> Result<Option<Reservation>> {
        let q = Query::new().with_index("subject", subject(key));
        Ok(self
            .find::<Reservation>(q)
            .await?
            .into_iter()
            .find(|r| r.state == ReservationState::Confirmed))
    }

    fn shortage(&self, free: u32) -> Shortage {
        if self.stock_shown {
            Shortage::shown(free)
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
            if r.subject.starts_with(SUBJECT) && r.to <= now {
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
        self.sweep_locked(window.from()).await?;
        if let Some(r) = self.hold_under(key).await? {
            let same = r.resource == item.resource() && r.quantity == amount.count();
            return if same {
                Ok(HoldVerdict::Held(held_of(&r)?))
            } else {
                Err(Error::Conflict("this key already holds something else"))
            };
        }
        let r = self
            .new_request(
                item.resource(),
                amount.count(),
                window.from(),
                window.until(),
                &self.actor,
                &subject(key),
                "",
            )
            .await?;
        let r = match self.confirm_request(r.id).await {
            Ok(r) => r,
            Err(Error::NotFree { free, .. }) => {
                self.withdraw(&r).await?;
                return Ok(HoldVerdict::NotEnough(self.shortage(free)));
            }
            Err(e) => return Err(e),
        };
        // Written: look again, because another process with its own lock may have written at the same time.
        let resource = self.require_resource(r.resource).await?;
        if let Err(Error::NotFree { free, .. }) = self.ensure_fits(&resource, &r).await {
            self.withdraw(&r).await?;
            return Ok(HoldVerdict::NotEnough(self.shortage(free)));
        }
        Ok(HoldVerdict::Held(held_of(&r)?))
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
        self.hold_under(key).await?.as_ref().map(held_of).transpose()
    }

    async fn sweep(&self, now: Timestamp) -> Result<usize> {
        let _write = self.lock.lock().await;
        self.sweep_locked(now).await
    }
}
