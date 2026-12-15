//! The port `Stock`, review fixes: the repo clock sweeps (not the window asked for), one key through two locks is one hold, every hold ends at its window.

mod common;

use common::twinning::Twinning;
use common::{ME, Stores, amount, make, stores, t};
use fs_resource_module::{
    Error, HoldKey, HoldVerdict, HoldWindow, ReservationState, ResourceKind, ResourceRepo, Stock,
    StockItem,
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

#[tokio::test]
async fn m1_a_hold_for_a_future_window_does_not_end_a_valid_hold() {
    let (repo, _) = setup().await;
    let item = common::item(&make(&repo, ResourceKind::Material, 1).await);
    repo.hold(&key("a"), item.clone(), amount(1), window(0, 10))
        .await
        .unwrap();
    let later = repo
        .hold(&key("b"), item.clone(), amount(1), window(20, 30))
        .await
        .unwrap();
    assert!(matches!(later, HoldVerdict::Held(_)));
    assert!(
        repo.held(&key("a")).await.unwrap().is_some(),
        "A is valid until hour 10 and stays"
    );
    // And A still counts: a hold overlapping A is refused.
    assert!(matches!(
        repo.hold(&key("c"), item.clone(), amount(1), window(5, 8))
            .await
            .unwrap(),
        HoldVerdict::NotEnough(_)
    ));
}

#[tokio::test]
async fn m3_a_hold_on_material_ends_at_its_window() {
    let (repo, _) = setup().await;
    let item = common::item(&make(&repo, ResourceKind::Material, 1).await);
    repo.hold(&key("abandoned"), item.clone(), amount(1), window(0, 2))
        .await
        .unwrap();
    // The clock stands at hour 0, so nothing was swept: the hold alone must not block the time after its window.
    assert!(matches!(
        repo.hold(&key("after"), item.clone(), amount(1), window(2, 4))
            .await
            .unwrap(),
        HoldVerdict::Held(_)
    ));
}

/// Two services on one store with separate locks: `one` writes through a store that lets `two` (the other process) write its twin of
/// the same key at the moment `one` has written, before `one` looks again. `older_twin`: the twin was requested before `one` started,
/// so its id is older than `one`'s hold.
async fn twin_race(
    stock: u32,
    older_twin: bool,
    twin_amount: u32,
) -> (Result<HoldVerdict, Error>, ResourceRepo, StockItem) {
    let s = stores().await;
    let two = repo_for(&s, "https://example.org/people/you");
    let item = common::item(&make(&two, ResourceKind::Material, stock).await);
    let pre = if older_twin {
        Some(
            two.reservations()
                .request(
                    item.resource(),
                    twin_amount,
                    t(0),
                    t(24),
                    ME,
                    "stock:same",
                    "ResourceSpecification",
                )
                .await
                .unwrap(),
        )
    } else {
        None
    };
    let other = two.clone();
    let stocked = item.resource();
    let hook: common::twinning::Hook = Box::pin(async move {
        let r = match pre {
            Some(r) => r,
            None => other
                .reservations()
                .request(
                    stocked,
                    twin_amount,
                    t(0),
                    t(24),
                    ME,
                    "stock:same",
                    "ResourceSpecification",
                )
                .await
                .unwrap(),
        };
        other.reservations().confirm(r.id).await.unwrap();
    });
    let wrapped = Twinning::new(s.main.clone(), hook);
    let one = ResourceRepo::new(wrapped, s.private.clone(), ME)
        .with_instance("example.org")
        .with_clock(|| t(0));
    let verdict = one
        .hold(&key("same"), item.clone(), amount(1), window(0, 24))
        .await;
    (verdict, two, item)
}

async fn confirmed_under_same(repo: &ResourceRepo, item: StockItem) -> usize {
    let all = repo
        .reservations()
        .of_resource(item.resource(), t(0), t(24), None)
        .await
        .unwrap()
        .items;
    all.iter()
        .filter(|r| r.state == ReservationState::Confirmed && r.subject == "stock:same")
        .count()
}

#[tokio::test]
async fn m2_an_older_twin_of_the_key_leaves_one_hold_and_both_answer_held() {
    let (verdict, two, item) = twin_race(2, true, 1).await;
    // The twin is older (id): `one` withdraws and answers with the twin's hold.
    assert!(matches!(verdict.unwrap(), HoldVerdict::Held(_)));
    assert_eq!(confirmed_under_same(&two, item).await, 1);
    assert!(two.held(&key("same")).await.unwrap().is_some());
}

#[tokio::test]
async fn m4_with_stock_one_the_twin_does_not_overbook_the_real_hold() {
    // Stock 1, the twin is OLDER: the twin keeps the unit, `one` withdraws and says Held(twin); the unit is held exactly once.
    let (verdict, two, item) = twin_race(1, true, 1).await;
    assert!(matches!(verdict.unwrap(), HoldVerdict::Held(_)));
    assert_eq!(confirmed_under_same(&two, item).await, 1);
    assert!(
        two.held(&key("same")).await.unwrap().is_some(),
        "the answer Held must mean a hold stands"
    );
}

#[tokio::test]
async fn m4_with_stock_one_the_older_hold_stays_when_the_twin_is_younger() {
    // `one` is the older: it keeps the unit although a younger twin was written (the twin counts as ONE with it).
    let (verdict, two, item) = twin_race(1, false, 1).await;
    assert!(
        matches!(verdict.unwrap(), HoldVerdict::Held(_)),
        "the hold must not withdraw itself over its own twin"
    );
    assert!(two.held(&key("same")).await.unwrap().is_some());
    assert!(confirmed_under_same(&two, item).await >= 1);
}

#[tokio::test]
async fn n1_a_twin_of_another_amount_is_a_conflict_and_holds_nothing_of_ours() {
    let (verdict, two, item) = twin_race(5, true, 2).await;
    assert!(matches!(verdict, Err(Error::Conflict(_))));
    assert_eq!(
        confirmed_under_same(&two, item).await,
        1,
        "only the twin's hold is left"
    );
}
