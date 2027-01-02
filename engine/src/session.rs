//! One book as the user reads it: it opens at its saved place or, if it has
//! none, at its start of reading, swipes turn its pages, and a tap sets or
//! removes a bookmark in the top right corner, follows a link or, in the top
//! third, opens the menu.

mod bookmarks;
mod panels;
mod search;

use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::blocks::Section;
use crate::chapters::Chapter;
use crate::choices::Choices;
use crate::draw::GrayImage;
use crate::layout::{Area, PageLink};
use crate::light::{self, Light};
use crate::places::Bookmark;
use crate::reader::{Place, Reader, Status, Turn};
use crate::settings::Settings;
use crate::stopwatch::Stopwatch;
use crate::text::{self, Family};
use crate::{Error, cache, places};
use panels::Panel;
use search::Results;

/// About 8 mm at 300 dpi, further than a finger slips during a tap.
const SHORTEST_SWIPE: i32 = 100;
/// How far to the side is enough on a page without a panel, below the top
/// third, where a tap only follows a link.
const SHORTEST_SHORT_SWIPE: i32 = 40;
/// The first choice in the list of fonts, for a book that carries fonts.
pub const BOOK_FONTS: &str = "Book\u{2019}s fonts";

/// How many jumps can be taken back.
const JUMPS_KEPT: usize = 10;

pub struct Session {
    reader: Reader,
    book: String,
    /// The file with the saved places.
    places: PathBuf,
    /// The file with what is known about the book.
    cache: PathBuf,
    /// The file with the books whose own fonts the user chose.
    book_fonts: PathBuf,
    /// The file with the bookmarks of all books.
    bookmarks_file: PathBuf,
    /// Those of this book, in its order.
    bookmarks: Vec<Bookmark>,
    /// Whether a change of them is not in the file yet.
    has_unwritten_bookmarks: bool,
    /// The place in the file with the places.
    saved: Place,
    /// Where the reader is, if the shown page may start elsewhere: from the
    /// opening, a change of the look, a jump or a way back until a page is
    /// turned.
    anchor: Option<Place>,
    /// The user's font and where it is kept, if it is kept.
    choices: Option<Choices>,
    /// Whether the look has changed since it was last written.
    is_unkept: bool,
    /// Why the last font that the user chose cannot be read.
    problem: Option<String>,
    /// Turns of a page since the screen was last clean.
    turns: usize,
    /// The places that were left by jumps, the latest last.
    jumps: Vec<Place>,
    /// The page that the last choice in the contents led to, and the number of
    /// the chapter.
    chosen: Option<(Place, usize)>,
    /// What the last search found.
    results: Results,
    /// What lies over the page.
    panel: Option<Panel>,
    /// The page with what lies over it, once it is drawn.
    shown: Option<GrayImage>,
    time: Stopwatch,
    /// Whether the pages of this book are counted.
    counts: bool,
}

/// What the device has to do after a touch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Nothing,
    /// Show the new page, which can also be the same one with a panel over it.
    Page,
    /// Show the new page and clear the traces of the old ones.
    Flash,
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gesture {
    Swipe(Turn),
    /// A swipe up or down, which only turns the screens of a list.
    Upright(Turn),
    /// Where the finger came down.
    Tap((i32, i32)),
}

impl Session {
    /// `settings.family` is one of the `families`. Beside the file with the
    /// places are a folder with a cache for each book, the file with the
    /// bookmarks and the file with the books whose own fonts the user chose,
    /// which replaces `settings.book_fonts`.
    pub fn open(
        book: &str,
        places: PathBuf,
        mut settings: Settings,
        families: Vec<Family>,
    ) -> Result<Self, Error> {
        let place = places::read(&places, book);
        let name = format!("cache/{:016x}", cache::hash(book));
        let cache = places.with_file_name(name);
        let book_fonts = book_fonts_file(&places);
        let bookmarks_file = places.with_file_name("bookmarks");
        settings.book_fonts = places::has_book_fonts(&book_fonts, book);
        let path = Path::new(book);
        let reader = Reader::open_with(path, place, settings, families, Some(&cache))?;
        let mut time = Stopwatch::default();
        time.start(SystemTime::now());
        // In another look the page with the place starts before it, and looking
        // at it must not move the place back. A place in a file that the book
        // no longer has is gone.
        let anchor = place.filter(|place| place.item == reader.place().item);
        Ok(Session {
            saved: anchor.unwrap_or_else(|| reader.place()),
            anchor,
            choices: None,
            is_unkept: false,
            problem: None,
            reader,
            book: book.to_owned(),
            places,
            cache,
            book_fonts,
            bookmarks: places::bookmarks(&bookmarks_file, book),
            bookmarks_file,
            has_unwritten_bookmarks: false,
            turns: 0,
            jumps: Vec::new(),
            chosen: None,
            results: Results::default(),
            panel: None,
            shown: None,
            time,
            counts: true,
        })
    }

    /// Takes back the choice of the fonts of a book. For a book that did not
    /// open: one of its fonts may be the cause, and the user could not choose
    /// another then.
    pub fn forget_book_fonts(places: &Path, book: &str) -> io::Result<()> {
        places::set_book_fonts(&book_fonts_file(places), book, false)
    }

    /// Writes where the user was in a book whose session is gone, as after a
    /// panic.
    pub fn keep_place(places: &Path, book: &str, place: Place) -> io::Result<()> {
        places::write(places, book, place)
    }

    /// Takes the user's choice of font, and keeps it from now on, with all
    /// that the user changes. Without it, only the built-in fonts can be
    /// chosen, and nothing is kept.
    pub fn keep_choices(&mut self, choices: Choices) {
        self.choices = Some(choices);
    }

    /// The pixels of the current page, drawn now if it was not prepared, with
    /// the sign of a bookmark and the panel that is open. A changed look is
    /// written once it is drawn.
    pub fn page(&mut self) -> &[u8] {
        self.page_over(None)
    }

    /// The same with the value of a light in a notice over it. It is not on the
    /// page that [`page`](Self::page) gives.
    pub fn page_with_light(&mut self, light: Light, level: i32) -> &[u8] {
        self.page_over(Some((light, level)))
    }

    fn page_over(&mut self, light: Option<(Light, i32)>) -> &[u8] {
        self.reader.draw();
        self.draw_over(light);
        // Only now, so that a look that crashes the drawing is not kept. After
        // an error, `save` tries again and reports it.
        let _ = self.write_choices();
        let page = self.reader.image();
        &self.shown.as_ref().unwrap_or(page).pixels
    }

    /// Leaves the pages of this book uncounted, because an earlier try to count
    /// them crashed.
    pub fn skip_counting(&mut self) {
        self.counts = false;
    }

    /// Draws a page beside the current one. Returns false if both are drawn. The
    /// device calls this soon after it shows a page, also when it wakes, so the
    /// time of the session runs again.
    pub fn prepare_page(&mut self) -> bool {
        self.time.start(SystemTime::now());
        self.reader.prepare_page()
    }

    /// Whether [`work`](Self::work) has counted the pages of the book.
    pub fn is_counted(&self) -> bool {
        self.reader.is_counted()
    }

    /// Prepares everything that can be, in small parts, until `waiting` says
    /// that the user or the device wants something. Returns whether nothing is
    /// left to do.
    pub fn work(&mut self, waiting: &mut dyn FnMut() -> bool) -> bool {
        while self.counts && !waiting() {
            if !self.reader.step() {
                return true;
            }
        }
        !self.counts
    }

    pub fn status(&self) -> Status {
        self.reader.status()
    }

    /// A finger came down and left, at places in pixels from the top left
    /// corner of the screen.
    pub fn touch(&mut self, from: (i32, i32), to: (i32, i32)) -> Result<Answer, Error> {
        self.act(self.gesture(from, to))
    }

    fn gesture(&self, from: (i32, i32), to: (i32, i32)) -> Gesture {
        let (right, down) = (to.0 - from.0, to.1 - from.1);
        let bare = self.panel.is_none();
        let is_upright = match bare {
            true => light::is_upright(right.abs(), down.abs()),
            false => down.abs() >= right.abs(),
        };
        let is_short_swipe = bare
            && !self.is_in_top_third(from.1)
            && right.abs() >= SHORTEST_SHORT_SWIPE
            && !is_upright;
        if right.abs().max(down.abs()) < SHORTEST_SWIPE && !is_short_swipe {
            return Gesture::Tap(from);
        }
        let turn = |moved| match moved < 0 {
            true => Turn::Next,
            false => Turn::Previous,
        };
        match is_upright {
            false => Gesture::Swipe(turn(right)),
            true => Gesture::Upright(turn(down)),
        }
    }

