//! The C interface of `plugin/treader.h`. A panic never crosses it: it ends the
//! session, and every later call for that book reports a failure. The place of
//! the last page that was shown is kept.
//!
//! A panic while a page is drawn in advance is no reason to close the book, or
//! one right before a page that always panics would close itself at each
//! opening. The session is then opened anew, and does no more work in advance.
//! The next touch only shows its page.
//!
//! A crash that is no panic, such as a full stack, ends Nickel, and Nickel may
//! open the same book again when it starts. So the file `opening` names a book
//! until the pages around its first one are drawn. If it is still there at the
//! next opening of that book, Kobo's reader gets the book once.
//!
//! The work after that goes through all chapters, and one that the user never
//! reads could crash it. So the file `counting` names the book during that work.
//! If it is still there at the next opening, the book opens without this work.

#[cfg(test)]
#[path = "../../engine/src/test_epub.rs"]
mod test_epub;
#[cfg(test)]
#[path = "../../engine/src/test_fonts.rs"]
mod test_fonts;
#[cfg(test)]
#[path = "../../engine/src/test_stardict.rs"]
mod test_stardict;

use std::ffi::{CStr, OsStr, c_char, c_int};
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use engine::choices::Choices;
use engine::dictionary::{self, stardict::StarDict};
use engine::error_log::write_error;
use engine::firmware;
use engine::light::Light;
use engine::reader::Place;
use engine::session::{Answer, Session};
use engine::settings::Settings;

/// The major version of the firmware that tReader is for on the Clara BW.
const BUILT_FOR: u32 = 4;

const NOTHING: c_int = 0;
const PAGE: c_int = 1;
const FLASH: c_int = 2;
const CLOSE: c_int = 3;

const NO_LIGHT: c_int = 0;
const BRIGHTNESS: c_int = 1;
const WARMTH: c_int = 2;

/// After this time, work in advance lets Nickel handle a touch.
const PREPARE_TIME: Duration = Duration::from_millis(20);

pub struct Book {
    /// None after a panic.
    session: Option<Session>,
    folder: PathBuf,
    /// The file that names the book, until it has opened without a crash.
    opening: Option<PathBuf>,
    path: String,
    /// The place of the last page that was drawn for the screen. A touch alone
    /// does not change it, because its page may panic when it is drawn.
    place: Option<Place>,
    /// Whether the screen still shows a page of the session before this one,
    /// maybe with a panel or in another font. A touch then only shows the page.
    is_stale: bool,
    /// Whether to draw pages in advance. Not after a panic there.
    prepares: bool,
    /// Whether to count the pages of the book. Not if that has crashed, and not
    /// if no pages are drawn in advance, because the count draws them too.
    counts: bool,
    /// Whether the file `counting` names the book since this opening.
    is_counting: bool,
    /// The user's, from the first long press until the book closes.
    dictionary: Option<StarDict>,
}

/// # Safety
/// Both arguments are C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn treader_runs(version_file: *const c_char, folder: *const c_char) -> c_int {
    static RUNS: OnceLock<bool> = OnceLock::new();
    // SAFETY: the caller promises it.
    let (file, folder) = unsafe { (CStr::from_ptr(version_file), CStr::from_ptr(folder)) };
    let path = |text: &CStr| PathBuf::from(OsStr::from_bytes(text.to_bytes()));
    let (file, folder) = (path(file), path(folder));
    let runs = panic::catch_unwind(|| *RUNS.get_or_init(|| runs(&file, &folder)));
    c_int::from(runs.unwrap_or(false))
}

/// Whether tReader is for the firmware that this file names. Otherwise the log
/// in `folder` gets the reason.
fn runs(version_file: &Path, folder: &Path) -> bool {
    firmware::check(version_in(version_file), BUILT_FOR)
        .inspect_err(|why| write_error(folder, why))
        .is_ok()
}

/// The version of the firmware from Kobo's file, which has one line, such as
/// `N365xxxxxxxxx,4.9.77,4.46.23852,4.9.77,4.9.77,00000000-0000-0000-0000-000000000391`.
/// The first field is the serial number of the device, so a reason never has
/// the text of the file.
fn version_in(file: &Path) -> Result<String, String> {
    let line = fs::read_to_string(file).map_err(|why| format!("{}: {why}", file.display()))?;
    let version = line.split(',').nth(2).unwrap_or_default().trim();
    if firmware::major(version).is_none() {
        return Err(format!("{} has none in its third field", file.display()));
    }
    Ok(version.into())
}

/// # Safety
/// Both arguments are C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn treader_open(book: *const c_char, folder: *const c_char) -> *mut Book {
    // SAFETY: the caller promises it.
    let (book, folder) = unsafe { (CStr::from_ptr(book), CStr::from_ptr(folder)) };
    let folder = PathBuf::from(OsStr::from_bytes(folder.to_bytes()));
    let opening = folder.join("opening");
    // For a book that crashed: a font of the book may be the cause.
    let forget_book_fonts = || {
        if let Ok(book) = book.to_str() {
            let _ = Session::forget_book_fonts(&folder.join("places"), book);
        }
    };
    if names(&opening, book.to_bytes()) {
        let _ = fs::remove_file(&opening);
        forget_book_fonts();
        write_error(
            &folder,
            "tReader did not finish opening this book last time",
        );
        return ptr::null_mut();
    }
    write_name(&opening, book.to_bytes());
    let opened = panic::catch_unwind(|| {
        let panic_folder = folder.clone();
        panic::set_hook(Box::new(move |panic| write_error(&panic_folder, panic)));
        if cfg!(feature = "panic") {
            panic!("this test version cannot open any book");
        }
        let path = book.to_str().unwrap();
        let counts = !names(&folder.join("counting"), path.as_bytes());
        let Some(session) = open_session(path, &folder, counts) else {
            return ptr::null_mut();
        };
        Box::into_raw(Box::new(Book {
            session: Some(session),
            folder: folder.clone(),
            opening: Some(opening.clone()),
            path: path.to_owned(),
            place: None,
            is_stale: false,
            prepares: true,
            counts,
            is_counting: false,
            dictionary: None,
        }))
    });
    let book = opened.unwrap_or_else(|_| {
        forget_book_fonts();
        ptr::null_mut()
    });
    if book.is_null() {
        let _ = fs::remove_file(&opening);
    }
    book
}

/// Opens a book at its saved place with what the user chose. None after an
/// error, which is then in the log.
fn open_session(book: &str, folder: &Path, counts: bool) -> Option<Session> {
    let mut settings = Settings::default();
    // Own fonts are in `fonts` at the root of the drive, two folders above that
    // of the plugin.
    let fonts = folder.ancestors().nth(2).unwrap_or(folder).join("fonts");
    let file = folder.join("settings.txt");
    let (choices, families, problem) = Choices::load(file, fonts, &mut settings);
    if let Some(problem) = problem {
        write_error(folder, &format_args!("settings.txt: {problem}"));
    }
    let mut session = Session::open(book, folder.join("places"), settings, families)
        .inspect_err(|error| write_error(folder, error))
        .ok()?;
    session.keep_choices(choices);
    // The fonts of the book, which the user chose, cannot be read.
    if let Some(problem) = session.take_problem() {
        write_error(folder, &problem);
    }
    if !counts {
        session.skip_counting();
    }
    Some(session)
}

