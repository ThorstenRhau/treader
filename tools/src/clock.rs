//! Clocks that tell working from sleeping. On the Kobo, `Instant` stands still
//! while the device sleeps.

use std::time::Duration;

/// Not available on the Mac, which has no such sleep during a test.
#[cfg(target_os = "linux")]
const WITH_SLEEP: libc::clockid_t = libc::CLOCK_BOOTTIME;
#[cfg(not(target_os = "linux"))]
const WITH_SLEEP: libc::clockid_t = libc::CLOCK_MONOTONIC;

/// The time since the device started.
pub fn uptime() -> Duration {
    read(WITH_SLEEP)
}

/// How long the device has slept since it started.
pub fn asleep() -> Duration {
    let awake = read(libc::CLOCK_MONOTONIC);
    uptime().saturating_sub(awake)
}

/// The processor time that this process has used.
pub fn processor() -> Duration {
    read(libc::CLOCK_PROCESS_CPUTIME_ID)
}

fn read(clock: libc::clockid_t) -> Duration {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `time` is a valid place for the result.
    unsafe { libc::clock_gettime(clock, &mut time) };
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread::sleep;

    #[test]
    fn waiting_takes_time_and_working_takes_processor_time() {
        let start = uptime();
        sleep(Duration::from_millis(20));
        assert!(uptime() - start >= Duration::from_millis(20));

        let used = processor();
        std::hint::black_box((0..100_000u64).map(std::hint::black_box).sum::<u64>());
        assert!(processor() > used);
    }

    #[test]
    fn a_running_test_is_not_asleep() {
        let before = asleep();
        sleep(Duration::from_millis(50));
        // The two clocks are not read at the same time, so the difference can
        // also become a little smaller.
        assert!(asleep().saturating_sub(before) < Duration::from_millis(25));
    }
}
