//! `package/treader-setup`, run on made-up drives in a temporary folder.

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

const CONFIG: &str = "system/config/extensions.cfg";
const BEFORE: &str = "system/config/extensions.cfg.before-treader";
const MEMORY: &str = "system/config/extensions.cfg.treader";
const PROGRAMS: [&str; 2] = ["applications/treader.app", "system/bin/treader.app"];

/// What a run of the script left.
struct Run {
    status: i32,
    out: String,
    error: String,
}

/// A made-up drive, removed at the end of its test.
struct Drive(PathBuf);

impl Drop for Drive {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

impl Drive {
    /// A drive with tReader on it, and this file of rows.
    fn new(name: &str, config: &str) -> Self {
        let id = std::process::id();
        let drive = Self(std::env::temp_dir().join(format!("treader-setup-{name}-{id}")));
        let _ = fs::remove_dir_all(&drive.0);
        for folder in ["applications", "system/bin", "system/config"] {
            fs::create_dir_all(drive.0.join(folder)).unwrap();
        }
        for program in PROGRAMS {
            drive.write(program, "");
        }
        drive.write(CONFIG, config);
        drive
    }

    fn write(&self, file: &str, text: &str) {
        fs::write(self.0.join(file), text).unwrap();
    }

    fn read(&self, file: &str) -> Option<String> {
        fs::read_to_string(self.0.join(file)).ok()
    }

    fn config(&self) -> String {
        self.read(CONFIG).unwrap()
    }

    /// The names in `system/config`, sorted.
    fn files(&self) -> Vec<String> {
        let folder = fs::read_dir(self.0.join("system/config")).unwrap();
        let mut names: Vec<String> = folder
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// Which file is there under this name, and when it was written.
    fn stamp(&self, file: &str) -> (u64, SystemTime) {
        let data = fs::metadata(self.0.join(file)).unwrap();
        (data.ino(), data.modified().unwrap())
    }

    fn run(&self, command: &str) -> Run {
        run(&[self.0.as_os_str().to_str().unwrap(), command])
    }

    /// Runs a command that has to succeed.
    fn does(&self, command: &str) -> String {
        let run = self.run(command);
        assert_eq!(run.status, 0, "{command}: {}", run.error);
        assert_eq!(run.error, "", "{command}");
        run.out
    }

    /// Runs a command that has to stop and leave everything as it was.
    fn refuses(&self, command: &str, expected: &str) {
        let before = (self.files(), self.read(CONFIG), self.read(MEMORY));
        let run = self.run(command);
        assert_eq!(run.status, 1, "{command}: {}{}", run.out, run.error);
        assert!(run.error.contains(expected), "{command}: {}", run.error);
        assert_eq!(run.out, "", "{command}");
        let after = (self.files(), self.read(CONFIG), self.read(MEMORY));
        assert_eq!(after, before, "{command}");
    }
}

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("package/treader-setup")
}

fn run(arguments: &[&str]) -> Run {
    let mut command = Command::new("python3");
    let output = command.arg(script()).args(arguments).output().unwrap();
    Run {
        status: output.status.code().unwrap(),
        out: String::from_utf8(output.stdout).unwrap(),
        error: String::from_utf8(output.stderr).unwrap(),
    }
}

/// A file with both rows, which list these programs.
fn rows(programs: &str) -> String {
    format!(
        "epub:@EPUB_file:1:{programs}:ICON_EPUB\n\
         epub3:@EPUB_file:1:{programs}:ICON_EPUB\n"
    )
}

const KOBALT: &str = "kobalt.app,eink-reader.app";
const SYSTEM: &str = "eink-reader.app";
const LAST: &str = "kobalt.app,treader.app";
const FIRST: &str = "treader.app,kobalt.app,eink-reader.app";

#[test]
fn each_command_from_each_state() {
    // The programs in the rows, the remembered reader, and the programs after
    // `open-with`, `default`, `restore` and `remove`. None is a refusal.
    type State<'a> = (&'a str, Option<&'a str>, [Option<&'a str>; 4]);
    let states: [State; 5] = [
        (
            KOBALT,
            None,
            [
                Some("kobalt.app,eink-reader.app,treader.app"),
                Some(FIRST),
                Some(KOBALT),
                Some(KOBALT),
            ],
        ),
        (
            SYSTEM,
            None,
            [
                Some("eink-reader.app,treader.app"),
                Some("treader.app,eink-reader.app"),
                Some(SYSTEM),
                Some(SYSTEM),
            ],
        ),
        (
            LAST,
            None,
            [
                Some(LAST),
                Some("treader.app,kobalt.app"),
                Some(LAST),
                Some("kobalt.app"),
            ],
        ),
        (
            FIRST,
            Some(SYSTEM),
            [
                Some(FIRST),
                Some(FIRST),
                Some("eink-reader.app,kobalt.app,treader.app"),
                Some("eink-reader.app,kobalt.app"),
            ],
        ),
        (FIRST, None, [Some(FIRST), Some(FIRST), None, None]),
    ];
    let commands = ["open-with", "default", "restore", "remove"];
    for (number, (start, remembered, ends)) in states.into_iter().enumerate() {
        for (command, end) in commands.into_iter().zip(ends) {
            let drive = Drive::new("states", &rows(start));
            if let Some(program) = remembered {
                drive.write(MEMORY, &format!("epub:{program}\nepub3:{program}\n"));
            }
            let case = format!("state {number}, {command}");
            let Some(end) = end else {
                drive.refuses(command, "not remembered");
                continue;
            };
            drive.does(command);
            assert_eq!(drive.config(), rows(end), "{case}");
            // A second time changes nothing.
            let stamp = drive.stamp(CONFIG);
            let memory = drive.read(MEMORY);
            let out = drive.does(command);
            assert!(out.contains("Nothing was written."), "{case}: {out}");
            assert_eq!(drive.config(), rows(end), "{case}");
            assert_eq!(drive.stamp(CONFIG), stamp, "{case}");
            assert_eq!(drive.read(MEMORY), memory, "{case}");
        }
    }
}

