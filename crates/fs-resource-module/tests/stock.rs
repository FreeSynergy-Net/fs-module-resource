//! The port `Stock`: hold, release, held, idempotence on the key, expiry, no number unless shown, and the race for the last unit.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use common::{ME, Stores, amount, make, stores, t};
use fs_kernel_types::{
    BaseKinds, BasicValue, Decimal, KindName, Measure, Reference, SpecificationRef, UnitRef,
};
use fs_resource_module::{
    Error, HoldKey, HoldVerdict, HoldWindow, Released, ResourceKind, ResourceRepo, Stock,
    StockAmount, StockItem,
};

/// A repo whose clock stands at hour 0 of the test calendar (the test times lie in the past of the system clock).
fn repo_for(s: &Stores, actor: &str) -> ResourceRepo {
    common::repo_for(s, actor).with_clock(|| t(0))
}

async fn setup() -> (ResourceRepo, Stores) {
    let s = stores().await;
    (repo_for(&s, ME), s)
}

fn key(text: &str) -> HoldKey {
    HoldKey::parse(text).unwrap()
}

fn window(from: i64, until: i64) -> HoldWindow {
    HoldWindow::new(t(from), t(until)).unwrap()
}

#[test]
fn values_are_checked_once_at_the_edge() {
    assert!(HoldKey::parse("  ").is_err());
    assert!(StockAmount::new(common::pieces(0)).is_err());
    assert!(StockAmount::new(common::pieces(-2)).is_err());
    let half = Measure::new(
        Decimal::new(15, 1).unwrap(),
        UnitRef::ucum("{piece}").unwrap(),
    );
    assert!(StockAmount::new(half).is_err());
    // a reference that names no resource id is no stock item
    let plain = Reference::parse("https://example.org/products/flour").unwrap();
    let spec =
        SpecificationRef::from_reference(plain, KindName::resource_specification(), &BaseKinds)
            .unwrap();
    assert!(StockItem::of(spec).is_err());
    assert!(HoldWindow::new(t(2), t(2)).is_err());
}

#[tokio::test]
async fn a_hold_is_made_found_and_released() {
    let (repo, _) = setup().await;
    let flour = common::item(&make(&repo, ResourceKind::Material, 5).await);
    let verdict = repo
        .hold(&key("o1:1"), flour.clone(), amount(3), window(0, 24))
        .await
        .unwrap();
    let HoldVerdict::Held(held) = verdict else {
        panic!("{verdict:?}")
    };
    assert_eq!(held.amount.measure(), &common::pieces(3));
    assert_eq!(repo.held(&key("o1:1")).await.unwrap(), Some(held));
    assert_eq!(
        repo.release(&key("o1:1")).await.unwrap(),
        Released::Released
    );
    assert_eq!(
        repo.release(&key("o1:1")).await.unwrap(),
        Released::NothingHeld
    );
    assert_eq!(repo.held(&key("o1:1")).await.unwrap(), None);
}

#[tokio::test]
async fn the_same_key_is_one_hold_and_another_amount_is_a_conflict() {
    let (repo, _) = setup().await;
    let flour = common::item(&make(&repo, ResourceKind::Material, 5).await);
    let first = repo
        .hold(&key("k"), flour.clone(), amount(3), window(0, 24))
        .await
        .unwrap();
    let again = repo
        .hold(&key("k"), flour.clone(), amount(3), window(0, 24))
        .await
        .unwrap();
    assert_eq!(first, again);
    // 3 held once, not twice: 2 are still free.
    assert!(matches!(
        repo.hold(&key("other"), flour.clone(), amount(2), window(0, 24))
            .await
            .unwrap(),
        HoldVerdict::Held(_)
    ));
    let other = repo
        .hold(&key("k"), flour.clone(), amount(1), window(0, 24))
        .await;
    assert!(matches!(other, Err(Error::Conflict(_))));
}