/// # Safety
/// `book` comes from `treader_open` and is not closed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn treader_page(book: *mut Book) -> *const u8 {
    // SAFETY: the caller promises it.
    let book = unsafe { &mut *book };
    let drawn = book.guard(None, |session, _| {
        let page = session.page().as_ptr();
        Some((page, session.place()))
    });
    let Some((page, place)) = drawn else {
        return ptr::null();
    };
    book.place = Some(place);
    book.is_stale = false;
    page
}

/// # Safety
/// See `treader_page`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn treader_touch(
    book: *mut Book,
    from_x: c_int,
    from_y: c_int,
    to_x: c_int,
    to_y: c_int,
) -> c_int {
    // SAFETY: the caller promises it.
    let book = unsafe { &mut *book };
    if book.is_stale {
        return FLASH;
    }
    book.guard(CLOSE, |session, folder| {
        let answer = session.touch((from_x, from_y), (to_x, to_y));
        // A font that the user chose and that cannot be read.
        if let Some(problem) = session.take_problem() {
            write_error(folder, &problem);
        }
        answer.map_or_else(
            |error| {
                write_error(folder, &error);
                CLOSE
            },
            number_of,
        )
    })
}

/// The number of an answer in `treader_answer`.
fn number_of(answer: Answer) -> c_int {
    match answer {
        Answer::Nothing => NOTHING,
        Answer::Page => PAGE,
        Answer::Flash => FLASH,
        Answer::Close => CLOSE,
    }
}

/// # Safety
/// See `treader_page`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn treader_define(book: *mut Book, x: c_int, y: c_int) -> c_int {
    // SAFETY: the caller promises it.
    let book = unsafe { &mut *book };
    if book.is_stale {
        return FLASH;
    }
    let kept = book.dictionary.take();
    let mut stardict = kept.unwrap_or_else(|| StarDict::new(book.folder.join("dictionary")));
    let answer = book.guard(CLOSE, |session, folder| match session.word((x, y)) {
        Ok(Some((word, _))) => {
            let text = dictionary::define(&word, |forms| stardict.look_up(forms));
            number_of(session.define(&text))
        }
        Ok(None) => NOTHING,
        // The place could not be written.
        Err(error) => {
            write_error(folder, &error);
            NOTHING
        }
    });
    book.dictionary = Some(stardict);
    answer
}

/// # Safety
/// See `treader_page`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn treader_light(
    book: *mut Book,
    from_x: c_int,
    from_y: c_int,
    to_x: c_int,
    to_y: c_int,
) -> c_int {
    // SAFETY: the caller promises it.
    let book = unsafe { &mut *book };
    book.guard(NO_LIGHT, |session, _| {
        match session.light((from_x, from_y), (to_x, to_y)) {
            None => NO_LIGHT,
            Some(Light::Brightness) => BRIGHTNESS,
            Some(Light::Warmth) => WARMTH,
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn treader_level(light: c_int, start: c_int, up: c_int) -> c_int {
    let height = i32::from(Settings::default().screen.height);
    light_of(light).level(start, up, height)
}

#[unsafe(no_mangle)]
pub extern "C" fn treader_shown(light: c_int, level: c_int) -> c_int {
    light_of(light).percent(level)
}

/// # Safety
/// See `treader_page`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn treader_notice(book: *mut Book, light: c_int, level: c_int) -> *const u8 {
    // SAFETY: the caller promises it.
    let book = unsafe { &mut *book };
    book.guard(ptr::null(), |session, _| {
        session.page_with_light(light_of(light), level).as_ptr()
    })
}

/// The light with a number of `treader_light`, which is not `NO_LIGHT`.
fn light_of(number: c_int) -> Light {
    match number {
        BRIGHTNESS => Light::Brightness,
        _ => Light::Warmth,
    }
}

/// # Safety
/// See `treader_page`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn treader_prepare(book: *mut Book) -> c_int {
    // SAFETY: the caller promises it.
    let book = unsafe { &mut *book };
    if book.session.is_none() {
        return 0;
    }
    if book.prepares {
        if book.guard(false, |session, _| session.prepare_page()) {
            return 1;
        }
        if book.session.is_none() {
            book.open_anew();
        }
    }
    book.opened();
    if !book.start_counting() {
        return 0;
    }
    let start = Instant::now();
    let is_done = book.guard(true, |session, _| {
        session.work(&mut || start.elapsed() >= PREPARE_TIME)
    });
    if is_done {
        book.stop_counting();
    }
    c_int::from(!is_done)
}

/// # Safety
/// See `treader_page`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn treader_save(book: *mut Book) {
    // SAFETY: the caller promises it.
    let book = unsafe { &mut *book };
    book.guard((), |session, folder| {
        if let Err(error) = session.save() {
            write_error(folder, &error);
        }
    });
    // Nickel may end after this without a close, as at a power off.
    book.stop_counting();
}

/// # Safety
/// See `treader_page`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn treader_percent(book: *mut Book) -> c_int {
    // SAFETY: the caller promises it.
    let book = unsafe { &mut *book };
    book.guard(-1, |session, _| session.status().percent() as c_int)
}

/// # Safety
/// See `treader_page`. The book is gone afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn treader_close(book: *mut Book) {
    // SAFETY: the caller promises it.
    let mut book = unsafe { Box::from_raw(book) };
    book.opened();
    book.stop_counting();
    let _ = panic::catch_unwind(AssertUnwindSafe(|| drop(book)));
}

impl Book {
    /// The book did not end Nickel, so its next opening is tReader's again.
    /// After a panic the file stays, as after a crash. Otherwise the book would
    /// close itself after every opening.
    fn opened(&mut self) {
        if self.session.is_none() {
            return;
        }
        if let Some(opening) = self.opening.take() {
            let _ = fs::remove_file(opening);
        }
    }

    /// Returns false if there is nothing to count or it must not be tried. The
    /// file is written before the first part of the work, and again if the work
    /// goes on after a save.
    fn start_counting(&mut self) -> bool {
        let is_counted = self.session.as_ref().is_none_or(Session::is_counted);
        if is_counted || !self.counts {
            return false;
        }
        if !self.is_counting {
            self.is_counting = true;
            write_name(&self.folder.join("counting"), self.path.as_bytes());
        }
        true
    }

    /// After a panic the file stays, as after a crash. Otherwise the book would
    /// close itself a moment after each opening.
    fn stop_counting(&mut self) {
        if self.is_counting && self.session.is_some() {
            self.is_counting = false;
            let _ = fs::remove_file(self.folder.join("counting"));
        }
    }