#[test]
fn the_round_trips_end_as_they_started() {
    // Other rows, comments, blank lines, a byte that is no UTF-8 and no final
    // newline stay as they are.
    let mut start = b"# a comment with epub: in it\n\n\
        pdf:@PDF_file:1:eink-reader.app:ICON_PDF\n\
        epub:@EPUB_file:1:kobalt.app,eink-reader.app:ICON_EPUB\n\
        \xff:x\n\
        epub3:@Other_name:7:eink-reader.app:ICON:with:colons\n\
        txt:@Text:1:eink-reader.app:ICON_TXT"
        .to_vec();
    for commands in [
        &["open-with", "default", "restore", "remove"][..],
        &["default", "remove"][..],
    ] {
        let drive = Drive::new("round", "");
        fs::write(drive.0.join(CONFIG), &start).unwrap();
        for command in commands {
            drive.does(command);
        }
        assert_eq!(fs::read(drive.0.join(CONFIG)).unwrap(), start);
        assert_eq!(fs::read(drive.0.join(BEFORE)).unwrap(), start);
        assert_eq!(drive.files(), [name(CONFIG), name(BEFORE)]);
    }
    // And with a final newline, the changed rows aside, byte for byte.
    start.push(b'\n');
    let drive = Drive::new("round-newline", "");
    fs::write(drive.0.join(CONFIG), &start).unwrap();
    drive.does("default");
    let changed = fs::read(drive.0.join(CONFIG)).unwrap();
    let differs = start
        .split(|&byte| byte == b'\n')
        .zip(changed.split(|&byte| byte == b'\n'))
        .filter(|(old, new)| old != new)
        .count();
    assert_eq!(differs, 2);
    assert!(changed.ends_with(b"ICON_TXT\n"));
    let row = b"epub3:@Other_name:7:treader.app,eink-reader.app:ICON:with:colons";
    assert!(changed.split(|&byte| byte == b'\n').any(|line| line == row));
}

fn name(file: &str) -> &str {
    file.rsplit('/').next().unwrap()
}

