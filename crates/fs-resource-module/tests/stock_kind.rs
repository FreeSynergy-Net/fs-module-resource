//! The port `Stock`, review round 2: the kind of the item is a typed member (never the note), the unit counts for a replay, and an
//! unreadable legacy unit text is refused.

mod common;

use common::{ME, Stores, amount, make, stores, t};
use fs_kernel_types::{Decimal, Measure, UnitRef};
use fs_objects::Query;
use fs_objects::traits::{ObjectQuery, ObjectRepository};
use fs_resource_module::{
    Error, HoldKey, HoldVerdict, HoldWindow, ResourceKind, ResourceRepo, Stock, StockAmount,
};

fn repo_for(s: &Stores) -> ResourceRepo {
    common::repo_for(s, ME).with_clock(|| t(0))
}

fn key(text: &str) -> HoldKey {
    HoldKey::parse(text).unwrap()
}

fn window() -> HoldWindow {
    HoldWindow::new(t(0), t(24)).unwrap()
}

/// Rewrite the stored hold under `key`: set its note, and drop the typed kind member (an old hold) when `old`.
async fn rewrite(s: &Stores, key: &str, note: &str, old: bool) {
    let q = Query::new().with_index("subject", format!("stock:{key}"));
    let mut found = ObjectQuery::query(&*s.main, &q).await.unwrap();
    let mut o = found.remove(0);
    let doc = o.content.as_object_mut().unwrap();
    doc.insert("fs:note".into(), note.into());
    if old {
        assert!(doc.remove("fs:item_kind").is_some());
    }
    ObjectRepository::put(&*s.main, o, ME).await.unwrap();
}

#[tokio::test]
async fn an_edited_note_or_an_old_hold_still_reads_back() {
    let s = stores().await;
    let repo = repo_for(&s);
    let flour = common::item(&make(&repo, ResourceKind::Material, 5).await);
    let HoldVerdict::Held(first) = repo
        .hold(&key("n"), flour.clone(), amount(2), window())
        .await
        .unwrap()
    else {
        panic!("must be held")
    };
    rewrite(&s, "n", "someone typed here", false).await;
    assert_eq!(repo.held(&key("n")).await.unwrap(), Some(first.clone()));
    // an old hold: no typed kind, an empty note
    rewrite(&s, "n", "", true).await;
    assert_eq!(repo.held(&key("n")).await.unwrap(), Some(first));
}

#[tokio::test]
async fn a_replay_in_another_unit_is_refused_not_held() {
    let s = stores().await;
    let repo = repo_for(&s);
    let flour = common::item(&make(&repo, ResourceKind::Material, 9).await);
    repo.hold(&key("u"), flour.clone(), amount(5), window())
        .await
        .unwrap();
    let kilos = Measure::new(Decimal::from_i64(5), UnitRef::ucum("kg").unwrap());
    let replay = repo
        .hold(&key("u"), flour, StockAmount::new(kilos).unwrap(), window())
        .await;
    assert!(matches!(replay, Err(Error::Invalid(_))), "{replay:?}");
}

#[tokio::test]
async fn only_an_empty_unit_text_counts_as_pieces() {
    let s = stores().await;
    let repo = repo_for(&s);
    let made = |unit: &'static str| {
        let repo = repo.clone();
        async move {
            let r = repo
                .items()
                .create(ResourceKind::Material, "Thing", 5, unit, "", "")
                .await
                .unwrap();
            common::item(&r)
        }
    };
    // empty: the legacy count of pieces
    let empty = made("").await;
    assert!(matches!(
        repo.hold(&key("e"), empty, amount(1), window()).await,
        Ok(HoldVerdict::Held(_))
    ));
    // a bare legacy text is no unit reference: refused, never pieces
    for text in ["kg", "piece"] {
        let legacy = made(text).await;
        let refused = repo.hold(&key(text), legacy, amount(1), window()).await;
        assert!(
            matches!(refused, Err(Error::Invalid(_))),
            "{text}: {refused:?}"
        );
        assert!(repo.held(&key(text)).await.unwrap().is_none());
    }
}
