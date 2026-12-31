//! Opens the book that the program was started with, as the Clara's plugin
//! does, with the same files in our folder.

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::time::{Instant, UNIX_EPOCH};

use engine::choices::Choices;
use engine::dictionary::{self, stardict::StarDict};
use engine::error_log::write_error;
use engine::light::Light;
use engine::reader::Status;
use engine::session::Session;
use engine::settings::{Screen, Settings};
use pocketbook::host::Host;
use pocketbook::progress;
use pocketbook::sqlite::{LIBRARY, Sqlite};

use crate::shown::Shown;

const NO_BOOK: &str = "No book was chosen.\n\nLong press a book in the library and choose \u{201c}Open with\u{201d}.\
     \n\nTap to close.";

/// The first argument that names an EPUB file.
pub fn book_of(arguments: &[OsString]) -> Option<&OsStr> {
    let is_book = |argument: &&OsString| {
        let name = argument.to_string_lossy().to_ascii_lowercase();
        name.ends_with(".epub") || name.ends_with(".epub3")
    };
    arguments.iter().find(is_book).map(OsString::as_os_str)
}

/// The book, or the message that says why there is none. `firmware` is what
/// [`pocketbook::firmware::check`] says. If it fails, only the log is touched.
/// `read_light` is for [`Host::new`]. A word is looked up in the user's
/// dictionary, which is in the folder `dictionary` of ours. `profile` is the
/// user's, as InkView names it. The library's database is in
/// `system/explorer-3`, beside our folder.
pub fn open(
    firmware: Result<(), String>,
    book: Option<&OsStr>,
    folder: &Path,
    screen: Screen,
    profile: Option<String>,
    read_light: impl FnMut(Light) -> Option<i32> + 'static,
) -> Shown {
    if let Err(why) = firmware {
        return refusal(&why, folder, screen);
    }
    let Some(book) = book else {
        return Shown::message(screen, NO_BOOK);
    };
    let book = book.to_string_lossy().into_owned();
    match session(&book, folder, screen) {
        Ok(session) => {
            let start = Instant::now();
            let log_folder = folder.to_owned();
            let mut stardict = StarDict::new(folder.join("dictionary"));
            let define =
                move |word: &str| dictionary::define(word, |forms| stardict.look_up(forms));
            let database = folder.with_file_name("explorer-3").join("explorer-3.db");
            let profile = profile.filter(|name| !name.is_empty());
            let profile = profile.unwrap_or_else(|| "default".into());
            let report = move |status| {
                report(&database, &book, &profile, status)
                    .map_err(|why| format!("no progress in the library: {why}"))
            };
            let host = Host::new(
                session,
                screen.height,
                move || start.elapsed(),
                move |line| write_error(&log_folder, line),
                read_light,
                define,
                report,
            );
            Shown::Book(Box::new(host))
        }
        Err(why) => refusal(&why.to_string(), folder, screen),
    }
}

/// The message that the book stays closed, with the reason, which also goes into
/// the log.
fn refusal(why: &str, folder: &Path, screen: Screen) -> Shown {
    write_error(folder, why);
    let words = format!("tReader cannot open this book:\n{why}\n\nTap to close.");
    Shown::message(screen, &words)
}

/// Writes the progress into the library's database.
fn report(database: &Path, book: &str, profile: &str, status: Status) -> Result<(), String> {
    let sqlite = Sqlite::load(LIBRARY)?;
    let now = UNIX_EPOCH.elapsed().map_err(|why| why.to_string())?;
    progress::write(&sqlite, database, book, profile, &status, now.as_secs())
}

