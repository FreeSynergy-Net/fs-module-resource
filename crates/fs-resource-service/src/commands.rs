//! The three commands of the module: `resources.stock.hold`, `resources.stock.release`, `resources.stock.held`.
//!
//! Pattern: Command (one method per command over the port `Stock`) - the text values of the wire checked into the values of the module
//! once (`args.rs`), a failure of the port as a `Refusal`. The actor is the connection, never an argument; whether the caller may is
//! asked by `Guarded` (the rules of the owner) before `apply`. A hold that is not free is an answer (`stock-not-enough`), not a refusal.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::kinds;
use fs_kernel_interfaces::module::{Applied, Invocation, Refusal};
use fs_resource_module::{HoldVerdict, Released, Stock};

use crate::args::{HOLD_ARGS, KEY_ARGS, amount_of, collect, item_of, key_of, symbol, window_of};
use crate::core::ResourceCore;
use crate::errors::refusal_of;
use crate::forms::refuse;

fn done(record: &str, text: &str) -> Applied {
    let mut done = Applied::default();
    record.clone_into(&mut done.record);
    text.clone_into(&mut done.text);
    done
}

fn no_expect(c: &Invocation) -> Result<(), Refusal> {
    if c.expect.is_some() {
        return Err(refuse(
            kinds::UNSUPPORTED,
            format!(
                "{} has no compare-and-set: `expect` is not taken",
                c.command
            ),
        ));
    }
    Ok(())
}

impl<S: Stock + 'static> ResourceCore<S> {
    /// Tells the port what to hold; the answer is `stock-held` or `stock-not-enough` (with the free amount when the seller shows stock).
    pub(crate) async fn hold(&self, c: &Invocation) -> Result<Applied, Refusal> {
        let got = collect(&c.args, &HOLD_ARGS)?;
        no_expect(c)?;
        let key = key_of(c, got.get("key"))?;
        let verdict = self
            .stock
            .hold(
                &key,
                item_of(&got, self.kinds.as_ref())?,
                amount_of(&got)?,
                window_of(&got)?,
            )
            .await
            .map_err(|e| refusal_of(&e))?;
        // The key is the caller's own and the same key is the same hold, so a hold makes no record with an id of its own: the answer
        // names none (the contract rule "a create twice makes two records" does not apply to a command idempotent on its key).
        Ok(match verdict {
            HoldVerdict::Held(_) => done("", "stock-held"),
            HoldVerdict::NotEnough(shortage) => done(
                "",
                &shortage.free().map_or_else(
                    || "stock-not-enough".to_owned(),
                    |free| format!("stock-not-enough:{} {}", free.value, symbol(&free.unit)),
                ),
            ),
        })
    }

    pub(crate) async fn release(&self, c: &Invocation) -> Result<Applied, Refusal> {
        let got = collect(&c.args, &KEY_ARGS)?;
        no_expect(c)?;
        let key = key_of(c, got.get("key"))?;
        let released = self.stock.release(&key).await.map_err(|e| refusal_of(&e))?;
        match released {
            // a release makes no record: the answer names none
            Released::Released => Ok(done("", "stock-released")),
            // The port is idempotent (nothing held = the same end state); the contract of the module says that a command on a record
            // that is not there is `unknown-record`, so a caller who retries a release reads the 404 as "gone".
            Released::NothingHeld => Err(refuse(
                kinds::UNKNOWN_RECORD,
                "nothing is held under this key",
            )),
        }
    }

    pub(crate) async fn held(&self, c: &Invocation) -> Result<Applied, Refusal> {
        let got = collect(&c.args, &KEY_ARGS)?;
        no_expect(c)?;
        let key = key_of(c, got.get("key"))?;
        let found = self.stock.held(&key).await.map_err(|e| refusal_of(&e))?;
        // A hold that is not there is an unknown record, as for every command of the contract.
        found.map_or_else(
            || {
                Err(refuse(
                    kinds::UNKNOWN_RECORD,
                    "nothing is held under this key",
                ))
            },
            |held| Ok(done(held.key.as_str(), "stock-held")),
        )
    }
}