    /// Where a tap on a page opens the menu.
    fn is_in_top_third(&self, y: i32) -> bool {
        y < i32::from(self.reader.settings().screen.height) / 3
    }

    /// A page button does what a swipe in its direction does, in every state.
    pub fn press(&mut self, turn: Turn) -> Result<Answer, Error> {
        self.act(Gesture::Swipe(turn))
    }

    fn act(&mut self, gesture: Gesture) -> Result<Answer, Error> {
        self.time.start(SystemTime::now());
        if let Some(panel) = self.panel.take() {
            return Ok(self.touch_panel(panel, gesture));
        }
        match gesture {
            Gesture::Swipe(turn) => self.turn(turn),
            Gesture::Upright(_) => Ok(Answer::Nothing),
            Gesture::Tap(at) => Ok(self.tap(at)),
        }
    }

    /// What a finger that is still down changes, if it slides along an edge of
    /// the page. A panel keeps its swipes.
    pub fn light(&self, from: (i32, i32), to: (i32, i32)) -> Option<Light> {
        if self.panel.is_some() {
            return None;
        }
        let width = i32::from(self.reader.settings().screen.width);
        Light::of(width, from, to)
    }

    /// The word at a point of the screen, as a dictionary has it, and the area
    /// of the part of a line that was touched. None while a panel is open.
    /// Before it returns a word, it writes the place, so that a lookup that ends
    /// the whole program does not lose it. The count to the next flash starts
    /// again, because the dictionary closes with one.
    pub fn word(&mut self, (x, y): (i32, i32)) -> io::Result<Option<(String, Area)>> {
        if self.panel.is_some() {
            return Ok(None);
        }
        let found = self.reader.word_at(x.max(0) as u16, y.max(0) as u16);
        if found.is_some() {
            self.write_place()?;
            self.turns = 0;
        }
        Ok(found)
    }

    /// Why the last font that the user chose, or the fonts of the book, cannot
    /// be read, once.
    pub fn take_problem(&mut self) -> Option<String> {
        self.problem.take().or_else(|| self.reader.take_problem())
    }

    /// Writes the place, if the reader has moved, the choices and the
    /// bookmarks, if writing them failed before, and what is known about the
    /// book, if that is new and complete. The device calls this when it leaves
    /// the page, as at sleep, and flashes the screen if it comes back. So the
    /// count of turns to a flash starts again, and the time of the session stops
    /// until the next touch or [`prepare_page`](Self::prepare_page).
    pub fn save(&mut self) -> io::Result<()> {
        self.turns = 0;
        self.time.stop(SystemTime::now());
        // Its file can stay unreadable, which must not hold up the rest.
        let place = self.write_place();
        self.write_choices()?;
        self.write_bookmarks()?;
        self.reader.save_cache(&self.cache)?;
        place
    }

    /// Where the reader is, which is at or after the start of the shown page.
    pub fn place(&self) -> Place {
        self.anchor.unwrap_or_else(|| self.reader.place())
    }

    /// Writes the place, if the reader has moved.
    fn write_place(&mut self) -> io::Result<()> {
        let place = self.place();
        if place != self.saved {
            places::write(&self.places, &self.book, place)?;
            self.saved = place;
        }
        Ok(())
    }

    /// Writes the choices, if they are kept and have changed.
    fn write_choices(&mut self) -> io::Result<()> {
        if let Some(choices) = &self.choices
            && self.is_unkept
        {
            let settings = self.reader.settings();
            choices.write(settings)?;
            places::set_book_fonts(&self.book_fonts, &self.book, settings.book_fonts)?;
            self.is_unkept = false;
        }
        Ok(())
    }

    /// Shows the book in another look, from the place where the reader is, so
    /// that several changes in a row do not move it.
    fn change(&mut self, settings: Settings, families: Option<Vec<Family>>) {
        let place = self.place();
        self.anchor = Some(place);
        self.reader.change_at(place, settings, families);
        self.is_unkept = true;
    }

    /// The names of the fonts that the user can choose: the families, and first
    /// [`BOOK_FONTS`] if the book carries fonts.
    pub fn families(&self) -> Vec<String> {
        self.with_book_fonts(text::families(self.own_fonts()))
    }

    /// The families that can be used, with [`BOOK_FONTS`] first if the book
    /// carries fonts.
    fn with_book_fonts(&self, mut names: Vec<String>) -> Vec<String> {
        if self.reader.has_book_fonts() {
            names.insert(0, BOOK_FONTS.to_owned());
        }
        names
    }

    /// The one of those names that the pages are in.
    pub fn font(&self) -> &str {
        match self.reader.settings().book_fonts {
            true => BOOK_FONTS,
            false => self.reader.family_name(),
        }
    }

    /// Shows the book in the font with this name, and keeps the choice: a
    /// family for all books, and [`BOOK_FONTS`] for this book. Returns false if
    /// the font cannot be read, and the pages look as before then.
    pub fn choose_font(&mut self, name: &str) -> bool {
        let of_book = name == BOOK_FONTS;
        if name != self.font() {
            // The user's family stays under the fonts of the book.
            let family = match of_book {
                true => self.reader.family_name(),
                false => name,
            };
            match text::with_family(family, self.own_fonts()) {
                Ok((families, family)) => {
                    let settings = Settings {
                        family,
                        book_fonts: of_book,
                        ..self.reader.settings()
                    };
                    self.change(settings, Some(families));
                }
                Err(why) => {
                    self.problem = Some(why);
                    return false;
                }
            }
            if of_book && !self.reader.settings().book_fonts {
                return false;
            }
        }
        // Also the shown one, which may not be the one in the file.
        if let Some(choices) = &mut self.choices {
            if !of_book {
                choices.font = name.to_owned();
            }
            self.is_unkept = true;
        }
        true
    }

    /// The folder with the user's own fonts.
    fn own_fonts(&self) -> &Path {
        let choices = self.choices.as_ref();
        choices.map_or(Path::new(""), |choices| &choices.fonts)
    }

    /// The chapters of the book. Empty until [`work`](Self::work) has read all
    /// files, and in a book without chapters.
    pub fn chapters(&self) -> &[Chapter] {
        &self.reader.index().chapters
    }

    /// The number of the last chapter that starts on the page or before it, when
    /// it is known. On the page that was chosen in the contents it is the
    /// chosen one, also if others start there, unless another look has moved it
    /// to the next page.
    pub fn current_chapter(&self) -> Option<usize> {
        let place = self.reader.place();
        let is_here = |chapter: usize| self.reader.shows(self.chapters()[chapter].place);
        let chosen = self
            .chosen
            .filter(|&(at, chapter)| at == place && is_here(chapter));
        chosen
            .map(|(_, chapter)| chapter)
            .or_else(|| self.reader.current_chapter())
    }

    /// The number of the page with a place, such as that of a chapter, counted
    /// from 1, once the pages are counted.
    pub fn page_of(&self, place: Place) -> Option<usize> {
        self.reader.page_of(place)
    }

    /// The link of the current page nearest to a point of the screen, if one is
    /// near enough to be meant. It is for [`follow`](Self::follow) and
    /// [`note`](Self::note), before another page is shown.
    pub fn link_at(&mut self, x: u16, y: u16) -> Option<PageLink> {
        self.reader.link_at(x, y)
    }

    /// The note that a link of the current page leads to, as a section with
    /// only its blocks. None if it is an ordinary link.
    pub fn note(&self, at: &PageLink) -> Option<Section> {
        self.reader.note(at)
    }

    /// Jumps to a place, such as that of a chapter.
    pub fn go_to(&mut self, place: Place) -> Answer {
        self.jump(|reader| reader.go_to(place).map(|()| Some(place)))
    }

    /// Jumps to a page, counted from 1. Nothing happens before the pages are
    /// counted, and the number of the shown page does not move the place.
    pub fn go_to_page(&mut self, page: usize) -> Answer {
        let anchor = self.anchor;
        let answer = self.jump(|reader| Ok(reader.go_to_page(page)?.then(|| reader.place())));
        if answer == Answer::Nothing {
            self.anchor = anchor;
        }
        answer
    }

    /// Jumps to where a link of the current page leads.
    pub fn follow(&mut self, at: &PageLink) -> Answer {
        let target = self.reader.target(at).clone();
        self.jump(|reader| reader.follow(&target))
    }

    pub fn can_go_back(&self) -> bool {
        !self.jumps.is_empty()
    }

    /// Goes back to where the last jump started.
    pub fn back(&mut self) -> Answer {
        let Some(place) = self.jumps.pop() else {
            return Answer::Nothing;
        };
        self.go(|reader| reader.go_to(place).map(|()| Some(place)))
    }

