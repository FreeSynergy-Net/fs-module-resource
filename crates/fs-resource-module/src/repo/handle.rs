//! [`ResourceRepo`]: the store-backed implementation of the resources traits.
//!
//! Pattern: Repository + Facade — one small type hides the object store and the envelope rules
//! behind `Items`, `Reservations`, `Capacities`, `Needs` and `ResourceFeed`. Its collaborators are
//! injected as the narrow store traits, so each can be swapped or wrapped (Decorator in tests).

use std::sync::Arc;

use fs_kernel_types::{BaseKinds, PublishedKinds};
use fs_objects::Timestamp;
use fs_objects::traits::{ChangeFeed, ObjectQuery, ObjectRepository, UnloggedObjects};
use tokio::sync::Mutex;

use crate::traits::{Capacities, GroupLookup, Items, Needs, Reservations};

/// Resources over an object store. Cheap to clone; clones share one write lock.
#[derive(Clone)]
pub struct ResourceRepo {
    pub(super) objects: Arc<dyn ObjectRepository>,
    pub(super) reads: Arc<dyn ObjectQuery>,
    pub(super) private: Arc<dyn UnloggedObjects>,
    pub(super) events: Arc<dyn ChangeFeed>,
    pub(super) groups: Option<Arc<dyn GroupLookup>>,
    pub(super) actor: String,
    pub(super) instance: String,
    pub(super) page_size: usize,
    /// Whether a refused hold says how many are free (the seller shows stock); default: it says nothing.
    pub(super) stock_shown: bool,
    /// What time it is for `Stock::hold` (default: the system clock); a test or a replay sets its own.
    pub(super) clock: Arc<dyn Fn() -> Timestamp + Send + Sync>,
    /// The kinds a stock item may be of (a hold names its specification by a typed reference, proven against these); default: the base kinds.
    pub(super) kinds: Arc<dyn PublishedKinds + Send + Sync>,
    /// Serialises every write that reads first (confirm, change, set quantity, accepting an offer,
    /// capacity), so two cannot overbook or overlap together.
    pub(super) lock: Arc<Mutex<()>>,
}

impl ResourceRepo {
    /// Resources over a store, with capacity, allocations and shares in a store of their own
    /// (`private`): they never touch `store`, its log or its feed. `actor` is the IRI of the acting
    /// person: the log of public objects names it, and every `Capacities` method acts for it.
    pub fn new<S, P>(store: Arc<S>, private: Arc<P>, actor: impl Into<String>) -> Self
    where
        S: ObjectRepository + ObjectQuery + ChangeFeed + 'static,
        P: UnloggedObjects + 'static,
    {
        Self {
            objects: store.clone(),
            reads: store.clone(),
            private,
            events: store,
            groups: None,
            actor: actor.into(),
            instance: "local.invalid".into(),
            page_size: 100,
            stock_shown: false,
            clock: Arc::new(chrono::Utc::now),
            kinds: Arc::new(BaseKinds),
            lock: Arc::new(Mutex::new(())),
        }
    }

    /// The groups program, for `group_load`. Without it that answers `Unsupported`.
    #[must_use]
    pub fn with_groups(mut self, groups: Arc<dyn GroupLookup>) -> Self {
        self.groups = Some(groups);
        self
    }

    /// Instance domain for external IRIs `https://<instance>/resources/<id>` (ADR 0027).
    #[must_use]
    pub fn with_instance(mut self, instance: impl Into<String>) -> Self {
        self.instance = instance.into();
        self
    }

    /// The seller shows stock: a refused `Stock::hold` then names the free quantity (default: it does not).
    #[must_use]
    pub fn with_stock_shown(mut self, shown: bool) -> Self {
        self.stock_shown = shown;
        self
    }

    /// The clock `Stock::hold` sweeps expired holds with (default: the system clock).
    #[must_use]
    pub fn with_clock(mut self, clock: impl Fn() -> Timestamp + Send + Sync + 'static) -> Self {
        self.clock = Arc::new(clock);
        self
    }

    /// The kinds a held item is read against (default: the base kinds; the service brings the published kinds with `Product`).
    #[must_use]
    pub fn with_kinds(mut self, kinds: Arc<dyn PublishedKinds + Send + Sync>) -> Self {
        self.kinds = kinds;
        self
    }

    /// Items per page (default 100, at least 1).
    #[must_use]
    pub fn with_page_size(mut self, n: usize) -> Self {
        self.page_size = n.max(1);
        self
    }

    /// The same repository for another person: it shares this one's write lock, store handles and
    /// ports. A server uses it per caller, because separate repos on one store share no lock.
    #[must_use]
    pub fn as_actor(&self, iri: impl Into<String>) -> Self {
        let mut other = self.clone();
        other.actor = iri.into();
        other
    }

    /// The `Items` interface of this provider.
    pub fn items(&self) -> &dyn Items {
        self
    }

    /// The `Reservations` interface of this provider.
    pub fn reservations(&self) -> &dyn Reservations {
        self
    }

    /// The `Capacities` interface of this provider; acts for the actor.
    pub fn capacity(&self) -> &dyn Capacities {
        self
    }

    /// The `Needs` interface of this provider.
    pub fn needs(&self) -> &dyn Needs {
        self
    }
}
