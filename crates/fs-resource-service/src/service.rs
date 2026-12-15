//! The factory of the capability of one connection.
//!
//! Pattern: Factory - `ResourceService` hands every connection fs-rpc accepts the `FormSource` of the one `Guarded<ResourceCore>`
//! (rights asked by the owner-only rules before every change and every read, never by this file). The caller is read by the system
//! (`SO_PEERCRED` on Unix); a connection whose caller the system does not tell is dropped by fs-rpc and reported to `refused`.

use std::rc::Rc;

use fs_resource_module::Stock;
use fs_rpc::{Caller, CallerError, Guarded, PerConnection, Ports};

use crate::core::ResourceCore;

/// The service: one provider of the port behind one guarded core, one `FormSource` per connection.
pub struct ResourceService<S: Stock + 'static> {
    guarded: Guarded<ResourceCore<S>>,
    refused: Rc<dyn Fn(&CallerError)>,
}

impl<S: Stock + 'static> ResourceService<S> {
    /// Serve `core` behind the wrapper with the `ports` of a composition root (the one way `FormSource` leaves this module).
    ///
    /// # Panics
    /// Outside a `LocalSet`: `Guarded::new` starts the pump of the change feed as a local task.
    pub fn guarding(
        core: ResourceCore<S>,
        ports: Ports,
        refused: impl Fn(&CallerError) + 'static,
    ) -> Self {
        Self {
            guarded: Guarded::new(core, ports),
            refused: Rc::new(refused),
        }
    }
}

impl<S: Stock + 'static> PerConnection for ResourceService<S> {
    fn bootstrap(&mut self, caller: &Caller) -> capnp::capability::Client {
        self.guarded.connect(caller).client
    }

    fn refused(&mut self, why: &CallerError) {
        (self.refused)(why);
    }
}
