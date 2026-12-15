//! What stock is asked of: a specification (a product, a product group ...), by its typed reference.
//!
//! Pattern: Value object (parse, don't validate) - a `SpecificationRef` of fs-kernel-types 0.1.13 (proven once to be a kind that extends
//! `ResourceSpecification`, trait review T5) whose target is, at this edge, also proven to be the id of the stocked resource.

use fs_kernel_types::{BasicValue, SpecificationRef};
use fs_objects::ObjectId;

use crate::error::{Error, Result};

/// What stock is asked of. INTERIM link to the seller's resource: the target of the specification is the `urn:uuid:` id of the resource
/// that holds the stock; a separate link from a shared Product to a seller's resource is a card (CHECKLIST.md).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StockItem {
    specification: SpecificationRef,
    resource: ObjectId,
}

impl StockItem {
    /// The stock of this specification; refused when its target names no resource id.
    pub fn of(specification: SpecificationRef) -> Result<Self> {
        let resource = specification
            .target()
            .canonical()
            .parse::<ObjectId>()
            .map_err(|_| Error::Invalid("the specification does not name a stocked resource"))?;
        Ok(Self {
            specification,
            resource,
        })
    }

    /// The specification.
    pub fn specification(&self) -> &SpecificationRef {
        &self.specification
    }

    /// The resource that holds the stock.
    pub fn resource(&self) -> ObjectId {
        self.resource
    }
}
