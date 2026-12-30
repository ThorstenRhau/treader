//! `last-error.log`, where the user finds why something failed: one line for
//! each error, with its time in UTC. The Kobo's C++ part adds lines without a
//! time.

use std::fmt::Display;
use std::path::Path;
use std::time::UNIX_EPOCH;

use crate::places::{read_lines, write_file};

/// The lines that the file keeps.
const KEPT: usize = 20;

/// Adds a line to the file in `folder`. It fails quietly, because it runs in
/// panic hooks and, on the Kobo, inside Nickel.
pub fn write_error(folder: &Path, error: &(impl Display + ?Sized)) {
    let file = folder.join("last-error.log");
    let now = UNIX_EPOCH.elapsed().map_or(0, |now| now.as_secs());
    let lines = appended(&read_lines(&file), now, &error.to_string());
    let _ = write_file(&file, lines.as_bytes());
}

/// The new content of the file: the old lines and one for this message, of
/// which the last [`KEPT`] stay.
fn appended(old: &str, seconds: u64, message: &str) -> String {
    let message: Vec<&str> = message.lines().collect();
    let new = format!("{} {}", utc(seconds), message.join(" "));
    let lines: Vec<&str> = old.lines().chain([new.as_str()]).collect();
    let kept = &lines[lines.len().saturating_sub(KEPT)..];
    kept.iter().map(|line| format!("{line}\n")).collect()
}

/// The time so many seconds after the start of 1970.
fn utc(seconds: u64) -> String {
    // The date, counted in eras of 400 years from 0000-03-01, so that a leap
    // day ends a year. From Howard Hinnant's `civil_from_days`.
    let days = seconds / 86_400 + 719_468;
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    // Counted from March, which is 0.
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = era * 400 + year + u64::from(month <= 2);
    let (hour, minute) = (seconds / 3600 % 24, seconds / 60 % 60);
    let second = seconds % 60;
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    /// A folder in the temporary folder, deleted when dropped.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("treader-error-log-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            Folder(folder)
        }

        fn lines(&self) -> Vec<String> {
            let log = fs::read_to_string(self.0.join("last-error.log")).unwrap();
            assert!(log.ends_with('\n'), "{log}");
            log.lines().map(str::to_owned).collect()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn now() -> String {
        utc(UNIX_EPOCH.elapsed().unwrap().as_secs())
    }

    #[test]
    fn the_time_is_the_date_and_the_clock_in_utc() {
        for (seconds, time) in [
            (0, "1970-01-01 00:00:00 UTC"),
            (951_782_400, "2000-02-29 00:00:00 UTC"),
            (1_735_689_599, "2024-12-31 23:59:59 UTC"),
            (1_798_569_612, "2026-12-29 18:40:12 UTC"),
            (1_798_761_600, "2027-01-01 00:00:00 UTC"),
            // 2100 is no leap year.
            (4_107_542_400, "2100-03-01 00:00:00 UTC"),
        ] {
            assert_eq!(utc(seconds), time);
        }
    }

    #[test]
    fn each_error_is_a_line_with_the_time_of_now_after_the_older_ones() {
        let folder = Folder::new("two");
        let before = now();
        write_error(&folder.0, "one reason");
        write_error(&folder.0, "another reason");
        let after = now();
        let lines = folder.lines();
        assert_eq!(lines.len(), 2, "{lines:?}");
        for (line, message) in lines.iter().zip(["one reason", "another reason"]) {
            let (time, rest) = line.split_at(before.len());
            assert!(*before <= *time && *time <= *after, "{line}");
            assert_eq!(rest, format!(" {message}"));
        }
    }

    #[test]
    fn only_the_last_20_lines_stay() {
        let folder = Folder::new("many");
        for number in 1..=25 {
            write_error(&folder.0, &format_args!("reason {number}"));
        }
        let lines = folder.lines();
        let reasons: Vec<&str> = lines
            .iter()
            .map(|line| line.split_once(" UTC ").unwrap().1)
            .collect();
        let expected: Vec<String> = (6..=25).map(|number| format!("reason {number}")).collect();
        assert_eq!(reasons, expected);
    }

    #[test]
    fn a_message_of_several_lines_is_one_line() {
        assert_eq!(
            appended("", 0, "panicked at src/a.rs:1:2:\r\nno such\npage"),
            "1970-01-01 00:00:00 UTC panicked at src/a.rs:1:2: no such page\n"
        );
    }

    #[test]
    fn older_lines_stay_as_they_are_also_without_a_time_or_with_bytes_that_are_no_text() {
        let folder = Folder::new("old");
        let old = b"a reason without a time\na bad \xff byte\nno line end";
        fs::write(folder.0.join("last-error.log"), old).unwrap();
        write_error(&folder.0, "new");
        let lines = folder.lines();
        let kept = [
            "a reason without a time",
            "a bad \u{fffd} byte",
            "no line end",
        ];
        assert_eq!(lines[..3], kept);
        assert!(lines[3].ends_with(" UTC new"), "{lines:?}");
        assert_eq!(lines.len(), 4);
    }

    #[test]
    fn a_folder_that_is_not_there_is_ignored() {
        let folder = Folder::new("none");
        write_error(&folder.0.join("gone"), "a reason");
        assert!(!folder.0.join("gone").exists());
    }
}
