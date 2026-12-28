//! Shared by the tests: a real service over the resource repo in memory with one stocked resource, one `invoke`, one page.
#![allow(dead_code)]

use std::sync::Arc;

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_rights::OwnerOnly;
use fs_kernel_types::{BasicValue as _, PersonArt, PersonRef, Reference};
use fs_objects::{Timestamp, TursoStore};
use fs_resource_module::{Resource, ResourceKind, ResourceRepo};
use fs_resource_service::{ResourceCore, ResourceService};
use fs_rpc::{ActorOfConnection, FixedPerson, Ports};
use tokio::sync::oneshot;

/// The owner of the tests.
pub fn me() -> PersonRef {
    PersonRef {
        id: Reference::parse("urn:uuid:01900000-0000-7000-8000-00000000000a").unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

/// Another person, who is not the owner.
pub fn stranger() -> PersonRef {
    PersonRef {
        id: Reference::parse("urn:uuid:01900000-0000-7000-8000-00000000000b").unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

/// A point in time `h` hours after Monday 2026-03-02 00:00 UTC (the clock of the tests stands at hour 0).
pub fn at(h: i64) -> Timestamp {
    Timestamp::from_timestamp(1_772_409_600 + h * 3600, 0).unwrap()
}

/// The same point as the text the wire carries.
pub fn when(h: i64) -> String {
    at(h).to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

async fn store() -> Arc<TursoStore> {
    Arc::new(
        TursoStore::open_with(":memory:", fs_objects::testing::options())
            .await
            .unwrap(),
    )
}

/// A repo over fresh stores (clock at hour 0) and one resource of `quantity` pieces.
pub async fn stocked(quantity: u32) -> (ResourceRepo, Resource) {
    let repo = ResourceRepo::new(
        store().await,
        store().await,
        "https://example.org/people/me",
    )
    .with_instance("example.org")
    .with_clock(|| at(0));
    let thing = repo
        .items()
        .create(
            ResourceKind::Material,
            "Flour",
            quantity,
            "ucum:{piece}",
            "",
            "",
        )
        .await
        .unwrap();
    (repo, thing)
}

/// The id of a resource as the item the wire names.
pub fn item(thing: &Resource) -> String {
    format!("urn:uuid:{}", thing.id)
}

/// A service over `repo` for `owner`, on `resources.sock` in `dir`; `actor` says person or bot. The rules are those of `me()`.
pub async fn serve(
    repo: ResourceRepo,
    dir: &std::path::Path,
    owner: PersonRef,
    actor: impl ActorOfConnection + 'static,
) -> (std::path::PathBuf, oneshot::Sender<()>) {
    let core = ResourceCore::new(repo, Box::new(OwnerOnly::new(me())));
    let service = ResourceService::guarding(core, Ports::new(actor, FixedPerson(owner)), |_| {});
    let socket = dir.join("resources.sock");
    let bound = fs_rpc::bind_socket(&socket).await.unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    tokio::task::spawn_local(async move {
        let _ = fs_rpc::serve_callers(bound, service, async {
            let _ = stopped.await;
        })
        .await;
    });
    (socket, stop)
}

/// The answer of one `invoke`.
#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    pub failed: bool,
    pub kind: String,
    pub detail: String,
    pub record: String,
    pub text: String,
}

/// One call.
pub async fn invoke(
    source: &form_source::Client,
    command: &str,
    record: &str,
    pairs: &[(&str, &str)],
) -> Answer {
    let mut request = source.invoke_request();
    {
        let mut p = request.get();
        p.set_command(command);
        p.set_record(record);
        let mut args = p.reborrow().init_args(u32::try_from(pairs.len()).unwrap());
        for (i, (k, v)) in pairs.iter().enumerate() {
            let mut a = args.reborrow().get(u32::try_from(i).unwrap());
            a.set_path(k);
            a.set_text(v);
        }
    }
    let answer = request.send().promise.await.unwrap();
    let answer = answer.get().unwrap();
    let text = |r: capnp::Result<capnp::text::Reader<'_>>| r.unwrap().to_string().unwrap();
    Answer {
        failed: answer.get_failed(),
        kind: text(answer.get_problem().unwrap().get_type()),
        detail: text(answer.get_problem().unwrap().get_detail()),
        record: text(answer.get_result().unwrap().get_record()),
        text: text(answer.get_result().unwrap().get_text()),
    }
}

/// One record: id, the commands it may run, the values by field name (a field may repeat), the revision.
pub type Row = (String, Vec<String>, Vec<(String, String)>, String);

/// One page: rows, the commands of the set, the exact total and the cursor of the next page.
pub struct Shown {
    pub rows: Vec<Row>,
    pub may: Vec<String>,
    pub total: Option<u64>,
    pub next: String,
}

pub fn field<'a>(row: &'a Row, name: &str) -> &'a str {
    row.2
        .iter()
        .find(|(p, _)| p == name)
        .map_or("", |(_, t)| t.as_str())
}

/// Every value of a repeated field, in order.
pub fn all<'a>(row: &'a Row, name: &str) -> Vec<&'a str> {
    row.2
        .iter()
        .filter(|(p, _)| p == name)
        .map(|(_, t)| t.as_str())
        .collect()
}

pub async fn page_with(
    source: &form_source::Client,
    form: &str,
    scope: &str,
    cursor: &str,
    limit: u32,
) -> Result<Shown, capnp::Error> {
    let mut request = source.page_request();
    {
        let mut p = request.get();
        p.set_form(form);
        p.set_scope(scope);
        p.set_limit(limit);
        p.init_cursor().set_opaque(cursor.as_bytes());
    }
    let answer = request.send().promise.await?;
    let answer = answer.get()?;
    let next = String::from_utf8(answer.get_next()?.get_opaque()?.to_vec()).unwrap();
    let page = answer.get_page()?;
    let texts = |l: capnp::text_list::Reader<'_>| {
        l.iter()
            .map(|t| t?.to_string().map_err(capnp::Error::from))
            .collect::<capnp::Result<Vec<_>>>()
    };
    let mut rows = Vec::new();
    for r in page.get_records()? {
        let values = r
            .get_values()?
            .iter()
            .map(|v| Ok((v.get_path()?.to_string()?, v.get_text()?.to_string()?)))
            .collect::<capnp::Result<Vec<_>>>()?;
        rows.push((
            r.get_id()?.to_string()?,
            texts(r.get_may()?)?,
            values,
            r.get_revision()?.to_string()?,
        ));
    }
    Ok(Shown {
        rows,
        may: texts(page.get_may()?)?,
        total: page.get_has_total().then(|| page.get_total()),
        next,
    })
}
