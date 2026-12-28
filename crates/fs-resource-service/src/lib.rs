//! `fs-resource-service`: the module resource as a service (one process per person) over fs-rpc. It serves the form source of the module
//! `resource` as `Guarded<ResourceCore<S>>` (rights: the owner only): the form `single-record@1.2.0` (one hold, scope = its key) and the
//! commands `resources.stock.hold`, `resources.stock.release` and `resources.stock.held`, all three told to the port `Stock` of
//! `fs-resource-module`. The expired holds are swept on a timer by the service (`Sweeper`).
//!
//! Nobody names the actor: the connection only decides who may call, the owner is the person "me" of the module person (the service
//! stays up and says `not-set-up-yet` until it exists). The legacy capability ids (`resources.create` ...) are not served here yet (a card).
//!
//! Pattern: Facade - this file only declares modules and re-exports.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod args;
mod catalog;
mod commands;
mod compose;
mod core;
mod errors;
mod forms;
mod rows;
mod service;
mod start;
mod sweeper;

pub use catalog::{COMMANDS, FORMS};
pub use compose::{build, build_over, open};
pub use core::ResourceCore;
pub use forms::{
    COMMAND_HELD, COMMAND_HOLD, COMMAND_RELEASE, FORM_RECORD, LEVEL, PROGRAM, PROVIDER,
};
pub use service::ResourceService;
pub use start::ResourceModule;
pub use sweeper::{SWEEP_EVERY, Sweeper};
