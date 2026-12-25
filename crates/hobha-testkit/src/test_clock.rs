use chrono::{DateTime, TimeDelta, Utc};
use hobha_orchestrator::Clock;
use tokio::time::Instant;

/// A clock that begins at the same moment in every test, and moves with Tokio's time. When a test
/// pauses that, waiting an hour takes no time at all.
#[derive(Debug, Clone, Copy)]
pub struct TestClock {
    created: Instant,
}

impl TestClock {
    /// What the clock shows when it is made.
    pub const START: DateTime<Utc> = DateTime::from_timestamp(1_800_000_000, 0).unwrap();

    #[must_use]
    #[expect(
        clippy::new_without_default,
        reason = "a new clock starts counting now"
    )]
    pub fn new() -> TestClock {
        TestClock {
            created: Instant::now(),
        }
    }
}

impl Clock for TestClock {
    fn now(&self) -> DateTime<Utc> {
        TestClock::START + TimeDelta::from_std(self.created.elapsed()).unwrap()
    }
}