#[test]
fn each_row_remembers_its_own_reader() {
    let start = "epub:t:1:kobalt.app:i\nepub3:t:1:eink-reader.app:i\n";
    let drive = Drive::new("own", start);
    let inode = drive.stamp(CONFIG).0;
    drive.does("default");
    // A new file takes the name of the old one, which is never written into.
    assert_ne!(drive.stamp(CONFIG).0, inode);
    let memory = "epub:kobalt.app\nepub3:eink-reader.app\n";
    assert_eq!(drive.read(MEMORY).as_deref(), Some(memory));
    // Nothing new to remember while tReader is the default.
    drive.does("default");
    drive.does("open-with");
    assert_eq!(drive.read(MEMORY).as_deref(), Some(memory));
    // It stays while a row holds tReader.
    drive.does("restore");
    assert_eq!(drive.read(MEMORY).as_deref(), Some(memory));
    assert_eq!(
        drive.config(),
        "epub:t:1:kobalt.app,treader.app:i\nepub3:t:1:eink-reader.app,treader.app:i\n"
    );
    // Another default since then is the one to remember.
    drive.write(
        CONFIG,
        &start.replace("kobalt.app", "other.app,treader.app"),
    );
    drive.does("default");
    assert_eq!(
        drive.read(MEMORY).unwrap(),
        "epub:other.app\nepub3:eink-reader.app\n"
    );
    drive.does("remove");
    assert_eq!(drive.read(MEMORY), None);
    assert_eq!(drive.config(), start.replace("kobalt.app", "other.app"));
}

#[test]
fn a_file_with_only_an_epub_row() {
    let start = "epub:t:1:kobalt.app:i\n";
    let drive = Drive::new("only", start);
    let out = drive.does("default");
    assert!(out.contains("no epub3 row"), "{out}");
    assert_eq!(drive.config(), "epub:t:1:treader.app,kobalt.app:i\n");
    drive.does("remove");
    assert_eq!(drive.config(), start);
}

#[test]
fn it_stops_at_a_file_that_it_must_not_change() {
    for (config, expected) in [
        ("epub3:t:1:kobalt.app:i\n", "no epub row"),
        ("pdf:t:1:kobalt.app:i\n", "no epub row"),
        ("epub:t:1:kobalt.app:i\r\n", "CRLF"),
        ("epub:t:1:kobalt.app:i\npdf:t:1:a.app:i\r\n", "CRLF"),
        ("epub:t:1:kobalt.app\n", "five fields"),
        ("epub:t:1:a.app:i\nepub:t:1:b.app:i\n", "two epub rows"),
        ("EPUB:t:1:a.app:i\nepub:t:1:b.app:i\n", "two epub rows"),
        (
            "epub:t:1:a.app:i\nepub3:t:1:a.app:i\nEpub3:t:1:a.app:i\n",
            "two epub3 rows",
        ),
        ("epub:t:1:,kobalt.app:i\n", "empty program name"),
        ("epub:t:1::i\n", "empty program name"),
        ("epub:t:1:kobalt.app, treader.app:i\n", "spaces around"),
    ] {
        let drive = Drive::new("stops", config);
        for command in ["open-with", "default", "restore", "remove", "show"] {
            drive.refuses(command, expected);
        }
    }
    let drive = Drive::new("no-file", "");
    fs::remove_file(drive.0.join(CONFIG)).unwrap();
    for command in ["open-with", "default", "restore", "remove", "show"] {
        drive.refuses(command, "no system/config/extensions.cfg");
    }
}

#[test]
fn a_changed_row_may_be_127_bytes_with_its_line_end_and_no_more() {
    let row = |extension: &str, length: usize, programs: &str| {
        format!("{extension}:{}:1:{programs}:i\n", "t".repeat(length))
    };
    // The longest type name that leaves room for `a.app,treader.app`.
    for (extension, longest) in [("epub", 99), ("epub3", 98)] {
        // The other row is short, and first in the file.
        let file = |length, programs| {
            let other = if extension == "epub" {
                String::new()
            } else {
                row("epub", 1, programs)
            };
            other + &row(extension, length, programs)
        };
        for command in ["open-with", "default"] {
            let fits = Drive::new("fits", &file(longest, "a.app"));
            fits.does(command);
            assert_eq!(fits.config().lines().last().unwrap().len() + 1, 127);

            let over = Drive::new("over", &file(longest + 1, "a.app"));
            over.refuses(command, &format!("the {extension} row would be 128 bytes"));
        }
    }
    // Also with all its colons early.
    let long_icon = format!("epub:t:1:a.app:{}\n", "i".repeat(120));
    Drive::new("icon", &long_icon).refuses("open-with", "127");
    // Bytes count, not letters: 78 letters here are 128 bytes.
    let accents = format!("epub:t:1:a.app:{}\n", "é".repeat(50));
    Drive::new("accents", &accents).refuses("open-with", "would be 128 bytes");
}

