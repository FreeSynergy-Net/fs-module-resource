//! The resource module as a `ModuleCore` for `fs_rpc::Guarded`: the form `single-record` (one hold) and the commands
//! `resources.stock.hold`, `resources.stock.release` and `resources.stock.held`, and nothing else.
//!
//! Pattern: Adapter - binds `FormSource` (`page`, `invoke`) to the port `Stock` (generic, so every provider of the port runs the very
//! same core). Tell, don't ask: a command tells the port what is wanted and answers yes or not enough. The order check -> change -> report
//! stands once in `Guarded<ResourceCore>`. Deviation: nothing is logged for taking back yet (`changes` is empty, `command_of` names
//! nothing, `revert` says `not-revertible`; a card in CHECKLIST.md). Rights are asked by `Guarded` and, once more before any read, by `page`.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`
#![allow(clippy::unused_async_trait_impl)] // the trait is async, some methods have nothing to await

use std::sync::Arc;

use fs_kernel_interfaces::module::kinds;
use fs_kernel_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert, Context, Declaration,
    ModuleCore, ModuleRead, Page, PageQuery, Refusal, RightsRules, StepRef,
};
use fs_kernel_interfaces::object::Stamped;
use fs_kernel_types::{BaseKinds, PublishedKinds, Utc};
use fs_resource_module::Stock;

use crate::args::key_of_scope;
use crate::catalog::declared;
use crate::errors::refusal_of;
use crate::forms::{COMMAND_HELD, COMMAND_HOLD, COMMAND_RELEASE, LEVEL, PROVIDER, refuse, serves};
use crate::rows::record;

/// The resource module over one provider of the port `Stock`, the kinds an item may be of and the rules that say who may.
pub struct ResourceCore<S> {
    pub(crate) stock: S,
    pub(crate) kinds: Arc<dyn PublishedKinds + Send + Sync>,
    rules: Box<dyn RightsRules>,
    declared: Declaration,
}

impl<S: Stock + 'static> ResourceCore<S> {
    /// The module over `stock`; `rules` say who may. An item is read against the base kinds until `with_kinds` says more.
    #[must_use]
    pub fn new(stock: S, rules: Box<dyn RightsRules>) -> Self {
        Self {
            stock,
            kinds: Arc::new(BaseKinds),
            rules,
            declared: declared(),
        }
    }

    /// The kinds an item may be of (the published kinds with `Product` come here once they exist).
    #[must_use]
    pub fn with_kinds(mut self, kinds: Arc<dyn PublishedKinds + Send + Sync>) -> Self {
        self.kinds = kinds;
        self
    }
}

impl<S: Stock + 'static> ModuleRead for ResourceCore<S> {
    fn level(&self) -> u32 {
        LEVEL
    }

    fn provider(&self) -> &str {
        PROVIDER
    }

    fn rules(&self) -> &dyn RightsRules {
        self.rules.as_ref()
    }

    fn declared(&self) -> &Declaration {
        &self.declared
    }

    async fn page(&self, cx: &Context, q: PageQuery) -> Result<Page, Refusal> {
        if !serves(&q.form) {
            return Err(refuse(
                kinds::UNKNOWN_FORM,
                "this module draws single-record@1.2.0 (the scope is the key of a hold)",
            ));
        }
        if self.rules.hidden(cx, "", "").is_some() {
            return Ok(Page::default());
        }
        let key = key_of_scope(&q.scope)?;
        let held = self.stock.held(&key).await.map_err(|e| refusal_of(&e))?;
        let Some(held) = held else {
            return Err(refuse(kinds::UNKNOWN_SCOPE, "no hold under this key"));
        };
        let mut page = Page::default();
        page.records = vec![record(&held)];
        page.total = Some(1);
        Ok(page)
    }

    async fn blob(&self, _cx: &Context, _record: &str, _field: &str) -> Result<Blob, Refusal> {
        Err(refuse(
            kinds::UNSUPPORTED,
            "this module has no image or file field",
        ))
    }

    async fn changes(&self, _cx: &Context, _q: ChangesQuery) -> Result<ChangePage, Refusal> {
        Ok(ChangePage::default())
    }

    fn feed(&self, _sink: ChangeFeed) {
        // Nothing is logged for taking back yet, so there is no change feed.
    }
}

impl<S: Stock + 'static> ModuleCore for ResourceCore<S> {
    async fn apply(&self, sent: &Stamped) -> Result<Applied, Refusal> {
        let c = &sent.command().what;
        match c.command.as_str() {
            COMMAND_HOLD => self.hold(c).await,
            COMMAND_RELEASE => self.release(c).await,
            COMMAND_HELD => self.held(c).await,
            other => Err(refuse(
                kinds::UNKNOWN_COMMAND,
                format!("no command {other:?}"),
            )),
        }
    }

    /// Nothing is logged with its command yet, so nothing can be taken back.
    async fn revert(
        &self,
        _cleared: ClearedRevert<'_>,
        _step: StepRef,
        _at: Utc,
    ) -> Result<Applied, Refusal> {
        Err(refuse(
            kinds::NOT_REVERTIBLE,
            "no command of this module is logged for taking back yet",
        ))
    }

    /// No change is recorded with its command: `None` for every change and every caller.
    async fn command_of(&self, _cx: &Context, _change: &str) -> Result<Option<String>, Refusal> {
        Ok(None)
    }
}