    /// Goes elsewhere and notes the way back, if that shows another page.
    fn jump(&mut self, go: impl FnOnce(&mut Reader) -> Result<Option<Place>, Error>) -> Answer {
        let from = self.place();
        let answer = self.go(go);
        if answer != Answer::Nothing {
            if self.jumps.len() == JUMPS_KEPT {
                self.jumps.remove(0);
            }
            self.jumps.push(from);
        }
        answer
    }

    /// Goes elsewhere. `go` returns the place that it went to, if there is one.
    fn go(&mut self, go: impl FnOnce(&mut Reader) -> Result<Option<Place>, Error>) -> Answer {
        // Two pages can have the same place.
        let page = |reader: &Reader| (reader.place().item, reader.page());
        let from = page(&self.reader);
        // A jump that fails, which never closes the book, or ends on the same
        // page shows nothing new.
        let target = go(&mut self.reader).ok().flatten();
        let answer = match target.is_some() && page(&self.reader) != from {
            true => self.moved(),
            false => Answer::Nothing,
        };
        // Exactly there, also on the page that was shown, so that the target
        // stays on the page when the look changes. On a way back the look may
        // have changed already, and the page starts before the target.
        if target.is_some() {
            self.anchor = target;
        }
        answer
    }

    fn turn(&mut self, turn: Turn) -> Result<Answer, Error> {
        if !self.reader.turn(turn) && !self.turn_file(turn)? {
            return Ok(Answer::Nothing);
        }
        Ok(self.moved())
    }

    /// What the device has to do for a new page, whether a turn or a jump led
    /// to it.
    fn moved(&mut self) -> Answer {
        self.anchor = None;
        self.turns += 1;
        if self.turns < usize::from(self.reader.settings().turns_per_flash) {
            return Answer::Page;
        }
        self.turns = 0;
        Answer::Flash
    }

    /// Goes to the start of the next file or the end of the previous one, past
    /// files without text. Returns false if there is none.
    fn turn_file(&mut self, turn: Turn) -> Result<bool, Error> {
        let mut place = self.reader.place();
        loop {
            place = match turn {
                Turn::Next if place.item + 1 < self.reader.item_count() => {
                    Place::new(place.item + 1, 0)
                }
                Turn::Previous if place.item > 0 => Place::new(place.item - 1, usize::MAX),
                _ => return Ok(false),
            };
            match self.reader.go_to(place) {
                Err(Error::NoText) => {}
                result => return result.map(|()| true),
            }
        }
    }
}

