//! What the module says about itself, and the refusals it speaks.
//!
//! Pattern: Adapter - the names of `catalog/forms.json` and `catalog/commands.json` as constants, and the `Refusal` of the module
//! contract (`fs_kernel_interfaces::module`) as one function; the wrapper adds the prefix `form-source-`.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::forms::parse_key;
use fs_kernel_interfaces::module::{NamedKind, Refusal};

/// Who the service says it is in `hello`: the module name and the contract.
pub const PROVIDER: &str = "resources";
/// The module name of the socket and the data folder (`resources.sock`).
pub const PROGRAM: &str = "resources";
/// The level of `FormSource` this core says: 1 = page and invoke (nothing is logged for taking back yet).
pub const LEVEL: u32 = 1;
/// One hold (scope = its key); `catalog/forms.json` declares it as `1.2.0`.
pub const FORM_RECORD: &str = "single-record@1.2.0";
/// `resources.stock.hold`: hold an amount of an item for a window under a key.
pub const COMMAND_HOLD: &str = "resources.stock.hold";
/// `resources.stock.release`: let go of the hold under a key.
pub const COMMAND_RELEASE: &str = "resources.stock.release";
/// `resources.stock.held`: the hold under a key, if there is one (read).
pub const COMMAND_HELD: &str = "resources.stock.held";

/// The form a key `name@x.y` or `name@x.y.z` names (the patch does not count), if this module draws it.
pub(crate) fn serves(form: &str) -> bool {
    parse_key(form).is_some_and(|(name, v)| name == "single-record" && v.major == 1 && v.minor == 2)
}

/// A refusal of `kind` with a reason for people (the status is the kind's).
pub(crate) fn refuse(kind: &'static NamedKind, detail: impl AsRef<str>) -> Refusal {
    Refusal::saying(&kind, detail.as_ref())
}
