//! The text arguments of a command and the values they are made into, once, at the edge.
//!
//! Pattern: Parameter Object + Value object (parse, don't validate) - the arguments by path, nothing else taken and nothing twice;
//! an unknown or doubled one is a refusal with its field and reason, never dropped. A hold is made of checked values only.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::collections::BTreeMap;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use fs_kernel_interfaces::module::kinds;
use fs_kernel_interfaces::module::{Invocation, Refusal, Value};
use fs_kernel_types::{
    BasicValue as _, CheckedName as _, Decimal, KindName, Measure, PublishedKinds, Reference,
    SpecificationRef, UnitRef,
};
use fs_resource_module::{HoldKey, HoldWindow, StockAmount, StockItem};

use crate::forms::refuse;

/// The arguments `resources.stock.hold` takes. `unit` empty = the legacy count of pieces; `kind` empty = a resource specification.
pub(crate) const HOLD_ARGS: [&str; 7] = ["key", "item", "amount", "unit", "kind", "from", "until"];
/// The arguments `resources.stock.release` and `resources.stock.held` take.
pub(crate) const KEY_ARGS: [&str; 1] = ["key"];

pub(crate) fn bad(field: &str, why: impl std::fmt::Display) -> Refusal {
    refuse(kinds::BAD_ARGUMENTS, format!("{field}: {why}"))
}

/// The text values by path; a path that is not in `allowed` or that comes twice is refused with the reason.
pub(crate) fn collect(
    args: &[Value],
    allowed: &[&str],
) -> Result<BTreeMap<String, String>, Refusal> {
    let mut got = BTreeMap::new();
    for a in args {
        if !allowed.contains(&a.path.as_str()) {
            return Err(bad(
                &a.path,
                format!("unknown argument (allowed: {})", allowed.join(", ")),
            ));
        }
        if got.insert(a.path.clone(), a.text.clone()).is_some() {
            return Err(bad(&a.path, "given twice"));
        }
    }
    Ok(got)
}

/// The key a call names: `record` or the argument `key` (the same one).
pub(crate) fn key_of(c: &Invocation, key: Option<&String>) -> Result<HoldKey, Refusal> {
    fn given(t: Option<&str>) -> Option<&str> {
        t.map(str::trim).filter(|t| !t.is_empty())
    }
    match (given(c.record.as_deref()), given(key.map(String::as_str))) {
        (Some(r), Some(a)) if r != a => Err(bad("key", "`record` and `key` name different holds")),
        (Some(t), _) | (None, Some(t)) => HoldKey::parse(t).map_err(|e| bad("key", e)),
        (None, None) => Err(bad("key", "is missing (or the record)")),
    }
}

/// The key a scope names (the scope of the form `single-record` is the key of the hold).
pub(crate) fn key_of_scope(scope: &str) -> Result<HoldKey, Refusal> {
    HoldKey::parse(scope).map_err(|e| bad("scope", e))
}

fn text<'a>(got: &'a BTreeMap<String, String>, field: &str) -> &'a str {
    got.get(field).map_or("", |t| t.trim())
}

fn required<'a>(got: &'a BTreeMap<String, String>, field: &str) -> Result<&'a str, Refusal> {
    match text(got, field) {
        "" => Err(bad(field, "is missing")),
        t => Ok(t),
    }
}

/// The item: the reference of the stocked resource, read as a specification of `kind` (empty = a resource specification).
pub(crate) fn item_of(
    got: &BTreeMap<String, String>,
    kinds_known: &dyn PublishedKinds,
) -> Result<StockItem, Refusal> {
    let target = Reference::parse(required(got, "item")?).map_err(|e| bad("item", e))?;
    let kind = match text(got, "kind") {
        "" => KindName::resource_specification(),
        k => KindName::parse(k).map_err(|e| bad("kind", e))?,
    };
    let spec =
        SpecificationRef::from_reference(target, kind, kinds_known).map_err(|e| bad("item", e))?;
    StockItem::of(spec).map_err(|e| bad("item", e))
}

/// The amount: a number and its unit (empty = pieces).
pub(crate) fn amount_of(got: &BTreeMap<String, String>) -> Result<StockAmount, Refusal> {
    let value = Decimal::from_str(required(got, "amount")?).map_err(|e| bad("amount", e))?;
    let unit = match text(got, "unit") {
        "" => UnitRef::ucum("{piece}").map_err(|e| bad("unit", e))?,
        u => UnitRef::parse(u).map_err(|e| bad("unit", e))?,
    };
    StockAmount::new(Measure::new(value, unit)).map_err(|e| bad("amount", e))
}

fn moment(got: &BTreeMap<String, String>, field: &str) -> Result<DateTime<Utc>, Refusal> {
    DateTime::parse_from_rfc3339(required(got, field)?)
        .map(|t| t.with_timezone(&Utc))
        .map_err(|_| bad(field, "is a time like 2026-12-15T10:00:00Z"))
}

/// The window: `from` until `until`.
pub(crate) fn window_of(got: &BTreeMap<String, String>) -> Result<HoldWindow, Refusal> {
    HoldWindow::new(moment(got, "from")?, moment(got, "until")?).map_err(|e| bad("until", e))
}

/// The unit as people write it: the UCUM code, an annotation (`{piece}`) as its word.
pub(crate) fn symbol(unit: &UnitRef) -> String {
    let code = unit.canonical();
    let code = code.strip_prefix("ucum:").unwrap_or(&code);
    code.trim_matches(|c| c == '{' || c == '}').to_owned()
}
