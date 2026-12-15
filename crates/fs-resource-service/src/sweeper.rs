//! The timer that lets expired holds go.
//!
//! Pattern: Active Object (a task of its own) over the port - every `every` it tells the port `Stock::sweep` what time it is, until the
//! stop of the module is asked. Nothing is decided here: which holds are over is the port's. A failed sweep is reported and tried again.

use std::rc::Rc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use fs_resource_module::Stock;
use fs_rpc::Stop;

/// How often the sweep runs when the composition root says nothing else (data: a settings profile replaces it).
pub const SWEEP_EVERY: Duration = Duration::from_secs(60);

/// The sweep on a timer: the port, the clock, how often, and the stop it ends with.
pub struct Sweeper<S> {
    stock: S,
    clock: Rc<dyn Fn() -> DateTime<Utc>>,
    every: Duration,
    stop: Stop,
}

impl<S: Stock + 'static> Sweeper<S> {
    /// A sweep of `stock` every `every` by `clock`, until `stop` is asked.
    pub fn new(
        stock: S,
        clock: Rc<dyn Fn() -> DateTime<Utc>>,
        every: Duration,
        stop: Stop,
    ) -> Self {
        Self {
            stock,
            clock,
            every,
            stop,
        }
    }

    /// One sweep now; how many holds were released.
    ///
    /// # Errors
    /// The port failed.
    pub async fn once(&self) -> fs_resource_module::Result<usize> {
        self.stock.sweep((self.clock)()).await
    }

    /// Sweeps every `every` until the stop is asked. Run it as a local task.
    pub async fn run(self) {
        let mut tick = tokio::time::interval(self.every);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                () = self.stop.requested() => return,
                _ = tick.tick() => {
                    if let Err(why) = self.once().await {
                        eprintln!("fs-resource-service: the sweep failed, tried again later: {why}");
                    }
                }
            }
        }
    }
}
