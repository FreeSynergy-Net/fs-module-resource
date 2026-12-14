//! The port [`Stock`]: the one stock authority.
//!
//! Pattern: Port (Hexagonal) + Tell, don't ask - a market intent or a recipe tells this module what to hold and gets yes or not enough;
//! it never reads the stock and decides for the module. Every call is idempotent on the key; a hold expires with its window.

use async_trait::async_trait;
use fs_objects::Timestamp;

use crate::error::Result;
use crate::model::{HoldKey, HoldVerdict, HoldWindow, Held, Released, StockAmount, StockItem};

/// Hold, release and look up stock.
#[async_trait]
pub trait Stock: Send + Sync {
    /// `stock.hold`: hold `amount` of `item` for `window` under `key`. The same key again answers the hold that exists (the same item and
    /// amount) or is refused as a conflict (another item or amount). Two callers racing for the last unit: exactly one gets `Held`.
    async fn hold(
        &self,
        key: &HoldKey,
        item: StockItem,
        amount: StockAmount,
        window: HoldWindow,
    ) -> Result<HoldVerdict>;

    /// `stock.release`: let go of the hold under `key`; releasing what is not held is `NothingHeld`, not an error.
    async fn release(&self, key: &HoldKey) -> Result<Released>;

    /// `stock.held`: the hold under `key`, if it exists.
    async fn held(&self, key: &HoldKey) -> Result<Option<Held>>;

    /// `stock.sweep`: release every hold whose window ended at or before `now`; how many were released.
    async fn sweep(&self, now: Timestamp) -> Result<usize>;
}