/// The file with the books whose own fonts the user chose.
fn book_fonts_file(places: &Path) -> PathBuf {
    places.with_file_name("book-fonts")
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::time::Duration;

    use super::*;
    use crate::settings::Margins;
    use crate::test_epub::TestEpub;
    use crate::text::built_in;

    pub const NEXT: ((i32, i32), (i32, i32)) = ((300, 200), (100, 210));
    pub const PREVIOUS: ((i32, i32), (i32, i32)) = ((100, 200), (300, 210));
    /// In the text, away from any link, in the top third and above every panel.
    pub const OUTSIDE: (i32, i32) = (500, 300);
    /// In the menu.
    pub const BACK: (i32, i32) = (536, 1214);
    pub const CONTENTS: (i32, i32) = (107, 1340);

    /// Opens a book on the screen of the Clara, which the panels are made for.
    pub fn open(test: &Test) -> Session {
        test.open_as_is(Settings::default()).unwrap()
    }

    /// A book in the temporary folder with a folder for its place and cache.
    pub struct Test {
        epub: TestEpub,
        folder: PathBuf,
        places: PathBuf,
    }

    impl Test {
        pub fn new(files: &[&str]) -> Self {
            Test::of(TestEpub::files(files))
        }

        pub fn of(epub: TestEpub) -> Self {
            let folder = epub.path.with_extension("folder");
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir(&folder).unwrap();
            let places = folder.join("places");
            Test {
                epub,
                folder,
                places,
            }
        }

        fn open(&self) -> Result<Session, Error> {
            self.open_with(Settings::default())
        }

        /// Opens with another of the built-in families.
        fn open_in(&self, family: usize) -> Result<Session, Error> {
            self.open_with(Settings {
                family,
                ..Settings::default()
            })
        }

        fn open_at(&self, size: u16) -> Result<Session, Error> {
            self.open_with(Settings {
                size,
                ..Settings::default()
            })
        }

        fn open_with(&self, mut settings: Settings) -> Result<Session, Error> {
            (settings.screen.width, settings.screen.height) = (400, 300);
            self.open_as_is(settings)
        }

        pub fn open_as_is(&self, settings: Settings) -> Result<Session, Error> {
            let book = self.epub.path.to_str().unwrap();
            Session::open(book, self.places.clone(), settings, built_in())
        }

        /// Keeps the choices of a session beside the places, with own fonts in
        /// a folder there.
        pub fn keep_choices(&self, session: &mut Session) {
            session.keep_choices(Choices {
                file: self.choices(),
                fonts: self.folder.join("fonts"),
                font: "Amaron".into(),
            });
        }

        /// The file with the choices.
        pub fn choices(&self) -> PathBuf {
            self.folder.join("settings.txt")
        }

        /// Puts a file into the folder with own fonts.
        pub fn add_font(&self, name: &str, bytes: &[u8]) {
            let fonts = self.folder.join("fonts");
            std::fs::create_dir_all(&fonts).unwrap();
            std::fs::write(fonts.join(name), bytes).unwrap();
        }

        /// Opens the book, does all work, and saves it.
        fn save_at(&self, size: u16) {
            let mut session = self.open_at(size).unwrap();
            session.work(&mut || false);
            session.save().unwrap();
        }
    }

    impl Drop for Test {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    impl Session {
        pub fn swipe(&mut self, (from, to): ((i32, i32), (i32, i32))) -> Answer {
            self.touch(from, to).unwrap()
        }

        pub fn item(&self) -> usize {
            self.reader.place().item
        }

        /// A link of the page, found by touches all over the screen.
        fn first_link(&mut self) -> PageLink {
            let mut points = (0..300)
                .step_by(10)
                .flat_map(|y| (0..400).step_by(10).map(move |x| (x, y)));
            points.find_map(|(x, y)| self.link_at(x, y)).unwrap()
        }
    }

    pub fn text(paragraphs: usize) -> String {
        let paragraph = "<p>The river ran slowly past the old mill, and nobody in the village
            could remember a summer that had been so extraordinarily quiet.</p>";
        format!("<html><body>{}</body></html>", paragraph.repeat(paragraphs))
    }

    /// A point on a word of the first line, on a screen of 400 by 300 pixels.
    fn on_a_word(session: &mut Session) -> (i32, i32) {
        let words = &session.reader.shown_page().words;
        let area = words[0].area;
        (i32::from(area.x + 2), i32::from(area.y + area.height / 2))
    }

    #[test]
    fn a_long_press_gives_the_word_and_its_place() {
        let test = Test::new(&[&text(9)]);
        let mut session = test.open().unwrap();
        let at = on_a_word(&mut session);
        let (word, area) = session.word(at).unwrap().unwrap();
        assert_eq!(word, "The");
        assert_eq!((i32::from(area.x) + 2, area.height > 0), (at.0, true));
        assert_eq!(session.word((1, 1)).unwrap(), None);
    }

    #[test]
    fn the_place_is_written_before_a_word_is_looked_up() {
        let test = Test::new(&[&text(9)]);
        let mut session = test.open().unwrap();
        session.swipe(NEXT);
        let at = on_a_word(&mut session);
        assert!(!test.places.exists());
        session.word((1, 1)).unwrap();
        assert!(!test.places.exists(), "only before a lookup");
        assert_eq!(session.turns, 1);
        session.word(at).unwrap().unwrap();
        assert_eq!(session.turns, 0, "the dictionary closes with a flash");
        assert_eq!(
            places::read(&test.places, &session.book),
            Some(session.place())
        );
    }

    #[test]
    fn a_panel_has_no_words_for_the_dictionary() {
        let test = Test::new(&[&text(9)]);
        let mut session = test.open().unwrap();
        let at = on_a_word(&mut session);
        session.touch((200, 50), (200, 50)).unwrap(); // Opens the menu.
        assert_eq!(session.word(at).unwrap(), None);
    }

    #[test]
    fn a_panel_keeps_the_swipes_at_the_edges() {
        let test = Test::new(&[&text(9)]);
        let mut session = test.open().unwrap();
        let (from, to) = ((10, 100), (10, 300));
        assert_eq!(session.light(from, to), Some(Light::Brightness));
        session.touch((10, 50), (10, 50)).unwrap(); // Opens the menu.
        assert_eq!(session.light(from, to), None);
    }

    #[test]
    fn a_page_swipe_that_drifts_at_an_edge_turns_and_starts_no_light() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        let page = session.page().to_vec();
        // In the right edge: first down, then to the side.
        let (from, on_the_way, to) = ((1060, 700), (1040, 850), (760, 850));
        assert_eq!(session.light(from, on_the_way), None);
        assert_eq!(session.light(from, to), None);
        assert_eq!(session.touch(from, to).unwrap(), Answer::Page);
        assert!(session.page() != page);
    }

    #[test]
    fn a_steep_swipe_from_the_right_edge_turns_and_is_no_light() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        let page = session.page().to_vec();
        // 300 px at about 50 degrees from horizontal.
        let from = (1060, 700);
        for step in 0..=30 {
            let on_the_way = (from.0 - 193 * step / 30, from.1 - 230 * step / 30);
            assert_eq!(session.light(from, on_the_way), None, "{step}");
        }
        assert_eq!(session.touch(from, (867, 470)).unwrap(), Answer::Page);
        assert!(session.page() != page);
    }

    /// What a move from a point of the first page or the second does.
    fn moved(session: &mut Session, from: (i32, i32), by: (i32, i32)) -> &'static str {
        let before = session.place();
        session.touch(from, (from.0 + by.0, from.1 + by.1)).unwrap();
        let after = session.place();
        let menu = session.panel.take().is_some();
        match (after.cmp(&before), menu) {
            (std::cmp::Ordering::Greater, false) => "next",
            (std::cmp::Ordering::Less, false) => "previous",
            (std::cmp::Ordering::Equal, true) => "menu",
            (std::cmp::Ordering::Equal, false) => "nothing",
            _ => panic!("a turn and a menu"),
        }
    }

    /// In the text of the second page, in the bottom two thirds.
    fn on_the_second_page(test: &Test) -> Session {
        let mut session = open(test);
        session.swipe(NEXT);
        session
    }

    #[test]
    fn a_swipe_is_upright_only_from_more_than_2_to_1() {
        let test = Test::new(&[&text(900)]);
        let mut session = on_the_second_page(&test);
        for down in [-200, 200] {
            for (right, turned) in [(-100, "next"), (100, "previous")] {
                assert_eq!(moved(&mut session, (500, 900), (right, down)), turned);
            }
            for right in [-100, 100] {
                let steeper = (right, down + down.signum());
                assert_eq!(moved(&mut session, (500, 900), steeper), "nothing");
            }
        }
    }

    #[test]
    fn a_short_swipe_turns_from_40_px_to_the_side() {
        let test = Test::new(&[&text(900)]);
        let mut session = on_the_second_page(&test);
        for (way, turned) in [(-1, "next"), (1, "previous")] {
            let mut moved = |right, down| moved(&mut session, (500, 900), (way * right, down));
            assert_eq!(moved(39, 0), "nothing");
            assert_eq!(moved(40, 0), turned);
            for down in [-1, 1] {
                assert_eq!(moved(40, down * 80), turned);
                assert_eq!(moved(40, down * 81), "nothing");
                assert_eq!(moved(99, down * 99), turned);
            }
        }
    }

    #[test]
    fn the_top_third_keeps_the_100_px_of_a_swipe() {
        let test = Test::new(&[&text(900)]);
        let mut session = on_the_second_page(&test);
        // The screen is 1448 px high.
        for (way, turned) in [(-1, "next"), (1, "previous")] {
            assert_eq!(moved(&mut session, (500, 481), (way * 99, 0)), "menu");
            assert_eq!(moved(&mut session, (500, 481), (way * 100, 0)), turned);
            assert_eq!(moved(&mut session, (500, 482), (way * 40, 0)), turned);
            // Where the finger came down counts, not where it left.
            assert_eq!(moved(&mut session, (500, 481), (way * 40, 10)), "menu");
            assert_eq!(moved(&mut session, (500, 482), (way * 40, -10)), turned);
        }
        // Where a tap sets a bookmark, 40 px are still a tap.
        assert_eq!(session.touch((1000, 60), (960, 60)).unwrap(), Answer::Page);
        assert!(session.is_marked());
    }

    #[test]
    fn a_short_swipe_on_a_link_turns_the_page() {
        let link = linked("2#x").replace("<html><body>", "");
        let file = text(9).replace("</body></html>", &link);
        // The last one is upright, so it stays a tap however far to the side.
        for (right, down, item) in [(-39, 0, 2), (-40, 0, 1), (-40, 81, 2)] {
            let test = Test::new(&[&file, &text(9), &anchored("x")]);
            let mut session = open(&test);
            let y = (482..1448)
                .step_by(10)
                .find(|&y| session.link_at(100, y).is_some());
            let y = i32::from(y.expect("a link in the bottom two thirds"));
            session.swipe(((100, y), (100 + right, y + down)));
            assert_eq!(session.item(), item, "{right} {down}");
        }
    }

    #[test]
    fn the_notice_of_a_light_is_only_on_the_page_asked_for_with_it() {
        let test = Test::new(&[&text(9)]);
        let mut session = test.open().unwrap();
        let page = session.page().to_vec();
        let with_notice = session.page_with_light(Light::Warmth, 4000).to_vec();
        assert_ne!(with_notice, page);
        // Nothing at the edges, where the thumbs are.
        let rows = with_notice.chunks(400).zip(page.chunks(400));
        for (with_notice, page) in rows {
            assert_eq!(with_notice[..20], page[..20]);
            assert_eq!(with_notice[380..], page[380..]);
        }
        assert_eq!(session.page(), page);
    }

    #[test]
    fn opens_at_the_saved_page() {
        let test = Test::new(&[&text(9)]);
        let mut session = test.open().unwrap();
        assert_eq!(session.swipe(NEXT), Answer::Page);
        assert_eq!(session.swipe(NEXT), Answer::Page);
        assert!(!test.places.exists(), "a turn writes nothing");
        let page = session.page().to_vec();
        session.save().unwrap();
        assert_eq!(test.open().unwrap().page(), page);
    }

    #[test]
    fn the_saved_place_survives_another_font() {
        let test = Test::new(&[&text(9)]);
        let mut session = test.open().unwrap();
        session.swipe(NEXT);
        session.swipe(NEXT);
        session.save().unwrap();
        let (place, page) = (session.reader.place(), session.page().to_vec());

        // The page with the place, which starts elsewhere in a wider font.
        let mut other = test.open_in(1).unwrap();
        assert!(other.reader.place().position <= place.position);
        other.save().unwrap();
        other.swipe(NEXT);
        assert!(other.reader.place().position > place.position);

        // Looking at it has not moved the place.
        assert_eq!(test.open().unwrap().page(), page);
    }

    /// The pictures and the text after them have the same position.
    #[test]
    fn opens_at_the_saved_page_among_pictures() {
        // Each box for a missing picture is two lines high.
        let pictures = "<img src='a'/>".repeat(9);
        let test = Test::new(&[&format!("<html><body>{pictures}<p>One</p></body></html>")]);
        let mut session = test.open().unwrap();
        let mut pages = 1;
        while session.swipe(NEXT) == Answer::Page {
            session.save().unwrap();
            assert_eq!(test.open().unwrap().reader.page(), pages);
            pages += 1;
        }
        assert!(pages > 3);
    }

    #[test]
    fn writes_only_a_new_place() {
        let test = Test::new(&[&text(9)]);
        let mut session = test.open().unwrap();
        session.save().unwrap();
        assert!(!test.places.exists());
        session.swipe(NEXT);
        session.save().unwrap();
        std::fs::remove_file(&test.places).unwrap();
        session.save().unwrap();
        assert!(!test.places.exists());
    }

    #[test]
    fn page_buttons_turn_forward_and_back() {
        let test = Test::new(&[&text(9)]);
        let mut session = test.open().unwrap();
        session.work(&mut || false);
        for (button, page) in [(Turn::Next, 2), (Turn::Previous, 1)] {
            assert_eq!(session.press(button).unwrap(), Answer::Page);
            assert_eq!(session.status().page, page);
        }
    }

    #[test]
    fn turns_past_files_without_text_and_stops_at_the_ends() {
        let test = Test::new(&["<html/>", &text(9), "<html/>", &text(1), "<html/>"]);
        let mut session = test.open().unwrap();
        assert_eq!(session.item(), 1);
        assert_eq!(session.swipe(PREVIOUS), Answer::Nothing);
        while session.item() == 1 {
            session.swipe(NEXT);
        }
        assert_eq!((session.item(), session.reader.page()), (3, 0));
        while session.swipe(NEXT) != Answer::Nothing {}
        assert_eq!(session.item(), 3);
        while session.item() == 3 {
            session.swipe(PREVIOUS);
        }
        let last = session.reader.page();
        assert!(session.item() == 1 && last > 0);
        session.swipe(NEXT);
        assert_eq!(session.item(), 3, "it was the last page of the file");
    }

    #[test]
    fn flashes_at_every_sixth_turn() {
        // A long file, then files of one page, where every turn reads a file.
        let short = "<html><body><p>One</p></body></html>";
        let long = text(30);
        let test = Test::new(&[&long, short, short, short, short]);
        let mut session = test.open().unwrap();
        let mut turns = 0;
        // The swipe at each end changes no page and does not count.
        for way in [NEXT, PREVIOUS, NEXT] {
            loop {
                let answer = session.swipe(way);
                if answer == Answer::Nothing {
                    break;
                }
                turns += 1;
                let flashes = turns % 6 == 0;
                let expected = if flashes { Answer::Flash } else { Answer::Page };
                assert_eq!(answer, expected, "turn {turns}");
            }
        }
        assert!(turns > 30);
    }

    #[test]
    fn a_jump_counts_as_a_turn_if_it_shows_another_page() {
        let test = Test::new(&[&text(30), &text(1)]);
        let mut session = test.open().unwrap();
        session.swipe(NEXT);
        let second = session.reader.place();
        session.swipe(PREVIOUS);
        assert_eq!(session.go_to(second), Answer::Page);
        assert_eq!(session.swipe(PREVIOUS), Answer::Page);
        // Four so far, and the page of the next two is the one that is shown.
        assert_eq!(session.back(), Answer::Nothing);
        assert_eq!(session.go_to(session.reader.place()), Answer::Nothing);
        assert_eq!(session.go_to(Place::new(1, 0)), Answer::Page);
        assert_eq!(session.back(), Answer::Flash);
    }

    /// The device saves when it leaves the page, as at sleep, and flashes the
    /// screen when it is back.
    #[test]
    fn the_count_to_a_flash_starts_again_after_a_save() {
        let test = Test::new(&[&text(30)]);
        let mut session = test.open().unwrap();
        for _ in 0..3 {
            assert_eq!(session.swipe(NEXT), Answer::Page);
        }
        session.save().unwrap();
        for _ in 0..5 {
            assert_eq!(session.swipe(NEXT), Answer::Page);
        }
        assert_eq!(session.swipe(NEXT), Answer::Flash);
    }

    #[test]
    fn a_damaged_file_is_an_error_and_keeps_the_page() {
        let test = Test::new(&[&text(1), "<html><body><p>One"]);
        let mut session = test.open().unwrap();
        let (from, to) = NEXT;
        let error = loop {
            match session.touch(from, to) {
                Ok(answer) => assert_eq!(answer, Answer::Page),
                Err(error) => break error,
            }
        };
        assert!(matches!(error, Error::Xml { .. }));
        assert_eq!(session.item(), 0);
    }

    /// The pages of the book, turned one by one from the first.
    fn turn_pages(session: &mut Session) -> Vec<(usize, usize, bool)> {
        let mut pages = Vec::new();
        loop {
            let status = session.status();
            pages.push((status.page, status.pages, status.is_exact));
            if session.swipe(NEXT) == Answer::Nothing {
                return pages;
            }
        }
    }

    #[test]
    fn work_counts_the_pages_of_the_book() {
        // The damaged file and the one without text have no pages.
        let damaged = "<html><body><p>One";
        let test = Test::new(&[&text(9), "<html/>", &text(20), damaged]);
        let mut session = test.open().unwrap();
        assert!(session.work(&mut || false));
        let total = session.status().pages;
        for page in 1..=total {
            let status = session.status();
            let numbers = (status.page, status.pages, status.is_exact);
            assert_eq!(numbers, (page, total, true));
            assert_eq!(status.share == 1.0, page == total);
            if page < total {
                session.swipe(NEXT);
            }
        }
        assert!(session.item() == 2 && !session.reader.turn(Turn::Next));
    }

    #[test]
    fn page_numbers_are_estimates_before_all_files_are_counted() {
        let files = [text(20), text(20), text(20)];
        let test = Test::new(&files.each_ref().map(String::as_str));
        // Taller pages than in other tests: on five lines, the pages that end
        // early make the estimate from the first one too rough.
        let mut settings = Settings::default();
        (settings.screen.width, settings.screen.height) = (400, 600);
        let mut session = test.open_as_is(settings).unwrap();
        let estimates = turn_pages(&mut session);
        assert!(estimates.iter().all(|&(_, _, is_exact)| !is_exact));
        session.work(&mut || false);
        let total = session.status().pages;
        for (number, (page, pages, _)) in estimates.into_iter().enumerate() {
            assert!(page.abs_diff(number + 1) * 10 < total, "{page}");
            assert!(pages.abs_diff(total) * 10 < total, "{pages}");
        }
    }

    #[test]
    fn work_stops_when_something_waits_and_goes_on_later() {
        let test = Test::new(&[&text(9), &text(9)]);
        let mut session = test.open().unwrap();
        assert!(!session.work(&mut || true));
        // The user turns pages between the parts, also into the next file.
        let mut parts = 0;
        loop {
            let mut steps = 0;
            let mut waiting = || {
                steps += 1;
                steps > 2
            };
            if session.work(&mut waiting) {
                break;
            }
            parts += 1;
            session.swipe(if parts % 9 < 6 { NEXT } else { PREVIOUS });
        }
        assert!(parts > 5);
        while session.swipe(PREVIOUS) != Answer::Nothing {}
        let mut whole = test.open().unwrap();
        whole.work(&mut || false);
        assert_eq!(turn_pages(&mut session), turn_pages(&mut whole));
    }

    #[test]
    fn page_numbers_are_exact_at_once_with_a_cache() {
        let test = Test::new(&[&text(9), "<html/>", &text(20)]);
        let mut first = test.open().unwrap();
        while first.item() == 0 {
            first.swipe(NEXT);
        }
        first.swipe(NEXT);
        first.save().unwrap();
        assert!(!test.folder.join("cache").exists(), "nothing is complete");
        first.work(&mut || false);
        first.save().unwrap();

        let mut second = test.open().unwrap();
        assert!(second.status().is_exact);
        assert_eq!(second.status(), first.status());
        assert_eq!(second.page(), first.page());
        assert_eq!(second.swipe(PREVIOUS), first.swipe(PREVIOUS));
        assert_eq!(second.page(), first.page());
        while second.swipe(PREVIOUS) != Answer::Nothing {}
        while first.swipe(PREVIOUS) != Answer::Nothing {}
        assert_eq!(turn_pages(&mut second), turn_pages(&mut first));
    }

    #[test]
    fn the_cache_keeps_the_two_latest_looks() {
        let test = Test::new(&[&text(9)]);
        let known = |size| test.open_at(size).unwrap().status().is_exact;
        test.save_at(30);
        test.save_at(40);
        assert_eq!([30, 40, 50].map(known), [true, true, false]);
        test.save_at(30);
        test.save_at(50);
        assert_eq!([30, 40, 50].map(known), [true, false, true]);
    }

    #[test]
    fn writes_the_cache_only_if_it_is_new() {
        let test = Test::new(&[&text(9)]);
        test.save_at(30);
        let cache = test.folder.join("cache");
        let files = || std::fs::read_dir(&cache).map_or(0, |files| files.count());
        assert_eq!(files(), 1);
        std::fs::remove_dir_all(&cache).unwrap();
        test.save_at(30);
        assert_eq!(files(), 1);

        let mut session = test.open_at(30).unwrap();
        std::fs::remove_dir_all(&cache).unwrap();
        session.work(&mut || false);
        session.swipe(NEXT);
        session.save().unwrap();
        assert_eq!(files(), 0);
    }

    /// A file with a link in its first line.
    pub fn linked(target: &str) -> String {
        format!("<html><body><p><a href='{target}'>go</a></p></body></html>")
    }

    /// A file with an element `x` after some paragraphs, which has `inside`.
    pub fn anchored(inside: &str) -> String {
        let (before, after) = (text(9), text(3));
        let after = after.strip_prefix("<html><body>").unwrap();
        let target = format!("<p id='x'>{inside}</p>{after}");
        before.replace("</body></html>", &target)
    }

    /// The position of that element.
    const ANCHOR: usize = 9 * 107;

    /// Whether the page shows the position.
    fn shows(session: &mut Session, position: usize) -> bool {
        let here = session.reader.place();
        let is_before = here.position <= position;
        let is_last = !session.reader.turn(Turn::Next);
        let is_after = is_last || session.reader.place().position > position;
        if !is_last {
            session.reader.turn(Turn::Previous);
        }
        is_before && is_after
    }

    #[test]
    fn follows_links_to_anchors_in_this_and_other_files() {
        let test = Test::new(&[&linked("1#x"), &anchored("<a href='#x'>here</a>")]);
        let mut session = test.open().unwrap();
        let link = session.first_link();
        assert_eq!(session.follow(&link), Answer::Page);
        assert_eq!(session.item(), 1);
        assert!(shows(&mut session, ANCHOR));

        // A link to the page that is shown changes nothing.
        let link = session.first_link();
        assert_eq!(session.follow(&link), Answer::Nothing);
        session.swipe(PREVIOUS);
        session.swipe(NEXT);
        assert_eq!(session.back(), Answer::Page);
        assert_eq!(session.reader.place(), Place::new(0, 0));
        assert!(!session.can_go_back());
    }

    #[test]
    fn follows_a_link_within_a_file() {
        let file = anchored("end").replacen("<p>", "<p><a href='#x'>go</a> ", 1);
        let test = Test::new(&[&file]);
        let mut session = test.open().unwrap();
        let link = session.first_link();
        assert_eq!(session.follow(&link), Answer::Page);
        assert!(shows(&mut session, ANCHOR + "go".len()));
        assert_eq!(session.back(), Answer::Page);
        assert_eq!(session.reader.place(), Place::new(0, 0));
    }

    #[test]
    fn a_link_to_a_missing_anchor_opens_the_start_of_its_file() {
        let test = Test::new(&[&linked("1#gone"), &anchored("x")]);
        let mut session = test.open().unwrap();
        let link = session.first_link();
        assert_eq!(session.follow(&link), Answer::Page);
        assert_eq!(session.reader.place(), Place::new(1, 0));
    }

    /// A book whose guide names where reading starts.
    fn starting(files: &[&str], start: &str) -> Test {
        let guide = format!("<reference type='text' href='{start}'/>");
        Test::of(TestEpub::guided(files, &guide, "<html/>"))
    }

    #[test]
    fn a_new_book_opens_at_its_start_of_reading() {
        // The first file is damaged, so that reading it would be an error.
        let test = starting(&["<html>", &text(9), &text(9)], "1");
        let mut session = test.open().unwrap();
        assert_eq!(session.reader.place(), Place::new(1, 0));
        assert!(!session.can_go_back());
        session.save().unwrap();
        assert!(!test.places.exists());
    }

    #[test]
    fn a_new_book_opens_at_the_anchor_of_its_start() {
        for (start, item, position) in [("0#x", 0, ANCHOR), ("1#x", 1, ANCHOR), ("1#gone", 1, 0)] {
            let test = starting(&[&anchored("x"), &anchored("x")], start);
            let mut session = test.open().unwrap();
            assert_eq!(session.item(), item);
            assert!(shows(&mut session, position), "{start}");
        }
    }

    #[test]
    fn pages_before_the_start_can_be_turned_to_and_saved() {
        let cover = "<html><body><p>Cover</p></body></html>";
        let test = starting(&[cover, &text(9)], "1");
        let mut session = test.open().unwrap();
        assert_eq!(session.swipe(PREVIOUS), Answer::Page);
        assert_eq!(session.reader.place(), Place::new(0, 0));
        session.save().unwrap();
        assert_eq!(test.open().unwrap().item(), 0);
    }

    #[test]
    fn a_start_that_cannot_be_shown_is_ignored() {
        // Not in the reading order, in it but damaged, and without text.
        for start in ["nav", "1", "2"] {
            let test = starting(&[&text(1), "<html>", "<html/>", &text(9)], start);
            let session = test.open().unwrap();
            assert_eq!(session.reader.place(), Place::new(0, 0), "{start}");
        }
    }

    #[test]
    fn a_start_after_more_than_half_of_the_book_is_ignored() {
        // More than half, exactly half and less.
        for (before, item) in [(9, 0), (8, 1), (7, 1)] {
            let test = starting(&[&text(before), &text(8)], "1");
            assert_eq!(test.open().unwrap().item(), item, "{before}");
        }
    }

    #[test]
    fn the_landmarks_win_over_the_guide() {
        let nav = "<html xmlns:epub='http://www.idpf.org/2007/ops'><nav epub:type='landmarks'>
            <ol><li><a epub:type='bodymatter' href='2'>Start</a></li></ol></nav></html>";
        let guide = "<reference type='text' href='1'/>";
        let files: &[&str] = &[&text(1), &text(1), &text(9)];
        let test = Test::of(TestEpub::guided(files, guide, nav));
        assert_eq!(test.open().unwrap().item(), 2);
    }

    #[test]
    fn a_saved_place_wins_over_the_start() {
        let test = starting(&[&text(1), &text(9)], "1");
        let book = test.epub.path.to_str().unwrap();
        // The book no longer has the last file.
        for (saved, opened) in [(0, 0), (1, 1), (9, 0)] {
            places::write(&test.places, book, Place::new(saved, 0)).unwrap();
            let session = test.open().unwrap();
            assert_eq!(session.reader.place(), Place::new(opened, 0));
        }
    }

    #[test]
    fn a_change_of_size_does_not_jump_to_a_place_in_a_file_that_is_gone() {
        let test = Test::new(&[&text(30)]);
        let book = test.epub.path.to_str().unwrap();
        places::write(&test.places, book, Place::new(9, 500)).unwrap();
        let mut session = test.open().unwrap();
        session.change(resized(&session, 48), None);
        assert_eq!(session.reader.place(), Place::new(0, 0));
    }

    #[test]
    fn a_place_that_cannot_be_written_keeps_nothing_else_from_the_save() {
        let test = Test::new(&[&text(60)]);
        let mut session = test.open().unwrap();
        session.work(&mut || false);
        session.swipe(NEXT);
        // A folder is where the file should be.
        std::fs::create_dir(&test.places).unwrap();
        assert!(session.save().is_err());
        assert!(test.open().unwrap().status().is_exact);
    }

    #[test]
    fn the_time_stops_at_a_save_until_the_device_prepares_pages() {
        let test = Test::new(&[&text(1)]);
        let mut session = test.open().unwrap();
        let hour = Duration::from_secs(3600);
        let runs = |session: &Session| session.time.time(SystemTime::now() + hour) >= hour;
        assert!(runs(&session));
        session.save().unwrap();
        assert!(!runs(&session));
        session.prepare_page();
        assert!(runs(&session));
    }

    /// A picture on a page of its own between a paragraph and a heading, with
    /// an element `y` before it and `x` after it.
    const PICTURED: &str = "<html><body><p>before</p>
        <div id='y' style='page-break-before: always'><img src='p'/></div>
        <h2 id='x' style='page-break-before: always'>Title</h2></body></html>";

    #[test]
    fn an_anchor_behind_a_picture_opens_the_page_after_it() {
        for (target, page) in [("1#y", 3), ("1#x", 4)] {
            let test = Test::new(&[&linked(target), PICTURED]);
            let mut session = test.open().unwrap();
            let link = session.first_link();
            assert_eq!(session.follow(&link), Answer::Page);
            session.work(&mut || false);
            assert_eq!(session.status().page, page, "{target}");
        }
    }

    #[test]
    fn a_link_to_a_picture_at_the_bottom_of_a_page_opens_that_page() {
        // The text after the picture or rule starts a page of its own. A rule
        // at the bottom of a page is not what a link means.
        let targets = [("<div id='x'><img src='p'/></div>", 0), ("<hr id='x'/>", 1)];
        for (target, position) in targets {
            let after = "<p style='page-break-before: always'>after</p>";
            let file = format!("<html><body><p>a</p>{target}{after}</body></html>");
            let test = Test::new(&[&linked("1#x"), &file]);
            let mut session = test.open().unwrap();
            let link = session.first_link();
            assert_eq!(session.follow(&link), Answer::Page);
            assert_eq!(session.reader.place().position, position, "{target}");
        }
    }

    #[test]
    fn a_chapter_behind_a_picture_opens_the_page_with_its_heading() {
        let test = Test::new(&["<html><body><h1>One</h1></body></html>", PICTURED]);
        let mut session = test.open().unwrap();
        session.work(&mut || false);
        let second = session.chapters()[1].place;
        session.go_to(second);
        assert_eq!(session.status().page, 4);
        assert_eq!(session.page_of(second), Some(4));
    }

    /// A paragraph that ends in pages of blank lines, and a heading.
    fn blank_pages() -> String {
        let breaks = "<br/>".repeat(12);
        let heading = "<h2 style='page-break-before: always'>Two</h2>";
        format!("<html><body><p>one{breaks}</p>{heading}</body></html>")
    }

    #[test]
    fn the_page_of_a_place_is_the_one_that_a_jump_to_it_shows() {
        for file in [PICTURED, &blank_pages()] {
            let test = Test::new(&[file]);
            let mut session = test.open().unwrap();
            session.work(&mut || false);
            for page in 1..=session.status().pages {
                session.go_to_page(page);
                let place = session.reader.place();
                let number = session.page_of(place);
                session.go_to_page(1);
                session.go_to(place);
                assert_eq!(number, Some(session.status().page), "{page}");
            }
        }
    }

    #[test]
    fn a_chapter_has_the_number_of_the_page_that_a_jump_to_it_opens() {
        // A picture at the bottom of a page starts its chapter there. A rule
        // there does not, and the chapter starts on the page after it.
        let targets = [("<div id='x'><img src='p'/></div>", 1), ("<hr id='x'/>", 2)];
        for (target, page) in targets {
            let after = "<p style='page-break-before: always'>after</p>";
            let file = format!("<html><body><p>a</p>{target}{after}</body></html>");
            let entry = |title, target| {
                format!(
                    "<navPoint><navLabel><text>{title}</text></navLabel>
                    <content src='{target}'/></navPoint>"
                )
            };
            let (one, two) = (entry("One", "0"), entry("Two", "0#x"));
            let ncx = format!("<ncx><navMap>{one}{two}</navMap></ncx>");
            let epub = TestEpub::book(
                r#"<item id="a" href="0"/><item id="ncx" href="ncx"/>"#,
                r#"<itemref idref="a"/>"#,
                &[("OEBPS/0", &file), ("OEBPS/ncx", &ncx)],
            );
            let test = Test::of(epub);
            let mut session = test.open().unwrap();
            session.work(&mut || false);
            let chapter = session.chapters()[1].place;
            assert_eq!(session.page_of(chapter), Some(page), "{target}");
            session.go_to(chapter);
            assert_eq!(session.status().page, page, "{target}");
            assert_eq!(session.current_chapter(), Some(1), "{target}");
        }
    }

    #[test]
    fn a_jump_between_two_pages_with_the_same_place_is_a_jump() {
        let test = Test::new(&[&blank_pages()]);
        let mut session = test.open().unwrap();
        session.work(&mut || false);
        let last = session.status().pages;
        session.go_to_page(last);
        let place = session.reader.place();
        assert_eq!(session.go_to_page(last - 1), Answer::Page);
        assert_eq!(session.reader.place(), place);
        assert_eq!(session.status().page, last - 1);
        assert_eq!(session.back(), Answer::Page);
        assert_eq!(session.status().page, last);
    }

    #[test]
    fn a_link_that_leads_nowhere_keeps_the_page() {
        // A missing file, one without text and a damaged one.
        let damaged = "<html><body><p>One";
        for target in ["gone", "1", "2"] {
            let test = Test::new(&[&linked(target), "<html/>", damaged]);
            let mut session = test.open().unwrap();
            let page = session.page().to_vec();
            let link = session.first_link();
            assert_eq!(session.follow(&link), Answer::Nothing, "{target}");
            assert_eq!(session.page(), page);
            assert!(!session.can_go_back());
        }
    }

    #[test]
    fn goes_back_over_several_jumps_also_at_another_size() {
        let second = anchored("<a href='2#x'>on</a>");
        let test = Test::new(&[&linked("1#x"), &second, &anchored("end")]);
        let mut session = test.open().unwrap();
        let link = session.first_link();
        session.follow(&link);
        // Where the first jump led, which is not where its page starts.
        let middle = session.place();
        assert_eq!(middle, Place::new(1, ANCHOR));
        let link = session.first_link();
        assert_eq!(session.follow(&link), Answer::Page);
        assert!(session.item() == 2 && shows(&mut session, ANCHOR));

        session.change(resized(&session, 48), None);
        assert_eq!(session.back(), Answer::Page);
        assert_eq!(session.item(), 1);
        assert!(shows(&mut session, middle.position));
        assert_eq!(session.back(), Answer::Page);
        assert_eq!(session.reader.place(), Place::new(0, 0));
        assert_eq!(session.back(), Answer::Nothing);
    }

    fn resized(session: &Session, size: u16) -> Settings {
        Settings {
            size,
            ..session.reader.settings()
        }
    }

    #[test]
    fn several_changes_and_back_show_the_same_page_at_the_same_place() {
        let test = Test::new(&[&text(90)]);
        let mut session = test.open().unwrap();
        for _ in 0..3 {
            session.swipe(NEXT);
        }
        let (place, page) = (session.reader.place(), session.page().to_vec());
        let first = session.reader.settings().size;
        // Each of these starts its page elsewhere.
        for size in [40, 44, 50, 30, 46, first] {
            session.change(resized(&session, size), None);
            assert!(session.reader.place().position <= place.position, "{size}");
        }
        assert_eq!(session.reader.place(), place);
        assert_eq!(session.page(), page);
        session.save().unwrap();
        assert_eq!(test.open().unwrap().page(), page);
    }

    #[test]
    fn a_change_does_not_move_the_saved_place() {
        let test = Test::new(&[&text(90)]);
        let mut session = test.open().unwrap();
        for _ in 0..3 {
            session.swipe(NEXT);
        }
        session.save().unwrap();
        let saved = std::fs::read(&test.places).unwrap();
        session.change(resized(&session, 50), None);
        session.save().unwrap();
        assert_eq!(std::fs::read(&test.places).unwrap(), saved);
        // Also when the book is opened in the new look, and changed back.
        let mut session = test.open_at(50).unwrap();
        session.change(resized(&session, 38), None);
        session.save().unwrap();
        assert_eq!(std::fs::read(&test.places).unwrap(), saved);
    }

    #[test]
    fn a_turn_after_a_change_is_saved() {
        let test = Test::new(&[&text(90)]);
        let mut session = test.open().unwrap();
        session.swipe(NEXT);
        session.change(resized(&session, 50), None);
        session.swipe(NEXT);
        let place = session.reader.place();
        session.change(resized(&session, 30), None);
        session.save().unwrap();
        assert_eq!(places::read(&test.places, &session.book), Some(place));
    }

    #[test]
    fn back_goes_to_where_a_jump_started_also_after_changes() {
        let test = Test::new(&[&text(90), &text(9)]);
        let mut session = test.open().unwrap();
        for _ in 0..3 {
            session.swipe(NEXT);
        }
        let (place, page) = (session.reader.place(), session.page().to_vec());
        session.change(resized(&session, 50), None);
        session.go_to(Place::new(1, 0));
        session.change(resized(&session, 38), None);
        session.back();
        assert_eq!(session.page(), page);
        session.change(resized(&session, 46), None);
        session.change(resized(&session, 38), None);
        assert_eq!(session.reader.place(), place);
        session.save().unwrap();
        assert_eq!(places::read(&test.places, &session.book), Some(place));
    }

    #[test]
    fn back_to_the_shown_page_also_goes_to_where_the_jump_started() {
        let test = Test::new(&[&text(90)]);
        let mut session = test.open().unwrap();
        session.work(&mut || false);
        let page = session.page().to_vec();
        assert_ne!(session.go_to_page(2), Answer::Nothing);
        // Its first page now reaches past where the second one started.
        session.change(resized(&session, 24), None);
        session.back();
        assert!(!session.can_go_back());
        assert_eq!(session.place(), Place::new(0, 0));
        session.change(resized(&session, 38), None);
        assert_eq!(session.page(), page);
    }

    #[test]
    fn a_jump_by_a_link_keeps_its_target_in_other_looks_until_a_turn() {
        // A rule has the position of the text after it, like a picture.
        let ruled = anchored("end").replace("<p id='x'>", "<hr/><p id='x'>");
        for (file, pictures) in [(anchored("end"), 0), (ruled, 1)] {
            let target = Place {
                pictures,
                ..Place::new(1, ANCHOR)
            };
            let test = Test::new(&[&linked("1#x"), &file]);
            let mut session = test.open().unwrap();
            let link = session.first_link();
            assert_eq!(session.follow(&link), Answer::Page);
            assert!(session.reader.place() < target, "it is inside of a page");
            session.save().unwrap();
            assert_eq!(places::read(&test.places, &session.book), Some(target));
            for size in [40, 44, 50, 30, 46, 24] {
                session.change(resized(&session, size), None);
                assert!(session.reader.shows(target), "{size}");
            }
            session.swipe(NEXT);
            assert_eq!(session.place(), session.reader.place());
        }
    }

    #[test]
    fn the_number_of_the_shown_page_does_not_move_the_place() {
        let test = Test::new(&[&text(90)]);
        let mut session = test.open().unwrap();
        session.work(&mut || false);
        let target = Place::new(0, 1000);
        session.go_to(target);
        assert!(session.reader.place() < target, "it is inside of a page");
        let page = session.status().page;
        assert_eq!(session.go_to_page(page), Answer::Nothing);
        assert_eq!(session.place(), target);
        assert_eq!(session.go_to_page(page + 1), Answer::Page);
        assert_eq!(session.place(), session.reader.place());
    }

    #[test]
    fn a_change_is_written_once_its_page_is_drawn_and_a_turn_writes_nothing() {
        let test = Test::new(&[&text(90)]);
        let mut session = test.open().unwrap();
        test.keep_choices(&mut session);
        session.page();
        session.save().unwrap();
        assert!(!test.choices().exists(), "nothing was changed");

        session.change(resized(&session, 50), None);
        assert!(!test.choices().exists(), "the page is not drawn");
        session.page();
        let written = std::fs::read_to_string(test.choices()).unwrap();
        assert_eq!(
            written,
            "font = Amaron\nsize pt = 12\nthickness = 1\nline spacing = 125\nmargins = 24\n\
             full refresh = 6\nalignment = left\nhyphenation = on\nprogress box = on\n"
        );

        std::fs::remove_file(test.choices()).unwrap();
        session.swipe(NEXT);
        session.page();
        session.save().unwrap();
        assert!(!test.choices().exists());
    }

    #[test]
    #[cfg_attr(
        not(debug_assertions),
        ignore = "the panic comes from an overflow check"
    )]
    fn a_look_that_crashes_the_drawing_is_not_kept() {
        let test = Test::new(&[&text(9)]);
        let mut session = test.open().unwrap();
        test.keep_choices(&mut session);
        // The text can be laid out in this look, but the progress box does not
        // fit above the bottom margin, so that drawing it panics.
        let settings = Settings {
            margins: Margins {
                top: 0,
                right: 24,
                bottom: 290,
                left: 24,
            },
            strip: 1,
            ..session.reader.settings()
        };
        session.change(settings, None);
        let drawing = catch_unwind(AssertUnwindSafe(|| session.page().len()));
        assert!(drawing.is_err(), "the look has to crash the drawing");
        assert!(!test.choices().exists());
    }

    #[test]
    fn a_choice_of_the_font_already_shown_is_kept() {
        let test = Test::new(&[&text(9)]);
        // Shown in another family than the one that the file has.
        let mut session = test.open_in(1).unwrap();
        test.keep_choices(&mut session);
        let shown = session.font().to_owned();
        assert_ne!(shown, "Amaron");
        assert!(session.choose_font(&shown));
        session.save().unwrap();
        let written = std::fs::read_to_string(test.choices()).unwrap_or_default();
        assert!(
            written.starts_with(&format!("font = {shown}\n")),
            "{written:?}"
        );
    }

    #[test]
    fn a_change_that_cannot_be_written_is_tried_again() {
        let test = Test::new(&[&text(9)]);
        let mut session = test.open().unwrap();
        test.keep_choices(&mut session);
        // A folder is where the file should be.
        std::fs::create_dir(test.choices()).unwrap();
        session.change(resized(&session, 50), None);
        session.page();
        assert!(session.save().is_err());
        std::fs::remove_dir(test.choices()).unwrap();
        session.save().unwrap();
        assert!(test.choices().is_file());
    }

    #[test]
    fn the_way_back_has_the_last_ten_jumps() {
        let test = Test::new(&[&text(1), &text(1)]);
        let mut session = test.open().unwrap();
        for jump in 1..=13 {
            assert_ne!(session.go_to(Place::new(jump % 2, 0)), Answer::Nothing);
        }
        let mut steps = 0;
        while session.back() != Answer::Nothing {
            steps += 1;
        }
        assert_eq!((steps, session.item()), (10, 1));
    }

    #[test]
    fn the_place_after_a_jump_is_saved() {
        let test = Test::new(&[&text(1), &text(9)]);
        let mut session = test.open().unwrap();
        session.go_to(Place::new(1, 500));
        let page = session.page().to_vec();
        session.save().unwrap();
        assert_eq!(test.open().unwrap().page(), page);
    }

    #[test]
    fn goes_to_a_chapter_and_knows_its_page() {
        let chapter = |title: &str| {
            let text = text(5);
            text.replace("<body>", &format!("<body><h1>{title}</h1>"))
        };
        let files = [chapter("One"), chapter("Two"), chapter("Three")];
        let test = Test::new(&files.each_ref().map(String::as_str));
        let mut session = test.open().unwrap();
        assert!(session.chapters().is_empty());
        assert_eq!(session.page_of(Place::new(1, 0)), None);
        session.work(&mut || false);
        let places: Vec<_> = session.chapters().iter().map(|c| c.place).collect();
        assert_eq!(places.len(), 3);
        for (number, place) in places.into_iter().enumerate().rev() {
            session.go_to(place);
            assert_eq!(session.current_chapter(), Some(number));
            assert_eq!(session.page_of(place), Some(session.status().page));
        }
    }

    #[test]
    fn goes_to_a_page_once_the_pages_are_counted() {
        let test = Test::new(&[&text(9), "<html/>", &text(5)]);
        let mut session = test.open().unwrap();
        assert_eq!(session.go_to_page(2), Answer::Nothing);
        session.work(&mut || false);
        let total = session.status().pages;
        for page in (1..=total).rev() {
            session.go_to_page(page);
            assert_eq!(session.status().page, page);
            let place = session.reader.place();
            assert_eq!(session.page_of(place), Some(page));
        }
        for page in [0, total + 1] {
            assert_eq!(session.go_to_page(page), Answer::Nothing);
        }
        assert_eq!(session.back(), Answer::Page);
        assert_eq!(session.status().page, 2);
    }

    #[test]
    fn a_note_comes_with_only_its_own_blocks() {
        let notes = "<html><body><p id='n'><a href='0'>1</a> The note.</p>
            <p id='m'><a href='0'>2</a> Another.</p></body></html>";
        let test = Test::new(&[&linked("1#n").replace(">go<", "><sup>1</sup><"), notes]);
        let mut session = test.open().unwrap();
        let link = session.first_link();
        let note = session.note(&link).unwrap();
        assert_eq!(note.blocks.len(), 1);
        // Also from the file that is open.
        let same = "<html><body><p>Text<a href='#n'><sup>1</sup></a></p>
            <p id='n'><a href='#a'>1</a> The note.</p></body></html>";
        let test = Test::new(&[same]);
        let mut session = test.open().unwrap();
        let link = session.first_link();
        assert_eq!(session.note(&link).unwrap().blocks.len(), 1);
        let test = Test::new(&[&linked("1#n"), notes]);
        let mut session = test.open().unwrap();
        let link = session.first_link();
        assert!(session.note(&link).is_none(), "its label is a word");
    }

    #[test]
    fn a_mark_that_points_back_to_another_file_is_followed_and_no_note() {
        let notes = "<html><body><p id='n'>The note.</p></body></html>";
        let mark = linked("0#n").replace(">go<", "><sup>1</sup><");
        let test = Test::new(&[notes, &mark]);
        let mut session = test.open().unwrap();
        session.go_to(Place::new(1, 0));
        let link = session.first_link();
        assert!(session.note(&link).is_none());
        assert_eq!(session.follow(&link), Answer::Page);
        assert_eq!(session.reader.place(), Place::new(0, 0));
    }

    #[test]
    fn a_swipe_in_a_panel_goes_mostly_sideways() {
        let test = Test::new(&[&text(9)]);
        let mut session = open(&test);
        session.touch((500, 300), (500, 300)).unwrap(); // Opens the menu.
        let gesture = |to| session.gesture((500, 700), to);
        assert_eq!(gesture((400, 700)), Gesture::Swipe(Turn::Next));
        assert_eq!(gesture((600, 780)), Gesture::Swipe(Turn::Previous));
        assert_eq!(gesture((401, 700)), Gesture::Tap((500, 700)));
        assert_eq!(gesture((400, 800)), Gesture::Upright(Turn::Previous));
        assert_eq!(gesture((400, 850)), Gesture::Upright(Turn::Previous));
        assert_eq!(gesture((400, 550)), Gesture::Upright(Turn::Next));
    }
}
