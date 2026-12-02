//! Waiting for a background job in tests, shared with the app's own
//! tests through `toolbox_gui::testing`.

use core::time::Duration;
use std::time::Instant;

/// How long a test waits for a background job: long enough for a loaded
/// machine, short enough for a hung test.
pub const PATIENCE: Duration = Duration::from_secs(20);
const POLL_GAP: Duration = Duration::from_millis(5);

/// Always answers the same instant, so a stamped time does not change
/// from run to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedClock(pub jiff::Timestamp);

impl toolbox_https::Clock for FixedClock {
    fn now(&self) -> jiff::Timestamp {
        self.0
    }
}

/// Calls `step` until it gives a value, a few milliseconds apart. Panics
/// with `what` once [`PATIENCE`] ran out, so a job that never ends says
/// which one it was.
///
/// # Panics
///
/// When `step` gave nothing within [`PATIENCE`].
pub fn poll<T>(what: &str, mut step: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(value) = step() {
            return value;
        }

        assert!(start.elapsed() < PATIENCE, "{what}");
        std::thread::sleep(POLL_GAP);
    }
}

/// # Panics
///
/// When `done` did not hold within [`PATIENCE`].
pub fn until(what: &str, mut done: impl FnMut() -> bool) {
    poll(what, || done().then_some(()));
}
