//! The conformance suite of the contract `module_v1` (crate `fs-kernel-module`) against the real service (`Guarded<ResourceCore>` over the
//! socket) in this process with a store in memory.
//!
//! Pattern: Template Method (the rules are the suite's; the fixture is `Resource` below). A rule the fixture cannot set up is skipped by
//! the suite, never passed; what is skipped here is listed with its reason.
#![cfg(unix)]
#![allow(clippy::redundant_closure_for_method_calls)] // the rule name type of the kit is not nameable from this crate

mod common;

use common::{invoke, item, me, serve, stocked, when};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_module::conformance::run_conformance;
use fs_kernel_module::{
    CommandKind, DeclaredCommand, DeclaredForm, FormSourceFixture, Sample, Verify, read_commands,
};
use fs_rpc::OsUserIsPerson;
use tokio::task::LocalSet;

const FORM: &str = "single-record@1.2.0";
/// The hold the suite finds in the form, and releases.
const SEEDED: &str = "seeded";

/// The suite's view of the resource module: two connections of the same service.
struct Resource {
    client: form_source::Client,
    other: form_source::Client,
    item: String,
}

impl FormSourceFixture for Resource {
    fn client(&self) -> form_source::Client {
        self.client.clone()
    }

    fn level(&self) -> u32 {
        fs_resource_service::LEVEL
    }

    fn second(&self) -> Option<form_source::Client> {
        Some(self.other.clone())
    }

    fn provider(&self) -> Option<&str> {
        Some(fs_resource_service::PROVIDER)
    }

    fn forms(&self) -> Vec<DeclaredForm> {
        let forms: serde_json::Value = serde_json::from_str(fs_resource_service::FORMS).unwrap();
        let fields: Vec<String> = forms[0]["fields"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        let mut form = DeclaredForm::new(FORM, fields);
        SEEDED.clone_into(&mut form.scope);
        vec![form]
    }

    fn commands(&self) -> Vec<DeclaredCommand> {
        read_commands(fs_resource_service::COMMANDS, |key| {
            if key == "resources.stock.hold" {
                CommandKind::Set
            } else {
                CommandKind::Record
            }
        })
        .unwrap()
    }

    fn samples(&self) -> Vec<Sample> {
        let a = |k: &str, v: &str| (k.to_owned(), v.to_owned());
        let mut hold = Sample::new("resources.stock.hold", "");
        hold.args = vec![
            a("key", "made"),
            a("item", &self.item),
            a("amount", "1"),
            a("from", &when(0)),
            a("until", &when(24)),
        ];
        // idempotent on its key: it makes no record with an id of its own (see `commands.rs`)
        hold.makes_record = false;
        let mut release = Sample::new("resources.stock.release", SEEDED);
        release.verify = Verify::Gone {
            form: FORM.into(),
            record: SEEDED.into(),
        };
        let mut look_up = Sample::new("resources.stock.held", SEEDED);
        look_up.makes_record = true; // it names the hold it found
        vec![hold, look_up, release]
    }

    fn strict_scope(&self) -> bool {
        true
    }
}

#[tokio::test(flavor = "current_thread")]
async fn the_suite_of_module_v1_passes_on_the_resource_service() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let (repo, thing) = stocked(10).await;
    LocalSet::new()
        .run_until(async {
            let (socket, _stop) = serve(repo, dir.path(), me(), OsUserIsPerson).await;
            let c = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            let other = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            let seeded = [
                ("key", SEEDED),
                ("item", &item(&thing)),
                ("amount", "2"),
                ("from", &when(0)),
                ("until", &when(24)),
            ];
            assert!(
                !invoke(&c.client, "resources.stock.hold", "", &seeded)
                    .await
                    .failed
            );
            let fixture = Resource {
                client: c.client.clone(),
                other: other.client.clone(),
                item: item(&thing),
            };
            let report = run_conformance(&fixture).await;
            assert!(report.failures().is_empty(), "{:#?}", report.failures());
            // Skipped, never passed: level 1 has no revert, step or change rows (a card: log the holds for taking back); no type of the source
            // is read; the fixture cannot lock a record or set and has no image field; no command is rights-per-person.
            assert!(
                report.skipped().iter().map(|s| s.as_str()).all(|s| {
                    [
                        "T source type",
                        "6 unknown scope at watch",
                        "9 resources.stock.",
                        "11 forbidden",
                        "20 blob",
                        "L2-",
                        "HR",
                        "W1-W10",
                        "TC1-TC6",
                        "23 function sets",
                        "18 twice",
                        "21 place",
                        "22 standard",
                    ]
                    .iter()
                    .any(|p| s.starts_with(p))
                }),
                "{:#?}",
                report.skipped()
            );
            assert!(report.checked() > 20, "{}", report.checked());
        })
        .await;
}
