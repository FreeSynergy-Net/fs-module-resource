//! `fs-resource-module`: the module `resource`: what we have (things, rooms, material), who has time (capacity), what we need and who
//! offers it. Moved from `fs-resources-core` (fs-resources 307e45a8).
//!
//! Pattern: Facade - this file only declares modules and re-exports the public API.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]
#![allow(
    clippy::missing_errors_doc,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::too_many_arguments
)]

mod error;
pub mod model;
mod repo;
pub mod state;
pub mod sweep;
pub mod traits;
mod unsupported;

pub use error::{Error, Result};
pub use model::{
    Allocation, AllocationState, Capacity, Cursor, FreePeriod, GroupLoad, GroupShare, Held,
    HoldKey, HoldVerdict, HoldWindow, Load, Need, NeedState, Offer, OfferState, Page, Released,
    Reservation, ReservationState, Resource, ResourceFilter, ResourceKind, Shortage, StockAmount,
    StockItem,
};
pub use repo::{CONTEXT, GROUP_ROUND, MIN_SHARING, ResourceRepo, WRITABLE_TYPES};
pub use traits::{
    Capacities, EntityKind, GroupLookup, Items, Needs, Reservations, ResourceChange,
    ResourceEntity, ResourceFeed, ResourceListener, Stock, Subscription,
};
pub use unsupported::not_possible;
