//! The time of a reading session, without the time when the device slept.

use std::time::{Duration, SystemTime};

/// It needs the clock of the calendar. Others stop whenever the processor
/// sleeps, which it does a few seconds after each page turn.
#[derive(Debug, Default)]
pub struct Stopwatch {
    before: Duration,
    /// None while the device sleeps.
    since: Option<SystemTime>,
}

impl Stopwatch {
    /// Changes nothing if it runs already.
    pub fn start(&mut self, now: SystemTime) {
        self.since.get_or_insert(now);
    }

    pub fn stop(&mut self, now: SystemTime) {
        self.before = self.time(now);
        self.since = None;
    }

    pub fn time(&self, now: SystemTime) -> Duration {
        // A clock that was set back adds nothing.
        let running = self.since.and_then(|since| now.duration_since(since).ok());
        self.before + running.unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(minutes: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(minutes * 60)
    }

    fn minutes(stopwatch: &Stopwatch, now: u64) -> u64 {
        stopwatch.time(at(now)).as_secs() / 60
    }

    #[test]
    fn leaves_out_the_sleep() {
        let mut stopwatch = Stopwatch::default();
        stopwatch.start(at(100));
        stopwatch.start(at(105));
        assert_eq!(minutes(&stopwatch, 107), 7);
        stopwatch.stop(at(110));
        assert_eq!(minutes(&stopwatch, 500), 10);
        // The place is saved twice, at sleep and when the book closes.
        stopwatch.stop(at(500));
        stopwatch.start(at(600));
        assert_eq!(minutes(&stopwatch, 603), 13);
    }

    #[test]
    fn a_clock_that_is_set_back_adds_nothing() {
        let mut stopwatch = Stopwatch::default();
        stopwatch.start(at(100));
        stopwatch.stop(at(110));
        stopwatch.start(at(120));
        assert_eq!(minutes(&stopwatch, 60), 10);
        stopwatch.stop(at(60));
        stopwatch.start(at(61));
        assert_eq!(minutes(&stopwatch, 63), 12);
    }
}