    /// Opens the session anew after a panic while a page was drawn in advance.
    /// The user still sees the page before it, whose place is written. If this
    /// fails too, the book has no session, as after any other panic.
    fn open_anew(&mut self) {
        self.prepares = false;
        self.counts = false;
        // A font of the book may be the cause.
        let _ = Session::forget_book_fonts(&self.folder.join("places"), &self.path);
        let opened = panic::catch_unwind(|| open_session(&self.path, &self.folder, false));
        self.session = opened.ok().flatten();
        self.is_stale = self.session.is_some();
    }

    /// Writes the place of the last page that was shown.
    fn keep_place(&self) {
        let places = self.folder.join("places");
        if let Some(place) = self.place
            && let Err(error) = Session::keep_place(&places, &self.path, place)
        {
            write_error(&self.folder, &error);
        }
    }

    /// Runs `work`. After a panic the session may be half changed, so it is
    /// not used again, and the place is kept.
    fn guard<T>(&mut self, failed: T, work: impl FnOnce(&mut Session, &Path) -> T) -> T {
        let Some(mut session) = self.session.take() else {
            return failed;
        };
        let done = panic::catch_unwind(AssertUnwindSafe(|| {
            let result = work(&mut session, &self.folder);
            (session, result)
        }));
        let Ok((session, result)) = done else {
            self.keep_place();
            return failed;
        };
        self.session = Some(session);
        result
    }
}

/// Whether the file has the name of the book.
fn names(file: &Path, book: &[u8]) -> bool {
    fs::read(file).is_ok_and(|name| name == book)
}