#[test]
fn a_long_row_stops_a_change_and_is_else_left_alone() {
    let row = |programs: &str| format!("epub:t:1:{programs}:{}\n", "i".repeat(130));
    // The way back changes the row, also where it makes it shorter.
    for command in ["restore", "remove"] {
        let drive = Drive::new("long-back", &row("treader.app,a.app"));
        drive.write(MEMORY, "epub:a.app\n");
        drive.refuses(command, "127");
    }
    for (programs, command) in [
        ("treader.app,a.app", "default"),
        ("treader.app,a.app", "open-with"),
        ("a.app,treader.app", "restore"),
        ("a.app", "remove"),
    ] {
        let drive = Drive::new("long-still", &row(programs));
        let out = drive.does(command);
        assert!(out.contains("Nothing was written."), "{command}: {out}");
        assert_eq!(drive.config(), row(programs));
    }
}

#[test]
fn a_remembered_reader_that_the_row_no_longer_lists_stays_out() {
    // The next program in the row, of two, becomes the default.
    let start = rows("treader.app,eink-reader.app,other.app");
    // Uninstalled, tReader itself, and lines that a hand may have left.
    for remembered in [
        "kobalt.app",
        "treader.app",
        "eink-reader.app:ICON_EPUB",
        "eink-reader.app,kobalt.app",
    ] {
        for (command, end) in [
            ("restore", "eink-reader.app,other.app,treader.app"),
            ("remove", "eink-reader.app,other.app"),
        ] {
            let drive = Drive::new("gone", &start);
            drive.write(MEMORY, &format!("epub:{remembered}\nepub3:{remembered}\n"));
            let out = drive.does(command);
            assert_eq!(drive.config(), rows(end), "{command} {remembered}");
            let note = format!(
                "The remembered {remembered} is not another reader in the row, \
                 so eink-reader.app is the default."
            );
            assert_eq!(out.matches(&note).count(), 2, "{out}");

            // With no other program there is none to make the default.
            let alone = Drive::new("alone", &rows("treader.app"));
            alone.write(MEMORY, &format!("epub:{remembered}\nepub3:{remembered}\n"));
            alone.refuses(command, "is not another reader in the row");
        }
    }
}

#[test]
fn a_row_in_capitals_is_the_readers_row_and_keeps_its_bytes() {
    let start = "EPUB:t:1:kobalt.app:i\n";
    let drive = Drive::new("capitals", start);
    drive.does("default");
    assert_eq!(drive.config(), "EPUB:t:1:treader.app,kobalt.app:i\n");
    assert_eq!(drive.read(MEMORY).as_deref(), Some("epub:kobalt.app\n"));
    drive.does("remove");
    assert_eq!(drive.config(), start);
}

#[test]
fn a_folder_that_cannot_be_written_gives_a_message() {
    let drive = Drive::new("locked", &rows(KOBALT));
    let folder = drive.0.join("system/config");
    let mode = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
    mode(0o555);
    let run = drive.run("default");
    mode(0o755);
    assert_eq!(run.status, 1);
    assert!(!run.error.contains("Traceback"), "{}", run.error);
    assert!(run.error.contains("Run show"), "{}", run.error);
    assert_eq!(drive.config(), rows(KOBALT));
    assert_eq!(drive.files(), [name(CONFIG)]);
}

#[test]
fn the_copy_from_before_is_made_once() {
    let start = rows(KOBALT);
    let drive = Drive::new("copy", &start);
    drive.does("remove");
    assert_eq!(drive.read(BEFORE), None);
    drive.does("open-with");
    assert_eq!(drive.read(BEFORE).as_ref(), Some(&start));
    let stamp = drive.stamp(BEFORE);
    drive.does("default");
    drive.does("remove");
    assert_eq!(drive.read(BEFORE).as_ref(), Some(&start));
    assert_eq!(drive.stamp(BEFORE), stamp);
}

