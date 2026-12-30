//! The reader's launcher, run with made-up programs in a temporary folder, and
//! the reader's own answers where there is no InkView.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const BOOK: &str = "/mnt/ext1/Books/A Secret Title.epub";

fn launcher() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("package/treader.sh")
}

fn program(path: PathBuf, script: &str) {
    fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// What a run of the launcher left in our folder.
struct Run {
    drive: PathBuf,
    /// The id of the launcher's process.
    id: u32,
}

impl Run {
    /// Runs the launcher from the place `from` on a made-up drive, with a
    /// program that runs this script.
    fn new(name: &str, from: &str, script: &str) -> Self {
        let drive = std::env::temp_dir().join(format!("treader-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&drive);
        let folder = drive.join("system/treader");
        fs::create_dir_all(&folder).unwrap();
        fs::create_dir_all(drive.join(from)).unwrap();
        program(folder.join("treader"), script);
        let app = drive.join(from).join("treader.app");
        fs::copy(launcher(), &app).unwrap();
        let mut child = Command::new("sh")
            .arg(app)
            .arg(BOOK)
            .env_remove("GLIBC_TUNABLES")
            .spawn()
            .unwrap();
        let id = child.id();
        assert!(child.wait().unwrap().success());
        Run { drive, id }
    }

    /// A file in our folder, or "" if there is none.
    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.drive.join("system/treader").join(file)).unwrap_or_default()
    }

    /// The file in `/tmp` with what the programs printed.
    fn output_is_left(&self) -> bool {
        Path::new(&format!("/tmp/treader-{}.log", self.id)).exists()
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.drive);
    }
}

/// Notes the arguments in the folder that is the first of them.
const NOTE: &str =
    "printf '%s\\n' \"${0##*/}\" \"${GLIBC_TUNABLES-nothing}\" \"$@\" >>\"$1/ran\"\necho printed";

#[test]
fn both_places_of_the_launcher_start_the_program_with_our_folder_and_the_book() {
    for (name, from) in [("tile", "applications"), ("handler", "system/bin")] {
        let run = Run::new(name, from, NOTE);
        let folder = run.drive.join("system/treader");
        let expected = format!(
            "treader\nglibc.rtld.execstack=2\n{}\n{BOOK}\n",
            folder.display()
        );
        assert_eq!(run.read("ran"), expected, "{from}");
        // A program that ends well leaves no output.
        assert_eq!(run.read("stderr.log"), "", "{from}");
        assert!(!run.output_is_left(), "{from}");
    }
}

#[test]
fn a_program_that_fails_leaves_its_output_in_our_folder() {
    let fails = "echo 'no framebuffer' >&2\nexit 134";
    let run = Run::new("fails", "applications", fails);
    assert_eq!(run.read("stderr.log"), "no framebuffer\n");
    assert!(!run.output_is_left());

    // 3, which says that InkView did not load, is a failure like any other.
    let run = Run::new("refused", "applications", &format!("{NOTE}\nexit 3"));
    let folder = run.drive.join("system/treader");
    let once = format!(
        "treader\nglibc.rtld.execstack=2\n{}\n{BOOK}\n",
        folder.display()
    );
    assert_eq!(run.read("ran"), once);
    assert_eq!(run.read("stderr.log"), "printed\n");
}

#[test]
fn a_program_that_prints_the_name_of_a_book_and_ends_well_leaves_nothing() {
    let run = Run::new("prints", "system/bin", "echo \"$2\"\necho \"$2\" >&2");
    assert!(!run.output_is_left());
    // Only the program itself, so the launcher wrote no file.
    let files = fs::read_dir(run.drive.join("system/treader")).unwrap();
    let files: Vec<_> = files.map(|file| file.unwrap().file_name()).collect();
    assert_eq!(files, ["treader"]);
}

#[test]
fn without_inkview_the_reader_ends_with_3() {
    let status = Command::new(env!("CARGO_BIN_EXE_treader"))
        .arg(std::env::temp_dir())
        .status();
    assert_eq!(status.unwrap().code(), Some(3));
}
