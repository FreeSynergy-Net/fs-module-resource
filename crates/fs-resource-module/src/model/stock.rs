//! The values of the port `Stock`: what is held, under which key, until when, and the two answers.
//!
//! Pattern: Value object (parse, don't validate) - every value is checked once where it is made; the port never hands out a bare text or
//! number the caller must interpret. What stock is asked of is a `StockItem` (a `SpecificationRef`), how many a `StockAmount` (a `Measure`),
//! see `stock_item.rs` and `stock_amount.rs`.

use std::fmt;

use fs_objects::Timestamp;

use super::{Shortage, StockAmount, StockItem};
use crate::error::{Error, Result};

/// The key a hold is made under: the market's `Key{offer, position}` as one checked text. The same key held twice is one hold.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HoldKey(String);

impl HoldKey {
    /// A key from the wire; refused when it is empty or only blanks.
    pub fn parse(text: &str) -> Result<Self> {
        if text.trim().is_empty() {
            return Err(Error::Invalid("a hold key must not be empty"));
        }
        Ok(Self(text.trim().to_owned()))
    }

    /// The text of the key.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for HoldKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// How long a hold lives: from `from` until `until` (excluded); after that it releases itself (the sweep).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoldWindow {
    from: Timestamp,
    until: Timestamp,
}

impl HoldWindow {
    /// A window; refused when it ends at or before its start.
    pub fn new(from: Timestamp, until: Timestamp) -> Result<Self> {
        if until <= from {
            return Err(Error::Invalid("`to` must be after `from`"));
        }
        Ok(Self { from, until })
    }

    /// Start (included).
    pub fn from(self) -> Timestamp {
        self.from
    }

    /// End (excluded): the hold expires here.
    pub fn until(self) -> Timestamp {
        self.until
    }
}

/// A hold that exists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    /// The key it was made under.
    pub key: HoldKey,
    /// What it holds.
    pub item: StockItem,
    /// How many.
    pub amount: StockAmount,
    /// How long it lives.
    pub window: HoldWindow,
}

/// The answer of `Stock::hold`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HoldVerdict {
    /// The hold exists (new, or the same key held before).
    Held(Held),
    /// Not enough is free for the whole window.
    NotEnough(Shortage),
}

/// The answer of `Stock::release`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Released {
    /// The hold was there and is gone.
    Released,
    /// Nothing was held under that key (already released or expired): the same end state.
    NothingHeld,
}
