//! Adds a line about the battery and the processor to a file, and prints it.
//! Two such lines, before and after some reading, show what the reading cost.
//!
//! ```text
//! snapshot <file>
//! ```

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{env, error::Error};

use tools::clock;
use tools::system::{self, Battery};

const POWER_SUPPLIES: &str = "/sys/class/power_supply";

fn main() -> Result<(), Box<dyn Error>> {
    let file = env::args().nth(1).ok_or("usage: snapshot <file>")?;
    let snapshot = Snapshot {
        time: SystemTime::now().duration_since(UNIX_EPOCH)?,
        battery: find_battery(Path::new(POWER_SUPPLIES)),
        busy: system::busy_time(),
        up: clock::uptime(),
        asleep: clock::asleep(),
    };
    let line = snapshot.line();
    let mut file = OpenOptions::new().create(true).append(true).open(file)?;
    writeln!(file, "{line}")?;
    // The message box of NickelMenu does not break long lines.
    println!("Saved:\n{}", line.replace(", ", "\n"));
    Ok(())
}

struct Snapshot {
    /// Since 1970, in UTC.
    time: Duration,
    battery: Option<Battery>,
    busy: Option<Duration>,
    up: Duration,
    asleep: Duration,
}

impl Snapshot {
    fn line(&self) -> String {
        let mut line = format!("time {}", self.time.as_secs());
        let mut add = |name: &str, value: Option<String>, unit: &str| {
            if let Some(value) = value {
                line += &format!(", {name} {value}{unit}");
            }
        };
        if let Some(battery) = &self.battery {
            let text = |number: Option<i64>| number.map(|number| number.to_string());
            add("battery", text(battery.percent), "%");
            add("status", battery.status.clone(), "");
            add("charge", text(battery.charge), " uAh");
            add("current", text(battery.current), " uA");
        }
        let seconds = |time: Duration| Some(format!("{:.1}", time.as_secs_f64()));
        add("busy", self.busy.and_then(seconds), " s");
        add("up", seconds(self.up), " s");
        add("asleep", seconds(self.asleep), " s");
        line
    }
}

/// The first power supply that knows its percentage. The others are chargers.
fn find_battery(folder: &Path) -> Option<Battery> {
    fs::read_dir(folder)
        .ok()?
        .filter_map(|entry| Some(Battery::read(&entry.ok()?.path())))
        .find(|battery| battery.percent.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(battery: Option<Battery>, busy: Option<Duration>) -> Snapshot {
        Snapshot {
            time: Duration::from_secs(1_800_000_000),
            battery,
            busy,
            up: Duration::from_millis(5_432_100),
            asleep: Duration::from_secs(4000),
        }
    }

    #[test]
    fn writes_only_what_the_system_offers() {
        let battery = Battery {
            percent: Some(87),
            status: Some("Discharging".into()),
            charge: Some(1_204_000),
            current: None,
        };
        assert_eq!(
            snapshot(Some(battery), Some(Duration::from_secs(300))).line(),
            "time 1800000000, battery 87%, status Discharging, charge 1204000 uAh, \
             busy 300.0 s, up 5432.1 s, asleep 4000.0 s"
        );
        assert_eq!(
            snapshot(None, None).line(),
            "time 1800000000, up 5432.1 s, asleep 4000.0 s"
        );
    }

    #[test]
    fn finds_the_battery_among_the_chargers() {
        let folder = env::temp_dir().join(format!("treader-power-{}", std::process::id()));
        for (name, file, text) in [("ac", "online", "1"), ("bat", "capacity", "42\n")] {
            fs::create_dir_all(folder.join(name)).unwrap();
            fs::write(folder.join(name).join(file), text).unwrap();
        }
        let battery = find_battery(&folder);
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(battery.unwrap().percent, Some(42));
        assert!(find_battery(&folder).is_none());
    }
}