#[tokio::test]
async fn not_enough_says_no_number_unless_the_seller_shows_stock() {
    let (repo, _) = setup().await;
    let flour = common::item(&make(&repo, ResourceKind::Material, 2).await);
    let HoldVerdict::NotEnough(hidden) = repo
        .hold(&key("a"), flour.clone(), amount(3), window(0, 24))
        .await
        .unwrap()
    else {
        panic!("must be refused")
    };
    assert_eq!(hidden.free(), None);
    let shown = repo.clone().with_stock_shown(true);
    let HoldVerdict::NotEnough(open) = shown
        .hold(&key("b"), flour.clone(), amount(3), window(0, 24))
        .await
        .unwrap()
    else {
        panic!("must be refused")
    };
    assert_eq!(open.free(), Some(&common::pieces(2)));
    assert_eq!(
        repo.held(&key("a")).await.unwrap(),
        None,
        "a refused hold holds nothing"
    );
}

#[tokio::test]
async fn an_expired_hold_releases_itself_and_frees_the_stock() {
    let (repo, _) = setup().await;
    let hours = Arc::new(AtomicI64::new(0));
    let clock = hours.clone();
    let repo = repo.with_clock(move || t(clock.load(Ordering::SeqCst)));
    let flour = common::item(&make(&repo, ResourceKind::Material, 1).await);
    repo.hold(&key("abandoned"), flour.clone(), amount(1), window(0, 2))
        .await
        .unwrap();
    // Before the end it still holds the last unit.
    assert!(matches!(
        repo.hold(&key("next"), flour.clone(), amount(1), window(1, 3))
            .await
            .unwrap(),
        HoldVerdict::NotEnough(_)
    ));
    hours.store(3, Ordering::SeqCst);
    // After the end the next hold sweeps it away by itself.
    assert!(matches!(
        repo.hold(&key("next"), flour.clone(), amount(1), window(3, 5))
            .await
            .unwrap(),
        HoldVerdict::Held(_)
    ));
    assert_eq!(repo.held(&key("abandoned")).await.unwrap(), None);
    assert_eq!(
        repo.sweep(t(10)).await.unwrap(),
        1,
        "the sweep releases what ended"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_buyers_race_for_the_last_unit_exactly_one_gets_it() {
    for round in 0..10 {
        let (repo, _) = setup().await;
        let item = common::item(&make(&repo, ResourceKind::Material, 1).await);
        let (a, b) = (repo.clone(), repo.clone());
        let (ka, kb) = (key("a"), key("b"));
        let (ia, ib) = (item.clone(), item);
        let (ra, rb) = tokio::join!(
            tokio::spawn(async move { a.hold(&ka, ia, amount(1), window(0, 24)).await }),
            tokio::spawn(async move { b.hold(&kb, ib, amount(1), window(0, 24)).await }),
        );
        let wins = [ra.unwrap().unwrap(), rb.unwrap().unwrap()]
            .iter()
            .filter(|v| matches!(v, HoldVerdict::Held(_)))
            .count();
        assert_eq!(wins, 1, "round {round}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_services_with_their_own_locks_never_oversell_the_last_unit() {
    // Two repos on ONE store share no lock (two service processes): the check after the write is what keeps the stock whole.
    for round in 0..20 {
        let s = stores().await;
        let (one, two) = (
            repo_for(&s, ME),
            repo_for(&s, "https://example.org/people/you"),
        );
        let item = common::item(&make(&one, ResourceKind::Material, 1).await);
        let (ka, kb) = (key("a"), key("b"));
        let (ia, ib) = (item.clone(), item);
        let (ra, rb) = tokio::join!(
            tokio::spawn(async move { one.hold(&ka, ia, amount(1), window(0, 24)).await }),
            tokio::spawn(async move { two.hold(&kb, ib, amount(1), window(0, 24)).await }),
        );
        let wins = [ra.unwrap().unwrap(), rb.unwrap().unwrap()]
            .iter()
            .filter(|v| matches!(v, HoldVerdict::Held(_)))
            .count();
        assert!(
            wins <= 1,
            "round {round}: oversold, {wins} holds of one unit"
        );
    }
}

#[tokio::test]
async fn an_amount_in_another_unit_than_the_stock_is_refused() {
    let (repo, _) = setup().await;
    let flour = common::item(&make(&repo, ResourceKind::Material, 5).await);
    let grams = Measure::new(Decimal::from_i64(2), UnitRef::ucum("g").unwrap());
    let refused = repo
        .hold(
            &key("g"),
            flour.clone(),
            StockAmount::new(grams).unwrap(),
            window(0, 24),
        )
        .await;
    assert!(matches!(refused, Err(Error::Invalid(_))));
    assert!(repo.held(&key("g")).await.unwrap().is_none());
}
