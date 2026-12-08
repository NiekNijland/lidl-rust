use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use crate::support::{BoxFuture, Clock};

#[derive(Debug, Default)]
struct State {
    sleeps: Vec<Duration>,
    millis: u64,
}

/// [`Clock`] that never sleeps: it records every sleep and advances its own time instead.
#[derive(Debug, Default)]
pub struct FakeClock {
    state: Mutex<State>,
}

impl FakeClock {
    /// Creates a clock at unix time 0 without recorded sleeps.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a clock that reports the given unix time in seconds.
    #[must_use]
    pub fn starting_at(now: u64) -> Self {
        Self {
            state: Mutex::new(State {
                sleeps: Vec::new(),
                millis: now.saturating_mul(1000),
            }),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sets the unix time in seconds reported by [`Clock::now`].
    pub fn set_now(&self, now: u64) {
        self.state().millis = now.saturating_mul(1000);
    }

    /// Advances time without recording a sleep, for example the duration of a slow request.
    pub fn advance_millis(&self, millis: u64) {
        let mut state = self.state();
        state.millis = state.millis.saturating_add(millis);
    }

    /// The recorded sleeps in call order.
    #[must_use]
    pub fn sleeps(&self) -> Vec<Duration> {
        self.state().sleeps.clone()
    }

    /// The recorded sleeps in call order, in milliseconds.
    #[must_use]
    pub fn sleeps_millis(&self) -> Vec<u128> {
        self.state()
            .sleeps
            .iter()
            .map(Duration::as_millis)
            .collect()
    }
}

impl Clock for FakeClock {
    fn sleep(&self, duration: Duration) -> BoxFuture<'_, ()> {
        {
            let mut state = self.state();
            state.sleeps.push(duration);
            state.millis = state
                .millis
                .saturating_add(u64::try_from(duration.as_millis()).unwrap_or(u64::MAX));
        }

        Box::pin(async {})
    }

    fn now(&self) -> i64 {
        i64::try_from(self.state().millis / 1000).unwrap_or(i64::MAX)
    }

    fn monotonic_millis(&self) -> u64 {
        self.state().millis
    }
}