#[test]
fn a_command_without_a_change_writes_nothing() {
    let drive = Drive::new("still", &rows(KOBALT));
    let stamp = drive.stamp(CONFIG);
    for command in ["restore", "remove", "show"] {
        drive.does(command);
    }
    assert_eq!(drive.stamp(CONFIG), stamp);
    assert_eq!(drive.files(), [name(CONFIG)]);
}

#[test]
fn open_with_and_default_need_both_programs() {
    for missing in PROGRAMS {
        let drive = Drive::new("programs", &rows(FIRST));
        drive.write(MEMORY, "epub:kobalt.app\nepub3:kobalt.app\n");
        fs::remove_file(drive.0.join(missing)).unwrap();
        for command in ["open-with", "default"] {
            drive.refuses(command, missing);
        }
        for command in ["show", "restore", "remove"] {
            drive.does(command);
        }
    }
}

#[test]
fn the_drive_must_have_system_config() {
    let drive = Drive::new("folder", "");
    for path in [drive.0.join("system"), drive.0.join(CONFIG)] {
        let run = run(&[path.to_str().unwrap(), "show"]);
        assert_eq!(run.status, 1);
        assert!(
            run.error.contains("no folder system/config"),
            "{}",
            run.error
        );
    }
}

#[test]
fn a_wrong_command_line_gives_the_usage() {
    for arguments in [&[][..], &["/x"], &["/x", "install"], &["/x", "show", "y"]] {
        let run = run(arguments);
        assert_eq!(run.status, 2, "{arguments:?}");
        let lines: Vec<&str> = run.error.lines().collect();
        assert_eq!(lines.len(), 5, "{}", run.error);
        for (line, command) in
            lines
                .iter()
                .zip(["open-with", "default", "restore", "remove", "show"])
        {
            assert!(
                line.starts_with(&format!("treader-setup <drive> {command} ")),
                "{line}"
            );
        }
    }
}

#[test]
fn it_says_what_each_row_was_and_is() {
    let drive = Drive::new("says", &rows("kobalt.app"));
    assert_eq!(
        drive.does("show"),
        "epub:@EPUB_file:1:kobalt.app:ICON_EPUB\n\
         epub: kobalt.app is the default. tReader is not listed.\n\
         epub3:@EPUB_file:1:kobalt.app:ICON_EPUB\n\
         epub3: kobalt.app is the default. tReader is not listed.\n"
    );
    assert_eq!(
        drive.does("default"),
        "epub: was kobalt.app (default); now treader.app (default), kobalt.app.\n\
         epub3: was kobalt.app (default); now treader.app (default), kobalt.app.\n\
         Eject the drive, then restart the reader, which may remember the old rows.\n"
    );
    let shown = drive.does("show");
    assert!(
        shown.contains("epub: tReader is the default. Remembered from before: kobalt.app.\n"),
        "{shown}"
    );
    assert_eq!(
        drive.does("default"),
        "epub: unchanged, treader.app (default), kobalt.app.\n\
         epub3: unchanged, treader.app (default), kobalt.app.\n\
         Nothing was written.\n"
    );
    // Nothing to remark on where the remembered reader is put back.
    let out = drive.does("restore");
    assert!(!out.contains("remembered"), "{out}");
    let shown = drive.does("show");
    assert!(
        shown.contains("epub: kobalt.app is the default. tReader is under \"Open with\"."),
        "{shown}"
    );
}

#[test]
fn only_the_marks_of_macos_for_its_own_files_go() {
    let drive = Drive::new("marks", &rows(KOBALT));
    let ours = [
        "._extensions.cfg",
        "._extensions.cfg.before-treader",
        "._extensions.cfg.treader",
    ];
    let others = ["._handlers.cfg", "._other", "handlers.cfg"];
    for file in ours.iter().chain(&others) {
        drive.write(&format!("system/config/{file}"), "x");
    }
    drive.does("show");
    drive.does("remove");
    for file in ours {
        assert!(drive.files().iter().any(|name| name == file), "{file}");
    }
    drive.does("default");
    let mut expected: Vec<&str> = others.to_vec();
    expected.extend([name(CONFIG), name(BEFORE), name(MEMORY)]);
    expected.sort_unstable();
    assert_eq!(drive.files(), expected);
    assert_eq!(drive.read("system/config/handlers.cfg").unwrap(), "x");
}