fn session(book: &str, folder: &Path, screen: Screen) -> Result<Session, engine::Error> {
    let mut settings = Settings {
        screen,
        ..Settings::default()
    };
    // Own fonts are in `system/fonts`, InkView's own folder for them, beside
    // our folder.
    let fonts = folder.with_file_name("fonts");
    let file = folder.join("settings.txt");
    let (choices, families, problem) = Choices::load(file, fonts, &mut settings);
    if let Some(problem) = problem {
        write_error(folder, &format_args!("settings.txt: {problem}"));
    }
    let mut session = Session::open(book, folder.join("places"), settings, families)?;
    session.keep_choices(choices);
    Ok(session)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use engine::reader::Turn;
    use pocketbook::host::{Action, Event, Refresh};
    use pocketbook::sqlite::Row;

    use super::*;
    use crate::test_epub::TestEpub;
    use crate::test_library::{SCHEMA, TRIGGERS};
    use crate::test_stardict;

    const SCREEN: Screen = Screen {
        width: 1264,
        height: 1680,
        dpi: 300,
    };

    /// A folder like `system/treader` on the device.
    struct Drive(PathBuf);

    impl Drive {
        fn new(name: &str) -> Self {
            let name = format!("treader-open-{name}-{}", std::process::id());
            let drive = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&drive);
            fs::create_dir_all(drive.join("system/treader")).unwrap();
            fs::create_dir_all(drive.join("system/fonts")).unwrap();
            Drive(drive)
        }

        fn folder(&self) -> PathBuf {
            self.0.join("system/treader")
        }

        fn open(&self, book: &Path) -> Shown {
            self.open_for(book, None)
        }

        fn open_for(&self, book: &Path, profile: Option<&str>) -> Shown {
            let profile = profile.map(Into::into);
            let light = |_| Some(42);
            open(
                Ok(()),
                Some(book.as_os_str()),
                &self.folder(),
                SCREEN,
                profile,
                light,
            )
        }

        /// The library with the two profiles `default` and `second`, which lists
        /// this book. None on a machine without SQLite, where the test says so
        /// and passes.
        fn library(&self, book: &Path) -> Option<Library> {
            let sqlite = Sqlite::load(LIBRARY)
                .inspect_err(|why| eprintln!("test skipped: {why}"))
                .ok()?;
            let file = self.0.join("system/explorer-3/explorer-3.db");
            fs::create_dir(file.parent().unwrap()).unwrap();
            fs::write(&file, "").unwrap();
            let library = Library { sqlite, file };
            for sql in SCHEMA.iter().chain(&TRIGGERS) {
                library.query(sql, &[]);
            }
            let folder = book.parent().unwrap().to_str().unwrap();
            let name = book.file_name().unwrap().to_str().unwrap();
            library.query("INSERT INTO folders VALUES (1, 1, ?1)", &[folder]);
            let file =
                "INSERT INTO files (storageid, folder_id, book_id, filename) VALUES (1, 1, 10, ?1)";
            library.query(file, &[name]);
            library.query(
                "INSERT INTO profiles VALUES (1, 'default'), (2, 'second')",
                &[],
            );
            Some(library)
        }

        /// What the panel shows after a long press on the first word of the
        /// first page, "The", and whether that is the page with `body` as the
        /// text of the panel.
        fn shows(&self, book: &Path, body: &str) -> bool {
            let mut shown = self.open(book);
            let page = shown.page().to_vec();
            shown.handle(Event::Down((60, 48)));
            let held = shown.handle(Event::Hold);
            assert_eq!(held[0], Action::Draw(Refresh::Page));
            let session = session(book.to_str().unwrap(), &self.folder(), SCREEN);
            let mut session = session.unwrap();
            session.define(body);
            assert!(shown.page() != page);
            shown.page() == session.page()
        }

        /// The log without the time of each line, which it must have.
        fn error(&self) -> String {
            let log = fs::read_to_string(self.folder().join("last-error.log"));
            let log = log.unwrap_or_default();
            let reason = |line| str::split_once(line, " UTC ").expect("a time").1;
            log.split_inclusive('\n').map(reason).collect()
        }
    }

    impl Drop for Drive {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct Library {
        sqlite: Sqlite,
        file: PathBuf,
    }

    impl Library {
        fn query(&self, sql: &str, values: &[&str]) -> Vec<Row> {
            let database = self.sqlite.open(&self.file).unwrap();
            database.query(sql, values).unwrap()
        }

        /// The profile, the page and whether the book is finished, of each row.
        fn progress(&self) -> Vec<String> {
            let sql = "SELECT profileid || ' ' || cpage || ' ' || completed FROM books_settings";
            self.query(sql, &[])
                .into_iter()
                .flatten()
                .flatten()
                .collect()
        }
    }

    fn book() -> TestEpub {
        let text = "<p>The river ran slowly past the old mill in the summer.</p>".repeat(90);
        TestEpub::files(&[&format!("<html><body>{text}</body></html>")])
    }

    #[test]
    fn the_book_is_the_first_argument_that_names_an_epub_file() {
        let of = |arguments: &[&str]| {
            let arguments: Vec<OsString> = arguments.iter().map(Into::into).collect();
            book_of(&arguments).map(|book| book.to_str().unwrap().to_owned())
        };
        assert_eq!(of(&["-x", "/a/b.EPUB", "c.epub"]), Some("/a/b.EPUB".into()));
        assert_eq!(of(&["b.epub3"]), Some("b.epub3".into()));
        assert_eq!(of(&["b.pdf", "epub"]), None);
        assert_eq!(of(&[]), None);
    }

    #[test]
    fn a_book_opens_with_the_screen_of_the_device_and_its_files_in_our_folder() {
        let (drive, book) = (Drive::new("book"), book());
        let library = drive.library(&book.path);
        let mut shown = drive.open(&book.path);
        assert!(matches!(shown, Shown::Book(_)));
        shown.handle(Event::Show);
        assert_eq!(shown.page().len(), 1264 * 1680);
        shown.handle(Event::Key(Turn::Next));
        shown.page();
        shown.handle(Event::Leave);
        assert!(drive.folder().join("places").exists());
        // Without SQLite, the log says that the progress was not written.
        if library.is_some() {
            assert_eq!(drive.error(), "");
        }
    }

    /// Opens the book, counts its pages, turns one and leaves.
    fn read(drive: &Drive, book: &Path, profile: Option<&str>) -> Vec<Action> {
        let mut shown = drive.open_for(book, profile);
        shown.handle(Event::Show);
        while !shown.handle(Event::Prepare).is_empty() {}
        shown.handle(Event::Key(Turn::Next));
        shown.handle(Event::Leave)
    }

    #[test]
    fn reading_writes_the_progress_for_the_profile_that_inkview_names() {
        for (profile, expected) in [
            (None, "1 2 0"),
            (Some(""), "1 2 0"),
            (Some("second"), "2 2 0"),
        ] {
            let (drive, book) = (Drive::new("progress"), book());
            let Some(library) = drive.library(&book.path) else {
                return;
            };
            let actions = read(&drive, &book.path, profile);
            assert!(actions.contains(&Action::TellLibrary));
            assert_eq!(library.progress(), [expected], "{profile:?}");
            // The real time, in seconds.
            let sql = "SELECT 1 FROM books_settings
                WHERE abs(opentime - strftime('%s', 'now')) < 60";
            assert_eq!(library.query(sql, &[]).len(), 1);
            assert_eq!(drive.error(), "");
        }
    }

    #[test]
    fn a_book_that_the_library_does_not_list_is_said_in_the_log_and_closes() {
        let (drive, book) = (Drive::new("unlisted"), book());
        let Some(library) = drive.library(Path::new("/mnt/ext1/another.epub")) else {
            return;
        };
        let actions = read(&drive, &book.path, None);
        assert!(!actions.contains(&Action::TellLibrary));
        assert_eq!(actions.last(), Some(&Action::Close));
        assert!(library.progress().is_empty());
        let why = "no progress in the library: the library does not list the book\n";
        assert_eq!(drive.error(), why);
    }

    #[test]
    fn a_missing_database_is_said_in_the_log_and_not_made() {
        let (drive, book) = (Drive::new("no-library"), book());
        let actions = read(&drive, &book.path, None);
        assert!(!actions.contains(&Action::TellLibrary));
        assert_eq!(actions.last(), Some(&Action::Close));
        // Also on a machine without SQLite, with another reason.
        let why = drive.error();
        assert!(why.starts_with("no progress in the library: "), "{why}");
        assert!(!drive.0.join("system/explorer-3").exists());
    }

    #[test]
    fn a_slide_counts_from_the_light_and_the_height_of_the_device() {
        let (drive, book) = (Drive::new("light"), book());
        let mut shown = drive.open(&book.path);
        shown.handle(Event::Down((50, 1200)));
        shown.handle(Event::Move((50, 1000)));
        // 10 percent of 1680 px.
        let up = shown.handle(Event::Move((50, 1000 - 168)));
        let set = Action::SetLight {
            light: Light::Brightness,
            percent: 52,
            is_kept: false,
        };
        assert_eq!(up[0], set);
    }

    #[test]
    fn a_long_press_shows_what_the_dictionary_in_our_folder_has_for_the_word() {
        let (drive, book) = (Drive::new("word"), book());
        let folder = drive.folder().join("dictionary/made-up");
        let words = [
            ("mill", "<div>a house</div>"),
            ("the", "<div><i>article</i><br/>that one</div>"),
        ];
        test_stardict::write(&folder, "made-up", &words, &[], 30);
        let body = "<p><b>the</b></p><p><i>article</i></p><p>that one</p>";
        assert!(drive.shows(&book.path, body));
        assert!(!drive.shows(&book.path, "<p><b>the</b></p><p>that one</p>"));
    }

    #[test]
    fn without_a_dictionary_a_long_press_says_where_one_goes() {
        let (drive, book) = (Drive::new("no-word"), book());
        let folder = drive.folder().join("dictionary");
        let body = format!(
            "<p>No dictionary.</p><p>no StarDict dictionary in {}</p>",
            folder.display()
        );
        assert!(drive.shows(&book.path, &body));
    }

    #[test]
    fn settings_and_own_fonts_are_read_as_on_the_clara() {
        let (drive, book) = (Drive::new("settings"), book());
        let settings = drive.folder().join("settings.txt");
        let first_page = |choice: &str| {
            fs::write(&settings, choice).unwrap();
            drive.open(&book.path).page().to_vec()
        };
        let amaron = first_page("font = Amaron\n");
        assert!(first_page("font = Amaron\nsize pt = 12\n") != amaron);
        assert_eq!(drive.error(), "");

        assert!(first_page("font = Comic\n") == amaron);
        let why = drive.error();
        assert!(
            why.starts_with("settings.txt: no font of the family Comic in "),
            "{why}"
        );
        assert!(why.contains("system/fonts"), "{why}");
    }

    #[test]
    fn a_setting_that_the_user_changes_is_kept_for_the_next_opening() {
        let (drive, book) = (Drive::new("kept"), book());
        let path = book.path.to_str().unwrap();
        let open = || session(path, &drive.folder(), SCREEN).unwrap();
        let mut first = open();
        assert_ne!(first.font(), "Literata");
        assert!(first.choose_font("Literata"));
        // Written once the page is drawn.
        first.page();
        assert_eq!(open().font(), "Literata");
    }

    #[test]
    fn a_book_that_cannot_be_opened_gives_a_message_and_a_reason_in_the_log() {
        let drive = Drive::new("bad");
        let damaged = drive.0.join("bad.epub");
        fs::write(&damaged, "no zip").unwrap();
        let gone = drive.0.join("gone.epub");
        let mut pages = Vec::new();
        for (path, reason) in [
            (&damaged, "not a valid EPUB: no zip directory\n"),
            (&gone, "the book cannot be read: "),
        ] {
            let mut shown = drive.open(path);
            assert!(matches!(shown, Shown::Message { .. }));
            // The newest reason, after that of the other book.
            let log = drive.error();
            let newest = log.split_inclusive('\n').next_back().unwrap();
            assert!(newest.starts_with(reason), "{log}");
            assert_eq!(log.lines().count(), pages.len() + 1, "{log}");
            pages.push(shown.page().to_vec());
        }
        assert!(pages[0] != pages[1]);
    }

    #[test]
    fn on_another_firmware_the_book_stays_closed_and_only_the_log_is_written() {
        let (drive, book) = (Drive::new("firmware"), book());
        let library = drive.library(&book.path);
        // Read with the book, and would give a line in the log.
        fs::write(drive.folder().join("settings.txt"), "font = Comic\n").unwrap();
        for (version, found) in [
            (Some("U710.7.0.284"), "this device has 7.0.284"),
            (
                None,
                "the version of this device cannot be read: InkView does not say it",
            ),
        ] {
            let _ = fs::remove_file(drive.folder().join("last-error.log"));
            let firmware = pocketbook::firmware::check(version, 6);
            let path = Some(book.path.as_os_str());
            let light = |_| panic!("the light was read");
            let mut shown = open(firmware, path, &drive.folder(), SCREEN, None, light);

            let why = format!("this tReader is for firmware 6, and {found}");
            let words = format!("tReader cannot open this book:\n{why}\n\nTap to close.");
            assert!(shown.page() == Shown::message(SCREEN, &words).page());
            assert_eq!(drive.error(), format!("{why}\n"));
            // A slide along the edge that changes a light.
            for event in [
                Event::Down((50, 1200)),
                Event::Move((50, 1000)),
                Event::Move((50, 800)),
            ] {
                assert_eq!(shown.handle(event), []);
            }
            assert_eq!(shown.handle(Event::Up((50, 800))), [Action::Close]);
            let files = fs::read_dir(drive.folder()).unwrap();
            let mut files: Vec<_> = files.map(|file| file.unwrap().file_name()).collect();
            files.sort();
            assert_eq!(files, ["last-error.log", "settings.txt"]);
            if let Some(library) = &library {
                assert!(library.progress().is_empty());
            }
        }
    }

    #[test]
    fn a_start_without_a_book_says_how_to_open_one() {
        let drive = Drive::new("none");
        let shown = open(Ok(()), None, &drive.folder(), SCREEN, None, |_| None);
        assert!(matches!(shown, Shown::Message { .. }));
        assert_eq!(drive.error(), "");
    }
}
