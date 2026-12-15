//! A hold as the record of the form `single-record`.
//!
//! Pattern: Adapter (Projection) - the hold of the port as a `RecordView` by the field names of `catalog/forms.json`; the module delivers
//! the values as text and lists on the record what may be done with it.

use fs_kernel_interfaces::module::{RecordView, Value};
use fs_kernel_types::BasicValue as _;
use fs_resource_module::Held;

use crate::args::symbol;
use crate::forms::COMMAND_RELEASE;

/// The hold as one record: its key, what it holds, how many, from when until when.
#[must_use]
pub(crate) fn record(held: &Held) -> RecordView {
    let measure = held.amount.measure();
    let mut view = RecordView::default();
    view.id = held.key.to_string();
    view.values = vec![
        Value::new("key", held.key.as_str()),
        Value::new("item", &held.item.specification().target().canonical()),
        Value::new(
            "amount",
            &format!("{} {}", measure.value, symbol(&measure.unit)),
        ),
        Value::new("from", &held.window.from().to_rfc3339()),
        Value::new("until", &held.window.until().to_rfc3339()),
    ];
    view.may = vec![COMMAND_RELEASE.to_owned()];
    view
}
