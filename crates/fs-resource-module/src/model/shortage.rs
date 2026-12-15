//! Why a hold was refused.
//!
//! Pattern: Value object - says how much is free only when the seller shows stock (probing a stock level by repeated holds is the
//! seller's business fact).

use fs_kernel_types::Measure;

/// A refused hold: it names the free quantity only when the seller shows stock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortage {
    free: Option<Measure>,
}

impl Shortage {
    /// A shortage that tells nothing.
    pub fn hidden() -> Self {
        Self { free: None }
    }

    /// A shortage of a seller who shows stock.
    pub fn shown(free: Measure) -> Self {
        Self { free: Some(free) }
    }

    /// How much was free, if the seller shows it.
    pub fn free(&self) -> Option<&Measure> {
        self.free.as_ref()
    }
}
