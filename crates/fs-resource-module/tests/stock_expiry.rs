//! The port `Stock`, review fixes: the repo clock sweeps (not the window asked for), one key through two locks is one hold, every hold ends at its window.

mod common;

use common::{ME, Stores, make, stores, t};
use fs_resource_module::{
    HoldKey, HoldVerdict, HoldWindow, ReservationState, ResourceKind, ResourceRepo, Stock,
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

fn amount(n: u32) -> StockAmount {
    StockAmount::new(n).unwrap()
}

fn window(from: i64, until: i64) -> HoldWindow {
    HoldWindow::new(t(from), t(until)).unwrap()
}

#[tokio::test]
async fn m1_a_hold_for_a_future_window_does_not_end_a_valid_hold() {
    let (repo, _) = setup().await;
    let item = StockItem::of(make(&repo, ResourceKind::Material, 1).await.id);
    repo.hold(&key("a"), item, amount(1), window(0, 10))
        .await
        .unwrap();
    let later = repo
        .hold(&key("b"), item, amount(1), window(20, 30))
        .await
        .unwrap();
    assert!(matches!(later, HoldVerdict::Held(_)));
    assert!(
        repo.held(&key("a")).await.unwrap().is_some(),
        "A is valid until hour 10 and stays"
    );
    // And A still counts: a hold overlapping A is refused.
    assert!(matches!(
        repo.hold(&key("c"), item, amount(1), window(5, 8))
            .await
            .unwrap(),
        HoldVerdict::NotEnough(_)
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn m2_the_same_key_through_two_locks_is_one_hold() {
    for round in 0..20 {
        let s = stores().await;
        let (one, two) = (
            repo_for(&s, ME),
            repo_for(&s, "https://example.org/people/you"),
        );
        let item = StockItem::of(make(&one, ResourceKind::Material, 2).await.id);
        let check = one.clone();
        let (ra, rb) = tokio::join!(
            tokio::spawn(
                async move { one.hold(&key("same"), item, amount(1), window(0, 24)).await }
            ),
            tokio::spawn(
                async move { two.hold(&key("same"), item, amount(1), window(0, 24)).await }
            ),
        );
        let (a, b) = (ra.unwrap().unwrap(), rb.unwrap().unwrap());
        assert!(
            matches!(a, HoldVerdict::Held(_)) && a == b,
            "round {round}: {a:?} {b:?}"
        );
        let all = check
            .reservations()
            .of_resource(item.resource(), t(0), t(24), None)
            .await
            .unwrap()
            .items;
        let confirmed = all
            .iter()
            .filter(|r| r.state == ReservationState::Confirmed)
            .count();
        assert_eq!(
            confirmed, 1,
            "round {round}: one key is one hold, not {confirmed}"
        );
    }
}

#[tokio::test]
async fn m3_a_hold_on_material_ends_at_its_window() {
    let (repo, _) = setup().await;
    let item = StockItem::of(make(&repo, ResourceKind::Material, 1).await.id);
    repo.hold(&key("abandoned"), item, amount(1), window(0, 2))
        .await
        .unwrap();
    // The clock stands at hour 0, so nothing was swept: the hold alone must not block the time after its window.
    assert!(matches!(
        repo.hold(&key("after"), item, amount(1), window(2, 4))
            .await
            .unwrap(),
        HoldVerdict::Held(_)
    ));
}
