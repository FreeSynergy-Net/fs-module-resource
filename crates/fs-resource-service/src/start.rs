//! What the resource module tells the shell of every module service about its start.
//!
//! Pattern: Factory Method (`DoorStart::doors`) over the one [`build`]: the doors are made from the start value of the shell (its owner,
//! data folder, clock and stop). The sweep of expired holds starts here as a task of its own and ends with the stop. The wait for the
//! person "me" is the shell's (`serve_late`), not the module's.

use std::io;

use fs_kernel_service_shell::{About, DoorStart, ModuleName, ModuleService};
use fs_resource_module::ResourceRepo;
use fs_rpc::{ServerIdentity, Start};

use crate::compose::{NAME, build, open};
use crate::forms::PROGRAM;
use crate::service::ResourceService;
use crate::sweeper::{SWEEP_EVERY, Sweeper};

/// The resource module as a service. It has no sample of its own and never starts without its owner.
#[derive(Clone, Copy, Debug, Default)]
pub struct ResourceModule;

impl ModuleService for ResourceModule {
    fn module(&self) -> ModuleName {
        ModuleName::new(PROGRAM)
    }

    fn identity(&self) -> ServerIdentity {
        ServerIdentity::new(NAME, env!("CARGO_PKG_VERSION"))
    }

    fn about(&self) -> About {
        About(
            "Serves the form source of the module resources (form single-record; commands resources.stock.hold, resource.stock.release, resource.stock.held) and sweeps expired holds; the actor is the connection.",
        )
    }
}

impl DoorStart for ResourceModule {
    type Doors = ResourceService<ResourceRepo>;

    async fn doors(&self, start: &Start) -> io::Result<Self::Doors> {
        let doors = build(start).await?;
        let clock = start.clock();
        let sweep = Sweeper::new(
            open(start).await?,
            std::rc::Rc::new(move || {
                chrono::DateTime::from_timestamp_millis(clock().millis())
                    .unwrap_or_else(chrono::Utc::now)
            }),
            SWEEP_EVERY,
            start.stop(),
        );
        tokio::task::spawn_local(sweep.run());
        Ok(doors)
    }
}
