//! Turns the blocks of a section into pages of positioned glyphs.
//!
//! Text is measured in whole numbers of 1/64 pixel, so that every device gets
//! the same lines and pages. The height of lines and gaps is in whole pixels.

mod decorations;
mod lines;
mod links;
mod look;
mod pages;
mod paragraph;
mod table;
mod words;

use std::ops::Range;

use crate::blocks::{Block, Content, Section};
use crate::settings::Settings;
use crate::style::Align;
use crate::text::{Face, Shaper};
use look::{Look, ParagraphStyle, Visible, visible_blocks};
use pages::{Row, gap, keeps_with_line_above, page_length};
use paragraph::{Context, Paragraph, place_marker};
use table::Table;

pub use links::PageLink;
pub use look::MainStyle;
pub use words::PageWord;

/// A length in 1/64 pixel.
pub type Unit = i32;
pub const PIXEL: Unit = 64;

/// The height of a rule in pixels.
const RULE_HEIGHT: u16 = 2;
/// A short centred block after a picture, of at most this many lines, is its
/// caption.
const CAPTION_LINES: usize = 3;
/// The height of the box for a picture that cannot be read, in lines of text.
const BOX_LINES: u16 = 2;

/// The pages of one section, for one look.
///
/// Layout starts at the beginning and can stop after any block or table, so
/// that a page can be shown before the rest is done.
pub struct Layout {
    section: Section,
    visible: Vec<Visible>,
    main: MainStyle,
    look: Look,
    /// One for each visible block. None before layout and for images and
    /// rules. The shaped words stay when only the size changes.
    paragraphs: Vec<Option<Paragraph>>,
    /// The tables that were needed so far.
    tables: Vec<Table>,
    /// The number of visible blocks that are laid out.
    done: usize,
    /// Those after the last page start.
    rows: Vec<Row>,
    /// Never empty. The page after the last start may still grow.
    page_starts: Vec<PageStart>,
}

/// Where a page starts.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PageStart {
    /// The place among the blocks that show something. In a table with columns,
    /// it is that of the first block of the table row.
    pub block: u32,
    /// The line in the block or table row.
    pub line: u32,
    /// The number of characters before the page.
    pub position: u32,
    /// The number of pictures and rules before the page that share its
    /// position.
    pub pictures: u32,
}

/// The index of the page with a place, among pages with these starts: the last
/// one that starts at the place or before it. The place is that of a character,
/// or of a picture or rule at its position, after `pictures` of them.
pub fn page_with(starts: &[PageStart], position: usize, pictures: usize) -> usize {
    let is_not_after = |start: &PageStart| {
        (start.position as usize, start.pictures as usize) <= (position, pictures)
    };
    starts.partition_point(is_not_after).saturating_sub(1)
}

/// What to draw on one page. Coordinates count from the top left corner of the
/// screen.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Page {
    /// The position of the first character, or of the first image or rule.
    pub position: usize,
    pub text: Vec<GlyphRun>,
    /// Black lines: those of `hr`, under text and through it.
    pub rules: Vec<Area>,
    pub images: Vec<Image>,
    /// Where the links are. They are not drawn.
    pub links: Vec<PageLink>,
    /// Where the text of each line is, for the dictionary and the search.
    pub words: Vec<PageWord>,
}

/// Glyphs of one face and size.
#[derive(Debug, PartialEq, Eq)]
pub struct GlyphRun {
    pub face: Face,
    /// The text size.
    pub size: Unit,
    pub glyphs: Vec<Glyph>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glyph {
    pub id: u16,
    /// The place of the glyph's origin.
    pub x: Unit,
    /// Usually the baseline, which is on a whole pixel.
    pub y: Unit,
}

/// In pixels.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

impl Area {
    /// The whole pixels around two lengths in units, as far as they are on the
    /// screen.
    fn around(x: Range<Unit>, y: Range<Unit>) -> Area {
        let pixels = |length: Range<Unit>| {
            let start = length.start.max(0) / PIXEL;
            let end = (length.end + PIXEL - 1) / PIXEL;
            (start as u16, (end - start) as u16)
        };
        let ((x, width), (y, height)) = (pixels(x), pixels(y));
        Area {
            x,
            y,
            width,
            height,
        }
    }

