//! How the kind of a held item is stored in a reservation: a typed, optional member.
//!
//! Pattern: Adapter - `KindName` has no serde form, so the member is written as its text and read through `KindName::parse` (parse,
//! don't validate); a reservation written before the member existed has none and reads as `None`.

use fs_kernel_types::{CheckedName, KindName};
use serde::{Deserialize, Deserializer, Serializer};

/// Write the kind as its text; `None` is written as null. (`&Option` is the shape serde's `with` calls.)
#[allow(clippy::ref_option)]
pub fn serialize<S: Serializer>(kind: &Option<KindName>, out: S) -> Result<S::Ok, S::Error> {
    match kind {
        Some(k) => out.serialize_some(&k.to_string()),
        None => out.serialize_none(),
    }
}

/// Read the kind from its text; a text that is no kind name is an error of the document.
pub fn deserialize<'de, D: Deserializer<'de>>(input: D) -> Result<Option<KindName>, D::Error> {
    Option::<String>::deserialize(input)?
        .map(|t| KindName::parse(&t).map_err(serde::de::Error::custom))
        .transpose()
}