/// Synced, because the user may have to cut the power when tReader hangs.
fn write_name(file: &Path, book: &[u8]) {
    let _ = File::create(file).and_then(|mut file| {
        file.write_all(book)?;
        file.sync_all()
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;
    use std::sync::{Mutex, MutexGuard, PoisonError};

    use crate::test_epub::TestEpub;
    use crate::test_fonts::{AMARON, LITERATA, renamed};

    fn c(path: &Path) -> CString {
        CString::new(path.to_str().unwrap()).unwrap()
    }

    /// The panic hook belongs to the whole process, so one test runs at a time.
    static ONE: Mutex<()> = Mutex::new(());

    /// A folder like the one on the device, deleted when dropped.
    struct Folder(PathBuf, #[expect(dead_code)] MutexGuard<'static, ()>);

    impl Folder {
        fn new(name: &str) -> Self {
            let one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
            let name = format!("treader-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            Folder(folder, one)
        }

        fn open(&self, book: &Path) -> *mut Book {
            unsafe { treader_open(c(book).as_ptr(), c(&self.0).as_ptr()) }
        }

        fn error(&self) -> String {
            fs::read_to_string(self.0.join("last-error.log")).unwrap()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    fn epub(second_file: &str) -> TestEpub {
        let text = "<p>The river ran slowly past the old mill in the summer.</p>".repeat(90);
        let first_file = format!("<html><body>{text}</body></html>");
        TestEpub::files(&[&first_file, second_file])
    }

    unsafe fn next(book: *mut Book) -> c_int {
        unsafe { treader_touch(book, 900, 700, 300, 700) }
    }

    unsafe fn page(book: *mut Book) -> Vec<u8> {
        unsafe { std::slice::from_raw_parts(treader_page(book), 1072 * 1448) }.to_vec()
    }

    #[test]
    fn the_header_has_the_same_numbers() {
        let header = include_str!("../plugin/treader.h");
        let screen = Settings::default().screen;
        for line in [
            format!("TREADER_WIDTH {}\n", screen.width),
            format!("TREADER_HEIGHT {}\n", screen.height),
            format!("TREADER_NOTHING = {NOTHING},"),
            format!("TREADER_PAGE = {PAGE},"),
            format!("TREADER_FLASH = {FLASH},"),
            format!("TREADER_CLOSE = {CLOSE},"),
            format!("TREADER_NO_LIGHT = {NO_LIGHT},"),
            format!("TREADER_BRIGHTNESS = {BRIGHTNESS},"),
            format!("TREADER_WARMTH = {WARMTH},"),
        ] {
            assert!(header.contains(&line), "{line}");
        }
    }

    /// The lines of the header, and below them the same types for the functions
    /// here, which otherwise do not compile. Neither sees two parameters of one
    /// type that are swapped here: the tests that check what a call does see it.
    #[test]
    fn the_header_has_the_same_functions() {
        let header = include_str!("../plugin/treader.h");
        let prototypes: Vec<_> = header
            .lines()
            .filter(|line| line.contains("treader_") && line.ends_with(");"))
            .collect();
        assert_eq!(
            prototypes,
            [
                "int treader_runs(const char *version_file, const char *folder);",
                "treader_book *treader_open(const char *book, const char *folder);",
                "const uint8_t *treader_page(treader_book *);",
                "int treader_touch(treader_book *, int from_x, int from_y, int to_x, int to_y);",
                "int treader_define(treader_book *, int x, int y);",
                "int treader_light(treader_book *, int from_x, int from_y, int to_x, int to_y);",
                "int treader_level(int light, int start, int up);",
                "int treader_shown(int light, int level);",
                "const uint8_t *treader_notice(treader_book *, int light, int level);",
                "int treader_prepare(treader_book *);",
                "void treader_save(treader_book *);",
                "int treader_percent(treader_book *);",
                "void treader_close(treader_book *);",
            ]
        );
        type Points = unsafe extern "C" fn(*mut Book, c_int, c_int, c_int, c_int) -> c_int;
        let _: unsafe extern "C" fn(*const c_char, *const c_char) -> c_int = treader_runs;
        let _: unsafe extern "C" fn(*const c_char, *const c_char) -> *mut Book = treader_open;
        let _: unsafe extern "C" fn(*mut Book) -> *const u8 = treader_page;
        let _: Points = treader_touch;
        let _: unsafe extern "C" fn(*mut Book, c_int, c_int) -> c_int = treader_define;
        let _: Points = treader_light;
        let _: extern "C" fn(c_int, c_int, c_int) -> c_int = treader_level;
        let _: extern "C" fn(c_int, c_int) -> c_int = treader_shown;
        let _: unsafe extern "C" fn(*mut Book, c_int, c_int) -> *const u8 = treader_notice;
        let _: unsafe extern "C" fn(*mut Book) -> c_int = treader_prepare;
        let _: unsafe extern "C" fn(*mut Book) = treader_save;
        let _: unsafe extern "C" fn(*mut Book) -> c_int = treader_percent;
        let _: unsafe extern "C" fn(*mut Book) = treader_close;
    }

    /// Kobo's file with this version, for a made-up serial number.
    fn version_file(folder: &Folder, version: &str) -> PathBuf {
        let file = folder.0.join("version");
        let id = "00000000-0000-0000-0000-000000000391";
        let line = format!("N365SERIAL,4.9.77,{version},4.9.77,4.9.77,{id}");
        fs::write(&file, line).unwrap();
        file
    }

    #[test]
    fn any_firmware_4_runs_and_writes_nothing() {
        let folder = Folder::new("firmware-4");
        for version in ["4.46.23852", "4.6.9960", "4.99.1", " 4.46.23852"] {
            assert!(
                runs(&version_file(&folder, version), &folder.0),
                "{version}"
            );
        }
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 1);
    }

    #[test]
    fn another_major_version_does_not_run_and_is_in_the_log() {
        let folder = Folder::new("firmware-other");
        for version in ["5.2.190625", "6.0.279225", "3.19.5761"] {
            let file = version_file(&folder, version);
            assert!(!runs(&file, &folder.0), "{version}");
            let why = format!("this tReader is for firmware 4, and this device has {version}\n");
            assert!(folder.error().ends_with(&why), "{}", folder.error());
        }
        // The file of the version, and the log.
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 2);
    }

    #[test]
    fn a_version_that_cannot_be_read_does_not_run_and_the_log_has_no_serial_number() {
        let folder = Folder::new("firmware-none");
        let cannot = "for firmware 4, and the version of this device cannot be read: ";
        let file = folder.0.join("version");
        assert!(!runs(&file, &folder.0));
        assert!(folder.error().contains(cannot), "{}", folder.error());
        for line in [
            "",
            "N365SERIAL",
            "N365SERIAL,4.9.77",
            "N365SERIAL,4.9.77,",
            "4.9.77,4.46.23852,N365SERIAL",
            "N365SERIAL 4.9.77 4.46.23852",
        ] {
            fs::remove_file(folder.0.join("last-error.log")).unwrap();
            fs::write(&file, line).unwrap();
            assert!(!runs(&file, &folder.0), "{line}");
            let log = folder.error();
            assert!(log.contains(cannot), "{log}");
            assert!(log.ends_with("/version has none in its third field\n"));
            assert!(!log.contains("SERIAL"), "{log}");
        }
    }

    /// The only test of `treader_runs`, which decides once in a process.
    #[test]
    fn the_first_answer_about_the_firmware_stays_and_is_said_once() {
        let folder = Folder::new("firmware-once");
        let ask = |version| {
            let file = version_file(&folder, version);
            unsafe { treader_runs(c(&file).as_ptr(), c(&folder.0).as_ptr()) }
        };
        assert_eq!(ask("5.2.190625"), 0);
        assert_eq!(ask("5.2.190625"), 0);
        assert_eq!(ask("4.46.23852"), 0);
        assert_eq!(folder.error().lines().count(), 1);
    }

    #[test]
    fn a_slide_at_an_edge_says_which_light_and_its_new_value() {
        let (epub, folder) = (epub("<html/>"), Folder::new("light"));
        unsafe {
            let book = folder.open(&epub.path);
            assert_eq!(treader_light(book, 10, 700, 10, 500), BRIGHTNESS);
            assert_eq!(treader_light(book, 1060, 700, 1060, 500), WARMTH);
            assert_eq!(treader_light(book, 500, 700, 500, 500), NO_LIGHT);
            // Only where it starts has to be at the edge.
            assert_eq!(treader_light(book, 10, 700, 200, 300), BRIGHTNESS);
            assert_eq!(treader_light(book, 200, 700, 10, 300), NO_LIGHT);
            let shown = page(book);
            for (number, light, level) in [
                (BRIGHTNESS, Light::Brightness, 45),
                (WARMTH, Light::Warmth, 4440),
            ] {
                let notice = treader_notice(book, number, level);
                let notice = std::slice::from_raw_parts(notice, shown.len()).to_vec();
                let session = (*book).session.as_mut().unwrap();
                assert!(notice == session.page_with_light(light, level), "{light:?}");
                assert!(notice != shown, "{light:?}");
            }
            assert_eq!(page(book), shown);
            treader_close(book);
        }
        // The whole height of the screen, 1448 px, is the whole range.
        assert_eq!(treader_level(BRIGHTNESS, 42, 724), 92);
        assert_eq!(treader_level(WARMTH, 4000, 724), 1550);
        // Kelvin that the notice shows as the same number.
        assert_eq!(treader_shown(WARMTH, 4930), treader_shown(WARMTH, 4927));
        assert_eq!(treader_shown(WARMTH, 4930), 30);
        assert_eq!(treader_shown(BRIGHTNESS, 42), 42);
    }

    /// A dictionary with the same definition for each word of [`epub`].
    fn write_dictionary(folder: &Folder, definition: &str) {
        let words = "the river ran slowly past old mill in summer".split(' ');
        let words: Vec<_> = words.map(|word| (word, definition)).collect();
        let to = folder.0.join("dictionary/made-up");
        test_stardict::write(&to, "made-up", &words, &[], 50);
    }

    /// A point on a word of the first page and of the second one.
    const ON_A_WORD: (c_int, c_int) = (100, 222);

    unsafe fn hold(book: *mut Book, (x, y): (c_int, c_int)) -> c_int {
        unsafe { treader_define(book, x, y) }
    }

    unsafe fn tap(book: *mut Book, (x, y): (c_int, c_int)) -> c_int {
        unsafe { treader_touch(book, x, y, x, y) }
    }

    #[test]
    fn a_long_press_shows_the_definition_until_a_tap_above_it() {
        let (epub, folder) = (epub("<html/>"), Folder::new("define"));
        write_dictionary(&folder, "<div>one</div>");
        unsafe {
            let book = folder.open(&epub.path);
            page(book);
            assert_eq!(next(book), PAGE);
            let plain = page(book);
            assert!(!folder.0.join("places").exists());
            assert_eq!(hold(book, ON_A_WORD), PAGE);
            assert!(folder.0.join("places").exists());
            let defined = page(book);
            assert!(defined != plain);
            // On the panel, at the end of the screen.
            assert_eq!(tap(book, (500, 1440)), NOTHING);
            assert!(page(book) == defined);
            assert_eq!(tap(book, ON_A_WORD), FLASH);
            assert!(page(book) == plain);

            // The dictionary stays open until the book is closed.
            fs::remove_dir_all(folder.0.join("dictionary")).unwrap();
            assert_eq!(hold(book, ON_A_WORD), PAGE);
            assert!(page(book) == defined);
            treader_close(book);
            let book = folder.open(&epub.path);
            assert_eq!(hold(book, ON_A_WORD), PAGE);
            assert!(page(book) != defined);
            treader_close(book);
        }
        assert!(!folder.0.join("last-error.log").exists());
    }

    #[test]
    fn the_text_of_the_panel_is_from_the_dictionary() {
        let (epub, folder) = (epub("<html/>"), Folder::new("definition"));
        // Without a dictionary the panel says "No dictionary."
        let shown = || unsafe {
            let book = folder.open(&epub.path);
            let plain = page(book);
            assert_eq!(hold(book, ON_A_WORD), PAGE);
            let shown = page(book);
            assert!(shown != plain);
            treader_close(book);
            shown
        };
        let without = shown();
        write_dictionary(&folder, "<div>one</div>");
        let one = shown();
        write_dictionary(&folder, "<div>two</div>");
        let two = shown();
        assert!(without != one && one != two && two != without);
    }

    #[test]
    fn a_long_press_beside_a_word_or_on_a_panel_changes_nothing() {
        let (epub, folder) = (epub("<html/>"), Folder::new("no-word"));
        write_dictionary(&folder, "<div>one</div>");
        unsafe {
            let book = folder.open(&epub.path);
            let plain = page(book);
            assert_eq!(hold(book, (1, 1)), NOTHING);
            assert!(page(book) == plain);

            // The menu, and then a definition.
            assert_eq!(tap(book, (500, 700)), PAGE);
            let menu = page(book);
            assert_eq!(hold(book, ON_A_WORD), NOTHING);
            assert!(page(book) == menu);
            assert_eq!(tap(book, ON_A_WORD), FLASH);
            assert_eq!(hold(book, ON_A_WORD), PAGE);
            let defined = page(book);
            assert_eq!(hold(book, ON_A_WORD), NOTHING);
            assert!(page(book) == defined);
            treader_close(book);
        }
    }

    #[test]
    fn without_a_written_place_a_long_press_shows_nothing_and_says_why() {
        let (epub, folder) = (epub("<html/>"), Folder::new("no-place"));
        // A folder in the way of the file.
        fs::create_dir(folder.0.join("places")).unwrap();
        unsafe {
            let book = folder.open(&epub.path);
            assert_eq!(next(book), PAGE);
            let plain = page(book);
            assert_eq!(hold(book, ON_A_WORD), NOTHING);
            assert!(page(book) == plain);
            assert_ne!(folder.error(), "");
            treader_close(book);
        }
    }

    #[test]
    fn a_book_opens_at_the_saved_page() {
        let (epub, folder) = (epub("<html/>"), Folder::new("place"));
        unsafe {
            let book = folder.open(&epub.path);
            let first = page(book);
            while treader_prepare(book) != 0 {}
            assert_eq!(next(book), PAGE);
            let second = page(book);
            assert_ne!(first, second);
            treader_save(book);
            assert!(folder.0.join("cache").exists());
            // The menu is a page like any other, and closes the book.
            assert_eq!(treader_touch(book, 500, 700, 500, 700), PAGE);
            assert_ne!(page(book), second);
            assert_eq!(treader_touch(book, 700, 1170, 700, 1170), NOTHING);
            assert_eq!(treader_touch(book, 964, 1340, 964, 1340), CLOSE);
            treader_save(book);
            treader_close(book);

            let book = folder.open(&epub.path);
            assert_eq!(page(book), second);
            treader_close(book);
        }
    }

    #[test]
    fn only_the_last_page_has_100_percent() {
        let (epub, folder) = (epub("<html/>"), Folder::new("percent"));
        unsafe {
            let book = folder.open(&epub.path);
            while treader_prepare(book) != 0 {}
            let pages = (*book).session.as_ref().unwrap().status().pages as c_int;
            assert!(pages > 2);
            for page in 1..pages {
                assert_eq!(treader_percent(book), page * 100 / pages);
                next(book);
            }
            assert_eq!(treader_percent(book), 100);
            // The end of the book is no page of its own.
            assert_eq!(next(book), NOTHING);
            assert_eq!(treader_percent(book), 100);
            assert_eq!(treader_touch(book, 300, 700, 900, 700), PAGE);
            assert_eq!(treader_percent(book), (pages - 1) * 100 / pages);
            treader_close(book);
        }
    }

    #[test]
    fn the_look_is_kept_in_a_text_file() {
        let (epub, root) = (epub("<html/>"), Folder::new("font"));
        // As on the reader: the plugin's folder is two below the root, and
        // own fonts are in `fonts` there.
        let folder = root.0.join(".adds/treader");
        fs::create_dir_all(&folder).unwrap();
        fs::create_dir_all(root.0.join("fonts")).unwrap();
        for (name, font) in ["a.ttf", "b.ttf"].iter().zip(LITERATA) {
            let font = renamed(font, "Literata", "Otherata");
            fs::write(root.0.join("fonts").join(name), font).unwrap();
        }
        let settings = folder.join("settings.txt");
        let open = || unsafe { treader_open(c(&epub.path).as_ptr(), c(&folder).as_ptr()) };
        let first_page = |choice: &str| unsafe {
            fs::write(&settings, choice).unwrap();
            let book = open();
            let first = page(book);
            treader_close(book);
            first
        };
        let log = folder.join("last-error.log");

        let amaron = first_page("font = Amaron");
        let literata = first_page("font = Literata\r\n");
        assert_ne!(literata, amaron);
        assert_eq!(first_page("font = Otherata\n"), literata);
        assert_ne!(first_page("font = Literata\nsize pt = 12"), literata);
        assert!(!log.exists());

        assert_eq!(first_page("font = Comic\n"), amaron);
        let why = fs::read_to_string(&log).unwrap();
        let why = reasons(&why);
        assert!(why[0].starts_with("settings.txt: no font of the family Comic in "));
        assert_eq!(why.len(), 1);

        // "Settings" in the menu, and then plus for the size, are written once
        // the page is drawn, and a page turn writes nothing.
        fs::remove_file(&settings).unwrap();
        unsafe {
            let tap = |book, x, y| treader_touch(book, x, y, x, y);
            let book = open();
            page(book);
            assert_eq!(tap(book, 500, 700), PAGE);
            assert_eq!(tap(book, 750, 1340), PAGE);
            assert_eq!(tap(book, 944, 1124), PAGE);
            assert!(!settings.exists());
            page(book);
            let written = fs::read_to_string(&settings).unwrap();
            assert!(
                written.starts_with("font = Amaron\nsize pt = 9.5\n"),
                "{written}"
            );
            assert_eq!(tap(book, 500, 300), FLASH);
            fs::remove_file(&settings).unwrap();
            assert_eq!(next(book), PAGE);
            page(book);
            treader_save(book);
            assert!(!settings.exists());
            treader_close(book);
        }
    }

    #[test]
    fn a_bad_book_gives_null_and_a_reason() {
        let folder = Folder::new("bad");
        let path = folder.0.join("bad.epub");
        fs::write(&path, "no zip").unwrap();
        assert!(folder.open(&path).is_null());
        let why = folder.error();
        assert_eq!(reasons(&why), ["not a valid EPUB: no zip directory"]);
        assert!(!folder.0.join("opening").exists());
    }

    #[test]
    fn a_book_that_ended_nickel_goes_to_kobo_once() {
        let (epub, other) = (epub("<html/>"), epub("<html/>"));
        let folder = Folder::new("crash");
        let opening = folder.0.join("opening");
        unsafe {
            // Nickel ends before any page is prepared, so the file stays.
            let lost = folder.open(&epub.path);
            assert!(opening.exists());
            // The fonts of the book, which the user had chosen, may be why.
            let book_fonts = folder.0.join("book-fonts");
            let chosen = format!("{}\n", epub.path.display());
            fs::write(&book_fonts, chosen).unwrap();
            assert!(folder.open(&epub.path).is_null());
            assert!(folder.error().contains("did not finish"));
            assert_eq!(fs::read_to_string(&book_fonts).unwrap(), "");

            let book = folder.open(&epub.path);
            treader_prepare(book);
            assert!(opening.exists(), "the next page is drawn first");
            treader_prepare(book);
            assert!(!opening.exists());
            treader_close(book);
            treader_close(lost);

            // Another book is not held back, and a close counts too.
            let lost = folder.open(&epub.path);
            let book = folder.open(&other.path);
            assert!(!book.is_null());
            treader_close(book);
            assert!(!opening.exists());
            treader_close(lost);
        }
    }

    /// The reasons in the log without their times, which each line has.
    fn reasons(log: &str) -> Vec<&str> {
        let reason = |line| str::split_once(line, " UTC ").expect("a time").1;
        log.lines().map(reason).collect()
    }

    #[test]
    fn the_next_opening_after_a_panic_keeps_the_reason_of_the_panic() {
        let (epub, folder) = (epub("<html/>"), Folder::new("panic-reason"));
        unsafe {
            // A panic leaves the file `opening`.
            let book = folder.open(&epub.path);
            (*book).guard((), |_, _| panic!("a made-up failure"));
            treader_close(book);
            assert!(folder.open(&epub.path).is_null());
        }
        let log = folder.error();
        let reasons = reasons(&log);
        assert_eq!(reasons.len(), 2, "{log}");
        assert!(reasons[0].starts_with("panicked at "), "{log}");
        assert!(reasons[0].ends_with(": a made-up failure"), "{log}");
        assert_eq!(
            reasons[1],
            "tReader did not finish opening this book last time"
        );
    }

    /// Calls as often as Nickel does after a page.
    unsafe fn prepare(book: *mut Book) {
        while unsafe { treader_prepare(book) } == 1 {}
    }

    /// Opens a book and works until it counts the pages.
    unsafe fn start_counting(book: *mut Book) {
        unsafe {
            while (*book).opening.is_some() {
                assert_eq!(treader_prepare(book), 1);
            }
            assert!((*book).is_counting);
        }
    }

    /// A book so long that one call cannot count it. A release build on the Mac
    /// counts one of its long files in about the time of a call.
    fn long_epub() -> TestEpub {
        let text = "<p>The river ran slowly past the old mill in the summer.</p>";
        let file = |paragraphs| format!("<html><body>{}</body></html>", text.repeat(paragraphs));
        let (short, long) = (file(90), file(9000));
        let mut files = vec![short.as_str()];
        files.resize(5, &long);
        TestEpub::files(&files)
    }

    #[test]
    fn a_book_that_crashed_while_counting_opens_without_it() {
        let long = long_epub();
        let folder = Folder::new("counting");
        let counting = folder.0.join("counting");
        // What the menu says about the pages, as the pixels of its left third.
        let words = |book| unsafe {
            assert_eq!(treader_touch(book, 500, 700, 500, 700), PAGE);
            let menu = page(book);
            assert_eq!(treader_touch(book, 500, 700, 500, 700), FLASH);
            let rows = menu.chunks(1072).skip(990).take(50);
            rows.flat_map(|row| &row[..360])
                .copied()
                .collect::<Vec<_>>()
        };
        unsafe {
            let lost = folder.open(&long.path);
            start_counting(lost);
            let counting_pages = words(lost);
            assert!(counting.exists());

            // Every time from now on, and not only once.
            for _ in 0..2 {
                let book = folder.open(&long.path);
                assert!(!book.is_null());
                prepare(book);
                assert_eq!(next(book), PAGE);
                prepare(book);
                assert!(!(*book).session.as_ref().unwrap().is_counted());
                assert_ne!(words(book), counting_pages);
                treader_save(book);
                treader_close(book);
                assert!(counting.exists());
            }
            treader_close(lost);

            // Without a crash the file goes away, at a close too.
            let book = folder.open(&long.path);
            start_counting(book);
            treader_close(book);
            assert!(!counting.exists());

            // A save may be the last call, but after a sleep the work goes on.
            let book = folder.open(&long.path);
            start_counting(book);
            treader_save(book);
            assert!(!counting.exists());
            assert_eq!(treader_prepare(book), 1);
            assert!(counting.exists());
            treader_close(book);

            let book = folder.open(&long.path);
            prepare(book);
            assert!((*book).session.as_ref().unwrap().is_counted());
            assert!(!counting.exists());
            treader_save(book);
            treader_close(book);

            // The next time nothing is left to count, so nothing is written.
            let book = folder.open(&long.path);
            prepare(book);
            assert!(!(*book).is_counting);
            treader_close(book);
        }
    }

    #[test]
    fn a_panic_while_counting_does_not_come_back() {
        let long = long_epub();
        let folder = Folder::new("counting-panic");
        unsafe {
            let book = folder.open(&long.path);
            start_counting(book);
            (*book).guard((), |_, _| panic!("wrong"));
            assert_eq!(treader_prepare(book), 0);
            treader_close(book);

            let book = folder.open(&long.path);
            prepare(book);
            assert!(!(*book).session.as_ref().unwrap().is_counted());
            assert_eq!(next(book), PAGE);
            treader_close(book);
        }
    }

    /// Made-up words that make the engine panic, as docs/design.md says of very
    /// long words: one when its last page is drawn, the other when it is laid
    /// out.
    fn bad_words() -> [(&'static str, String); 2] {
        [
            ("drawn", "\u{4e00}".repeat(22_000)),
            ("laid-out", "a".repeat(67_000)),
        ]
    }

    /// A book with such a word between pages of text. The word "z" is only in
    /// its second file.
    fn bad_epub(word: &str) -> TestEpub {
        let text = "<p>The river ran slowly past the old mill in the summer.</p>".repeat(90);
        TestEpub::files(&[
            &format!("<html><body>{text}<p>{word}</p>{text}</body></html>"),
            &format!("<html><body>{text}<p>z</p>{text}</body></html>"),
        ])
    }

    /// Does what Nickel does with an answer. None if the book closes.
    unsafe fn shown(book: *mut Book, answer: c_int) -> Option<Vec<u8>> {
        unsafe {
            let closes = answer == CLOSE || treader_page(book).is_null();
            (!closes).then(|| page(book))
        }
    }

    /// Nickel's calls when a page goes away.
    unsafe fn leave(book: *mut Book) {
        unsafe {
            treader_save(book);
            treader_close(book);
        }
    }

    /// Reads until a turn closes the book, and returns the last page. The pages
    /// are not counted, as if the user turned quickly.
    unsafe fn read_to_the_bad_page(folder: &Folder, epub: &TestEpub) -> Vec<u8> {
        unsafe {
            fs::write(folder.0.join("counting"), c(&epub.path).as_bytes()).unwrap();
            let book = folder.open(&epub.path);
            let mut last = page(book);
            prepare(book);
            // More turns than the book has pages before the bad one.
            for _ in 0..50 {
                let Some(page) = shown(book, next(book)) else {
                    leave(book);
                    return last;
                };
                last = page;
                prepare(book);
            }
            panic!("the words no longer panic, or no turn gets there");
        }
    }

    fn panics(folder: &Folder) -> usize {
        folder.error().matches("panicked at ").count()
    }

    #[test]
    fn a_page_that_always_panics_does_not_make_the_book_unusable() {
        for (name, word) in bad_words() {
            let (epub, folder) = (bad_epub(&word), Folder::new(&format!("bad-{name}")));
            unsafe {
                let before = read_to_the_bad_page(&folder, &epub);
                // In advance, and at the turn.
                assert_eq!(panics(&folder), 2, "{name}");

                for opening in 0..4 {
                    // As after another book was counted.
                    let _ = fs::remove_file(folder.0.join("counting"));
                    fs::remove_file(folder.0.join("last-error.log")).unwrap();
                    let book = folder.open(&epub.path);
                    assert!(!book.is_null(), "{name} {opening}");
                    assert!(page(book) == before, "{name} {opening}");
                    prepare(book);
                    assert_eq!(panics(&folder), 1, "{name} {opening}");
                    assert!(!folder.0.join("opening").exists());

                    // The first touch, the menu, and a turn back and forth.
                    assert_eq!(tap(book, (500, 700)), FLASH, "{name} {opening}");
                    assert!(page(book) == before, "{name} {opening}");
                    let menu = shown(book, tap(book, (500, 700)));
                    assert!(menu.is_some_and(|menu| menu != before), "{name} {opening}");
                    assert_eq!(tap(book, (500, 700)), FLASH);
                    prepare(book);
                    assert!(shown(book, previous(book)).is_some_and(|page| page != before));
                    prepare(book);
                    assert!(shown(book, next(book)) == Some(before.clone()));
                    prepare(book);
                    assert_eq!(panics(&folder), 1, "{name} {opening}");

                    assert!(shown(book, next(book)).is_none(), "{name} {opening}");
                    assert_eq!(panics(&folder), 2, "{name} {opening}");
                    leave(book);
                }

                // Past it: in the menu "Search", the key z and "Search", and
                // the first match.
                let book = folder.open(&epub.path);
                prepare(book);
                assert!(shown(book, next(book)) == Some(before.clone()), "{name}");
                for at in [(500, 700), (321, 1340), (250, 1222), (870, 1340)] {
                    assert_eq!(tap(book, at), PAGE, "{name} {at:?}");
                }
                let past = shown(book, tap(book, (500, 150)));
                assert!(past.is_some(), "{name}");
                prepare(book);
                // A tap on the page closes the bar of the match.
                let past = shown(book, tap(book, (500, 300))).unwrap();
                assert!(past != before, "{name}");
                leave(book);
                let book = folder.open(&epub.path);
                assert!(page(book) == past, "{name}");
                leave(book);
            }
        }
    }

    unsafe fn previous(book: *mut Book) -> c_int {
        unsafe { treader_touch(book, 300, 700, 900, 700) }
    }

    #[test]
    fn the_first_touch_after_a_panic_in_advance_only_shows_the_page() {
        let [(_, word), _] = bad_words();
        let (epub, folder) = (bad_epub(&word), Folder::new("first-touch"));
        unsafe {
            let before = read_to_the_bad_page(&folder, &epub);
            let book = folder.open(&epub.path);
            page(book);
            prepare(book);
            // Until the page is drawn.
            assert_eq!(previous(book), FLASH);
            assert_eq!(previous(book), FLASH);
            assert!(page(book) == before);
            assert_eq!(previous(book), PAGE);
            assert!(page(book) != before);
            treader_close(book);

            // A long press is a touch too.
            let book = folder.open(&epub.path);
            page(book);
            prepare(book);
            assert_eq!(hold(book, ON_A_WORD), FLASH);
            assert!(page(book) == before);
            assert_eq!(hold(book, ON_A_WORD), PAGE);
            assert!(page(book) != before);
            treader_close(book);
        }
    }

    #[test]
    fn a_panel_on_the_screen_at_a_panic_in_advance_goes_at_the_first_touch() {
        let [_, (_, word)] = bad_words();
        let (epub, folder) = (bad_epub(&word), Folder::new("stale-panel"));
        let log = folder.0.join("last-error.log");
        unsafe {
            read_to_the_bad_page(&folder, &epub);
            // To where the bad page is no neighbor.
            let book = folder.open(&epub.path);
            for _ in 0..2 {
                assert_eq!(previous(book), PAGE);
                page(book);
            }
            leave(book);
            fs::remove_file(&log).unwrap();

            let book = folder.open(&epub.path);
            page(book);
            prepare(book);
            assert!(!log.exists());
            // The menu, "Settings", and minus for the size until it is one.
            assert_eq!(tap(book, (500, 700)), PAGE);
            assert_eq!(tap(book, (750, 1340)), PAGE);
            let minus = (504, 1124);
            let mut sheet = page(book);
            while !log.exists() {
                assert_eq!(tap(book, minus), PAGE);
                sheet = page(book);
                prepare(book);
            }
            assert_eq!(panics(&folder), 1);

            assert_eq!(tap(book, minus), FLASH);
            let plain = page(book);
            assert!(plain != sheet);
            // The menu opens and closes as ever.
            assert_eq!(tap(book, (500, 700)), PAGE);
            assert!(page(book) != plain);
            assert_eq!(tap(book, (500, 700)), FLASH);
            assert!(page(book) == plain);
            leave(book);

            let book = folder.open(&epub.path);
            assert!(page(book) == plain, "without the sheet");
            treader_close(book);
        }
    }

    #[test]
    fn a_panic_at_a_touch_keeps_the_place() {
        let (epub, folder) = (epub("<html/>"), Folder::new("touch-panic"));
        unsafe {
            let book = folder.open(&epub.path);
            page(book);
            prepare(book);
            next(book);
            page(book);
            next(book);
            let last = page(book);
            prepare(book);
            assert_eq!((*book).guard(CLOSE, |_, _| panic!("wrong")), CLOSE);
            leave(book);

            let book = folder.open(&epub.path);
            // The progress box is the same once the pages are counted.
            prepare(book);
            assert!(page(book) == last);
            treader_close(book);
        }
    }

    #[test]
    fn a_place_that_cannot_be_kept_after_a_panic_is_said_in_the_log() {
        let (epub, folder) = (epub("<html/>"), Folder::new("panic-no-place"));
        // A folder in the way of the file.
        fs::create_dir(folder.0.join("places")).unwrap();
        unsafe {
            let book = folder.open(&epub.path);
            page(book);
            (*book).guard((), |_, _| panic!("wrong"));
            leave(book);
        }
        let log = folder.error();
        let reasons = reasons(&log);
        assert_eq!(reasons.len(), 2, "{log}");
        assert!(reasons[1].starts_with("places: "), "{log}");
    }

    #[test]
    fn a_panic_while_preparing_a_page_takes_back_the_fonts_of_the_book() {
        let [(_, word), _] = bad_words();
        let (epub, folder) = (bad_epub(&word), Folder::new("prepare-fonts"));
        let book_fonts = folder.0.join("book-fonts");
        unsafe {
            read_to_the_bad_page(&folder, &epub);
            fs::write(&book_fonts, format!("{}\n", epub.path.display())).unwrap();
            let book = folder.open(&epub.path);
            page(book);
            assert_ne!(fs::read_to_string(&book_fonts).unwrap(), "");
            prepare(book);
            assert_eq!(fs::read_to_string(&book_fonts).unwrap(), "");
            treader_close(book);
        }
    }

    #[test]
    fn a_book_that_cannot_be_opened_anew_after_a_panic_closes() {
        let [(_, word), _] = bad_words();
        let (epub, folder) = (bad_epub(&word), Folder::new("not-anew"));
        unsafe {
            read_to_the_bad_page(&folder, &epub);
            let book = folder.open(&epub.path);
            page(book);
            fs::write(&epub.path, "no zip").unwrap();
            prepare(book);
            assert!(folder.error().ends_with("no zip directory\n"));
            assert_eq!(next(book), CLOSE);
            leave(book);
            assert!(folder.0.join("opening").exists());
        }
    }

    #[test]
    fn a_panic_before_pages_are_prepared_gives_the_book_to_kobo_once() {
        let (epub, folder) = (epub("<html/>"), Folder::new("prepare-panic"));
        let opening = folder.0.join("opening");
        unsafe {
            let book = folder.open(&epub.path);
            page(book);
            // As if a quick turn to the page beside the first one did it.
            (*book).guard(false, |_, _| panic!("wrong"));
            assert_eq!(treader_prepare(book), 0);
            assert!(opening.exists(), "after the work");
            assert_eq!(next(book), CLOSE);
            treader_save(book);
            treader_close(book);
            assert!(opening.exists(), "after the close");

            assert!(folder.open(&epub.path).is_null());
            let book = folder.open(&epub.path);
            assert!(!book.is_null());
            treader_close(book);
        }
    }

    #[test]
    fn a_damaged_chapter_closes_the_book_and_keeps_the_place() {
        let (epub, folder) = (epub("<html><body>"), Folder::new("damaged"));
        unsafe {
            let book = folder.open(&epub.path);
            let mut answer = next(book);
            while matches!(answer, PAGE | FLASH) {
                answer = next(book);
            }
            assert_eq!(answer, CLOSE);
            assert!(reasons(&folder.error())[0].starts_with("OEBPS/1 is malformed"));
            treader_save(book);
            treader_close(book);
        }
        assert!(folder.0.join("places").exists());
    }

    #[test]
    fn a_save_that_fails_is_said_in_the_log() {
        let (epub, folder) = (epub("<html/>"), Folder::new("save-fails"));
        // A folder in the way of the file.
        fs::create_dir(folder.0.join("places")).unwrap();
        unsafe {
            let book = folder.open(&epub.path);
            assert_eq!(next(book), PAGE);
            assert!(!folder.0.join("last-error.log").exists());
            treader_save(book);
            assert_eq!(reasons(&folder.error()).len(), 1);
            treader_close(book);
        }
    }

    /// Opens a book while the thread unwinds from another panic. `set_hook`
    /// panics then, so this is a panic inside `treader_open`.
    fn open_with_a_panic(folder: &Folder, book: &Path) -> *mut Book {
        struct Opens<'a>(&'a Folder, &'a Path, &'a mut *mut Book);
        impl Drop for Opens<'_> {
            fn drop(&mut self) {
                *self.2 = self.0.open(self.1);
            }
        }
        let mut opened = ptr::dangling_mut();
        let _ = panic::catch_unwind(AssertUnwindSafe(|| {
            let _opens = Opens(folder, book, &mut opened);
            panic::resume_unwind(Box::new(()));
        }));
        opened
    }

    #[test]
    fn a_panic_at_the_opening_takes_back_the_fonts_of_the_book() {
        let (epub, folder) = (epub("<html/>"), Folder::new("open-panic"));
        let book_fonts = folder.0.join("book-fonts");
        fs::write(&book_fonts, format!("{}\n", epub.path.display())).unwrap();
        assert!(open_with_a_panic(&folder, &epub.path).is_null());
        assert_eq!(fs::read_to_string(&book_fonts).unwrap(), "");
        assert!(!folder.0.join("opening").exists());
    }

    #[test]
    fn a_chosen_font_that_cannot_be_read_is_said_in_the_log() {
        let (epub, root) = (epub("<html/>"), Folder::new("broken-font"));
        let folder = root.0.join(".adds/treader");
        fs::create_dir_all(&folder).unwrap();
        fs::create_dir_all(root.0.join("fonts")).unwrap();
        for (style, font) in AMARON.iter().enumerate() {
            let font = renamed(font, "Amaron", "Broken");
            // A copy that was broken off.
            let end = font.len() - if style == 2 { 100 } else { 0 };
            let name = root.0.join("fonts").join(format!("{style}.ttf"));
            fs::write(name, &font[..end]).unwrap();
        }
        unsafe {
            let book = treader_open(c(&epub.path).as_ptr(), c(&folder).as_ptr());
            page(book);
            // The menu, "Settings", the name of the font, and in the list the
            // fourth font, after the three built-in ones.
            assert_eq!(tap(book, (500, 700)), PAGE);
            assert_eq!(tap(book, (750, 1340)), PAGE);
            assert_eq!(tap(book, (724, 1340)), PAGE);
            assert_eq!(tap(book, (500, 414)), FLASH);
            treader_close(book);
        }
        let log = fs::read_to_string(folder.join("last-error.log")).unwrap();
        assert!(log.ends_with("2.ttf is cut off\n"), "{log}");
        assert_eq!(reasons(&log).len(), 1, "{log}");
    }

    #[test]
    fn a_panic_ends_the_book_and_nothing_else() {
        let (epub, folder) = (epub("<html/>"), Folder::new("panic"));
        unsafe {
            let book = folder.open(&epub.path);
            assert_eq!((*book).guard(CLOSE, |_, _| panic!("wrong")), CLOSE);
            assert!(folder.error().contains("wrong"));
            assert!(treader_page(book).is_null());
            assert_eq!(next(book), CLOSE);
            assert_eq!(treader_prepare(book), 0);
            assert_eq!(hold(book, ON_A_WORD), CLOSE);
            assert_eq!(treader_percent(book), -1);
            treader_save(book);
            treader_close(book);
        }
        assert!(!folder.0.join("places").exists());
    }
}
