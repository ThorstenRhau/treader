//! Shows one spine file of a book, page by page, with the pages before and
//! after the current one drawn in advance. Reads the other files in the
//! background, in small steps, to know the pages and chapters of the book.

use std::io;
use std::path::Path;

use crate::blocks::{Content, Section};
use crate::cache::{self, Looks};
use crate::chapters::Finder;
use crate::draw::{GrayImage, Painter};
use crate::epub::{Book, Link};
use crate::index::{Index, PageTable};
use crate::layout::{Area, Layout, MainStyle, Page, PageLink};
use crate::search::{Found, Match, Search};
use crate::settings::{Screen, Settings};
use crate::text::{Family, Shaper, built_in};
use crate::ui::definition::Definition;
use crate::ui::note::Note;
use crate::ui::{self, Canvas, progress};
use crate::{Error, embedded, links};

/// The place of the current page among the images.
const CURRENT: usize = 1;
/// The page tables of this many looks are kept.
const LOOKS: usize = 2;

pub struct Reader {
    book: Book,
    index: Index,
    /// None when the index is complete.
    finder: Option<Finder>,
    table: PageTable,
    /// The tables of looks before this one, the latest first.
    older_looks: Looks,
    /// The looks in the book's cache.
    saved_looks: Vec<u64>,
    /// Whether a file counts as empty that could be read another time.
    may_work_again: bool,
    /// Another file that is being laid out for the table, and its number.
    background: Option<(usize, Layout)>,
    /// The shares of the book before the pages where chapters start. None until
    /// a page is drawn after the pages were counted.
    marks: Option<Vec<f32>>,
    settings: Settings,
    shaper: Shaper,
    painter: Painter,
    /// The number of the spine file that is laid out.
    item: usize,
    layout: Layout,
    page: usize,
    /// The previous, the current and the next page.
    images: [PageImage; 3],
    /// Why the fonts of the book cannot be read, until it is taken.
    problem: Option<String>,
}

struct PageImage {
    /// None if the image does not show a page of the current layout.
    page: Option<usize>,
    /// Whether its progress box was drawn after the pages were counted.
    is_exact: bool,
    image: GrayImage,
}

/// The most characters of the first words of a page, more than a row of a list
/// has room for.
const FIRST_WORDS: usize = 90;

/// A place in a book, as it will be saved.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    /// The number of the spine file, counted from 0.
    pub item: usize,
    /// The number of characters before it in the file, without white space.
    pub position: usize,
    /// The number of pictures and rules between that character and the place.
    pub pictures: usize,
}

impl Place {
    /// The first place with this position.
    pub fn new(item: usize, position: usize) -> Self {
        Place {
            item,
            position,
            pictures: 0,
        }
    }
}

/// Where the current page is in the book.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Status {
    /// Counted from 1.
    pub page: usize,
    /// The number of pages in the book.
    pub pages: usize,
    /// Whether the two numbers are counted. Until then they are estimates.
    pub is_exact: bool,
    /// The share of the book up to the end of the page, from 0 to 1.
    pub share: f64,
}

