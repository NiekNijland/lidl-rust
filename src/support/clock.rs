use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::BoxFuture;

/// Source of time and sleeping, injectable so tests assert exact sleep sequences without
/// waiting.
///
/// Sleeps are plain futures: dropping the future aborts the sleep immediately.
pub trait Clock: Send + Sync {
    /// Sleeps for the given duration.
    fn sleep(&self, duration: Duration) -> BoxFuture<'_, ()>;

    /// Current time as unix seconds. Used to resolve `Retry-After` dates and today's folder.
    fn now(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
    }

    /// Milliseconds on a monotonic scale. Only differences are meaningful. Used for request
    /// spacing.
    fn monotonic_millis(&self) -> u64;
}

/// Clock backed by `tokio::time::sleep`, the system time and a monotonic [`Instant`].
#[derive(Debug, Clone, Copy)]
pub struct TokioClock {
    start: Instant,
}

impl TokioClock {
    /// Creates a clock whose monotonic scale starts now.
    #[must_use]
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Default for TokioClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for TokioClock {
    fn sleep(&self, duration: Duration) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            if !duration.is_zero() {
                tokio::time::sleep(duration).await;
            }
        })
    }

    fn monotonic_millis(&self) -> u64 {
        u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}
