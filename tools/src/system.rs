//! Reads what the Linux kernel says about the whole device. All of it is
//! missing on the Mac.

use std::fs;
use std::path::Path;
use std::time::Duration;

/// The kernel counts processor time in hundredths of a second.
const TICKS_PER_SECOND: f64 = 100.0;

/// The processor time that all programs and the kernel have used since the
/// device started.
pub fn busy_time() -> Option<Duration> {
    parse_busy_time(&fs::read_to_string("/proc/stat").ok()?)
}

/// The first line has the ticks for normal, low priority, kernel, idle, disk,
/// interrupt and soft interrupt work.
fn parse_busy_time(stat: &str) -> Option<Duration> {
    let ticks: Vec<f64> = stat
        .lines()
        .next()?
        .strip_prefix("cpu ")?
        .split_whitespace()
        .map_while(|ticks| ticks.parse().ok())
        .collect();
    let busy: f64 = [0, 1, 2, 5, 6].iter().filter_map(|&i| ticks.get(i)).sum();
    Some(Duration::from_secs_f64(busy / TICKS_PER_SECOND))
}

/// The most memory that this process has used so far, in MiB.
pub fn peak_memory() -> Option<f64> {
    parse_peak_memory(&fs::read_to_string("/proc/self/status").ok()?)
}

fn parse_peak_memory(status: &str) -> Option<f64> {
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))?;
    let kib: f64 = line.trim().strip_suffix(" kB")?.parse().ok()?;
    Some(kib / 1024.0)
}

/// What the battery's folder under `/sys/class/power_supply` tells. Kernels
/// differ in which files they have.
#[derive(Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: Option<i64>,
    pub status: Option<String>,
    /// In µAh.
    pub charge: Option<i64>,
    /// In µA.
    pub current: Option<i64>,
}

impl Battery {
    pub fn read(folder: &Path) -> Self {
        let text = |name| {
            Some(
                fs::read_to_string(folder.join(name))
                    .ok()?
                    .trim()
                    .to_owned(),
            )
        };
        let number = |name| text(name)?.parse().ok();
        Battery {
            percent: number("capacity"),
            status: text("status"),
            charge: number("charge_now"),
            current: number("current_now"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busy_time_leaves_out_waiting() {
        let stat = "cpu  100 20 30 90000 5000 7 3 0 0 0\ncpu0 100 20 30\nintr 5\n";
        assert_eq!(parse_busy_time(stat), Some(Duration::from_millis(1600)));
        assert_eq!(parse_busy_time("intr 5"), None);
    }

    #[test]
    fn finds_the_peak_memory() {
        let status = "VmPeak:\t   20480 kB\nVmHWM:\t   15872 kB\nVmRSS:\t 1024 kB\n";
        assert_eq!(parse_peak_memory(status), Some(15.5));
        assert_eq!(parse_peak_memory("Name:\tbench\n"), None);
    }

    #[test]
    fn reads_what_the_battery_offers() {
        let folder = std::env::temp_dir().join(format!("treader-battery-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("capacity"), "87\n").unwrap();
        fs::write(folder.join("status"), "Discharging\n").unwrap();
        fs::write(folder.join("current_now"), "-41000\n").unwrap();
        let battery = Battery::read(&folder);
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(
            battery,
            Battery {
                percent: Some(87),
                status: Some("Discharging".into()),
                charge: None,
                current: Some(-41000),
            }
        );
    }
}