impl Status {
    /// Rounded down, so that only the last page has 100. The numbers of the pages
    /// give it exactly: 100 times a share of 0.29 is a little less than 29.
    pub fn percent(&self) -> usize {
        match self.is_exact {
            true => self.page * 100 / self.pages,
            false => (self.share * 100.0) as usize,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Next,
    Previous,
}

impl Reader {
    /// Lays out the file with the place as far as its page. If there is no text
    /// there, because it is the beginning or another edition of the book, this
    /// opens the first file with text. Nothing is drawn yet.
    pub fn open(path: &Path, place: Place, settings: Settings) -> Result<Self, Error> {
        Self::open_with(path, place, settings, built_in(), None)
    }

    /// Like [`open`](Self::open), with other families than the built-in ones,
    /// where `settings.family` is one of them, and with the file in which
    /// [`save_cache`](Self::save_cache) may have left what is known about the
    /// book. With `settings.book_fonts`, the fonts of the book are read too.
    ///
    /// Without a place, this opens the [`opening`](Book::opening) of the book.
    /// If there is none, or it cannot be shown, it opens the first page.
    pub fn open_with(
        path: &Path,
        place: impl Into<Option<Place>>,
        mut settings: Settings,
        mut families: Vec<Family>,
        cache: Option<&Path>,
    ) -> Result<Self, Error> {
        let book = Book::open(path)?;
        let files = book.spine.len();
        let problem = add_book_fonts(&book, &mut families, &mut settings);
        let shaper = Shaper::new(families, &book.language).with_user(settings.family);
        let (index, finder, mut looks) = match cache.and_then(|file| cache::read(file, book.hash()))
        {
            Some((index, looks)) => (index, None, looks),
            None => (Index::new(&book), Some(Finder::new(&book)), Looks::new()),
        };
        let saved_looks = looks.iter().map(|(look, _)| *look).collect();
        let blank = || PageImage {
            page: None,
            is_exact: false,
            image: GrayImage::new(settings.screen),
        };
        let mut reader = Reader {
            finder,
            table: take_table(&mut looks, cache::look(settings, &shaper), files),
            older_looks: looks,
            saved_looks,
            may_work_again: false,
            background: None,
            marks: None,
            settings,
            shaper,
            painter: Painter::default(),
            // No file is open yet.
            item: files,
            layout: Layout::new(Section::default(), index.main, settings),
            page: 0,
            images: [blank(), blank(), blank()],
            problem,
            book,
            index,
        };
        let place = place.into();
        if place.is_none()
            && let Some(link) = reader.book.opening().cloned()
            && matches!(reader.follow(&link), Ok(Some(_)))
        {
            return Ok(reader);
        }
        let starts = (0..files).map(|item| Place::new(item, 0));
        for place in place.into_iter().chain(starts) {
            match reader.go_to(place) {
                Err(Error::NoText) => {}
                result => return result.map(|()| reader),
            }
        }
        Err(Error::NoText)
    }

    /// Goes to another place, maybe in another file, and keeps the shaped
    /// words and drawn glyphs. Nothing is drawn yet, and after an error the
    /// page is the same as before.
    pub fn go_to(&mut self, place: Place) -> Result<(), Error> {
        self.show(place.item, |layout, shaper| page_at(layout, place, shaper))
    }

    /// Goes to the target of a link and returns its place. An anchor that the
    /// file lacks stands for its start. None if the book has no such file.
    pub fn follow(&mut self, link: &Link) -> Result<Option<Place>, Error> {
        let Some(item) = self.item_of(&link.path) else {
            return Ok(None);
        };
        let mut place = Place::new(item, 0);
        self.show(item, |layout, shaper| {
            let anchor = link.anchor.as_deref().and_then(|id| layout.anchor(id));
            if let Some(anchor) = anchor {
                (place.position, place.pictures) = (anchor.position, anchor.pictures);
            }
            page_at(layout, place, shaper)
        })?;
        Ok(Some(place))
    }

    /// Goes to a page of the whole book, counted from 1. Returns false if there
    /// is none, or the pages are not counted yet.
    pub fn go_to_page(&mut self, page: usize) -> Result<bool, Error> {
        let file = self.table.is_complete().then(|| self.table.file_of(page));
        let Some((item, number)) = file.flatten() else {
            return Ok(false);
        };
        self.show(item, |layout, shaper| {
            while layout.page_count() <= number && layout.advance(shaper) {}
            (number < layout.page_count()).then_some(number)
        })?;
        Ok(true)
    }

    /// Shows the page of a spine file that `find` names. The file that is open
    /// is not read again and keeps its drawn pages, which know their numbers.
    fn show(
        &mut self,
        item: usize,
        find: impl FnOnce(&mut Layout, &mut Shaper) -> Option<usize>,
    ) -> Result<(), Error> {
        let mut other = None;
        if item != self.item {
            let started = self.background.take_if(|(file, _)| *file == item);
            other = Some(match started {
                Some((_, layout)) => layout,
                None => {
                    let file = self.book.spine.get(item).ok_or(Error::NoText)?;
                    let section = Section::read(&self.book, &file.path)?;
                    self.layout_of(item, section)
                }
            });
        }
        let layout = other.as_mut().unwrap_or(&mut self.layout);
        self.page = find(layout, &mut self.shaper).ok_or(Error::NoText)?;
        if let Some(layout) = other {
            self.layout = layout;
            self.item = item;
            self.forget_images();
        }
        Ok(())
    }

    /// Everything that is on the current page.
    pub(crate) fn shown_page(&mut self) -> Page {
        self.layout.page(self.page, &mut self.shaper)
    }

    /// The link of the current page nearest to a point of the screen, if one is
    /// near enough to be meant.
    pub fn link_at(&mut self, x: u16, y: u16) -> Option<PageLink> {
        self.shown_page().link_at(x, y).copied()
    }

    /// The word of the current page at a point of the screen, as a dictionary
    /// has it, and the area of the part of a line that was touched.
    pub fn word_at(&mut self, x: u16, y: u16) -> Option<(String, Area)> {
        let page = self.shown_page();
        let part = page.word_at(x, y)?;
        Some((self.layout.word(part)?, part.area))
    }

    /// Searches the whole book. None for words without a letter or digit.
    pub fn search(&self, words: &str) -> Option<Found> {
        Search::new(words).map(|search| search.run(&self.book))
    }

    /// Where the words of a match are on the current page. Empty if none are.
    pub fn areas_of(&mut self, found: &Match) -> Vec<Area> {
        match found.place.item == self.item {
            true => self.shown_page().areas_of(found.block, &found.range),
            false => Vec::new(),
        }
    }

    /// Where a link of the current page leads.
    pub fn target(&self, at: &PageLink) -> &Link {
        &self.layout.link(at).1.target
    }

    /// The note that a link of the current page leads to, as a section with
    /// only its blocks. None if it is an ordinary link.
    pub fn note(&self, at: &PageLink) -> Option<Section> {
        let (block, link) = self.layout.link(at);
        // Both checks come before the file is read, which takes time.
        if !links::is_mark(block, link) {
            return None;
        }
        let item = self.item_of(&link.target.path)?;
        // Notes come after their marks.
        if item < self.item {
            return None;
        }
        let read;
        let target = match item == self.item {
            true => self.layout.section(),
            false => {
                read = Section::read(&self.book, &self.book.spine[item].path).ok()?;
                &read
            }
        };
        let blocks = links::note(&self.book.spine, self.item, block, link, target)?;
        let mut note = Section {
            blocks: target.blocks[blocks].to_vec(),
            ..Section::default()
        };
        note.measure_pictures(&self.book);
        Some(note)
    }

    /// Lays out and draws a note for its panel.
    pub fn draw_note(&mut self, note: Section) -> Note {
        let main = MainStyle::of(&note.blocks);
        let (mut layout, is_cut) = self.lay_out(note, main, ui::note::settings);
        let screen = ui::note::settings(&self.settings, is_cut).screen;
        Note::new(self.draw_part(&mut layout, 0, screen), is_cut)
    }

    /// Lays out the definition of a word for its panel, with the look that the
    /// panel gives it, and draws its first part.
    pub fn define(&mut self, text: Section) -> Definition {
        let main = MainStyle::default();
        let (layout, _) = self.lay_out(text, main, ui::definition::settings);
        self.draw_definition(layout, 0)
    }

    /// Draws a part of a definition that [`define`](Self::define) has laid out.
    pub fn draw_definition(&mut self, mut layout: Layout, part: usize) -> Definition {
        // High enough for a part with or without the counter below it. The
        // image is cut off below its last line.
        let screen = ui::definition::settings(&self.settings, false).screen;
        let image = self.draw_part(&mut layout, part, screen);
        Definition::new(layout, part, image)
    }

    /// Lays out the text of a panel. `settings` gives the look for it from that
    /// of the book, first for a text that has room in the panel. One that has
    /// more than one page there is laid out again with the look for those, and
    /// true is returned.
    fn lay_out(
        &mut self,
        text: Section,
        main: MainStyle,
        settings: impl Fn(&Settings, bool) -> Settings,
    ) -> (Layout, bool) {
        let shaper = &mut self.shaper;
        let mut layout = Layout::new(text, main, settings(&self.settings, false));
        while layout.advance(shaper) {}
        let is_long = layout.page_count() > 1;
        if is_long {
            layout.restart(settings(&self.settings, true));
            while layout.advance(shaper) {}
        }
        (layout, is_long)
    }

    /// Draws a page of such a text on an image of its own.
    fn draw_part(&mut self, layout: &mut Layout, page: usize, screen: Screen) -> GrayImage {
        let mut image = GrayImage::new(screen);
        let (page, thickness) = (layout.page(page, &mut self.shaper), self.settings.thickness);
        let read = |path: &str| self.book.read(path).ok();
        self.painter
            .draw(&page, thickness, &mut self.shaper, read, &mut image);
        image
    }

    /// The number of the last chapter that starts on the page or before it, when
    /// it is known.
    pub fn current_chapter(&self) -> Option<usize> {
        let mut chapters = self.index.chapters.iter();
        chapters.rposition(|chapter| {
            let place = chapter.place;
            let page = || self.layout.page_with(place.position, place.pictures);
            place.item < self.item || place.item == self.item && page() <= self.page
        })
    }

    /// The number of the page with a place, counted from 1, once the pages are
    /// counted.
    pub fn page_of(&self, place: Place) -> Option<usize> {
        let is_known = self.table.is_complete() && place.item < self.item_count();
        is_known.then(|| {
            self.table
                .page_of(place.item, place.position, place.pictures)
        })
    }

    fn item_of(&self, path: &str) -> Option<usize> {
        self.book.spine.iter().position(|item| item.path == path)
    }

    /// Prepares the layout of a file, and notes what is in it.
    fn layout_of(&mut self, item: usize, mut section: Section) -> Layout {
        if let Some(finder) = &mut self.finder {
            finder.add(item, &section);
        }
        section.measure_pictures(&self.book);
        let mut layout = Layout::new(section, self.index.main, self.settings);
        if let Some(starts) = &self.table.0[item] {
            layout.use_page_starts(starts.clone());
        }
        layout
    }

    /// Does one small part of what can be done before the user needs it: draws
    /// a page beside the current one, reads a file or lays out a block. Returns
    /// false if there is nothing left to do.
    pub fn step(&mut self) -> bool {
        if self.prepare_page() {
            return true;
        }
        if self.table.0[self.item].is_none() {
            if !self.layout.advance(&mut self.shaper) {
                self.table.0[self.item] = Some(self.layout.page_starts().to_vec());
            }
            return true;
        }
        if let Some((item, layout)) = &mut self.background {
            if !layout.advance(&mut self.shaper) {
                self.table.0[*item] = Some(layout.page_starts().to_vec());
                self.background = None;
            }
            return true;
        }
        let files = self.item_count();
        let mut others = (1..files).map(|distance| (self.item + distance) % files);
        if let Some(item) = others.find(|&item| self.table.0[item].is_none()) {
            match Section::read(&self.book, &self.book.spine[item].path) {
                Ok(section) => self.background = Some((item, self.layout_of(item, section))),
                // It has no pages here. On the way there the user gets the
                // error, so it must not become the background layout.
                Err(error) => {
                    self.may_work_again |= may_work_again(&error);
                    if let Some(finder) = &mut self.finder {
                        finder.add(item, &Section::default());
                    }
                    self.table.0[item] = Some(Vec::new());
                }
            }
            return true;
        }
        if let Some(finder) = self.finder.take() {
            self.index.complete(finder);
        }
        false
    }

    /// Whether the chapters are known, also if there are none.
    pub fn knows_chapters(&self) -> bool {
        self.finder.is_none()
    }

    /// Whether the pages and chapters of the whole book are known.
    pub fn is_counted(&self) -> bool {
        self.finder.is_none() && self.table.is_complete()
    }

    /// Lays out the text again with other settings, as far as the page with
    /// the start of the current one. Nothing is drawn yet.
    pub fn change(&mut self, settings: Settings) {
        self.change_at(self.place(), settings, None);
    }

    /// Like [`change`](Self::change), but goes to the page with a place, and
    /// shapes with other families if they are given. `settings.family` is then
    /// one of them. `settings.book_fonts` can only change with other families,
    /// and is taken back if the fonts of the book cannot be read.
    pub fn change_at(
        &mut self,
        place: Place,
        mut settings: Settings,
        families: Option<Vec<Family>>,
    ) {
        // A change that moves no text, as of the thickness, keeps the page, the
        // layout and the count.
        let look = |settings| cache::look(settings, &self.shaper);
        if families.is_none() && look(settings) == look(self.settings) {
            self.settings = settings;
            self.forget_images();
            return;
        }
        // With the old fonts, which the look before was made with.
        self.older_looks = self.known_looks();
        if let Some(mut families) = families {
            self.problem = add_book_fonts(&self.book, &mut families, &mut settings);
            self.shaper = Shaper::new(families, &self.book.language).with_user(settings.family);
            // Its glyphs are those of the old fonts.
            self.painter = Painter::default();
            self.layout.forget_words();
        }
        let (look, files) = (cache::look(settings, &self.shaper), self.item_count());
        self.table = take_table(&mut self.older_looks, look, files);
        self.settings = settings;
        self.background = None;
        self.marks = None;
        self.layout.restart(settings);
        if let Some(starts) = &self.table.0[self.item] {
            self.layout.use_page_starts(starts.clone());
        }
        self.page = page_at(&mut self.layout, place, &mut self.shaper).unwrap_or(0);
        self.forget_images();
    }

    /// Writes what is known about the book for the next time, if that is
    /// complete and not in the file yet. Not after a read that may work again,
    /// or its file would have no pages for good.
    pub fn save_cache(&mut self, file: &Path) -> io::Result<()> {
        let looks = self.known_looks();
        let names: Vec<u64> = looks.iter().map(|(look, _)| *look).collect();
        if self.finder.is_none() && !self.may_work_again && names != self.saved_looks {
            cache::write(file, self.book.hash(), &self.index, &looks)?;
            self.saved_looks = names;
        }
        Ok(())
    }

    /// The latest looks with a complete table.
    pub fn known_looks(&self) -> Looks {
        let look = cache::look(self.settings, &self.shaper);
        let current = (look, self.table.clone());
        let current = Some(current).filter(|(_, table)| table.is_complete());
        let older = self.older_looks.iter().cloned();
        current.into_iter().chain(older).take(LOOKS).collect()
    }

    pub fn index(&self) -> &Index {
        &self.index
    }

    /// Lays out the rest of the file, so that no turn has to.
    pub fn finish_layout(&mut self) {
        while self.layout.advance(&mut self.shaper) {}
    }

    /// Goes to the next or previous page of the file. Returns false if there is
    /// none.
    pub fn turn(&mut self, turn: Turn) -> bool {
        let page = match turn {
            Turn::Next => Some(self.page + 1),
            Turn::Previous => self.page.checked_sub(1),
        };
        let Some(page) = page.filter(|&page| self.has_page(page)) else {
            return false;
        };
        self.page = page;
        match turn {
            Turn::Next => self.images.rotate_left(1),
            Turn::Previous => self.images.rotate_right(1),
        }
        true
    }

    /// Draws the current page, unless that is done already.
    pub fn draw(&mut self) {
        self.draw_page(self.page, CURRENT);
    }

    /// Draws the pages after and before the current one, unless that is done
    /// already.
    pub fn prepare(&mut self) {
        while self.prepare_page() {}
    }

    /// Draws one of those pages. Returns false if there is none left.
    pub fn prepare_page(&mut self) -> bool {
        let next = self.page + 1;
        let previous = self.page.checked_sub(1);
        self.has_page(next) && self.draw_page(next, CURRENT + 1)
            || previous.is_some_and(|previous| self.draw_page(previous, CURRENT - 1))
    }

    /// The current page, after it is drawn.
    pub fn image(&self) -> &GrayImage {
        &self.images[CURRENT].image
    }

    /// A copy of that image with something drawn on it.
    pub fn draw_over_page(&mut self, draw: impl FnOnce(&mut Canvas)) -> GrayImage {
        let mut image = self.image().clone();
        draw(&mut Canvas {
            image: &mut image,
            painter: &mut self.painter,
            shaper: &mut self.shaper,
            settings: self.settings,
        });
        image
    }

    /// For what a touch means where it depends on the width of words.
    pub fn shaper(&mut self) -> &mut Shaper {
        &mut self.shaper
    }

    pub fn page(&self) -> usize {
        self.page
    }

    /// The place of the current page.
    pub fn place(&self) -> Place {
        Place {
            item: self.item,
            position: self.layout.page_position(self.page),
            pictures: self.layout.pictures_before(self.page),
        }
    }

    /// Whether the current page is the one that holds a place, or starts at it,
    /// as a blank page does that has the same place as the page after it.
    pub fn shows(&self, place: Place) -> bool {
        let page = || self.layout.page_with(place.position, place.pictures);
        self.place() == place || place.item == self.item && page() == self.page
    }

    /// The words from a position of the file that is open.
    pub fn words_from(&self, position: usize) -> String {
        let blocks = self.layout.section().blocks.iter();
        let texts = blocks.filter_map(|block| match &block.content {
            Content::Text(text) => Some((block.position, &text.text)),
            _ => None,
        });
        let characters = texts.flat_map(|(start, text)| {
            let characters = text.chars().chain([' ']);
            characters.scan(start, |next, character| {
                let at = *next;
                *next += usize::from(!character.is_whitespace());
                Some((at, character))
            })
        });
        let words: String = characters
            .skip_while(|&(at, character)| at < position || character.is_whitespace())
            .map(|(_, character)| character)
            .take(FIRST_WORDS)
            .collect();
        words.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    pub fn status(&self) -> Status {
        let (item, layout, table) = (self.item, &self.layout, &self.table);
        let share = self.share_after(self.page);
        let is_exact = self.is_counted();
        let (page, pages) = if is_exact {
            let files = self.item_count();
            (
                table.pages_before(item) + self.page + 1,
                table.pages_before(files),
            )
        } else {
            let laid_out = layout.page_count();
            let part = layout.share_before(laid_out);
            let pages = table.estimate(&self.index, item, part, laid_out).max(1);
            (((share * pages as f64).round() as usize).max(1), pages)
        };
        Status {
            page,
            pages,
            is_exact,
            share,
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings
    }

    /// The name of the family that the pages are in.
    pub fn family_name(&self) -> &str {
        self.shaper.family_name(self.settings.family)
    }

    /// Whether the book carries fonts that it gives to text.
    pub fn has_book_fonts(&self) -> bool {
        !self.book.fonts.is_empty()
    }

    /// Why the fonts of the book cannot be read, once.
    pub fn take_problem(&mut self) -> Option<String> {
        self.problem.take()
    }

    /// The number of spine files.
    pub fn item_count(&self) -> usize {
        self.book.spine.len()
    }

    fn has_page(&mut self, page: usize) -> bool {
        while self.layout.page_count() <= page {
            if !self.layout.advance(&mut self.shaper) {
                return false;
            }
        }
        true
    }

    /// Returns false if the image shows the page already. If the pages were
    /// counted since it was drawn, it still gets the exact progress box.
    fn draw_page(&mut self, page: usize, place: usize) -> bool {
        let is_counted = self.is_counted();
        let slot = &mut self.images[place];
        if slot.page == Some(page) {
            if is_counted && !slot.is_exact {
                self.draw_progress(page, place);
            }
            return false;
        }
        slot.page = Some(page);
        let drawn = self.layout.page(page, &mut self.shaper);
        let (thickness, shaper) = (self.settings.thickness, &mut self.shaper);
        let read = |path: &str| self.book.read(path).ok();
        self.painter
            .draw(&drawn, thickness, shaper, read, &mut slot.image);
        self.draw_progress(page, place);
        true
    }

    /// Draws the progress box on the image of a page, over an old one.
    fn draw_progress(&mut self, page: usize, place: usize) {
        let is_counted = self.is_counted();
        if is_counted && self.marks.is_none() {
            self.marks = Some(self.chapter_shares());
        }
        if self.settings.strip > 0 {
            let area = progress::area(&self.settings);
            let share = self.share_after(page) as f32;
            let marks = self.marks.as_deref().unwrap_or_default();
            progress::draw(&mut self.images[place].image, area, share, marks);
        }
        self.images[place].is_exact = is_counted;
    }

    /// The share of the book up to the end of a page of this file: of its pages,
    /// or of its text until they are counted.
    fn share_after(&self, page: usize) -> f64 {
        if self.is_counted() {
            let pages = self.table.pages_before(self.item_count());
            let before = self.table.pages_before(self.item);
            return (before + page + 1) as f64 / pages as f64;
        }
        let part = self.layout.share_before(page + 1);
        let share = self.index.share(self.item, part);
        // Pages with only pictures can follow, which have no share of the text.
        let is_last = || {
            let shows_nothing = |file: &Option<Vec<_>>| file.as_ref().is_some_and(Vec::is_empty);
            let last_start = self.layout.page_with(usize::MAX, 0);
            last_start <= page && self.table.0[self.item + 1..].iter().all(shows_nothing)
        };
        match share < 1.0 || is_last() {
            true => share,
            false => 0.999,
        }
    }

    /// Works out the marks, once the pages are counted.
    fn chapter_shares(&self) -> Vec<f32> {
        let pages = self.table.pages_before(self.item_count());
        let chapters = self.index.chapters.iter();
        chapters
            .filter_map(|chapter| self.page_of(chapter.place))
            .map(|page| ((page - 1) as f64 / pages as f64) as f32)
            .collect()
    }

    fn forget_images(&mut self) {
        for image in &mut self.images {
            image.page = None;
        }
    }
}

/// Whether a file of the book may be read another time after this error. A book
/// that ends too early stays as it is.
fn may_work_again(error: &Error) -> bool {
    matches!(error, Error::Io(error) if error.kind() != io::ErrorKind::UnexpectedEof)
}

/// Adds the families of the book after the others, if the settings ask for
/// them. If the book has none or they cannot be read, the settings no longer
/// do, and the latter returns why.
fn add_book_fonts(
    book: &Book,
    families: &mut Vec<Family>,
    settings: &mut Settings,
) -> Option<String> {
    settings.book_fonts &= !book.fonts.is_empty();
    if !settings.book_fonts {
        return None;
    }
    match embedded::read(book) {
        Ok(of_book) => {
            families.extend(of_book);
            None
        }
        Err(why) => {
            settings.book_fonts = false;
            Some(why)
        }
    }
}

/// The page table of a look, or a new one if it is not known.
fn take_table(looks: &mut Looks, look: u64, files: usize) -> PageTable {
    match looks.iter().position(|(known, _)| *known == look) {
        Some(index) => looks.remove(index).1,
        None => PageTable::new(files),
    }
}

fn page_at(layout: &mut Layout, place: Place, shaper: &mut Shaper) -> Option<usize> {
    layout.page_after_pictures(place.position, place.pictures, shaper)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_epub::TestEpub;
    use crate::test_fonts::{AMARON, LITERATA, renamed};
    use crate::text::with_family;
    use crate::xml::DEEPEST;

    const START: Place = Place {
        item: 0,
        position: 0,
        pictures: 0,
    };

    fn settings() -> Settings {
        let mut settings = Settings::default();
        (settings.screen.width, settings.screen.height) = (400, 300);
        settings
    }

    fn open(place: Place) -> Reader {
        let paragraph = "<p>The river ran slowly past the old mill, and nobody in the village
            could remember a summer that had been so extraordinarily quiet.</p>";
        let long = format!("<html><body>{}</body></html>", paragraph.repeat(6));
        let end = "<html><body><h1>End</h1></body></html>";
        let epub = TestEpub::files(&[&long, end, "<html/>"]);
        Reader::open(&epub.path, place, settings()).unwrap()
    }

    #[test]
    fn a_place_at_a_picture_stays_on_its_page_in_another_look() {
        let after = "<p style='page-break-before: always'>after</p>";
        let pictures = "<div><img src='p'/></div>".repeat(2);
        let file = format!("<html><body><p>one</p>{pictures}{after}</body></html>");
        let epub = TestEpub::files(&[&file]);
        let other = Settings {
            size: 40,
            ..Settings::default()
        };
        let mut reader = Reader::open(&epub.path, START, other).unwrap();
        // The second picture, which here is at the bottom of the first page. In
        // another look it was at the top of a page.
        let picture = Place {
            position: 3,
            pictures: 1,
            ..START
        };
        reader.change_at(picture, Settings::default(), None);
        assert_eq!(reader.place(), START);
    }

    #[test]
    fn a_change_that_moves_no_text_keeps_the_page_and_the_count() {
        let mut reader = open(START);
        // As far as the first file, which is not all.
        while reader.table.0[0].is_none() {
            assert!(reader.step());
        }
        assert!(!reader.is_counted());
        assert!(reader.turn(Turn::Next));
        reader.draw();
        let (place, image) = (reader.place(), reader.image().clone());
        let table = reader.table.clone();
        reader.change(Settings {
            thickness: 4,
            turns_per_flash: 1,
            ..settings()
        });
        assert_eq!((reader.page(), reader.place()), (1, place));
        assert_eq!(reader.table, table);
        reader.draw();
        assert_ne!(*reader.image(), image);
        reader.change(settings());
        reader.draw();
        assert_eq!(*reader.image(), image);
        while reader.step() {}
        assert!(reader.is_counted());
    }

    #[test]
    fn has_100_percent_only_at_the_end() {
        let estimate = |share| Status {
            page: 1,
            pages: 1,
            is_exact: false,
            share,
        };
        let shares = [0.0, 0.129, 0.999, 1.0].map(|share| estimate(share).percent());
        assert_eq!(shares, [0, 12, 99, 100]);
        let pages = [(11, 516), (29, 100), (515, 516), (516, 516)];
        let pages = pages.map(|(page, pages)| Status {
            page,
            pages,
            is_exact: true,
            share: page as f64 / pages as f64,
        });
        assert_eq!(pages.map(|status| status.percent()), [2, 29, 99, 100]);
    }

    /// The library would count the book as read.
    #[test]
    fn an_estimate_has_100_percent_only_on_the_last_page() {
        let paragraph = "<p>The river ran slowly past the old mill in the summer.</p>".repeat(20);
        let picture = "<div style='page-break-before: always'><img src='p'/></div>";
        let file = |body: &str| format!("<html><body>{body}</body></html>");
        let books = [
            vec![file(&paragraph), file("<img src='p'/>")],
            vec![file(&format!("{paragraph}{picture}"))],
            vec![file(&paragraph)],
        ];
        for files in books {
            let files: Vec<&str> = files.iter().map(String::as_str).collect();
            let epub = TestEpub::files(&files);
            let mut reader = Reader::open(&epub.path, START, settings()).unwrap();
            while reader.step() {}
            // Now the lengths are known, but not the pages.
            reader.change(Settings {
                size: 40,
                ..settings()
            });
            let mut percents = vec![reader.status().percent()];
            loop {
                while reader.turn(Turn::Next) {
                    percents.push(reader.status().percent());
                }
                let next = Place::new(reader.item + 1, 0);
                if reader.go_to(next).is_err() {
                    break;
                }
                percents.push(reader.status().percent());
            }
            assert!(!reader.is_counted());
            assert_eq!(percents.pop(), Some(100));
            assert!(percents.iter().all(|&percent| percent < 100));
        }
    }

    #[test]
    fn a_count_with_a_read_that_may_work_again_is_not_kept() {
        let text = "<html><body><p>The river ran slowly.</p></body></html>";
        let epub = TestEpub::files(&[text, text]);
        let cache = epub.path.with_extension("cache");
        let _ = std::fs::remove_file(&cache);
        let open = |path: &Path| {
            Reader::open_with(path, None, settings(), built_in(), Some(&cache)).unwrap()
        };
        let mut reader = open(&epub.path);
        reader.book.lose_file();
        while reader.step() {}
        reader.save_cache(&cache).unwrap();
        assert!(!cache.exists());

        // The last file claims data after the end of the book, which stays so.
        let mut bytes = std::fs::read(&epub.path).unwrap();
        let path = Book::open(&epub.path).unwrap().spine[1].path.clone();
        let name = bytes
            .windows(path.len())
            .rposition(|w| w == path.as_bytes());
        let sizes = name.unwrap() - 46 + 20;
        bytes[sizes..sizes + 4].copy_from_slice(&900_000_u32.to_le_bytes());
        let damaged = TestEpub::from_bytes(&bytes);
        let mut reader = open(&damaged.path);
        while reader.step() {}
        reader.save_cache(&cache).unwrap();
        assert!(open(&damaged.path).is_counted());
        std::fs::remove_file(&cache).unwrap();
    }

    #[test]
    fn a_file_half_counted_in_the_old_look_is_counted_again_in_the_new_one() {
        let paragraph = "<p>The river ran slowly past the old mill in the summer.</p>".repeat(9);
        let text = format!("<html><body>{paragraph}</body></html>");
        let epub = TestEpub::files(&[&text, &text]);
        let cache = epub.path.with_extension("cache");
        let _ = std::fs::remove_file(&cache);
        let large = Settings {
            size: 48,
            ..settings()
        };
        let open = |settings| {
            Reader::open_with(&epub.path, START, settings, built_in(), Some(&cache)).unwrap()
        };
        let mut reader = open(settings());
        while reader.background.is_none() {
            assert!(reader.step());
        }
        assert!(reader.step());
        assert!(reader.background.is_some(), "half counted");
        reader.change(large);
        while reader.step() {}
        reader.save_cache(&cache).unwrap();

        let next = open(large);
        assert!(next.is_counted());
        let mut fresh = Reader::open(&epub.path, START, large).unwrap();
        while fresh.step() {}
        assert_eq!(next.table, fresh.table);
        std::fs::remove_file(&cache).unwrap();
    }

    #[test]
    fn a_save_before_the_chapters_are_known_does_not_lose_them() {
        let chapter = |title: &str| format!("<html><body><h1>{title}</h1></body></html>");
        let epub = TestEpub::files(&[&chapter("One"), &chapter("Two")]);
        let cache = epub.path.with_extension("cache");
        let _ = std::fs::remove_file(&cache);
        let open =
            || Reader::open_with(&epub.path, START, settings(), built_in(), Some(&cache)).unwrap();
        let mut reader = open();
        // All pages are counted one step before the chapters are known.
        while reader.known_looks().is_empty() {
            assert!(reader.step());
        }
        assert!(!reader.knows_chapters());
        reader.save_cache(&cache).unwrap();

        let mut next = open();
        while next.step() {}
        let chapters = next.index.chapters.iter();
        let titles: Vec<_> = chapters.map(|chapter| chapter.title.as_str()).collect();
        assert_eq!(titles, ["One", "Two"]);
        let _ = std::fs::remove_file(&cache);
    }

    #[test]
    fn a_prepared_page_is_the_same_as_a_drawn_one() {
        let mut reader = open(START);
        reader.draw();
        let first = reader.image().clone();
        reader.prepare();
        assert!(reader.turn(Turn::Next));
        let second = reader.image().clone();
        assert_ne!(first, second);

        let position = reader.layout.page_position(1);
        let mut direct = open(Place { position, ..START });
        assert_eq!(direct.page(), 1);
        direct.draw();
        assert_eq!(direct.image(), &second);

        assert!(reader.turn(Turn::Previous));
        assert_eq!(reader.image(), &first);
    }

    #[test]
    fn going_to_the_shown_page_keeps_the_drawn_pages() {
        let mut reader = open(START);
        assert!(reader.turn(Turn::Next));
        reader.draw();
        reader.prepare();
        reader.go_to(reader.place()).unwrap();
        let drawn = reader.images.each_ref().map(|image| image.page);
        assert_eq!(drawn, [Some(0), Some(1), Some(2)]);
        // The page with the same number in another file is another one, and so
        // is another page of this file.
        let end = Place::new(1, 0);
        for (from, to) in [(START, end), (end, START), (START, Place::new(0, 300))] {
            let mut reader = open(from);
            reader.draw();
            reader.go_to(to).unwrap();
            reader.draw();
            let mut direct = open(to);
            direct.draw();
            assert!(reader.image() == direct.image(), "{from:?} to {to:?}");
        }
    }

    /// The grays in the middle row of the progress box.
    fn progress(reader: &Reader) -> Vec<u8> {
        let area = progress::area(&reader.settings);
        let start = usize::from(area.y + area.height / 2) * reader.image().width;
        let inside = start + usize::from(area.x) + 2..start + usize::from(area.x + area.width) - 2;
        reader.image().pixels[inside].to_vec()
    }

    #[test]
    fn the_progress_box_gets_its_marks_when_the_chapters_are_known() {
        let paragraph = "<p>The river ran slowly past the old mill in the summer.</p>".repeat(9);
        let body = format!("<h1>One</h1>{paragraph}<h1>Two</h1>{paragraph}");
        let epub = TestEpub::illustrated(&body, &[]);
        let mut reader = Reader::open(&epub.path, START, settings()).unwrap();
        reader.draw();
        reader.prepare();
        assert!(!progress(&reader).contains(&0));
        while reader.step() {}
        // On the pages that are drawn already, too. The next one is as if it
        // were drawn now.
        assert!(reader.turn(Turn::Next));
        reader.draw();
        let ready = reader.image().clone();
        assert!(progress(&reader).contains(&0));
        reader.forget_images();
        reader.draw();
        assert!(*reader.image() == ready);

        // In another size the chapters are known, but not their pages.
        reader.change(Settings {
            size: 44,
            ..settings()
        });
        reader.draw();
        assert!(!progress(&reader).contains(&0));
        while reader.step() {}
        reader.draw();
        assert!(progress(&reader).contains(&0));
        // The next page was drawn before the pages were counted.
        assert!(reader.turn(Turn::Next));
        reader.draw();
        let ready = reader.image().clone();
        reader.forget_images();
        reader.draw();
        assert!(*reader.image() == ready);
    }

    #[test]
    fn the_box_and_its_marks_go_by_pages() {
        // A page of a few words before a chapter is as wide in the box as one
        // that is full of text.
        let paragraph = "<p>The river ran slowly past the old mill in the summer.</p>".repeat(8);
        let page =
            |title: &str, text: &str| format!("<html><body><h1>{title}</h1>{text}</body></html>");
        let files = [page("One", ""), page("Two", ""), page("Three", &paragraph)];
        let epub = TestEpub::files(&files.each_ref().map(String::as_str));
        let mut reader = Reader::open(&epub.path, START, settings()).unwrap();
        while reader.step() {}
        let pages = reader.status().pages;
        assert!((5..20).contains(&pages));
        for page in 1..=pages {
            reader.go_to_page(page).unwrap();
            reader.draw();
            assert_eq!(reader.status().share, page as f64 / pages as f64);
            let row = progress(&reader);
            let at = |pages_before: usize| {
                (row.len() as f32 * (pages_before as f64 / pages as f64) as f32) as usize
            };
            // The fill ends with the page. Another mark can start there.
            assert_eq!(row[at(page) - 1], 170);
            assert!(row[at(page)..].iter().all(|&gray| gray != 170));
            let is_mark = |&x: &usize| row[x] == 0 && (x == 0 || row[x - 1] != 0);
            let marks: Vec<_> = (0..row.len()).filter(is_mark).collect();
            assert_eq!(marks, [at(1), at(2)]);
        }
    }

    #[test]
    fn the_box_of_the_last_page_is_full() {
        let mut reader = open(Place::new(1, 0));
        while reader.step() {}
        reader.draw();
        // Between the marks of the chapters, if there are any.
        assert!(
            progress(&reader)
                .iter()
                .all(|&gray| gray == 170 || gray == 0)
        );
    }

    #[test]
    fn without_a_strip_there_is_no_box() {
        let paragraph = "<p>The river ran slowly past the old mill in the summer.</p>".repeat(9);
        let epub = TestEpub::illustrated(&paragraph, &[]);
        let settings = Settings {
            strip: 0,
            ..settings()
        };
        let mut reader = Reader::open(&epub.path, START, settings).unwrap();
        reader.draw();
        assert!(progress(&reader).iter().all(|&gray| gray == 255));
    }

    #[test]
    fn a_book_of_pictures_goes_by_pages() {
        // Each box for a missing picture is two lines high, so the first file
        // has two pages.
        let files = ["<img src='a'/>".repeat(4), "<img src='a'/>".into()];
        let files = files.map(|body| format!("<html><body>{body}</body></html>"));
        let epub = TestEpub::files(&files.each_ref().map(String::as_str));
        let mut reader = Reader::open(&epub.path, START, settings()).unwrap();
        while reader.step() {}
        assert_eq!(reader.status().pages, 3);
        assert_eq!(reader.status().share, 1.0 / 3.0);
        reader.turn(Turn::Next);
        assert_eq!(reader.status().share, 2.0 / 3.0);
        reader.go_to(Place::new(1, 0)).unwrap();
        assert_eq!(reader.status().share, 1.0);
    }

    #[test]
    fn a_page_is_drawn_when_it_was_not_prepared() {
        let mut reader = open(START);
        assert!(reader.turn(Turn::Next) && reader.turn(Turn::Next));
        reader.draw();
        let third = reader.image().clone();
        assert!(reader.turn(Turn::Previous) && reader.turn(Turn::Next));
        reader.draw();
        assert_eq!(reader.image(), &third);
    }

    #[test]
    fn turning_stops_at_the_ends_of_the_file() {
        let mut reader = open(START);
        assert!(!reader.turn(Turn::Previous));
        while reader.turn(Turn::Next) {}
        let last = reader.page();
        assert!(last > 1);
        reader.finish_layout();
        assert_eq!(reader.layout.page_count(), last + 1);
        assert!(!reader.turn(Turn::Next));
        assert_eq!(reader.page(), last);
        reader.prepare();
    }

    #[test]
    fn another_size_keeps_the_place() {
        let mut reader = open(START);
        while reader.turn(Turn::Next) {}
        reader.draw();
        let (page, old) = (reader.page(), reader.image().clone());
        let position = reader.layout.page_position(page);
        reader.change(Settings {
            size: 48,
            ..settings()
        });
        reader.draw();
        assert!(reader.page() > page);
        assert!(reader.layout.page_position(reader.page()) <= position);
        assert_ne!(reader.image(), &old);
    }

    #[test]
    fn another_size_counts_the_pages_again_and_keeps_the_chapters() {
        let mut reader = open(START);
        assert_eq!(reader.current_chapter(), None);
        while reader.step() {}
        let index = reader.index.clone();
        assert_eq!(index.lengths, [6 * 107, 3, 0]);
        let old = reader.status().pages;
        reader.change(Settings {
            size: 48,
            ..settings()
        });
        assert!(!reader.status().is_exact);
        assert_eq!(reader.index, index);
        while reader.step() {}
        assert!(reader.status().is_exact && reader.status().pages > old);
    }

    #[test]
    fn going_back_to_the_last_size_needs_no_new_count() {
        let mut reader = open(START);
        while reader.step() {}
        reader.draw();
        let (pages, old) = (reader.status().pages, reader.image().clone());
        for size in [48, settings().size] {
            reader.change(Settings { size, ..settings() });
        }
        let status = reader.status();
        assert_eq!((status.pages, status.is_exact), (pages, true));
        reader.draw();
        assert!(*reader.image() == old);
    }

    /// Words and glyphs of the old family must not come back.
    #[test]
    fn another_own_family_in_the_same_place_is_drawn_like_a_new_one() {
        let folder = std::env::temp_dir().join(format!("treader-reader-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for (style, font) in AMARON.iter().enumerate() {
            let font = renamed(font, "Amaron", "Ownfnt");
            std::fs::write(folder.join(format!("a{style}.ttf")), font).unwrap();
        }
        for (style, font) in LITERATA.iter().enumerate() {
            let font = renamed(font, "Literata", "Otherata");
            std::fs::write(folder.join(format!("b{style}.ttf")), font).unwrap();
        }
        let family = |name: &str| with_family(name, &folder).unwrap();
        let text = "<html><body><p>The river ran slowly past the old mill.</p></body></html>";
        let epub = TestEpub::files(&[text]);
        let open = |name| {
            let (families, family) = family(name);
            let settings = Settings {
                family,
                ..settings()
            };
            let mut reader =
                Reader::open_with(&epub.path, START, settings, families, None).unwrap();
            while reader.step() {}
            reader.draw();
            reader
        };
        let mut reader = open("Ownfnt");
        let old = reader.image().clone();
        let (families, _) = family("Otherata");
        reader.change_at(START, reader.settings(), Some(families));
        reader.draw();
        assert_eq!(reader.family_name(), "Otherata");
        assert!(reader.image() != &old && reader.image() == open("Otherata").image());
        // The pages of the old font are not those of the new one.
        assert!(!reader.is_counted());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn knows_the_chapter_of_its_page() {
        let paragraph = "<p>The river ran slowly past the old mill in the summer.</p>".repeat(9);
        // On a page with room for eight lines.
        let body = format!("{paragraph}<h3>One</h3>{paragraph}<h3>Two</h3>{paragraph}");
        let epub = TestEpub::illustrated(&body, &[]);
        let mut settings = settings();
        settings.screen.height = 430;
        let mut reader = Reader::open(&epub.path, START, settings).unwrap();
        while reader.step() {}
        let chapters = reader.index.chapters.iter();
        let starts: Vec<_> = chapters
            .map(|chapter| (reader.page_of(chapter.place).unwrap(), chapter.place))
            .collect();
        let mut in_the_middle = 0;
        loop {
            // The page where a chapter starts belongs to it.
            let status = reader.status();
            let expected = match status.page {
                page if page < starts[0].0 => None,
                page if page < starts[1].0 => Some(0),
                _ => Some(1),
            };
            assert_eq!(reader.current_chapter(), expected);
            let is_below_the_top = |&(page, place): &(usize, Place)| {
                page == status.page && place.position > reader.place().position
            };
            in_the_middle += starts
                .iter()
                .filter(|start| is_below_the_top(start))
                .count();
            if !reader.turn(Turn::Next) {
                break;
            }
        }
        assert!(starts[0].0 > 1 && in_the_middle > 0);
    }

    #[test]
    fn a_picture_page_before_a_heading_belongs_to_the_chapter_before() {
        // The picture has the position of the heading after it.
        let body = "<h2>One</h2><p>before</p>
            <div style='page-break-before: always'><img src='p'/></div>
            <h2 style='page-break-before: always'>Two</h2>";
        let epub = TestEpub::illustrated(body, &[]);
        let mut reader = Reader::open(&epub.path, START, settings()).unwrap();
        while reader.step() {}
        assert_eq!(reader.status().pages, 3);
        for (page, chapter) in [(1, 0), (2, 0), (3, 1)] {
            reader.go_to_page(page).unwrap();
            assert_eq!(reader.current_chapter(), Some(chapter), "page {page}");
        }
    }

    #[test]
    fn goes_to_another_file() {
        let mut reader = open(START);
        reader.draw();
        let old = reader.image().clone();
        reader.go_to(Place { item: 1, ..START }).unwrap();
        reader.draw();
        assert_ne!(reader.image(), &old);
        for item in [2, 3] {
            let nothing = reader.go_to(Place { item, ..START });
            assert!(matches!(nothing, Err(Error::NoText)));
            assert_eq!(reader.place(), Place { item: 1, ..START });
        }
    }

    #[test]
    fn shows_the_pictures_of_a_book() {
        let picture = include_bytes!("../test-pictures/gray.jpg");
        let body = "<img src='a.jpg'/>";
        let epub = TestEpub::illustrated(body, &[("OEBPS/a.jpg", picture)]);
        let mut reader = Reader::open(&epub.path, START, settings()).unwrap();
        reader.draw();
        let page = reader.layout.page(0, &mut reader.shaper);
        // 32 pixels of the picture are twice the text size, in the middle.
        let area = page.images[0].area;
        assert_eq!((area.width, area.height), (76, 76));
        let image = reader.image();
        let gray = |x: u16, y: u16| image.pixels[usize::from(y) * image.width + usize::from(x)];
        let (quarter, half) = (area.width / 4, area.width / 2);
        let (x, y) = (area.x + quarter, area.y + quarter);
        assert_eq!([gray(x, y), gray(x + half, y + half)], [0, 255]);
    }

    #[test]
    fn letters_that_amaron_lacks_come_from_another_built_in_font() {
        let text = "<html><body><p>\u{3bb}\u{3cc}\u{3b3}\u{3bf}\u{3c2}</p></body></html>";
        let epub = TestEpub::files(&[text]);
        let mut reader = Reader::open(&epub.path, START, settings()).unwrap();
        let page = reader.layout.page(0, &mut reader.shaper);
        let glyphs: Vec<_> = page.text.iter().flat_map(|run| &run.glyphs).collect();
        assert_eq!(glyphs.len(), 5);
        assert!(glyphs.iter().all(|glyph| glyph.id != 0));
    }

    /// Another edition of the book can lack the file, or have no text there.
    #[test]
    fn a_place_without_text_opens_the_start() {
        for item in [2, 99] {
            let position = 5;
            assert_eq!(open(Place::new(item, position)).place(), START);
        }
    }

    #[test]
    fn a_damaged_file_is_not_passed_over() {
        let two = "<html><body><p>Two</p></body></html>";
        let epub = TestEpub::files(&["<html><body><p>One", two]);
        let reader = Reader::open(&epub.path, START, settings());
        assert!(matches!(reader, Err(Error::Xml { .. })));
    }

    /// Passing over it would hide that text is missing.
    #[test]
    fn a_damaged_file_is_an_error_at_any_time() {
        let text = "<html><body><p>One</p></body></html>";
        let epub = TestEpub::files(&[text, "<html><body><p>One", text]);
        for steps in 0..9 {
            let mut reader = Reader::open(&epub.path, START, settings()).unwrap();
            for _ in 0..steps {
                reader.step();
            }
            let result = reader.go_to(Place { item: 1, ..START });
            assert!(matches!(result, Err(Error::Xml { .. })), "{steps} steps");
        }
    }

    #[test]
    fn a_deeply_nested_file_is_shown_up_to_the_limit() {
        // Matching the longest selector also takes a call for each part.
        let open = |depth: usize| {
            let (start, end) = ("<div>".repeat(depth - 2), "</div>".repeat(depth - 2));
            let selector = vec!["div"; 64].join(">");
            let head = format!("<head><style>{selector} {{ font-weight: bold }}</style></head>");
            let file = format!("<html>{head}<body>{start}word{end}</body></html>");
            Reader::open(&TestEpub::files(&[&file]).path, START, settings())
        };
        let mut reader = open(DEEPEST).unwrap();
        reader.draw();
        assert!(reader.image().pixels.contains(&0));
        for depth in [50_000, DEEPEST + 1] {
            assert!(matches!(open(depth), Err(Error::TooDeep(path)) if path == "OEBPS/0"));
        }
    }

    #[test]
    fn a_very_long_selector_does_not_fill_the_stack() {
        let count = 50_000;
        let selector = vec!["b"; count].join("+");
        let head = format!("<head><style>{selector} {{ font-style: italic }}</style></head>");
        let file = format!(
            "<html>{head}<body>{}</body></html>",
            "<b>w</b> ".repeat(count)
        );
        let epub = TestEpub::files(&[&file]);
        let mut reader = Reader::open(&epub.path, START, settings()).unwrap();
        while reader.step() {}
        assert!(reader.status().pages > 1);
    }

    #[test]
    fn a_book_without_text_is_an_error() {
        let epub = TestEpub::files(&["<html/>"]);
        let reader = Reader::open(&epub.path, START, settings());
        assert!(matches!(reader, Err(Error::NoText)));
    }
}
