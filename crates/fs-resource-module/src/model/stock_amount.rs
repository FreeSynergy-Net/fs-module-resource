//! How many are held and what is free: a `Measure` that counts whole units.
//!
//! Pattern: Value object (parse, don't validate) - `Measure` of fs-kernel-types 0.1.13 (a decimal and its unit), checked once: a hold is
//! a positive whole number; the booking inside counts in `u32` of the resource's unit, so the number never leaves the module bare.

use fs_kernel_types::{Decimal, Measure, UnitRef};

use crate::error::{Error, Result};

/// How many are held: a positive whole number of one unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StockAmount {
    measure: Measure,
    units: u32,
}

impl StockAmount {
    /// An amount; refused when it is not a positive whole number that fits the booking.
    pub fn new(measure: Measure) -> Result<Self> {
        let units = whole(&measure.value).ok_or(Error::Invalid(
            "the quantity must be a positive whole number",
        ))?;
        Ok(Self { measure, units })
    }

    /// The amount as a measure.
    pub fn measure(&self) -> &Measure {
        &self.measure
    }

    /// `units` of `unit` (inside the module only, from a booking).
    pub(crate) fn counted(units: u32, unit: UnitRef) -> Result<Self> {
        Self::new(Measure::new(Decimal::from_i64(i64::from(units)), unit))
    }

    /// The count of the booking.
    pub(crate) fn units(&self) -> u32 {
        self.units
    }
}

/// A free quantity (zero allowed), as the shortage of a refused hold shows it.
pub(crate) fn free_measure(units: u32, unit: UnitRef) -> Measure {
    Measure::new(Decimal::from_i64(i64::from(units)), unit)
}

/// The value as a positive whole count, if it is one.
fn whole(value: &Decimal) -> Option<u32> {
    let n = value.normalized();
    if n.scale() != 0 || n.is_negative() || n.is_zero() {
        return None;
    }
    u32::try_from(n.mantissa()).ok()
}
