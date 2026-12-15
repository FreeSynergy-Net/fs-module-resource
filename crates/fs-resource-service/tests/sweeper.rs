//! The sweep on a timer: an expired hold goes without anybody asking, a live one stays, and the timer ends with the stop.
//!
//! Pattern: Scenario test - the real `Sweeper` over a `ResourceRepo` in memory with a clock the test moves, and paused tokio time.
#![cfg(unix)]

mod common;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use common::{at, stocked};
use fs_kernel_types::{BaseKinds, BasicValue as _, KindName, Reference, SpecificationRef};
use fs_resource_module::{HoldKey, HoldVerdict, HoldWindow, Stock, StockAmount, StockItem};
use fs_resource_service::Sweeper;
use fs_rpc::Stop;

async fn held(
    repo: &impl Stock,
    thing: &fs_resource_module::Resource,
    key: &str,
    until: i64,
) -> HoldKey {
    let target = Reference::parse(&format!("urn:uuid:{}", thing.id)).unwrap();
    let spec =
        SpecificationRef::from_reference(target, KindName::resource_specification(), &BaseKinds)
            .unwrap();
    let key = HoldKey::parse(key).unwrap();
    let amount = StockAmount::new(fs_kernel_types::Measure::new(
        fs_kernel_types::Decimal::from_i64(1),
        fs_kernel_types::UnitRef::ucum("{piece}").unwrap(),
    ))
    .unwrap();
    let verdict = repo
        .hold(
            &key,
            StockItem::of(spec).unwrap(),
            amount,
            HoldWindow::new(at(0), at(until)).unwrap(),
        )
        .await
        .unwrap();
    assert!(matches!(verdict, HoldVerdict::Held(_)));
    key
}

#[tokio::test(flavor = "current_thread", start_paused = true)]
async fn the_timer_lets_an_expired_hold_go_and_keeps_a_live_one_and_ends_with_the_stop() {
    let (repo, thing) = stocked(5).await;
    let (short, long) = (
        held(&repo, &thing, "short", 2).await,
        held(&repo, &thing, "long", 48).await,
    );
    let now = Rc::new(Cell::new(1_i64));
    let clock = {
        let now = now.clone();
        Rc::new(move || at(now.get()))
    };
    let stop = Stop::new();
    let sweeper = Sweeper::new(repo.clone(), clock, Duration::from_secs(60), stop.clone());
    let local = tokio::task::LocalSet::new();
    local
        .run_until(async {
            let task = tokio::task::spawn_local(sweeper.run());
            tokio::time::sleep(Duration::from_secs(61)).await;
            assert!(
                repo.held(&short).await.unwrap().is_some(),
                "not over at hour 1"
            );
            now.set(3);
            tokio::time::sleep(Duration::from_secs(61)).await;
            assert!(
                repo.held(&short).await.unwrap().is_none(),
                "over at hour 3: swept"
            );
            assert!(repo.held(&long).await.unwrap().is_some(), "still live");
            stop.request();
            task.await.unwrap();
        })
        .await;
}
