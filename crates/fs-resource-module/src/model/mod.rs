//! Value types of the resources contract.
//!
//! Pattern: Value objects — plain data, one file per concept; no storage logic.

#[macro_use]
mod names;
mod capacity;
pub(crate) mod item_kind;
mod need;
mod page;
mod record;
mod reservation;
mod resource;
mod shortage;
mod stock;
mod stock_amount;
mod stock_item;

pub use capacity::{Allocation, AllocationState, Capacity, GroupLoad, GroupShare, Load};
pub use need::{Need, NeedState, Offer, OfferState};
pub use page::{Cursor, Page};
pub use record::{NS, Record, document, from_document};
pub use reservation::{FreePeriod, Reservation, ReservationState};
pub use resource::{Resource, ResourceFilter, ResourceKind};
pub use shortage::Shortage;
pub use stock::{Held, HoldKey, HoldVerdict, HoldWindow, Released};
pub use stock_amount::StockAmount;
pub(crate) use stock_amount::free_measure;
pub use stock_item::StockItem;
