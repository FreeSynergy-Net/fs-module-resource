//! The ONE way the resource module comes into being: from the start value of the shell.
//!
//! Pattern: Factory Method - the owner (ready, never asked for here), the data folder, the clock, the stop and who on a connection is a
//! person come from the composition root; no owner makes no module. The stock is `ResourceRepo` over the store `objects.db` and the
//! private store `private.db` in the data folder; a test brings its own provider of the port to `build_over`.

use std::io;
use std::sync::Arc;

use fs_kernel_rights::OwnerOnly;
use fs_kernel_types::PersonRef;
use fs_objects::{OpenOptions, TursoStore};
use fs_resource_module::{ResourceRepo, Stock};
use fs_rpc::{Ports, Start, prepare_data_dir};

use crate::core::ResourceCore;
use crate::service::ResourceService;

/// The name in front of every line of the module.
pub(crate) const NAME: &str = "fs-resource-service";

/// The actor of the store itself; the owner acts through every connection.
const STORE_ACTOR: &str = "urn:freesynergy:module:resource";

/// The stock over the two stores in [`Start::data`], owned by [`Start::owner`].
///
/// # Errors
/// The start value has no owner (nothing is opened then), the data folder is not private to this user or cannot be made, or a store does
/// not open or is another owner's.
pub async fn open(start: &Start) -> io::Result<ResourceRepo> {
    let owner = start
        .owner()
        .cloned()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the start value has no owner"))?;
    let data = prepare_data_dir(start.data())?;
    let options = OpenOptions::default().with_owner(owner);
    let main = TursoStore::open_with(data.join("objects.db"), options.clone())
        .await
        .map_err(io::Error::other)?;
    let private = TursoStore::open_with(data.join("private.db"), options)
        .await
        .map_err(io::Error::other)?;
    Ok(ResourceRepo::new(
        Arc::new(main),
        Arc::new(private),
        STORE_ACTOR,
    ))
}

/// The module over the stores of the start value. Call it inside the `LocalSet` of the program.
///
/// # Errors
/// As [`open`], and the start value has no ports.
pub async fn build(start: &Start) -> io::Result<ResourceService<ResourceRepo>> {
    let repo = open(start).await?;
    let owner = start
        .owner()
        .cloned()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the start value has no owner"))?;
    Ok(build_over(repo, owner, start.ports()?))
}

/// The module over a provider of the port `Stock` (the repo, or a test's) behind the door, with the rules of `me`.
#[must_use]
pub fn build_over<S: Stock + 'static>(stock: S, me: PersonRef, ports: Ports) -> ResourceService<S> {
    let core = ResourceCore::new(stock, Box::new(OwnerOnly::new(me)));
    ResourceService::guarding(core, ports, |why| {
        eprintln!("{NAME}: connection dropped, the system did not say who it is: {why:?}");
    })
}
