//! The resource service end to end: hold, held, release over the socket like a frontend; the answers yes / not enough; refusals; a bot at the door.
//!
//! Pattern: Scenario test - a real `Guarded<ResourceCore>` over a `ResourceRepo` in memory, called over the socket.
#![cfg(unix)]

mod common;

use common::{invoke, item, me, page_with, serve, stocked, stranger, when};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_rpc::{AllBots, OsUserIsPerson};
use tokio::task::LocalSet;

const RECORD: &str = "single-record@1.2.0";

macro_rules! connected {
    ($thing:ident, $s:ident, $stock:expr, $body:block) => {{
        let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
        let (repo, $thing) = stocked($stock).await;
        LocalSet::new()
            .run_until(async {
                let (socket, _stop) = serve(repo, dir.path(), me(), OsUserIsPerson).await;
                let c = fs_rpc::connect::<form_source::Client>(&socket)
                    .await
                    .unwrap();
                let $s = &c.client;
                $body
            })
            .await;
    }};
}

fn hold_args<'a>(
    item: &'a str,
    amount: &'a str,
    from: &'a str,
    until: &'a str,
) -> Vec<(&'a str, &'a str)> {
    vec![
        ("item", item),
        ("amount", amount),
        ("from", from),
        ("until", until),
    ]
}

async fn hold(s: &form_source::Client, key: &str, args: &[(&str, &str)]) -> common::Answer {
    let mut all = vec![("key", key)];
    all.extend_from_slice(args);
    invoke(s, "resources.stock.hold", "", &all).await
}

#[tokio::test(flavor = "current_thread")]
async fn a_hold_is_made_read_back_and_released() {
    connected!(thing, s, 5, {
        let (item, from, until) = (item(&thing), when(0), when(24));
        let said = hold(s, "o1:1", &hold_args(&item, "3", &from, &until)).await;
        assert!(!said.failed, "{said:?}");
        assert_eq!(
            (said.text.as_str(), said.record.as_str()),
            ("stock-held", "")
        );

        let held = invoke(s, "resources.stock.held", "o1:1", &[]).await;
        assert_eq!(
            (held.text.as_str(), held.record.as_str()),
            ("stock-held", "o1:1")
        );
        let shown = page_with(s, RECORD, "o1:1", "", 0).await.unwrap();
        let row = &shown.rows[0];
        assert_eq!(common::field(row, "amount"), "3 piece");
        assert_eq!(common::field(row, "item"), item);
        assert_eq!(row.1, ["resources.stock.release"]);

        let gone = invoke(s, "resources.stock.release", "o1:1", &[]).await;
        assert_eq!(gone.text, "stock-released");
        // nothing is held any more: the contract says unknown-record, for the release again, the look-up and the form
        let again = invoke(s, "resources.stock.release", "o1:1", &[]).await;
        assert!(
            again.failed && again.kind == "form-source-unknown-record",
            "{again:?}"
        );
        let none = invoke(s, "resources.stock.held", "o1:1", &[]).await;
        assert!(
            none.failed && none.kind == "form-source-unknown-record",
            "{none:?}"
        );
        assert!(page_with(s, RECORD, "o1:1", "", 0).await.is_err());
    });
}

#[tokio::test(flavor = "current_thread")]
async fn the_same_key_is_one_hold_and_too_much_is_not_enough() {
    connected!(thing, s, 5, {
        let (item, from, until) = (item(&thing), when(0), when(24));
        let first = hold(s, "k", &hold_args(&item, "3", &from, &until)).await;
        let replay = hold(s, "k", &hold_args(&item, "3", &from, &until)).await;
        assert_eq!(
            (first.text.as_str(), replay.text.as_str()),
            ("stock-held", "stock-held")
        );
        let other = hold(s, "k2", &hold_args(&item, "3", &from, &until)).await;
        assert!(!other.failed, "{other:?}");
        assert_eq!(
            other.text, "stock-not-enough",
            "the seller shows no stock: no number"
        );
        let conflict = hold(s, "k", &hold_args(&item, "4", &from, &until)).await;
        assert!(conflict.failed, "{conflict:?}");
    });
}

#[tokio::test(flavor = "current_thread")]
async fn bad_arguments_are_refused_with_their_field() {
    connected!(thing, s, 5, {
        let (item, from, until) = (item(&thing), when(0), when(24));
        for (args, field) in [
            (hold_args(&item, "x", &from, &until), "amount"),
            (hold_args(&item, "0", &from, &until), "amount"),
            (hold_args(&item, "1.5", &from, &until), "amount"),
            (hold_args(&item, "1", &until, &from), "until"),
            (hold_args(&item, "1", "yesterday", &until), "from"),
            (hold_args("not a reference", "1", &from, &until), "item"),
            (
                vec![("amount", "1"), ("from", &from[..]), ("until", &until[..])],
                "item",
            ),
        ] {
            let said = hold(s, "k", &args).await;
            assert!(
                said.failed && said.kind == "form-source-bad-arguments",
                "{field}: {said:?}"
            );
            assert!(said.detail.starts_with(field), "{field}: {said:?}");
        }
        let unknown = invoke(
            s,
            "resources.stock.hold",
            "",
            &[("key", "k"), ("colour", "red")],
        )
        .await;
        assert!(unknown.failed, "{unknown:?}");
        let blank = invoke(s, "resources.stock.release", "", &[]).await;
        assert!(blank.failed && blank.detail.starts_with("key"), "{blank:?}");
        let twice = invoke(s, "resources.stock.release", "a", &[("key", "b")]).await;
        assert!(twice.failed, "{twice:?}");
        // nothing was held by all this
        assert!(invoke(s, "resources.stock.held", "k", &[]).await.failed);
    });
}

#[tokio::test(flavor = "current_thread")]
async fn a_stranger_and_a_bot_are_refused_at_the_door() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let (repo, thing) = stocked(5).await;
    LocalSet::new()
        .run_until(async {
            let (socket, _stop) = serve(repo.clone(), dir.path(), stranger(), OsUserIsPerson).await;
            let c = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            let said = hold(
                &c.client,
                "k",
                &hold_args(&item(&thing), "1", &when(0), &when(24)),
            )
            .await;
            assert!(said.failed, "{said:?}");
            assert_eq!(said.kind, "form-source-forbidden");
        })
        .await;
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let (socket, _stop) = serve(repo, dir.path(), me(), AllBots).await;
            let c = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            let said = hold(
                &c.client,
                "k",
                &hold_args(&item(&thing), "1", &when(0), &when(24)),
            )
            .await;
            assert!(said.failed, "{said:?}");
        })
        .await;
}
