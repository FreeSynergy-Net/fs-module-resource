//! A refusal of the port as the refusal of the contract.
//!
//! Pattern: Adapter - an `Error` of the module as the `Refusal` of the module contract, each with its status and reason.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_interfaces::module::kinds;
use fs_resource_module::Error;

use crate::forms::refuse;

/// The refusal for an error of the port. A hold that is not free is NOT an error (it is the answer `stock-not-enough`).
#[must_use]
pub(crate) fn refusal_of(why: &Error) -> Refusal {
    match why {
        Error::Invalid(_) | Error::NotFree { .. } => refuse(kinds::REJECTED, why.to_string()),
        Error::Conflict(_) | Error::InvalidTransition { .. } => {
            refuse(kinds::CONFLICT, why.to_string())
        }
        Error::NotFound { .. } | Error::Unknown(_) => {
            refuse(kinds::UNKNOWN_RECORD, "no such record")
        }
        Error::Unsupported(_) => refuse(kinds::UNSUPPORTED, "not possible in this module"),
        _ => refuse(kinds::INTERNAL, "the module failed"),
    }
}