    /// The area without an edge of a width.
    pub(crate) fn inside(self, edge: u16) -> Area {
        Area {
            x: self.x + edge,
            y: self.y + edge,
            width: self.width.saturating_sub(2 * edge),
            height: self.height.saturating_sub(2 * edge),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Image {
    /// The file in the book.
    pub path: String,
    pub area: Area,
}

/// Numbers that tell how well the lines of a section are filled.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Quality {
    pub lines: usize,
    /// Justified lines with spaces over twice as wide as normal.
    pub loose: usize,
    /// The same with three times.
    pub very_loose: usize,
    /// Lines that extend beyond their width, not counting punctuation that
    /// hangs into the margin.
    pub too_wide: usize,
    pub hyphens: usize,
    /// Lines with a hyphen after another one.
    pub consecutive_hyphens: usize,
}

impl Quality {
    pub fn add(&mut self, other: &Quality) {
        self.lines += other.lines;
        self.loose += other.loose;
        self.very_loose += other.very_loose;
        self.too_wide += other.too_wide;
        self.hyphens += other.hyphens;
        self.consecutive_hyphens += other.consecutive_hyphens;
    }
}

impl Layout {
    pub fn new(section: Section, main: MainStyle, settings: Settings) -> Self {
        let visible = visible_blocks(&section.blocks);
        Layout {
            paragraphs: visible.iter().map(|_| None).collect(),
            section,
            visible,
            main,
            look: Look::new(settings, main),
            tables: Vec::new(),
            done: 0,
            rows: Vec::new(),
            page_starts: vec![PageStart::default()],
        }
    }

    /// Starts again with other settings. The next pages come faster than the
    /// first time, unless the font or the weight changes.
    pub fn restart(&mut self, settings: Settings) {
        self.look = Look::new(settings, self.main);
        for paragraph in self.paragraphs.iter_mut().flatten() {
            paragraph.lines.clear();
        }
        self.tables.clear();
        self.done = 0;
        self.rows.clear();
        self.page_starts.truncate(1);
    }

    /// Forgets the shaped words, which only the shaper that made them can use.
    /// Then [`restart`](Self::restart) for another one.
    pub fn forget_words(&mut self) {
        for paragraph in &mut self.paragraphs {
            *paragraph = None;
        }
    }

    /// Takes the page starts from an earlier layout of the same section with
    /// the same look, so that a page needs no layout of those before it.
    pub fn use_page_starts(&mut self, starts: Vec<PageStart>) {
        // A section that shows nothing has none.
        if !starts.is_empty() {
            self.page_starts = starts;
            self.rows.clear();
            self.done = self.visible.len();
        }
    }

    /// Lays out the next block or table. Returns false if there is none.
    pub fn advance(&mut self, shaper: &mut Shaper) -> bool {
        if self.is_complete() {
            return false;
        }
        let rows = self.block_rows(self.done, shaper);
        self.rows.extend(rows);
        self.done = self.next_block(self.done);
        self.end_full_pages();
        true
    }

    pub fn is_complete(&self) -> bool {
        self.done == self.visible.len()
    }

    /// Where the pages start that will not change any more.
    pub fn page_starts(&self) -> &[PageStart] {
        &self.page_starts[..self.page_count()]
    }

    /// Lays out pages up to the one that shows a position, and returns its
    /// number. None if the section is empty. Pictures share the position of
    /// the text after them, and this is the page with the first of them.
    pub fn page_at(&mut self, position: usize, shaper: &mut Shaper) -> Option<usize> {
        self.page_after_pictures(position, 0, shaper)
    }

    /// Like [`Layout::page_at`], but for the place after this many pictures and
    /// rules at the position.
    pub fn page_after_pictures(
        &mut self,
        position: usize,
        pictures: usize,
        shaper: &mut Shaper,
    ) -> Option<usize> {
        loop {
            let page = page_with(&self.page_starts, position, pictures);
            if page < self.page_count() {
                return Some(page);
            }
            if !self.advance(shaper) {
                return self.page_count().checked_sub(1);
            }
        }
    }

    /// The number of pages that will not change any more.
    pub fn page_count(&self) -> usize {
        match self.is_complete() && !self.visible.is_empty() {
            true => self.page_starts.len(),
            false => self.page_starts.len() - 1,
        }
    }

    /// The position of the first character on a page.
    pub fn page_position(&self, page: usize) -> usize {
        self.page_starts[page].position as usize
    }

    /// The page that shows a place, as [`page_with`] finds it. If it is not laid
    /// out yet, this is a later page than all that are.
    pub fn page_with(&self, position: usize, pictures: usize) -> usize {
        page_with(&self.page_starts, position, pictures)
    }

    /// The share of the section's characters before a page, or 1 if the pages
    /// end before it.
    pub fn share_before(&self, page: usize) -> f64 {
        let length = self.section.length.max(1) as f64;
        let start = self.page_starts.get(page);
        start.map_or(1.0, |start| f64::from(start.position) / length)
    }

    /// The number of pictures and rules before a page that share its position.
    pub fn pictures_before(&self, page: usize) -> usize {
        self.page_starts[page].pictures as usize
    }

    /// Places everything on a page.
    pub fn page(&mut self, page: usize, shaper: &mut Shaper) -> Page {
        let rows = self.page_rows(page, shaper);
        let settings = &self.look.settings;
        let mut out = Page {
            position: self.page_position(page),
            ..Page::default()
        };
        let mut y = settings.text_top();
        for (at, row) in rows.iter().enumerate() {
            y += gap(row, at == 0);
            let index = row.block as usize;
            let style = self.style(index);
            let area = Area {
                x: settings.margins.left + (style.left / PIXEL) as u16,
                y,
                width: (style.width / PIXEL) as u16,
                height: row.height,
            };
            match &self.block(index).content {
                Content::Text(_) => self.place_text(row, y, shaper, &mut out),
                Content::Image { path, .. } => out.images.push(Image {
                    path: path.clone(),
                    area: self.place_picture(index, area),
                }),
                Content::Rule => out.rules.push(area),
            }
            y += row.height;
        }
        out
    }

    /// Places the text of a row whose top is at `y`.
    fn place_text(&self, row: &Row, y: u16, shaper: &mut Shaper, out: &mut Page) {
        let look = &self.look;
        let lines = self.lines_on(row.block as usize, row.line as usize);
        let origin = (
            look.settings.margins.left as Unit * PIXEL,
            baseline(y, row.height, self.text_size(&lines)),
        );
        for (index, line) in lines {
            let block = self.block(index);
            let Content::Text(text) = &block.content else {
                continue;
            };
            let style = self.style(index);
            let context = Context { text, look, style };
            if let Some(marker) = block.marker.as_ref().filter(|_| line == 0) {
                place_marker(marker, &context, shaper, origin, &mut out.text);
            }
            let (spans, parts, rules) =
                self.paragraph(index)
                    .place_line(line, &context, shaper, origin, &mut out.text);
            out.rules.extend(rules);
            let block = self.visible[index].block;
            let top = Unit::from(y) * PIXEL;
            let height = top..top + Unit::from(row.height) * PIXEL;
            out.links
                .extend(spans.into_iter().map(|span| span.on_page(block, &height)));
            out.words
                .extend(parts.into_iter().map(|part| part.on_page(block, &height)));
        }
    }

    /// Measures the lines laid out so far.
    pub fn quality(&self, shaper: &mut Shaper) -> Quality {
        let mut quality = Quality::default();
        for index in 0..self.done {
            if let Content::Text(text) = &self.block(index).content {
                let context = Context {
                    text,
                    look: &self.look,
                    style: self.style(index),
                };
                self.paragraph(index)
                    .add_quality(&context, shaper, &mut quality);
            }
        }
        quality
    }

    /// The rows of a block, or of the table with columns that starts there.
    /// They depend on no rows before them, so that layout can begin anywhere.
    fn block_rows(&mut self, index: usize, shaper: &mut Shaper) -> Vec<Row> {
        self.divide_tables_at(index, shaper);
        let mut rows = match self.table(index) {
            Some(_) => self.table_rows(index),
            None => self.plain_rows(index, shaper),
        };
        if self.is_picture(index) {
            self.fit_on_page(&mut rows[0], shaper);
        }
        if index > 0 && self.is_picture(index - 1) && self.caption(index - 1, shaper).is_some() {
            rows.iter_mut().for_each(|row| row.keep = true);
        }
        let above = self.above(index);
        rows[0].keep |= above.is_some_and(|above| above.heading.is_some());
        rows
    }

    /// The rows of a block as if it were alone on its page.
    fn plain_rows(&mut self, index: usize, shaper: &mut Shaper) -> Vec<Row> {
        let row = |height, keep| Row {
            block: index as u32,
            height,
            keep,
            ..Row::default()
        };
        let mut rows = match &self.block(index).content {
            Content::Text(_) => self.paragraph_rows(index, shaper),
            Content::Image { .. } => vec![row(self.picture_size(index).1, false)],
            // A rule at the top of a page would seem to belong to the page
            // before.
            Content::Rule => vec![row(RULE_HEIGHT, true)],
        };
        rows[0].gap = self.gap_above(index);
        rows[0].new_page = self.starts_page(index);
        rows
    }

    /// The block after a block, or after the table with columns that it is in.
    fn next_block(&self, index: usize) -> usize {
        self.table(index)
            .map_or(index + 1, |table| table.blocks.end)
    }

    fn is_picture(&self, index: usize) -> bool {
        matches!(self.block(index).content, Content::Image { .. })
    }

    /// The space above a block or table, unless it is first on a page by chance.
    fn gap_above(&self, index: usize) -> u16 {
        let block = self.block(index);
        let above = self.above(index);
        let visible = &self.visible[index];
        // Columns also stand apart from the text around them.
        if self.table(index).is_some() || (index > 0 && above.is_none()) {
            let line = self
                .look
                .line_height(self.look.settings.size as Unit * PIXEL);
            let gap = self.look.gap(visible.gap_beside_columns, above, block);
            gap.max(line / 2)
        } else {
            self.look.gap(visible.gap, above, block)
        }
    }

    /// Whether the book starts a new page or section at a block.
    fn starts_page(&self, index: usize) -> bool {
        index == 0 || self.visible[index].page_break
    }

    /// The height of the caption of a picture, with the gap above it. None if
    /// the block after the picture does not look like one. A caption stays on
    /// the page of its picture, which makes room for it.
    fn caption(&mut self, picture: usize, shaper: &mut Shaper) -> Option<u16> {
        let index = picture + 1;
        let visible = self.visible.get(index)?;
        let block = self.block(index);
        let may_be_caption = !visible.page_break
            && matches!(block.content, Content::Text(_))
            && block.heading.is_none()
            && block.align == Align::Center;
        if !may_be_caption {
            return None;
        }
        self.divide_tables_at(index, shaper);
        if self.table(index).is_some() {
            return None;
        }
        let rows = self.plain_rows(index, shaper);
        let height = height(&rows) + u32::from(rows[0].gap);
        // Taking more would leave little of the picture.
        let quarter = self.look.settings.text_height() / 4;
        let is_short = rows.len() <= CAPTION_LINES && height <= quarter.into();
        is_short.then_some(height as u16)
    }

    /// Makes a picture small enough for a page that also has its caption and
    /// the headings above it, which stay on its page. The gap above it counts
    /// only there and where it starts a section.
    fn fit_on_page(&mut self, row: &mut Row, shaper: &mut Shaper) {
        let index = row.block as usize;
        let below = self.caption(index, shaper).unwrap_or(0);
        let taken = below + self.headings_above(index, shaper);
        let room = self.look.settings.text_height().saturating_sub(taken);
        row.height = row.height.min(room).max(1);
        if row.new_page {
            row.gap = row.gap.min(room.saturating_sub(row.height));
        }
    }

    /// The height of the headings right above a picture, and of the space down
    /// to it. A short centred title that starts the section counts as one. 0 if
    /// they take more than half of the page, as a list of them does.
    fn headings_above(&mut self, picture: usize, shaper: &mut Shaper) -> u16 {
        let half = u32::from(self.look.settings.text_height() / 2);
        // From the block at `index` to the picture. The gap above the first
        // block counts only if it starts a page.
        let mut taken = u32::from(self.gap_above(picture));
        let (mut headings, mut lines, mut only_headings) = (0, 0, true);
        let mut index = picture;
        while !self.starts_page(index) && headings <= half {
            index -= 1;
            self.divide_tables_at(index, shaper);
            let block = self.block(index);
            let is_text = matches!(block.content, Content::Text(_));
            let is_heading = block.heading.is_some();
            let is_title = is_heading || (is_text && block.align == Align::Center);
            if !is_title || self.table(index).is_some() {
                break;
            }
            let rows = self.plain_rows(index, shaper);
            only_headings &= is_heading;
            lines += rows.len();
            if !only_headings && lines > CAPTION_LINES {
                break;
            }
            taken += height(&rows);
            if only_headings {
                headings = taken;
            }
            taken += u32::from(rows[0].gap);
            if rows[0].new_page {
                headings = taken;
            }
        }
        if headings > half { 0 } else { headings as u16 }
    }

    /// The width and height of a picture, before a caption takes room from it.
    fn picture_size(&self, index: usize) -> (u16, u16) {
        let settings = &self.look.settings;
        let room = (
            (self.style(index).width / PIXEL) as u16,
            settings.text_height(),
        );
        match self.block(index).content {
            Content::Image {
                size: Some(size),
                wanted,
                ..
            } => self.look.picture_size(size, wanted, room),
            // The box for a picture that cannot be read.
            _ => {
                let line = self.look.line_height(settings.size as i32 * PIXEL);
                (room.0, (BOX_LINES * line).min(room.1))
            }
        }
    }

    /// Where a picture is shown, given the area of its row. One that is alone
    /// in its file is in the middle of the page.
    fn place_picture(&self, index: usize, row: Area) -> Area {
        let (width, height) = self.picture_size(index);
        // Narrower in the same shape, if a caption took some of its height.
        let width = match row.height < height {
            true => (u32::from(width) * u32::from(row.height) + u32::from(height) / 2)
                .div_euclid(height.into())
                .max(1) as u16,
            false => width,
        };
        let is_alone = self.visible.len() == 1;
        let free = row.width - width;
        let block = self.block(index);
        let settings = &self.look.settings;
        let x = match block.align {
            // Equal margins leave the middle of the page as that of the box,
            // also where they are limited to less equal ones.
            align
                if (is_alone || align == Align::Center)
                    && block.margin_left == block.margin_right =>
            {
                settings.margins.left + (settings.text_width() - width) / 2
            }
            _ if is_alone => row.x + free / 2,
            Align::Center => row.x + free / 2,
            Align::Right => row.x + free,
            Align::Left | Align::Justify => row.x,
        };
        let top = match is_alone {
            true => settings.text_top() + (settings.text_height() - row.height) / 2,
            false => row.y,
        };
        Area {
            x,
            y: top,
            width,
            height: row.height,
        }
    }

    fn paragraph_rows(&mut self, index: usize, shaper: &mut Shaper) -> Vec<Row> {
        let paragraph = self.paragraphs[index].as_ref();
        if paragraph.is_none_or(|paragraph| paragraph.lines.is_empty()) {
            self.shape_paragraph(index, self.style(index), shaper);
            self.break_paragraph(index, shaper);
        }

        let block = self.block(index);
        // Without letters or digits it is an ornament, such as "* * *", that
        // marks a scene break.
        let is_ornament = matches!(&block.content, Content::Text(text)
            if !text.text.contains(char::is_alphanumeric));
        let is_heading = block.heading.is_some();
        let lines = self.paragraph(index).lines.len();
        let beside_cap = self.paragraph(index).lines_beside_cap();
        let row = |line: usize| {
            let glued = line > 0 && line < beside_cap;
            let keep = match line {
                0 => is_ornament,
                // A page turn does not split a word with an added hyphen.
                _ => {
                    let after_hyphen = self.paragraph(index).lines[line - 1].hyphen;
                    glued || is_heading || after_hyphen || keeps_with_line_above(line, lines)
                }
            };
            Row {
                block: index as u32,
                line: line as u32,
                height: self.look.line_height(self.text_size(&[(index, line)])),
                keep,
                glued,
                ..Row::default()
            }
        };
        (0..lines).map(row).collect()
    }

    /// Shapes the words of a block of text, unless they are still right from
    /// another look.
    fn shape_paragraph(&mut self, index: usize, style: ParagraphStyle, shaper: &mut Shaper) {
        let shaped = self.paragraphs[index].take();
        let Content::Text(text) = &self.block(index).content else {
            return;
        };
        let look = &self.look;
        let context = Context { text, look, style };
        let paragraph = shaped
            .filter(|shaped| shaped.suits(&context, shaper))
            .unwrap_or_else(|| Paragraph::new(&context, shaper));
        self.paragraphs[index] = Some(paragraph);
    }

    /// Breaks the lines of a block whose words are shaped.
    fn break_paragraph(&mut self, index: usize, shaper: &Shaper) {
        let paragraph = self.paragraphs[index].take();
        let Content::Text(text) = &self.block(index).content else {
            return;
        };
        let context = Context {
            text,
            look: &self.look,
            style: self.style(index),
        };
        self.paragraphs[index] = paragraph.map(|mut paragraph| {
            paragraph.break_lines(&context, shaper);
            paragraph
        });
    }

    /// The size of the largest text on lines of blocks.
    fn text_size(&self, lines: &[(usize, usize)]) -> Unit {
        let sizes = lines
            .iter()
            .map(|&(index, line)| match &self.block(index).content {
                Content::Text(text) => self.paragraph(index).line_size(text, line),
                _ => 0.0,
            });
        self.look.size(sizes.fold(0.0, f32::max))
    }

    /// Starts new pages until the rest fits on the last one.
    fn end_full_pages(&mut self) {
        let page_height = self.look.settings.text_height();
        while let Some(length) = page_length(&self.rows, page_height) {
            self.rows.drain(..length);
            let row = self.rows[0];
            let position = self.row_position(&row);
            let block = self.visible[row.block as usize].block;
            self.page_starts.push(PageStart {
                block: row.block,
                line: row.line,
                position: position as u32,
                pictures: self.section.pictures_before(block, position) as u32,
            });
        }
    }

    fn row_position(&self, row: &Row) -> usize {
        // Of cells side by side in a table, the first one with text there
        // counts. It comes first in the book.
        let (index, line) = self.lines_on(row.block as usize, row.line as usize)[0];
        let block = self.block(index);
        match &block.content {
            Content::Text(text) => {
                let paragraph = self.paragraph(index);
                // In a long paragraph, count on from the last page start in it.
                // In a table with columns, its line is not one of the paragraph.
                let (from, before) = match self.page_starts.last() {
                    Some(last)
                        if last.block == row.block
                            && last.line > 0
                            && self.table(index).is_none() =>
                    {
                        (
                            paragraph.line_start(last.line as usize),
                            last.position as usize,
                        )
                    }
                    _ => (0, block.position),
                };
                let shown = text.text[from..paragraph.line_start(line)].chars();
                before + shown.filter(|c| !c.is_whitespace()).count()
            }
            _ => block.position,
        }
    }

    /// The rows of a page, made from only the blocks on it. The columns of a
    /// table depend on all its cells, so inside of one this begins at its first
    /// block.
    fn page_rows(&mut self, page: usize, shaper: &mut Shaper) -> Vec<Row> {
        let place = |start: &PageStart| (start.block, start.line);
        let start = place(&self.page_starts[page]);
        let next = self.page_starts.get(page + 1).map_or((u32::MAX, 0), place);
        let mut index = start.0 as usize;
        self.divide_tables_at(index, shaper);
        index = self.table(index).map_or(index, |table| table.blocks.start);
        let mut rows = Vec::new();
        while index < self.visible.len() && (index as u32, 0) < next {
            rows.extend(self.block_rows(index, shaper));
            index = self.next_block(index);
        }
        rows.retain(|row| (start..next).contains(&(row.block, row.line)));
        rows
    }

    fn block(&self, index: usize) -> &Block {
        &self.section.blocks[self.visible[index].block]
    }

    /// The block above, if it is not in a table with columns.
    fn above(&self, index: usize) -> Option<&Block> {
        let above = index.checked_sub(1)?;
        self.table(above).is_none().then(|| self.block(above))
    }

    fn paragraph(&self, index: usize) -> &Paragraph {
        self.paragraphs[index]
            .as_ref()
            .expect("rows exist only for paragraphs that are laid out")
    }

    fn style(&self, index: usize) -> ParagraphStyle {
        self.style_in_table(index).unwrap_or_else(|| {
            let visible = &self.visible[index];
            self.look.paragraph(
                self.block(index),
                visible.gap,
                self.above(index),
                visible.is_aligned_by_hand,
            )
        })
    }
}

/// The height of rows without the gaps.
fn height(rows: &[Row]) -> u32 {
    rows.iter().map(|row| u32::from(row.height)).sum()
}

/// The baseline of a line, on a whole pixel. Most of the text size is above
/// it, and the rest of the height is divided equally.
fn baseline(top: u16, height: u16, size: Unit) -> Unit {
    let above = (height as Unit * PIXEL - size) / 2 + size * 4 / 5;
    (top as Unit + (above + PIXEL / 2) / PIXEL) * PIXEL
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{Raise, TextStyle};
    use crate::text::{amaron, literata};

    const LONG: &str = "<p>The river ran slowly past the old mill, and nobody in the
        village could remember a summer that had been so extraordinarily quiet. Even
        the children had stopped shouting, because their grandmother was asleep.</p>";

    pub fn shaper() -> Shaper {
        Shaper::new(vec![literata()], "en")
    }

    pub fn unfinished(css: &str, body: &str) -> Layout {
        let section = Section::from_html(css, body);
        let main = MainStyle::of(&section.blocks);
        Layout::new(section, main, Settings::for_tests())
    }

    pub fn all_pages(layout: &mut Layout, shaper: &mut Shaper) -> Vec<Page> {
        while layout.advance(shaper) {}
        (0..layout.page_count())
            .map(|page| layout.page(page, shaper))
            .collect()
    }

    fn pages(css: &str, body: &str) -> Vec<Page> {
        all_pages(&mut unfinished(css, body), &mut shaper())
    }

    /// The baselines on a page, in pixels.
    pub fn baselines(page: &Page) -> Vec<Unit> {
        let glyphs = page.text.iter().flat_map(|run| &run.glyphs);
        let mut baselines: Vec<Unit> = glyphs.map(|glyph| glyph.y / PIXEL).collect();
        baselines.dedup();
        baselines
    }

    fn line_counts(css: &str, body: &str) -> Vec<usize> {
        let pages = pages(css, body);
        pages.iter().map(|page| baselines(page).len()).collect()
    }

    #[test]
    fn fills_pages_from_the_top() {
        // Each paragraph has five lines.
        let pages = pages("", &LONG.repeat(3));
        assert_eq!(pages.len(), 2);
        let expected: Vec<Unit> = (0..10).map(|line| 56 + 40 + line * 56).collect();
        assert_eq!(baselines(&pages[0]), expected);
        assert_eq!(baselines(&pages[1]), expected[..5]);
        assert_eq!(pages[1].text[0].size, 40 * PIXEL);
    }

    #[test]
    fn close_lines_keep_clear_of_the_ends_of_the_page() {
        let mut layout = unfinished("", &LONG.repeat(4));
        layout.restart(Settings {
            line_spacing: 90,
            ..Settings::for_tests()
        });
        let page = &all_pages(&mut layout, &mut shaper())[0];
        // 4 px are free above the first line of 36 px and below the last one,
        // so 15 lines fit where 15.5 would.
        let expected: Vec<Unit> = (0..15).map(|line| 56 + 4 + 30 + line * 36).collect();
        assert_eq!(baselines(page), expected);
    }

    #[test]
    fn a_page_with_the_default_settings() {
        let section = Section::from_html("", &"<p>one</p>".repeat(40));
        let main = MainStyle::of(&section.blocks);
        let mut layout = Layout::new(section, main, Settings::default());
        let page = &all_pages(&mut layout, &mut Shaper::new(vec![amaron()], "en"))[0];
        assert_eq!(page.text[0].size, 38 * PIXEL);
        assert_eq!(page.text[0].glyphs[0].x, 24 * PIXEL);
        // The descenders of Amaron take a quarter of the text size, and stay
        // above the margin of 12 px.
        let baselines = baselines(page);
        assert_eq!((baselines.len(), baselines[0]), (29, 47));
        assert!(baselines[28] + 38 / 4 < 1448 - 12);
    }

    #[test]
    fn pages_start_at_character_positions() {
        let section = Section::from_html("", &LONG.repeat(3));
        let paragraph = section.length / 3;
        let positions: Vec<usize> = pages("", &LONG.repeat(3))
            .iter()
            .map(|page| page.position)
            .collect();
        assert_eq!(positions, [0, 2 * paragraph]);

        let start_of_line_3 = "Theriverranslowlypasttheoldmill,andnobody\
            inthevillagecouldrememberasummerthathad";
        let body = format!("<p>one</p>{}", LONG.repeat(2));
        let mut layout = unfinished("p { margin: 0 }", &body);
        // A hyphen would move the start of the page up.
        layout.restart(Settings {
            hyphenate: false,
            ..Settings::for_tests()
        });
        let positions: Vec<usize> = all_pages(&mut layout, &mut shaper())
            .iter()
            .map(|page| page.position)
            .collect();
        assert!(positions[1] > 3 + paragraph + start_of_line_3.len());
    }

    #[test]
    fn page_starts_in_long_blocks_count_from_the_start_of_the_block() {
        // Two paragraphs of many pages, and a table with a row of many pages,
        // whose second column has several paragraphs.
        let long = format!("<p>{}</p>", "one two three ".repeat(600));
        let cell = "<p>four five six seven eight nine ten</p>".repeat(30);
        let table = format!("<table><tr><td>a</td><td>{cell}</td></tr></table>");
        let mut layout = unfinished("", &format!("<p>before</p>{long}{long}{table}"));
        while layout.advance(&mut shaper()) {}
        let starts = layout.page_starts().to_vec();
        for block in 1..4 {
            assert!(starts.iter().filter(|start| start.block == block).count() > 2);
        }
        assert!(layout.table(3).is_some());
        for start in starts {
            let (index, line) = layout.lines_on(start.block as usize, start.line as usize)[0];
            let block = layout.block(index);
            let Content::Text(text) = &block.content else {
                panic!("all blocks are text");
            };
            let before = &text.text[..layout.paragraph(index).line_start(line)];
            let count = before.chars().filter(|c| !c.is_whitespace()).count();
            assert_eq!(start.position as usize, block.position + count, "{start:?}");
        }
    }

    #[test]
    fn a_page_may_end_early_for_the_sake_of_a_paragraph() {
        let one = "<p>one</p>";
        // The third line of the last paragraph, which is indented, would end the
        // page, but it ends with a hyphen.
        assert_eq!(line_counts("", &format!("{LONG}{one}{LONG}")), [8, 3]);
        let body = format!("{LONG}{}{LONG}", one.repeat(4));
        assert_eq!(line_counts("", &body), [9, 5]);
        let heading = format!("{LONG}{}<h4>two</h4>{LONG}", one.repeat(3));
        assert_eq!(line_counts("h4 { margin: 0 }", &heading), [8, 6]);
    }

    #[test]
    fn a_heading_is_not_divided() {
        let heading = LONG.replace("<p>", "<h4>").replace("</p>", "</h4>");
        let counts = line_counts("", &format!("{LONG}{heading}"));
        assert_eq!(counts[0], 5);
        assert_eq!(counts.len(), 2);
    }

    #[test]
    fn the_lines_beside_a_drop_cap_stay_together() {
        let css = "p { margin: 0 } span { float: left; font-size: 5em }";
        let text = LONG.replace("<p>The", "<p><span>T</span>he");
        // Four lines would not fit on the first page.
        let body = format!("{}{text}{LONG}", "<p>one</p>".repeat(8));
        let mut layout = unfinished(css, &body);
        let pages = all_pages(&mut layout, &mut shaper());
        assert_eq!(baselines(&pages[0]).len(), 8);
        // The page starts with the letter, which has the first position.
        assert_eq!(pages[1].position, 8 * 3);
        assert_eq!(layout.style(8).indent, 0);
        assert!(layout.style(9).indent > 0);
        let glyphs = pages.iter().flat_map(|page| &page.text);
        assert_eq!(glyphs.filter(|run| run.size > 100 * PIXEL).count(), 1);
    }

    /// Lines of one word, and then a word of parts that are each too wide to
    /// share a line, with `joint` between them.
    fn long_word(before: usize, parts: usize, joint: &str) -> String {
        let word = vec!["m".repeat(20); parts].join(joint);
        format!("<p>{}{word}<br/>one<br/>two</p>", "one<br/>".repeat(before))
    }

    #[test]
    fn a_word_is_not_split_over_a_page_turn() {
        // Pages have ten lines.
        let counts = |before, parts, joint| line_counts("", &long_word(before, parts, joint));
        assert_eq!(counts(9, 2, "&#173;"), [9, 4]);
        // A hyphen of the text is no reason to move a line.
        assert_eq!(counts(9, 2, "-"), [10, 3]);
        // Nor is one higher up on the page.
        assert_eq!(counts(8, 2, "&#173;"), [10, 2]);
        // Four hyphenated lines in a row move together.
        assert_eq!(counts(7, 5, "&#173;"), [7, 7]);
    }

    #[test]
    fn a_page_of_two_lines_splits_a_word_rather_than_stay_empty() {
        let mut layout = unfinished("", &long_word(0, 6, "&#173;"));
        layout.restart(Settings {
            screen: crate::settings::Screen {
                width: 960 + 2 * 56,
                height: 2 * 56 + 2 * 56,
                dpi: 300,
            },
            ..Settings::for_tests()
        });
        let pages = all_pages(&mut layout, &mut shaper());
        let counts: Vec<usize> = pages.iter().map(|page| baselines(page).len()).collect();
        assert_eq!(counts, [2, 2, 2, 2]);
    }

    #[test]
    fn a_word_split_beside_a_drop_cap_takes_the_cap_along() {
        let css = "p { margin: 0 } span { float: left; font-size: 3em }";
        let [first, second] = ["m".repeat(16), "m".repeat(20)];
        // The second line beside the letter would end the page.
        let body = format!(
            "{}<p><span>T</span>one<br/>{first}&#173;{second}<br/>end</p>",
            "<p>one</p>".repeat(8)
        );
        assert_eq!(line_counts(css, &body), [8, 4]);
    }

    #[test]
    fn a_rule_or_ornament_is_not_first_on_a_page() {
        let css = "p { margin: 0 }";
        for scene_break in ["<hr/>", "<p>* * *</p>"] {
            let body = format!("{LONG}{LONG}{scene_break}{LONG}");
            let pages = pages(css, &body);
            // Two lines of the paragraph above go along, and one more for the
            // hyphen before them.
            assert_eq!(baselines(&pages[0]).len(), 7, "{scene_break}");
        }
    }

    #[test]
    fn page_breaks_in_the_book_start_a_page_with_its_gap() {
        let css = ".new { page-break-before: always; margin-top: 4em }";
        let pages = pages(
            css,
            "<p>one</p><p>two</p><p>three</p><p class='new'>four</p>",
        );
        assert_eq!(baselines(&pages[0]), [96, 152, 208]);
        assert_eq!(baselines(&pages[1]), [96 + 160]);
    }

    #[test]
    fn stopping_early_does_not_change_the_pages() {
        let body = LONG.repeat(20);
        let expected = pages("", &body);

        let mut layout = unfinished("", &body);
        let mut shaper = shaper();
        let position = expected[4].position + 1;
        assert_eq!(layout.page_at(position, &mut shaper), Some(4));
        assert!(!layout.is_complete());
        assert_eq!(layout.page_position(4), expected[4].position);
        assert_eq!(layout.page(4, &mut shaper), expected[4]);
        assert_eq!(all_pages(&mut layout, &mut shaper), expected);
    }

    #[test]
    fn a_page_start_names_its_block_and_line() {
        // Pages have ten lines and paragraphs five, but no gaps.
        let mut layout = unfinished("p { margin: 0 }", &format!("<p>one</p>{}", LONG.repeat(3)));
        all_pages(&mut layout, &mut shaper());
        let starts = layout.page_starts();
        let places: Vec<_> = starts
            .iter()
            .map(|start| (start.block, start.line))
            .collect();
        // The last page has at least two lines of its paragraph. It has three,
        // since the line before them ends with a hyphen.
        assert_eq!(places, [(0, 0), (2, 2)]);
        assert!(starts[1].position > layout.block(2).position as u32);
        assert!(starts[1].position < layout.block(3).position as u32);
    }

    #[test]
    fn a_page_from_its_start_is_the_same_as_in_the_whole_section() {
        let row = "<tr><td>one</td><td>two words</td></tr>";
        let table = format!("<table>{}</table>", row.repeat(14));
        let caption = "<p class='c'>The old mill</p>";
        let css = "p { text-indent: 1em; margin: 0 } .c { text-align: center }
            .cap { float: left; font-size: 3em }";
        let body = format!(
            "{LONG}<h2>One</h2><h3>Two</h3><img src='a'/>{caption}{LONG}{table}{LONG}
            <p><span class='cap'>T</span>he old mill</p>{LONG}{table}<p>one</p><hr/>
            {}<img src='a'/>{LONG}",
            "<h2>Two</h2>".repeat(13)
        );
        let new = || with_pictures(css, &body, &[(400, 400); 2]);
        let (mut whole, mut shaper) = (new(), shaper());
        let expected = all_pages(&mut whole, &mut shaper);
        assert!(expected.len() > 9);

        // Each page is the first one after opening, followed by those before.
        for first in 0..expected.len() {
            let mut layout = new();
            layout.use_page_starts(whole.page_starts().to_vec());
            for number in (0..=first).rev() {
                let page = layout.page(number, &mut shaper);
                assert_eq!(page, expected[number], "{number}, opened at {first}");
            }
            assert_eq!(layout.page_count(), expected.len());
        }
    }

    #[test]
    fn a_page_inside_a_table_keeps_the_gaps_of_the_whole_table() {
        // Only the first row has two lines, which puts a quarter of a line
        // between all rows, also those on the next page.
        let long = "word ".repeat(30);
        let rows = "<tr><td>2</td><td>two</td></tr>".repeat(20);
        let body = format!("<table><tr><td>1</td><td>{long}</td></tr>{rows}</table>");
        let pages = pages("", &body);
        let second = baselines(&pages[1]);
        assert!(second.len() > 3);
        assert!(second.windows(2).all(|pair| pair[1] - pair[0] == 56 + 14));
    }

    #[test]
    fn a_drop_cap_of_three_or_four_lines_is_not_divided() {
        // Room is left for one line less than the cap has, two beside a cap of
        // 4em and three beside one of 5em. The lines of the last paragraph have
        // no hyphens that would keep them together.
        for (size, before) in [(4, 8), (5, 7)] {
            let css = format!("p {{ margin: 0 }} span {{ float: left; font-size: {size}em }}");
            let body = "<p>one</p>".repeat(before)
                + "<p><span>T</span>one<br/>two<br/>three<br/>four<br/>five<br/>six</p>";
            assert_eq!(line_counts(&css, &body), [before, 6], "{size}em");
        }
    }

    #[test]
    fn page_starts_of_an_empty_section_change_nothing() {
        let mut empty = unfinished("", "<p> </p>");
        assert!(empty.page_starts().is_empty());
        empty.use_page_starts(Vec::new());
        assert_eq!(empty.page_at(0, &mut shaper()), None);
    }

    #[test]
    fn finds_the_page_of_a_position() {
        let mut layout = unfinished("", &LONG.repeat(3));
        let mut shaper = shaper();
        let second = {
            while layout.advance(&mut shaper) {}
            layout.page_position(1)
        };
        for (position, page) in [(0, 0), (second - 1, 0), (second, 1), (9999, 1)] {
            assert_eq!(layout.page_at(position, &mut shaper), Some(page));
        }
        let mut empty = unfinished("", "<p> </p>");
        assert_eq!(empty.page_at(0, &mut shaper), None);
        assert_eq!(empty.page_count(), 0);
    }

    #[test]
    fn a_position_finds_the_picture_before_its_text() {
        let css = ".new { page-break-before: always }";
        let picture = "<img src='a.png'/>";
        let body = format!("{picture}<p class='new'>one</p>{picture}<p class='new'>two</p>");
        let mut layout = unfinished(css, &body);
        let pages = [0, 2, 3, 6].map(|position| layout.page_at(position, &mut shaper()));
        // The picture before "two" is at the bottom of the page of "one".
        assert_eq!(pages, [0, 1, 1, 2].map(Some));

        let mut pictures = unfinished("", &picture.repeat(12));
        assert_eq!(pictures.page_at(0, &mut shaper()), Some(0));
    }

    #[test]
    fn pages_that_share_a_position_differ_in_their_pictures() {
        // Three pages of pictures share the position of the text after them,
        // and the last two pages that of the end.
        let body = format!("<p>one</p>{0}{0}{0}{LONG}{0}{0}", "<img src='a'/>");
        let mut layout = with_pictures("", &body, &[(400, 400); 5]);
        let pages = all_pages(&mut layout, &mut shaper());
        assert_eq!(pages.len(), 7);
        for (number, page) in pages.iter().enumerate() {
            let pictures = layout.pictures_before(number);
            let mut new = with_pictures("", &body, &[(400, 400); 5]);
            let found = new.page_after_pictures(page.position, pictures, &mut shaper());
            assert_eq!(found, Some(number), "after {pictures} pictures");
        }
    }

    /// All pages of a body with pictures, see [`with_pictures`].
    fn illustrated(css: &str, body: &str, sizes: &[(u32, u32)]) -> Vec<Page> {
        all_pages(&mut with_pictures(css, body, sizes), &mut shaper())
    }

    /// A body whose pictures have these sizes in their own pixels, in order.
    /// The text is 40 px, so one of them is 2.5 px.
    fn with_pictures(css: &str, body: &str, sizes: &[(u32, u32)]) -> Layout {
        let mut section = Section::from_html(css, body);
        let mut sizes = sizes.iter();
        for block in &mut section.blocks {
            if let Content::Image { size, .. } = &mut block.content {
                *size = sizes.next().copied();
            }
        }
        let main = MainStyle::of(&section.blocks);
        Layout::new(section, main, Settings::for_tests())
    }

    /// The left, top, width and height of each picture on each page, from the
    /// corner of the text area of 960 by 560 px.
    fn pictures(pages: &[Page]) -> Vec<Vec<(u16, u16, u16, u16)>> {
        let on_page = |page: &Page| {
            let areas = page.images.iter().map(|image| image.area);
            areas
                .map(|area| (area.x - 56, area.y - 56, area.width, area.height))
                .collect()
        };
        pages.iter().map(on_page).collect()
    }

    /// The width and height of one picture between two lines of text.
    fn shown_size(css: &str, image: &str, size: (u32, u32)) -> (u16, u16) {
        let body = format!("<p>one</p>{image}<p>two</p>");
        let pages = illustrated(css, &body, &[size]);
        let (.., width, height) = pictures(&pages).concat()[0];
        (width, height)
    }

    #[test]
    fn a_picture_without_a_size_has_its_own_pixels() {
        let image = "<img src='a'/>";
        assert_eq!(shown_size("", image, (100, 40)), (250, 100));
        // Also if the book's text is small.
        let css = "p { font-size: 0.5em }";
        assert_eq!(shown_size(css, image, (100, 40)), (250, 100));
    }

    #[test]
    fn a_picture_takes_the_size_that_the_book_gives_it() {
        let size = |css, size| shown_size(css, "<img src='a'/>", size);
        assert_eq!(size("img { width: 50% }", (100, 40)), (480, 192));
        assert_eq!(size("img { height: 50% }", (100, 40)), (700, 280));
        // 16 px are one em, which is the text size of 40 px.
        assert_eq!(size("img { width: 160px }", (100, 40)), (400, 160));
        assert_eq!(size("img { height: 2em }", (100, 40)), (200, 80));
        let image = "<img src='a' width='160' height='64'/>";
        assert_eq!(shown_size("", image, (100, 40)), (400, 160));
        // Both would distort it, so it fits inside of them.
        let css = "img { width: 100%; height: 1em }";
        assert_eq!(size(css, (100, 40)), (100, 40));
        let css = "img { width: 1em; height: 100% }";
        assert_eq!(size(css, (100, 40)), (40, 16));
        // Inside a narrow block, it is relative to that and no wider.
        let css = "p { margin: 0 } div { margin: 0 10% }";
        let image = "<div><img src='a'/></div>";
        assert_eq!(shown_size(css, image, (1000, 100)), (768, 77));
    }

    #[test]
    fn a_block_with_a_width_around_a_picture_limits_it() {
        let size = |css, size| shown_size(css, "<div><img src='a'/></div>", size);
        assert_eq!(size("div { width: 25% }", (1000, 100)), (240, 24));
        let css = "div { width: 25% } img { width: 100% }";
        assert_eq!(size(css, (10, 10)), (240, 240));
        let css = "div { width: 50% } img { width: 50% }";
        assert_eq!(size(css, (10, 10)), (240, 240));
        // 10 em of 40 px.
        let css = "div { width: 10em } img { width: 50% }";
        assert_eq!(size(css, (10, 10)), (200, 200));
        let image = "<div class='a'><div class='b'><img src='a'/></div></div>";
        let css = ".a { width: 50% } .b { width: 50% } img { width: 100% }";
        assert_eq!(shown_size(css, image, (10, 10)), (240, 240));
        // The percentage is of what is around the block, so its own margins do
        // not count twice.
        let css = "div { width: 40%; margin: 0 30% }";
        assert_eq!(size(css, (1000, 100)), (384, 38));
        // The margins of blocks around it do leave less to take it of.
        let nested = "<div class='a'><div class='b'><img src='a'/></div></div>";
        let css = ".a { margin: 0 25% } .b { width: 20% } img { width: 100% }";
        assert_eq!(shown_size(css, nested, (10, 10)), (96, 96));
        // Margins that leave nothing would hide the picture.
        let css = ".a { margin: 0 60% } .b { width: 20% } img { width: 100% }";
        assert_eq!(shown_size(css, nested, (10, 10)), (192, 192));
        // An inline block has a width too, but a plain inline element has none.
        let in_span = "<span><img src='a'/></span>";
        let css = "span { display: inline-block; width: 25% }";
        assert_eq!(shown_size(css, in_span, (1000, 100)), (240, 24));
        let css = "span { width: 25% }";
        assert_eq!(shown_size(css, in_span, (1000, 100)), (960, 96));
        // A block without a width of its own does not change that.
        let css = ".a { width: 25% } .b { width: auto } img { width: 100% }";
        assert_eq!(shown_size(css, image, (10, 10)), (240, 240));
    }

    #[test]
    fn a_picture_in_a_narrow_block_with_auto_margins_is_in_the_middle() {
        let left = |css, image: &str| {
            let body = format!("<p>one</p>{image}<p>two</p>");
            let pages = illustrated(css, &body, &[(100, 100)]);
            pictures(&pages).concat()[0].0
        };
        let in_div = "<div><img src='a'/></div>";
        assert_eq!(left("div { width: 25%; margin: 0 auto }", in_div), 360);
        assert_eq!(left("div { width: 25% }", in_div), 0);
        // Equal margins are in the middle, also where they are limited so that
        // text keeps half of the page.
        let css = "div { width: 40%; margin: 0 30%; text-align: center }";
        assert_eq!(left(css, in_div), 355);
        // Also a picture that is a block of its own.
        let css = "img { display: block; margin: 0 auto; width: 25% }";
        assert_eq!(left(css, "<img src='a'/>"), 360);
    }

    #[test]
    fn padding_around_a_picture_takes_room_like_a_margin() {
        let shown = |css: &str, size| {
            let body = "<p>one</p><div><img src='a'/></div><p>two</p>";
            let pages = illustrated(css, body, &[size]);
            let (left, _, width, _) = pictures(&pages).concat()[0];
            (left, width)
        };
        // A small picture moves with the block, and keeps its size.
        assert_eq!(shown("div { padding-left: 2em }", (100, 40)), (80, 250));
        // A wide one gets narrower, as the text there does.
        let css = "div { padding: 0 10% }";
        assert_eq!(shown(css, (1000, 100)), (96, 768));
        // A block with a width has it inside of its padding.
        let css = "div { width: 25%; padding: 0 2em }";
        assert_eq!(shown(css, (1000, 100)), (80, 240));
        let css = "div { width: 25%; padding: 0 2em; margin: 0 auto }";
        assert_eq!(shown(css, (1000, 100)), (360, 240));
    }

    #[test]
    fn a_picture_is_no_larger_than_the_page() {
        let size = |css, size| shown_size(css, "<img src='a'/>", size);
        assert_eq!(size("", (4000, 1000)), (960, 240));
        assert_eq!(size("", (100, 4000)), (14, 560));
        assert_eq!(
            size("img { width: 300%; height: 90em }", (10, 10)),
            (560, 560)
        );
        assert_eq!(size("img { width: 0 }", (10, 10)), (1, 1));
        assert_eq!(size("", (1, 4_000_000_000)), (1, 560));
    }

    #[test]
    fn a_cover_in_an_svg_wrapper_fills_the_page() {
        let cover = "<svg xmlns:xlink='http://www.w3.org/1999/xlink'>
            <image xlink:href='a'/></svg>";
        assert_eq!(shown_size("", cover, (100, 40)), (960, 384));
        assert_eq!(shown_size("", cover, (40, 100)), (224, 560));
    }

    #[test]
    fn pictures_follow_the_alignment_of_their_text() {
        let css = ".c { text-align: center } .r { text-align: right }
            .j { text-align: justify } p { margin: 0 }";
        let body = "<p><img src='a'/></p><p class='c'><img src='a'/></p>
            <p class='r'><img src='a'/></p><p class='j'><img src='a'/></p>";
        let pages = illustrated(css, body, &[(40, 20); 4]);
        let lefts: Vec<u16> = pictures(&pages).concat().iter().map(|p| p.0).collect();
        assert_eq!(lefts, [0, 430, 860, 0]);
    }

    #[test]
    fn a_picture_alone_in_its_file_is_in_the_middle() {
        let pages = illustrated("", "<img src='a'/>", &[(100, 40)]);
        assert_eq!(pictures(&pages), [[(355, 230, 250, 100)]]);
        // Also a high one with a margin, which must stay on the page.
        let css = "img { } div { margin-top: 3em }";
        let pages = illustrated(css, "<div><img src='a'/></div>", &[(100, 1000)]);
        assert_eq!(pictures(&pages), [[(452, 0, 56, 560)]]);
    }

    #[test]
    fn a_picture_at_the_top_of_a_page_leaves_room_for_its_gap() {
        let css = ".new { page-break-before: always; margin-top: 2em }";
        let body = "<p>one</p><div class='new'><img src='a'/></div><p>two</p>";
        let pages = illustrated(css, body, &[(100, 100)]);
        assert_eq!(pictures(&pages)[1], [(0, 80, 250, 250)]);
        let pages = illustrated(css, body, &[(400, 400)]);
        assert_eq!(pictures(&pages)[1], [(0, 0, 560, 560)]);
        let pages = illustrated(css, body, &[(100, 40)]);
        assert_eq!(pictures(&pages)[1], [(0, 80, 250, 100)]);
    }

    #[test]
    fn a_caption_stays_with_its_picture() {
        let css = ".c { text-align: center; margin: 0 }";
        let body = format!("{LONG}<img src='a'/><p class='c'>The old mill</p>{LONG}");
        let pages = illustrated(css, &body, &[(400, 400)]);
        // The picture gives the caption a line of 56 px and a gap of half of
        // that.
        assert_eq!(pictures(&pages)[1], [(0, 0, 476, 476)]);
        assert_eq!(baselines(&pages[1]), [56 + 476 + 28 + 40]);

        // A small one leaves a page together with its caption.
        let body = format!("{LONG}{LONG}<img src='a'/><p class='c'>The old mill</p>");
        let pages = illustrated(css, &body, &[(40, 20)]);
        assert_eq!(pictures(&pages), [vec![], vec![(0, 0, 100, 50)]]);
        assert_eq!(baselines(&pages[1]), [56 + 50 + 28 + 40]);
    }

    #[test]
    fn a_high_picture_leaves_room_for_the_heading_above_it() {
        let css = "h2 { margin: 0 } .c { text-align: center; margin: 0 }";
        for caption in ["", "<p class='c'>The old mill</p>"] {
            let body = format!("{LONG}<h2>Two</h2><img src='a'/>{caption}");
            let pages = illustrated(css, &body, &[(400, 400)]);
            let last = pages.last().unwrap();
            let area = last.images[0].area;
            assert_eq!(baselines(last).len(), 1 + usize::from(!caption.is_empty()));
            assert!(baselines(last)[0] < i32::from(area.y));
            // Together they fill the page.
            let below = if caption.is_empty() { 0 } else { 28 + 56 };
            assert_eq!(area.y + area.height + below, 56 + 560, "{caption}");
        }

        // Under a long list of headings, it keeps its size.
        let body = "<h2>Two</h2>".repeat(8) + "<img src='a'/>";
        let pages = illustrated(css, &body, &[(400, 400)]);
        assert_eq!(pictures(&pages).concat()[0].3, 560);
    }

    #[test]
    fn other_text_does_not_have_to_stay_with_a_picture() {
        let css = ".c { text-align: center } h2 { text-align: center }
            .new { text-align: center; page-break-before: always }";
        let long = LONG.replace("<p>", "<p class='c'>");
        for after in [
            LONG.to_owned(),
            // Centred, and too long for a caption.
            long,
            "<h2>Two</h2>".to_owned(),
            "<p class='new'>Two</p>".to_owned(),
            "<p>Short</p>".to_owned(),
        ] {
            let body = format!("<p>one</p><img src='a'/>{after}");
            let pages = illustrated(css, &body, &[(400, 400)]);
            let all = pictures(&pages).concat();
            assert_eq!((all[0].2, all[0].3), (560, 560), "{after}");
        }
    }

    #[test]
    fn a_caption_takes_no_more_than_a_quarter_of_the_page() {
        let css = ".far { text-align: center; margin: 5em 0 0 }
            .big { text-align: center; margin: 0; font-size: 3em }";
        // Far more lines than a row count of pixels can add up.
        let many = format!("<p class='big'>{}</p>", "x<br/>".repeat(1500));
        for after in [
            "<p class='far'>Title</p>",
            "<p class='big'>One two three four five six seven eight nine</p>",
            &many,
        ] {
            let body = format!("{LONG}<img src='a'/>{after}");
            let pages = illustrated(css, &body, &[(400, 400)]);
            assert_eq!(pictures(&pages)[1], [(0, 0, 560, 560)], "{after}");
        }
    }

    #[test]
    fn a_picture_leaves_room_for_a_title_that_starts_its_section() {
        let css = ".c { text-align: center; margin: 0 }";
        let body = "<p class='c'>Part one</p><img src='a'/>";
        let pages = illustrated(css, body, &[(400, 400)]);
        assert_eq!(pages.len(), 1);
        // Below a line of 56 px and a gap of half of that.
        assert_eq!(pictures(&pages)[0], [(0, 84, 476, 476)]);

        // Further into a section it is ordinary text.
        let body = format!("{LONG}<p class='c'>Part one</p><img src='a'/>");
        let pages = illustrated(css, &body, &[(400, 400)]);
        assert_eq!(pictures(&pages).concat()[0].3, 560);
    }

    #[test]
    fn a_picture_that_cannot_be_read_has_a_box_of_two_lines() {
        let body = "<p>one</p><img src='a' class='wide'/><p>two</p>";
        let pages = illustrated(".wide { width: 10px }", body, &[]);
        // Below a line of text and the margin of its paragraph.
        assert_eq!(pictures(&pages)[0], [(0, 56 + 40, 960, 112)]);
    }

    #[test]
    fn pictures_do_not_change_the_positions_of_pages() {
        let body = format!("{LONG}<img src='a'/>{LONG}<img src='a'/>");
        let pages = illustrated("", &body, &[(400, 400); 2]);
        let positions: Vec<usize> = pages.iter().map(|page| page.position).collect();
        let length = Section::from_html("", LONG).length;
        assert_eq!(positions, [0, length, length, 2 * length]);
    }

    #[test]
    fn a_large_gap_leaves_the_text_on_the_page() {
        let css = ".far { page-break-before: always; margin-top: 90em }";
        let pages = pages(css, "<p>one</p><p>two</p><p class='far'>For you</p>");
        assert_eq!(baselines(&pages[1]), [96 + 560 / 2]);
    }

    /// The left edge of each line on the first page, in pixels from the
    /// margin.
    fn line_starts(css: &str, body: &str) -> Vec<Unit> {
        let page = &pages(css, body)[0];
        let glyphs = page.text.iter().flat_map(|run| &run.glyphs);
        let mut starts: Vec<(Unit, Unit)> = glyphs.map(|glyph| (glyph.y, glyph.x)).collect();
        starts.dedup_by_key(|start| start.0);
        starts.iter().map(|start| start.1 / PIXEL - 56).collect()
    }

    #[test]
    fn the_indent_replaces_white_space_at_the_start_of_a_paragraph() {
        let body = "<p>one</p><p>&#160;&#160;two</p><p>&#8195;three</p><p>four</p>";
        assert_eq!(line_starts("", body), [0, 48, 48, 48]);
        // The first paragraph after a heading or a scene break has no indent.
        let body = "<p>&#160;one</p><p>&#160;two</p><hr/><p>&#160;three</p>";
        assert_eq!(line_starts("", body), [0, 48, 0]);
        // Only the last word is below an empty line.
        let body = "<p>one</p><p>&#160;<br/>two</p>";
        assert_eq!(baselines(&pages("", body)[0]), [96, 96 + 2 * 56]);
    }

    #[test]
    fn white_space_returns_when_new_settings_remove_the_indent() {
        let css = "p { margin: 1em 0 0 } .near { margin-top: 0.7em }";
        let body = "<p>one</p><p>two</p><p>three</p><p class='near'>&#160;four</p>";
        let mut layout = unfinished(css, body);
        let mut shaper = shaper();
        let mut glyphs = |line_spacing| {
            layout.restart(Settings {
                line_spacing,
                ..Settings::for_tests()
            });
            let page = &all_pages(&mut layout, &mut shaper)[0];
            page.text[0].glyphs[3 + 3 + 5].x / PIXEL - 56
        };
        // The last gap is 12 px smaller than the others. That is less than a
        // quarter of a line of 56 px, but not of one of 40 px.
        assert_eq!(glyphs(140), 48);
        assert_eq!(glyphs(100), 8);
    }

    #[test]
    fn lines_without_an_indent_keep_their_white_space() {
        let css = "p { text-indent: 1em } .verse { text-indent: 0 }";
        let body = "<p>one ordinary paragraph</p><p class='verse'>&#160;&#160;two</p>";
        assert!(line_starts(css, body)[1] > 0);
    }

    #[test]
    fn lines_aligned_with_white_space_stay_aligned() {
        let body = "<p>one</p><p>&#160;&#160;two<br/>&#160;&#160;three</p>";
        let starts = line_starts("", body);
        assert!(starts[1] > 0);
        assert_eq!(starts[1], starts[2]);

        let body = "<p>one</p><p>two<br/>&#160;&#160;three<br/>four</p>";
        let starts = line_starts("", body);
        assert_eq!((starts[1], starts[3]), (0, 0));
        assert!(starts[2] > 0);

        // An empty line says nothing about the others.
        let body = "<p>one</p><p>two<br/>&#160;<br/>three</p>";
        assert_eq!(line_starts("", body)[1], 48);
    }

    #[test]
    fn the_first_block_keeps_its_gap() {
        let css = ".low { margin-top: 2em }";
        let body = "<p class='low'>one</p><p>two</p><p>three</p>";
        assert_eq!(baselines(&pages(css, body)[0])[0], 96 + 80);
    }

    #[test]
    fn a_line_of_small_text_is_as_high_as_the_others() {
        let body = "<p>one ordinary line<br/><small>two</small><br/>three</p>";
        assert_eq!(baselines(&pages("", body)[0]), [96, 96 + 56, 96 + 2 * 56]);
    }

    #[test]
    fn other_settings_give_the_same_pages_as_a_new_layout() {
        let body = LONG.repeat(6);
        let mut layout = unfinished("", &body);
        let mut shaper = shaper();
        all_pages(&mut layout, &mut shaper);
        // The second change needs a heavier font, and the third one other
        // letter shapes.
        for (size, weight) in [(44, 400), (44, 500), (90, 500)] {
            let settings = Settings {
                size,
                weight,
                ..Settings::for_tests()
            };
            layout.restart(settings);
            let section = Section::from_html("", &body);
            let mut new = Layout::new(section, layout.main, settings);
            assert_eq!(
                all_pages(&mut layout, &mut shaper),
                all_pages(&mut new, &mut self::shaper())
            );
        }
    }

    #[test]
    fn places_rules_and_pictures() {
        let css = "hr { margin: 1em 2em }";
        let page = &pages(css, "<p>one</p><hr/><img src='a.png'/>")[0];
        let rule = Area {
            x: 56 + 80,
            y: 56 + 56 + 40,
            width: 800,
            height: 2,
        };
        assert_eq!(page.rules, [rule]);
        let image = Image {
            path: "text/a.png".into(),
            area: Area {
                x: 56,
                y: 56 + 56 + 40 + 2 + 40,
                width: 960,
                height: 112,
            },
        };
        assert_eq!(page.images, [image]);
    }

    /// The place of each glyph of the first page, in pixels from the margin.
    fn glyph_places(css: &str, body: &str) -> Vec<Unit> {
        let page = &pages(css, body)[0];
        let glyphs = page.text.iter().flat_map(|run| &run.glyphs);
        glyphs.map(|glyph| glyph.x / PIXEL - 56).collect()
    }

    /// The width in pixels of a mark in the text of the tests.
    fn mark_width(mark: &str) -> Unit {
        let mut shaper = shaper();
        let look = Look::new(Settings::for_tests(), MainStyle::default());
        let style = TextStyle {
            font: 0,
            size: 1.0,
            bold: false,
            italic: false,
            small_caps: false,
            raise: Raise::None,
        };
        let face = shaper.load(look.face(&style, 40 * PIXEL));
        shaper.word(face, mark).width * 40 / 1000
    }

    #[test]
    fn long_and_wide_marks_stay_on_the_screen() {
        let lists = [
            ("1", 100),
            ("1", 2008),
            ("1", 2_000_000_000),
            ("I", 88),
            ("I", 90),
            ("I", 388),
            ("I", 2000),
            // mm, and seven letters.
            ("a", 351),
            ("a", i32::MAX),
        ];
        let body: String = lists
            .iter()
            .map(|(kind, start)| format!("<ol type='{kind}' start='{start}'><li>x</li></ol>"))
            .collect();
        for size in [38, 50, 70] {
            let mut layout = unfinished("", &body);
            layout.restart(Settings {
                size,
                ..Settings::default()
            });
            for page in all_pages(&mut layout, &mut shaper()) {
                let mut glyphs = page.text.iter().flat_map(|run| &run.glyphs);
                assert!(glyphs.all(|glyph| glyph.x >= 0), "at {size}");
            }
        }
    }

    #[test]
    fn a_mark_stands_left_of_the_text_of_its_item() {
        let css = "p { margin: 0; text-indent: 1em } ol { margin: 0 0 0 4em; padding: 0 }";
        // The paragraph is longer than the items, so that it is the main style.
        let body = "<p>ordinary</p><ol start='9'><li><i>a</i></li><li>b</li></ol>";
        let places = glyph_places(css, body);
        // The items have no indent, and their marks end 16 px before the text
        // at 160 px.
        let [.., nine, _, a, one, _, _, b] = places[..] else {
            panic!("{places:?}");
        };
        assert_eq!((places[0], a, b), (0, 160, 160));
        assert!((nine + mark_width("9.") + 16 - a).abs() <= 1);
        assert!((one + mark_width("10.") + 16 - b).abs() <= 1);
        // The mark of the italic item is upright.
        let page = &pages(css, body)[0];
        let italic = page.text.iter().filter(|run| run.face.italic);
        assert_eq!(italic.map(|run| run.glyphs.len()).sum::<usize>(), 1);
    }

    #[test]
    fn a_list_with_marks_is_inset_from_the_ordinary_text() {
        // The book gives its paragraphs a margin and its list none.
        let css = "p { margin: 0 0 0 2em } ul { margin: 0; padding: 0 }";
        let body = "<p>The ordinary text of this book.</p><ul><li>a</li></ul>";
        let places = glyph_places(css, body);
        // 1.6 times the text size.
        assert_eq!(places.last(), Some(&64));
        assert!(places[places.len() - 2] > 0);
        // A list without marks stays where the book puts it, with the indent
        // of a paragraph.
        let css = format!("{css} li {{ list-style: none }}");
        assert_eq!(glyph_places(&css, body).last(), Some(&48));
    }

    #[test]
    fn marks_do_not_count_in_the_positions_of_pages() {
        let body = format!("<ol>{}</ol>", "<li>one</li>".repeat(12));
        let pages = pages("", &body);
        let positions: Vec<usize> = pages.iter().map(|page| page.position).collect();
        // The margin of the list leaves room for nine items of three letters.
        assert_eq!(positions, [0, 27]);
    }

    #[test]
    fn large_text_makes_its_line_higher() {
        let css = "p { margin: 0 } b { font-size: 2em }";
        let page = &pages(css, "<p>one</p><p>two <b>big</b> words</p><p>three</p>")[0];
        // 40 px text has lines of 56 px, and 80 px text lines of 96 px.
        assert_eq!(baselines(page), [96, 56 + 56 + 72, 56 + 56 + 96 + 40]);
    }

    #[test]
    fn measures_the_quality_of_lines() {
        let mut layout = unfinished("", &format!("{LONG}<p>one</p>"));
        let mut shaper = shaper();
        while layout.advance(&mut shaper) {}
        let mut quality = layout.quality(&mut shaper);
        let expected = Quality {
            lines: 6,
            ..Quality::default()
        };
        assert_eq!(quality, expected);
        quality.add(&expected);
        assert_eq!(quality.lines, 12);
    }
}
