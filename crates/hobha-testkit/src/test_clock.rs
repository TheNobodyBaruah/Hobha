use std::sync::Mutex;
use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use hobha_orchestrator::Clock;
use tokio::time::Instant;

/// A clock that begins at the same moment in every test, and moves with Tokio's time. When a test
/// pauses that, waiting an hour takes no time at all.
#[derive(Debug)]
pub struct TestClock {
    created: Instant,
    slept: Mutex<Duration>,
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
            slept: Mutex::default(),
        }
    }

    /// Moves the clock on while the program stands still, as when the computer sleeps.
    pub fn sleep_computer(&self, time: Duration) {
        *self.slept.lock().unwrap() += time;
    }
}

impl Clock for TestClock {
    fn now(&self) -> DateTime<Utc> {
        let passed = self.created.elapsed() + *self.slept.lock().unwrap();
        TestClock::START + TimeDelta::from_std(passed).unwrap()
    }
}
