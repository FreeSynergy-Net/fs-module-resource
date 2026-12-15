//! Shared helpers of the integration tests.

#![allow(dead_code)] // each test file uses a different subset

pub mod failing;
pub mod twinning;

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use fs_kernel_types::{
    BaseKinds, BasicValue, Decimal, KindName, Measure, Reference, SpecificationRef, UnitRef,
};
use fs_objects::{ObjectId, Timestamp, TursoStore};
use fs_resource_module::{
    GroupLookup, Reservation, ReservationState, Resource, ResourceKind, ResourceRepo, Result,
    StockAmount, StockItem,
};

/// The stock item of a resource: its `urn:uuid:` reference, read as a `ResourceSpecification`.
pub fn item(resource: &Resource) -> StockItem {
    let target = Reference::parse(&format!("urn:uuid:{}", resource.id)).unwrap();
    let spec =
        SpecificationRef::from_reference(target, KindName::resource_specification(), &BaseKinds)
            .unwrap();
    StockItem::of(spec).unwrap()
}

/// A whole number of pieces, the unit the test resources count in.
pub fn pieces(count: i64) -> Measure {
    Measure::new(Decimal::from_i64(count), UnitRef::ucum("{piece}").unwrap())
}

/// A stock amount of `count` pieces.
pub fn amount(count: i64) -> StockAmount {
    StockAmount::new(pieces(count)).unwrap()
}

/// A volatile store with the fixed test owner.
async fn open_store() -> TursoStore {
    TursoStore::open_with(":memory:", fs_objects::testing::options())
        .await
        .unwrap()
}

pub const ME: &str = "https://example.org/people/me";

/// The two stores of a program: the main one, and the one private records live in.
/// Derefs to the main store.
pub struct Stores {
    pub main: Arc<TursoStore>,
    pub private: Arc<TursoStore>,
}

impl std::ops::Deref for Stores {
    type Target = TursoStore;
    fn deref(&self) -> &TursoStore {
        &self.main
    }
}

/// Two fresh in-memory stores.
pub async fn stores() -> Stores {
    Stores {
        main: Arc::new(open_store().await),
        private: Arc::new(open_store().await),
    }
}

/// A repository over fresh stores, and the stores.
pub async fn setup() -> (ResourceRepo, Stores) {
    let s = stores().await;
    (repo_for(&s, ME), s)
}

/// Another view of the same stores, acting for `actor`.
pub fn repo_for(s: &Stores, actor: &str) -> ResourceRepo {
    ResourceRepo::new(s.main.clone(), s.private.clone(), actor).with_instance("example.org")
}

/// The IRI of person `n`.
pub fn person(n: &str) -> String {
    format!("https://example.org/people/{n}")
}

/// A point in time `h` hours after Monday 2026-03-02 00:00 UTC.
pub fn t(h: i64) -> Timestamp {
    Timestamp::from_timestamp(1_772_409_600 + h * 3600, 0).unwrap()
}

/// A point in time `m` minutes after the same Monday.
pub fn min(m: i64) -> Timestamp {
    Timestamp::from_timestamp(1_772_409_600 + m * 60, 0).unwrap()
}

/// A new resource of `kind` with `quantity`.
pub async fn make(repo: &ResourceRepo, kind: ResourceKind, quantity: u32) -> Resource {
    repo.items()
        .create(kind, "Thing", quantity, "ucum:{piece}", "", "")
        .await
        .unwrap()
}

/// A requested reservation of `quantity` for `[from, to)` hours.
pub async fn ask(
    repo: &ResourceRepo,
    res: &Resource,
    quantity: u32,
    from: i64,
    to: i64,
) -> Reservation {
    repo.reservations()
        .request(res.id, quantity, t(from), t(to), ME, "", "")
        .await
        .unwrap()
}

/// A confirmed reservation of `quantity` for `[from, to)` hours.
pub async fn hold(
    repo: &ResourceRepo,
    res: &Resource,
    quantity: u32,
    from: i64,
    to: i64,
) -> Reservation {
    let r = ask(repo, res, quantity, from, to).await;
    let r = repo.reservations().confirm(r.id).await.unwrap();
    assert_eq!(r.state, ReservationState::Confirmed);
    r
}

/// Who is in which group, fixed for a test.
#[derive(Default)]
pub struct Roster(pub BTreeMap<ObjectId, Vec<String>>);

#[async_trait]
impl GroupLookup for Roster {
    async fn members(&self, group: ObjectId) -> Result<Vec<String>> {
        Ok(self.0.get(&group).cloned().unwrap_or_default())
    }
}

/// A capacity record of `minutes_per_week` for `[from, to)` hours, for whoever sets it.
pub fn cap(minutes_per_week: u32, from: i64, to: i64) -> fs_resource_module::Capacity {
    fs_resource_module::Capacity {
        id: ObjectId::new(),
        person: String::new(),
        from: t(from),
        to: t(to),
        minutes_per_week,
        note: "private note".into(),
    }
}
