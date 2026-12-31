//! Turns one spine file into a flat list of blocks, ready for layout.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;

use roxmltree::{Document, Node};

use crate::draw::picture;
use crate::epub::{Book, Link};
use crate::style::{
    Align, Cascade, Decoration, Display, Length, Marks, Raise, Style, TextStyle, Transform,
};
use crate::{Error, xml};

/// The content of one spine file.
///
/// Positions count the characters shown before a place, from the start of the
/// file and without white space, so they do not depend on the look.
#[derive(Debug, Default, PartialEq)]
pub struct Section {
    pub blocks: Vec<Block>,
    pub anchors: Vec<Anchor>,
    /// The position of the end of the file.
    pub length: usize,
    /// This is the page about the book that Calibre can add.
    pub is_jacket: bool,
}

/// An element that a link can point to.
#[derive(Debug, PartialEq, Eq)]
pub struct Anchor {
    pub id: String,
    pub position: usize,
    /// The number of pictures and rules that share its position and are before
    /// the element, or are rules that it starts with.
    pub pictures: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub position: usize,
    pub content: Content,
    /// The block starts on a new page.
    pub page_break: bool,
    /// 1 to 6 for the text of h1 to h6.
    pub heading: Option<u8>,
    pub align: Align,
    pub indent: Length,
    /// The margins include those of the elements around the block. The space
    /// between two blocks is the larger of the margins that meet there.
    pub margin_top: Length,
    pub margin_bottom: Length,
    pub margin_left: Length,
    pub margin_right: Length,
    /// The bullet or number of a list item, for its first block with text. It
    /// does not count in positions.
    pub marker: Option<Marker>,
    /// In lists with marks, how far the text is at least inset from that of
    /// ordinary paragraphs, in multiples of the base font size.
    pub list_inset: f32,
    /// The table cell that the block is in.
    pub cell: Option<Cell>,
}

/// The place of a table cell. Tables and rows are numbered through the file,
/// and columns within their row.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub table: u32,
    pub row: u32,
    pub column: u32,
    /// The number of columns that it covers.
    pub span: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Marker {
    pub text: String,
    /// The style of the list item.
    pub style: TextStyle,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    Text(Text),
    Image {
        path: String,
        /// The width and height of the picture in its pixels. None before
        /// [`Section::measure_pictures`] and if the picture cannot be read.
        size: Option<(u32, u32)>,
        wanted: Wanted,
    },
    /// A line across the page, from `hr`.
    Rule,
}

/// The size that the book asks for.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Wanted {
    pub width: Option<Length>,
    pub height: Option<Length>,
    /// The width of the innermost block around the picture that has one, with
    /// its share of the page width. None is the whole width.
    pub within: Option<Length>,
    /// As large as the page allows, as a cover in an SVG wrapper is shown.
    pub fills: bool,
}

/// A paragraph with white space collapsed. A `'\n'` is a forced line break.
/// The text of a blank line is empty.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Text {
    pub text: String,
    /// Cover the text without gaps.
    pub runs: Vec<Run>,
    /// The length in bytes of the drop cap at the start, or 0. There is text
    /// after it.
    pub cap: usize,
    /// In order and without overlap.
    pub links: Vec<TextLink>,
    /// The parts with a line under or through them, in order and without
    /// overlap. They are beside the runs, so that they move no text.
    pub decorated: Vec<(Range<usize>, Decoration)>,
}

/// The part of a paragraph that is a link to a place in the book.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLink {
    /// Byte range in the paragraph.
    pub range: Range<usize>,
    pub target: Link,
    /// Some of it is raised, as the mark of a note often is.
    pub is_raised: bool,
}

/// A stretch of text in one style.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// Byte range in the paragraph.
    pub range: Range<usize>,
    pub style: TextStyle,
}

impl Section {
    /// Reads a spine file and its style sheets from the book.
    pub fn read(book: &Book, path: &str) -> Result<Self, Error> {
        let text = book.read_text(path)?;
        let load_sheet = |sheet: &str| book.read_text(sheet).ok();
        Self::parse(&text, path, &book.fonts.names, load_sheet)
    }

    /// Finds the size of each picture, which layout needs. This reads only as
    /// much of the start of its file as the header takes, and each file once.
    pub fn measure_pictures(&mut self, book: &Book) {
        let mut sizes = HashMap::new();
        for block in &mut self.blocks {
            let Content::Image { path, size, .. } = &mut block.content else {
                continue;
            };
            *size = *sizes
                .entry(path.clone())
                .or_insert_with(|| picture_size(|part| book.read_start(path, part).ok()));
        }
    }

    /// Reads text that is in no book, such as the definition of a word: a style
    /// sheet, and what stands in the body of a file.
    pub fn from_body(css: &str, body: &str) -> Result<Self, Error> {
        let text = format!("<html><head><style>{css}</style></head><body>{body}</body></html>");
        Self::parse(&text, "the text", &[], |_| None)
    }

    /// Reads a page that exists only in a test.
    #[cfg(test)]
    pub fn from_html(css: &str, body: &str) -> Self {
        Self::from_html_of_book(&[], css, body)
    }

    /// The same in a book that carries the families with these names.
    #[cfg(test)]
    pub fn from_html_of_book(families: &[String], css: &str, body: &str) -> Self {
        let text = format!("<html><head><style>{css}</style></head><body>{body}</body></html>");
        Self::parse(&text, "text/one.xhtml", families, |_| None).unwrap()
    }

    /// The number of pictures and rules right before the block at `index` that
    /// share a position with it, or with what comes there.
    pub fn pictures_before(&self, index: usize, position: usize) -> usize {
        let before = self.blocks[..index].iter().rev();
        let shared = before.take_while(|block| block.position == position);
        shared.filter(|block| !block.is_blank()).count()
    }

    /// `families` are the names of those that the book carries. `load_sheet`
    /// returns the text of a style sheet, or None if the book lacks it.
    fn parse(
        text: &str,
        path: &str,
        families: &[String],
        load_sheet: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, Error> {
        let text = xml::replace_entities(text);
        let document = xml::parse(&text, path)?;
        let sheets = style_sheets(&document, path, load_sheet);
        let mut builder = Builder {
            cascade: Cascade::new(&sheets, families),
            path,
            section: Section {
                is_jacket: is_jacket(&document),
                ..Section::default()
            },
            open: Text::default(),
            open_position: 0,
            container: Container::default(),
            space_above: Length::default(),
            padding_above: Length::default(),
            page_break: false,
            next_number: 1,
            marker: None,
            line_ends: Vec::new(),
            next_cell: Cell::default(),
            link: None,
            in_link: false,
        };
        builder.add_element(document.root_element(), &Style::default());
        builder.section.move_anchors_past_rules();
        Ok(builder.section)
    }

    /// A link to a rule, or to a chapter with one above its heading, means
    /// what comes after it, so the place of the anchor has passed the rule. A
    /// picture there is what is meant.
    fn move_anchors_past_rules(&mut self) {
        for anchor in &mut self.anchors {
            let blocks = &self.blocks;
            let first = blocks.partition_point(|block| block.position < anchor.position);
            let shared = blocks[first..]
                .iter()
                .take_while(|block| block.position == anchor.position)
                .filter(|block| !block.is_blank());
            let rules = shared
                .skip(anchor.pictures)
                .take_while(|block| matches!(block.content, Content::Rule))
                .count();
            anchor.pictures += rules;
        }
    }
}

/// The size of a picture in a file, of which `read_start` gives at most as many
/// bytes as asked for.
fn picture_size(mut read_start: impl FnMut(usize) -> Option<Vec<u8>>) -> Option<(u32, u32)> {
    /// The header of nearly every picture ends within the first of these, and
    /// that of all but a few within the second.
    const PARTS: [usize; 3] = [4 << 10, 64 << 10, usize::MAX];
    for part in PARTS {
        let start = read_start(part)?;
        let size = picture::size(&start);
        // Only a JPEG can have its size further in than this. The others have
        // it at a fixed place.
        if size.is_some() || start.len() < part || !start.starts_with(b"\xff\xd8") {
            return size;
        }
    }
    None
}

/// The text of the linked and embedded style sheets in document order, without
/// those whose `media` is `print`.
fn style_sheets(
    document: &Document,
    path: &str,
    load_sheet: impl Fn(&str) -> Option<String>,
) -> Vec<String> {
    let for_print = |node: &Node| {
        let media = node.attribute("media").unwrap_or_default();
        media.trim().eq_ignore_ascii_case("print")
    };
    let sheet = |node: Node| match node.tag_name().name() {
        "style" | "link" if for_print(&node) => None,
        "style" => node.text().map(str::to_owned),
        "link" => {
            let is_sheet = node.attribute("rel")?.eq_ignore_ascii_case("stylesheet");
            let href = node.attribute("href").filter(|_| is_sheet)?;
            load_sheet(&Link::resolve(path, href).path)
        }
        _ => None,
    };
    document.descendants().filter_map(sheet).collect()
}

fn is_jacket(document: &Document) -> bool {
    document.descendants().any(|node| {
        node.attribute("name") == Some("calibre-content")
            && node.attribute("content") == Some("jacket")
    })
}

impl Block {
    /// A paragraph that shows nothing, such as one with only a non-breaking
    /// space.
    pub fn is_blank(&self) -> bool {
        matches!(&self.content, Content::Text(text) if text.text.trim().is_empty())
    }

    /// The length of its text in bytes.
    pub fn text_length(&self) -> usize {
        match &self.content {
            Content::Text(text) => text.text.len(),
            _ => 0,
        }
    }
}

/// Walks the XML tree and collects blocks.
struct Builder<'a> {
    cascade: Cascade<'a>,
    /// The spine file, which image paths are relative to.
    path: &'a str,
    section: Section,
    /// The paragraph being collected, and the position where it starts.
    open: Text,
    open_position: usize,
    container: Container,
    /// The collapsed margins since the last block or padding.
    space_above: Length,
    /// Padding since the last block, and the margins that it keeps apart.
    padding_above: Length,
    /// A page break is due before the next block.
    page_break: bool,
    /// The number of the next item in the list around.
    next_number: i32,
    /// The mark of a list item that has no text yet.
    marker: Option<Marker>,
    /// Where lines of preformatted text end in the open paragraph.
    line_ends: Vec<usize>,
    /// Where the next cell of a table goes.
    next_cell: Cell,
    /// Where the link around the open text leads.
    link: Option<Link>,
    /// The open text is that of a link, also of one out of the book.
    in_link: bool,
}

/// What a block takes from the block elements around it.
#[derive(Clone, Copy, Default)]
struct Container {
    style: Style,
    heading: Option<u8>,
    margin_left: Length,
    margin_right: Length,
    within: Option<Length>,
    /// One of the blocks with a width is in the middle.
    centred: bool,
    list_inset: f32,
    cell: Option<Cell>,
}

impl Container {
    /// The width that limits the pictures inside an element of a style, which
    /// is a child of this container.
    fn within_of(&self, style: &Style) -> Option<Length> {
        // Without a block that has a width around it, a percentage is one of
        // what the side margins of the outer blocks leave of the page. Only
        // their percentages count: the others are small in real books, and a
        // large one must not make the pictures vanish.
        let margins = self.margin_left.percent + self.margin_right.percent;
        let taken = if margins < 100.0 { margins } else { 0.0 };
        let page = Length {
            base: 0.0,
            percent: 100.0 - taken,
        };
        // A width of 0 would hide them.
        let width = style.width.filter(|w| w.base > 0.0 || w.percent > 0.0);
        width
            .map(|width| width.of(self.within.unwrap_or(page)))
            .or(self.within)
    }
}

impl Builder<'_> {
    fn add_element(&mut self, element: Node, parent: &Style) {
        let style = self.cascade.style(element, parent);
        if style.display == Display::None {
            return;
        }
        let name = element.tag_name().name();
        // Older books name their link targets with <a name="...">.
        let old_id = element.attribute("name").filter(|_| name == "a");
        if let Some(id) = element.attribute("id").or(old_id) {
            let (position, blocks) = (self.section.length, self.section.blocks.len());
            self.section.anchors.push(Anchor {
                id: id.to_owned(),
                position,
                pictures: self.section.pictures_before(blocks, position),
            });
        }
        // Links do not nest, but an `a` that only names a place can be in one.
        let is_link = name == "a" && element.has_attribute("href");
        if is_link {
            self.in_link = true;
            let href = element.attribute("href").filter(|href| !is_external(href));
            self.link = href.map(|href| Link::resolve(self.path, href));
        }
        match name {
            // Converted books mark page breaks with a styled `br`.
            "br" if style.break_before || style.break_after => {
                self.close_paragraph();
                self.page_break = true;
            }
            "br" => self.add_line_break(&style),
            "img" => {
                let wanted = Wanted {
                    width: style.width,
                    height: style.height,
                    within: self.container.within,
                    fills: false,
                };
                let centred = style.display.is_block() && style.auto_margins == [true; 2];
                let centred = centred || self.container.centred;
                self.add_image(element.attribute("src"), wanted, centred);
            }
            // Covers often wrap a plain image in SVG. Other SVG is not drawn.
            "svg" => {
                const HREF: (&str, &str) = ("http://www.w3.org/1999/xlink", "href");
                let wanted = Wanted {
                    fills: true,
                    ..Wanted::default()
                };
                for node in element.descendants() {
                    if node.tag_name().name() == "image" {
                        let source = node.attribute(HREF).or(node.attribute("href"));
                        self.add_image(source, wanted, false);
                    }
                }
            }
            _ if style.display.is_block() => self.add_block_element(element, &style),
            _ => {
                let outer = self.container.within;
                if style.display == Display::InlineBlock {
                    self.container.within = self.container.within_of(&style);
                }
                let starts_paragraph = self.open.text.is_empty();
                self.add_children(element, &style);
                if style.float_left && starts_paragraph && self.is_cap(parent) {
                    self.open.cap = self.open.text.trim_end().len();
                }
                self.container.within = outer;
            }
        }
        if is_link {
            self.link = None;
            self.in_link = false;
        }
    }

    /// Whether the open text, which floats at the left, is a large letter at
    /// the start of a paragraph. It can have a quote before it. `around` is
    /// the style of the text after it.
    fn is_cap(&self, around: &Style) -> bool {
        let letters = self.open.text.chars().filter(|c| !c.is_whitespace());
        let is_large = |run: &Run| run.style.size > SMALLEST_CAP * around.text.size;
        let Container {
            style,
            heading,
            cell,
            ..
        } = self.container;
        (1..=2).contains(&letters.count())
            && self.open.runs.iter().any(is_large)
            && matches!(style.align, Align::Left | Align::Justify)
            && heading.is_none()
            && cell.is_none()
    }

    fn add_children(&mut self, element: Node, style: &Style) {
        for child in element.children() {
            if child.is_element() {
                self.add_element(child, style);
            } else if child.is_text() {
                self.add_text(child.text().unwrap_or_default(), style);
            }
        }
    }

    fn add_block_element(&mut self, element: Node, style: &Style) {
        self.close_paragraph();
        let outer = self.container;
        let name = element.tag_name().name();
        let centred = style.width.is_some() && style.auto_margins == [true; 2];
        self.container = Container {
            style: *style,
            heading: heading_level(name).or(outer.heading),
            margin_left: outer
                .margin_left
                .plus(style.margin_left)
                .plus(style.padding_left),
            margin_right: outer
                .margin_right
                .plus(style.margin_right)
                .plus(style.padding_right),
            within: outer.within_of(style),
            centred: outer.centred || centred,
            list_inset: outer.list_inset,
            // A table inside a cell is part of its text.
            cell: outer.cell.or_else(|| self.cell(element)),
        };
        self.space_above = self.space_above.max(style.margin_top);
        self.add_padding(style.padding_top);
        self.page_break |= style.break_before;
        let blocks_before = self.section.blocks.len();

        let outer_number = self.next_number;
        match name {
            "ol" | "ul" => {
                let number = element
                    .attribute("start")
                    .and_then(|n| n.trim().parse().ok());
                self.next_number = number.unwrap_or(1);
                self.container.list_inset += self.list_inset(element, style);
            }
            "li" => {
                let mark = self.take_marker(element, style);
                self.marker = mark.map(|text| Marker {
                    text,
                    style: style.text,
                });
                // An item without a list around it needs room too.
                if self.marker.is_some() && self.container.list_inset == 0.0 {
                    self.container.list_inset = MARK_ROOM * style.text.size;
                }
            }
            _ => {}
        }

        if name == "hr" {
            self.add_block(Content::Rule);
        } else {
            self.add_children(element, style);
            self.close_paragraph();
        }

        // Without blocks of its own, the element's margins collapse into the
        // space above the next block. So they do after padding.
        let has_padding = self.add_padding(style.padding_bottom);
        let space_below = match self.section.blocks[blocks_before..].last_mut() {
            Some(last) if !has_padding => &mut last.margin_bottom,
            _ => &mut self.space_above,
        };
        *space_below = space_below.max(style.margin_bottom);
        self.page_break |= style.break_after;
        self.container = outer;
        match name {
            "ol" | "ul" => self.next_number = outer_number,
            "li" => self.marker = None,
            _ => {}
        }
    }

    /// The cell that an element of a table is. This also counts the cells.
    fn cell(&mut self, element: Node) -> Option<Cell> {
        let next = &mut self.next_cell;
        match element.tag_name().name() {
            "table" => {
                next.table += 1;
                // Cells that cover several rows are very rare. A table with one
                // counts as a single cell, so its text stays in one column.
                let covers_rows = |cell: Node| cell.attribute("rowspan").is_some_and(|n| n != "1");
                let is_one_cell = element.descendants().any(covers_rows);
                is_one_cell.then_some(*next)
            }
            "tr" => {
                next.row += 1;
                next.column = 0;
                None
            }
            "td" | "th" => {
                let span = element.attribute("colspan").and_then(|n| n.parse().ok());
                next.span = span.unwrap_or(1).max(1);
                let cell = *next;
                next.column += u32::from(cell.span);
                Some(cell)
            }
            _ => None,
        }
    }

    /// Adds padding above the next block, and returns whether there is any.
    /// The margins before it no longer collapse with those after it.
    fn add_padding(&mut self, padding: Length) -> bool {
        if padding.base <= 0.0 && padding.percent <= 0.0 {
            return false;
        }
        if let Some(last) = self.section.blocks.last_mut() {
            let below = std::mem::take(&mut last.margin_bottom);
            self.space_above = self.space_above.max(below);
        }
        let space = std::mem::take(&mut self.space_above);
        self.padding_above = self.padding_above.plus(space).plus(padding);
        true
    }

    /// The mark of a list item, which also counts it.
    fn take_marker(&mut self, item: Node, style: &Style) -> Option<String> {
        let value = item.attribute("value").and_then(|n| n.trim().parse().ok());
        let number = value.unwrap_or(self.next_number);
        self.next_number = number.saturating_add(1);
        let is_list_item = style.display == Display::ListItem;
        is_list_item.then(|| marker(style.marks, number))?
    }

    /// The room that the marks of a list need left of its text, so that they
    /// do not leave the screen. It is wider than usual for long numbers.
    fn list_inset(&mut self, list: Node, style: &Style) -> f32 {
        let start = self.next_number;
        let items = list
            .children()
            .filter(|item| item.tag_name().name() == "li");
        let widest = items
            .filter_map(|item| {
                let style = self.cascade.style(item, style);
                let shown = style.display != Display::None;
                let mark = shown.then(|| self.take_marker(item, &style))??;
                // Half of the text size for each character is room enough
                // for most marks. Long or wide ones need their width.
                let length = 0.5 * mark.chars().count() as f32;
                Some(length.max(width_of(&mark)).max(MARK_ROOM) * style.text.size)
            })
            .fold(0.0, f32::max);
        self.next_number = start;
        widest
    }

    /// Images are always blocks of their own, also within a line of text.
    fn add_image(&mut self, source: Option<&str>, wanted: Wanted, centred: bool) {
        if let Some(source) = source {
            self.close_paragraph();
            let path = Link::resolve(self.path, source).path;
            self.add_block(Content::Image {
                path,
                size: None,
                wanted,
            });
            if let Some(block) = self.section.blocks.last_mut().filter(|_| centred) {
                block.align = Align::Center;
            }
        }
    }

    fn add_block(&mut self, content: Content) {
        let Container { style, heading, .. } = self.container;
        let marker = match &content {
            Content::Text(text) if !text.text.trim().is_empty() => self.marker.take(),
            _ => None,
        };
        self.section.blocks.push(Block {
            position: self.open_position,
            content,
            page_break: self.page_break && !self.section.blocks.is_empty(),
            heading,
            align: style.align,
            indent: style.indent,
            margin_top: self.padding_above.plus(self.space_above),
            margin_bottom: Length::default(),
            margin_left: self.container.margin_left,
            margin_right: self.container.margin_right,
            marker,
            list_inset: self.container.list_inset,
            cell: self.container.cell,
        });
        self.space_above = Length::default();
        self.padding_above = Length::default();
        self.page_break = false;
        self.open_position = self.section.length;
    }

    fn close_paragraph(&mut self) {
        if !self.open.text.is_empty() {
            let mut text = std::mem::take(&mut self.open);
            text.join_wrapped_lines(&std::mem::take(&mut self.line_ends));
            text.trim_end();
            if text.text[text.cap..].trim().is_empty() {
                text.cap = 0;
            }
            self.add_block(Content::Text(text));
        }
    }

    fn add_text(&mut self, text: &str, style: &Style) {
        // An empty CDATA section. It must not take the character before it.
        if text.is_empty() {
            return;
        }
        // Positions count the characters that are shown, so a sharp s that
        // becomes two capitals counts twice.
        let text = match style.transform {
            Transform::None => Cow::Borrowed(text),
            Transform::Upper => text.to_uppercase().into(),
            Transform::Lower => text.to_lowercase().into(),
        };
        let text: &str = &text;
        let start = self.open.text.len();
        if style.pre {
            let ends = text.match_indices('\n').map(|(at, _)| start + at);
            self.line_ends.extend(ends);
            self.open.push(text, style.text);
        } else {
            self.open.push_collapsed(text, style.text);
        }
        if let Some(target) = &self.link {
            let is_raised = style.text.raise == Raise::Super;
            self.open.extend_links(start, target, is_raised);
        }
        // Links get no line, however the book asks for one: many converted
        // books underline them.
        if !self.in_link {
            self.open.decorate(start, style.decoration);
        }
        self.section.length += text.chars().filter(|c| !c.is_whitespace()).count();
    }

    fn add_line_break(&mut self, style: &Style) {
        self.open.trim_spaces();
        self.open.push("\n", style.text);
    }
}

impl Text {
    fn push(&mut self, text: &str, style: TextStyle) {
        let start = self.text.len();
        self.text.push_str(text);
        self.extend_runs(start, style);
    }

    /// Adds text with each stretch of white space as one space, and none at
    /// the start of a line.
    fn push_collapsed(&mut self, text: &str, style: TextStyle) {
        let start = self.text.len();
        let is_space = |c: char| c.is_ascii_whitespace();
        let line_start = self.text.is_empty() || self.text.ends_with([' ', '\n']);
        if text.starts_with(is_space) && !line_start {
            self.text.push(' ');
        }
        for word in text.split_ascii_whitespace() {
            self.text.push_str(word);
            self.text.push(' ');
        }
        if !text.ends_with(is_space) {
            self.text.pop();
        }
        self.extend_runs(start, style);
    }

    /// Gives the text from `start` a style.
    fn extend_runs(&mut self, start: usize, style: TextStyle) {
        let end = self.text.len();
        match self.runs.last_mut() {
            _ if start == end => {}
            Some(run) if run.style == style => run.range.end = end,
            _ => self.runs.push(Run {
                range: start..end,
                style,
            }),
        }
    }

    /// Gives the text from `start` its lines, if it has any.
    fn decorate(&mut self, start: usize, decoration: Decoration) {
        let end = self.text.len();
        if start == end || decoration == Decoration::default() {
            return;
        }
        match self.decorated.last_mut() {
            Some((range, last)) if range.end == start && *last == decoration => range.end = end,
            _ => self.decorated.push((start..end, decoration)),
        }
    }

    /// Makes the text from `start` part of a link. A link starts only at
    /// something that shows.
    fn extend_links(&mut self, start: usize, target: &Link, is_raised: bool) {
        let end = self.text.len();
        match self.links.last_mut() {
            Some(link) if link.range.end == start && link.target == *target => {
                link.range.end = end;
                link.is_raised |= is_raised;
            }
            _ if self.text[start..].trim().is_empty() => {}
            _ => self.links.push(TextLink {
                range: start..end,
                target: target.clone(),
                is_raised,
            }),
        }
    }

    /// Many books keep the line breaks of an old text file. Where a line ends
    /// only because the next word had no room, the two lines become one.
    /// `line_ends` are the places where lines may be joined, in order.
    ///
    /// Other such files have a paragraph on each line. They show it by their
    /// long lines, and are left as they are. So is a paragraph in which few
    /// lines ran out of room, such as verse or an index, and so are the
    /// parts of it that are laid out by hand.
    fn join_wrapped_lines(&mut self, line_ends: &[usize]) {
        if line_ends.is_empty() {
            return;
        }
        let lengths = self
            .text
            .split('\n')
            .map(|line| line.trim_end().chars().count());
        let filled = lengths.clone().filter(|&length| length > 0).count();
        if lengths.filter(|&length| length > 80).count() * 10 > filled {
            return;
        }
        // Only the breaks with a line on both sides could be for lack of room.
        let filled_around = |&at: &usize| {
            let above = self.text[..at].rsplit('\n').next().unwrap_or_default();
            let below = self.text[at + 1..].split('\n').next().unwrap_or_default();
            !above.trim().is_empty() && !below.trim().is_empty()
        };
        let between = line_ends.iter().copied().filter(filled_around);
        let is_wrapped = |&at: &usize| is_wrapped(&self.text, at);
        let mut wrapped: Vec<usize> = between.clone().filter(is_wrapped).collect();
        // In running text most of them are.
        if wrapped.len() * 3 <= between.count() {
            return;
        }
        let by_hand = laid_out_by_hand(&self.text);
        wrapped.retain(|at| !by_hand.iter().any(|part| part.contains(at)));
        // From the end, so that the earlier places stay right.
        for &at in wrapped.iter().rev() {
            let above = &self.text[..at];
            let mut last = above.chars().rev();
            // A compound word that was broken at its hyphen.
            let is_compound =
                last.next() == Some('-') && last.next().is_some_and(char::is_alphabetic);
            if is_compound || above.ends_with(' ') {
                self.remove(at);
            } else {
                self.text.replace_range(at..=at, " ");
            }
        }
        if !wrapped.is_empty() {
            self.join_sentence_spaces();
        }
    }

    /// Old text files often set two spaces after a sentence. A line that
    /// breaks between them would be indented, so one of them goes from the
    /// lines that are too long to have been kept as they were.
    fn join_sentence_spaces(&mut self) {
        let mut second_spaces = Vec::new();
        let mut start = 0;
        for line in self.text.split('\n') {
            if line.chars().count() > 64 {
                for (at, _) in line.match_indices("  ") {
                    let ends_sentence = line[..at].ends_with(['.', '?', '!', ':', '"', '\u{201d}']);
                    let is_two = !line[at + 2..].starts_with(' ');
                    if ends_sentence && is_two {
                        second_spaces.push(start + at + 1);
                    }
                }
            }
            start += line.len() + 1;
        }
        for &at in second_spaces.iter().rev() {
            self.remove(at);
        }
    }

    /// Removes a character of one byte.
    fn remove(&mut self, at: usize) {
        self.text.remove(at);
        self.cap -= usize::from(self.cap > at);
        let runs = self.runs.iter_mut().map(|run| &mut run.range);
        let links = self.links.iter_mut().map(|link| &mut link.range);
        let decorated = self.decorated.iter_mut().map(|(range, _)| range);
        for range in runs.chain(links).chain(decorated) {
            range.start -= usize::from(range.start > at);
            range.end -= usize::from(range.end > at);
        }
        self.runs.retain(|run| !run.range.is_empty());
        self.links.retain(|link| !link.range.is_empty());
        self.decorated.retain(|(range, _)| !range.is_empty());
    }

    /// Removes what HTML does not show at the end of a paragraph: spaces and
    /// one line break.
    fn trim_end(&mut self) {
        self.trim_spaces();
        if self.text.ends_with('\n') {
            self.truncate(self.text.len() - 1);
        }
    }

    fn trim_spaces(&mut self) {
        self.truncate(self.text.trim_end_matches(' ').len());
    }

    fn truncate(&mut self, end: usize) {
        // Without this, each line break looks at all the links before it.
        if end == self.text.len() {
            return;
        }
        self.text.truncate(end);
        self.runs.retain(|run| run.range.start < end);
        if let Some(run) = self.runs.last_mut() {
            run.range.end = end;
        }
        self.links.retain(|link| link.range.start < end);
        if let Some(link) = self.links.last_mut() {
            link.range.end = link.range.end.min(end);
        }
        self.decorated.retain(|(range, _)| range.start < end);
        if let Some((range, _)) = self.decorated.last_mut() {
            range.end = range.end.min(end);
        }
    }
}

impl Text {
    /// The number of the link that a byte of the text is in.
    pub fn link_at(&self, offset: usize) -> Option<usize> {
        let next = self.links.partition_point(|link| link.range.end <= offset);
        (self.links.get(next)?.range.start <= offset).then_some(next)
    }

    /// The lines under and through a byte of the text.
    pub fn decoration_at(&self, offset: usize) -> Decoration {
        let next = self
            .decorated
            .partition_point(|(range, _)| range.end <= offset);
        let found = self.decorated.get(next);
        let found = found.filter(|(range, _)| range.start <= offset);
        found.map_or_else(Decoration::default, |&(_, decoration)| decoration)
    }

    /// The size of most of the text.
    pub fn main_size(&self) -> f32 {
        let sizes = self
            .runs
            .iter()
            .map(|run| (run.style.size, run.range.len()));
        most_common(sizes).unwrap_or(1.0)
    }
}

/// The key with the largest sum of weights, or the first of several.
pub fn most_common<K: PartialEq>(items: impl Iterator<Item = (K, usize)>) -> Option<K> {
    let mut sums: Vec<(K, usize)> = Vec::new();
    for (key, weight) in items {
        match sums.iter_mut().find(|(known, _)| *known == key) {
            Some((_, sum)) => *sum += weight,
            None => sums.push((key, weight)),
        }
    }
    let largest = sums.iter().map(|(_, sum)| *sum).max()?;
    let (key, _) = sums.into_iter().find(|(_, sum)| *sum == largest)?;
    Some(key)
}

impl Length {
    /// What this length comes to where a percentage is one of `whole`.
    pub fn of(self, whole: Self) -> Self {
        let share = self.percent / 100.0;
        Length {
            base: self.base + share * whole.base,
            percent: share * whole.percent,
        }
    }

    pub fn plus(self, other: Self) -> Self {
        Length {
            base: self.base + other.base,
            percent: self.percent + other.percent,
        }
    }

    /// The larger of two margins, taken for each part since the page width is
    /// not known here. Negative margins count as zero, because the space above
    /// a block starts there.
    pub fn max(self, other: Self) -> Self {
        Length {
            base: self.base.max(other.base),
            percent: self.percent.max(other.percent),
        }
    }
}

/// The parts of the text, between empty lines, in which a line after the first
/// is indented, as in verse or above a signature.
fn laid_out_by_hand(text: &str) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    let (mut start, mut indented, mut at) = (None, false, 0);
    // The empty line at the end closes the last part.
    for line in text.split('\n').chain([""]) {
        if line.trim().is_empty() {
            if let Some(start) = start.take()
                && indented
            {
                parts.push(start..at);
            }
            indented = false;
        } else if start.is_some() {
            indented |= line.starts_with("  ");
        } else {
            start = Some(at);
        }
        at += line.len() + 1;
    }
    parts
}

/// Whether the line break at `at` is only there because the next word had no
/// room on a line of up to 80 characters. Verse, code and lists have shorter or
/// indented lines, and columns have runs of spaces.
fn is_wrapped(text: &str, at: usize) -> bool {
    let above = text[..at].rsplit('\n').next().unwrap_or_default();
    let below = text[at + 1..].split('\n').next().unwrap_or_default();
    // Empty if the line below starts with white space.
    let word = below.split(char::is_whitespace).next().unwrap_or_default();
    let length = above.trim_end().chars().count();
    !word.is_empty()
        && length <= 80
        && length + word.chars().count() > 64
        && !below.trim_end().contains("   ")
}

/// Whether a reference has a scheme, such as "http:", and so leads out of the
/// book. A colon further on can be part of an anchor.
fn is_external(reference: &str) -> bool {
    let start = reference.split(['/', '#']).next();
    start.is_some_and(|start| start.contains(':'))
}

/// A drop cap is larger than this many times the text beside it.
const SMALLEST_CAP: f32 = 1.2;

/// The inset of a list with marks, in its text size.
const MARK_ROOM: f32 = 1.6;

/// About the width of a mark in its text size, rather too much than too
/// little. The space after it may reach into the page margin.
fn width_of(mark: &str) -> f32 {
    let hundredths: u32 = mark
        .chars()
        .map(|c| match c {
            'M' | 'W' | 'm' | 'w' => 110,
            '1' | 'I' | 'i' | 'l' => 42,
            '.' => 34,
            'A'..='Z' => 80,
            _ => 62,
        })
        .sum();
    hundredths as f32 / 100.0
}

/// The bullet or number of the item with a number in its list.
fn marker(marks: Marks, number: i32) -> Option<String> {
    let (text, upper) = match marks {
        Marks::None => return None,
        Marks::Bullet => return Some("\u{2022}".to_owned()),
        Marks::Roman { upper } if (1..4000).contains(&number) => (roman(number), upper),
        Marks::Letters { upper } if number > 0 => (letters(number), upper),
        // As browsers show what letters cannot say.
        Marks::Decimal | Marks::Roman { .. } | Marks::Letters { .. } => (number.to_string(), false),
    };
    let text = if upper {
        text.to_ascii_uppercase()
    } else {
        text
    };
    Some(text + ".")
}

fn roman(mut number: i32) -> String {
    const PARTS: [(i32, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut out = String::new();
    for (value, letters) in PARTS {
        while number >= value {
            out.push_str(letters);
            number -= value;
        }
    }
    out
}

/// a to z, then aa, ab and so on. The number must be above 0.
fn letters(mut number: i32) -> String {
    let mut out = Vec::new();
    while number > 0 {
        number -= 1;
        out.push(char::from(b'a' + (number % 26) as u8));
        number /= 26;
    }
    out.into_iter().rev().collect()
}

fn heading_level(name: &str) -> Option<u8> {
    match name {
        "h1" => Some(1),
        "h2" => Some(2),
        "h3" => Some(3),
        "h4" => Some(4),
        "h5" => Some(5),
        "h6" => Some(6),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_epub::TestEpub;

    fn parse(css: &str, body: &str) -> Section {
        Section::from_html(css, body)
    }

    /// Each block as text: images and rules by name, page breaks as "| ".
    fn outline(css: &str, body: &str) -> Vec<String> {
        let describe = |block: &Block| {
            let content = match &block.content {
                Content::Text(text) => text.text.clone(),
                Content::Image { path, .. } => format!("image {path}"),
                Content::Rule => "rule".to_owned(),
            };
            format!("{}{content}", if block.page_break { "| " } else { "" })
        };
        parse(css, body).blocks.iter().map(describe).collect()
    }

    fn runs(section: &Section) -> Vec<(&str, TextStyle)> {
        let Content::Text(text) = &section.blocks[0].content else {
            panic!("the first block is not text");
        };
        text.runs
            .iter()
            .map(|run| (&text.text[run.range.clone()], run.style))
            .collect()
    }

    /// The top and bottom margins of each block, in base font sizes.
    fn vertical_margins(css: &str, body: &str) -> Vec<(f32, f32)> {
        let margins = |block: &Block| (block.margin_top.base, block.margin_bottom.base);
        parse(css, body).blocks.iter().map(margins).collect()
    }

    #[test]
    fn lines_stay_on_their_text_when_it_changes() {
        let decorated = |body: &str| {
            let section = parse("", body);
            let Content::Text(text) = &section.blocks[0].content else {
                panic!("the first block is not text");
            };
            let shown = text.decorated.iter();
            let shown = shown.map(|(range, _)| text.text[range.clone()].to_owned());
            shown.collect::<Vec<_>>()
        };
        assert_eq!(decorated("<p>a <u>b <i>c</i> </u> </p>"), ["b c"]);
        assert_eq!(decorated("<p><u>one </u>two</p>"), ["one "]);
        // Other lines that touch stay apart.
        assert_eq!(decorated("<p><u>a</u><s>b</s></p>"), ["a", "b"]);
        // Short lines of an old text file are joined, and the second space
        // after a sentence goes.
        let line = "It was late.  Nobody in the village could remember such a summer as";
        let body = format!("<pre>{line}\n{line}\nthis one. <u>Then</u> it rained.</pre>");
        assert_eq!(decorated(&body), ["Then"]);
    }

    #[test]
    fn collapses_white_space() {
        let body = "\n <p>\n  one <i> two</i>\t\n three&nbsp; </p>\n <p> </p> ";
        assert_eq!(outline("", body), ["one two three\u{a0}"]);
    }

    #[test]
    fn keeps_white_space_in_pre() {
        assert_eq!(outline("", "<pre>a  b\n  c\n</pre>"), ["a  b\n  c"]);
    }

    /// The text of one preformatted element with these lines.
    fn pre(lines: &[&str]) -> String {
        outline("", &format!("<pre>{}</pre>", lines.join("\n"))).remove(0)
    }

    /// A line of words with a length.
    fn line(length: usize) -> String {
        let mut line = "word ".repeat(length / 5 + 1);
        line.truncate(length - 1);
        line + "x"
    }

    #[test]
    fn joins_lines_that_were_broken_for_lack_of_room() {
        let (full, last) = (line(72), "the end.");
        assert_eq!(pre(&[&full, &full, last]), format!("{full} {full} {last}"));
        // Verse and code have shorter lines, or their next line is indented.
        let (short, indented) = (line(50), format!("  {full}"));
        assert_eq!(pre(&[&short, &short]), format!("{short}\n{short}"));
        assert_eq!(pre(&[&full, &indented]), format!("{full}\n{indented}"));
        let spaced = format!("\u{a0}{full}");
        assert_eq!(pre(&[&full, &spaced]), format!("{full}\n{spaced}"));
        // A line of over 80 characters was not made to fit.
        let long = line(100);
        assert_eq!(pre(&[&long, last]), format!("{long}\n{last}"));
        // The next word must not have had room.
        assert_eq!(pre(&[&line(60), "and"]), format!("{}\nand", line(60)));
        let joined = format!("{} stone", line(60));
        assert_eq!(pre(&[&line(60), "stone"]), joined);
    }

    #[test]
    fn keeps_the_lines_of_text_with_a_paragraph_on_each() {
        // Where many lines are longer than 80 characters, a line was never
        // broken for lack of room, also not a shorter one.
        let (full, long) = (line(72), line(100));
        let lines = [long.as_str(), &full, &full, &long];
        assert_eq!(pre(&lines), lines.join("\n"));
        // A long line here and there, such as an address, changes nothing.
        let mut lines = vec![full.as_str(); 10];
        lines.extend(["", &long]);
        let expected = format!("{}\n\n{long}", [full.as_str(); 10].join(" "));
        assert_eq!(pre(&lines), expected);
    }

    #[test]
    fn keeps_the_lines_where_few_of_them_ran_out_of_room() {
        // In verse, casts and indexes some lines are long, but most breaks
        // were made on purpose.
        let (full, short) = (line(70), line(30));
        let lines = [full.as_str(), &short, &short, "", &short];
        assert_eq!(pre(&lines[..3]), format!("{full} {short}\n{short}"));
        let lines = [full.as_str(), &short, &short, &short];
        assert_eq!(pre(&lines), lines.join("\n"));
        // Empty lines say nothing about it.
        let lines = [full.as_str(), &short, "", &short, "", &short];
        assert_eq!(pre(&lines), format!("{full} {short}\n\n{short}\n\n{short}"));
    }

    #[test]
    fn keeps_the_lines_of_a_part_with_an_indented_line() {
        // Verse, a signature: its lines are where the writer put them.
        let full = line(70);
        let lines = [full.as_str(), "end", "  indented"];
        assert_eq!(pre(&lines), lines.join("\n"));
        // An indented first line starts a paragraph, one space is nothing,
        // and another part of the text is not concerned.
        let first = format!("     {full}");
        let lines = [first.as_str(), "end", " one space"];
        assert_eq!(pre(&lines), format!("{first} end\n one space"));
        let lines = [full.as_str(), "end", "", "a", "  b"];
        assert_eq!(pre(&lines), format!("{full} end\n\na\n  b"));
    }

    #[test]
    fn keeps_columns_that_are_made_with_spaces() {
        let row = format!("{}      {}", line(30), line(36));
        assert_eq!(pre(&[&row, &row]), format!("{row}\n{row}"));
        // Spaces above do not keep a line that goes on below apart.
        let full = line(72);
        assert_eq!(pre(&[&row, &full]), format!("{row} {full}"));
    }

    #[test]
    fn joined_lines_have_one_space_between_sentences() {
        // A line that breaks between two spaces would be indented by one.
        let full = format!("{}.  Then {}", line(30), line(36));
        let single = format!("{}. Then {}", line(30), line(36));
        assert_eq!(pre(&[&full, &full]), format!("{single} {single}"));
        // Text that is not reflowed keeps its spaces.
        assert_eq!(pre(&["One.  Two."]), "One.  Two.");
        let short = "No.  1";
        assert_eq!(
            pre(&[short, &full, "end."]),
            format!("{short}\n{single} end.")
        );
    }

    #[test]
    fn joins_the_parts_of_a_compound_word_without_a_space() {
        let (above, below) = (format!("{} well-", line(66)), line(20));
        assert_eq!(pre(&[&above, &below]), format!("{above}{below}"));
        // A dash is not part of a word, and a space at the end is enough.
        let above = format!("{} --", line(69));
        assert_eq!(pre(&[&above, &below]), format!("{above} {below}"));
        let above = format!("{} ", line(72));
        assert_eq!(pre(&[&above, &below]), format!("{above}{below}"));
    }

    #[test]
    fn joins_only_the_lines_of_preformatted_text() {
        let full = line(72);
        let body = format!("<pre>{full}<br/>{full}\n<i>{full}</i>\n{full}</pre>");
        let section = parse("", &body);
        let expected = format!("{full}\n{full} {full} {full}");
        assert_eq!(outline("", &body), [expected]);
        let italic: Vec<usize> = runs(&section).iter().map(|(text, _)| text.len()).collect();
        assert_eq!(italic, [146, 72, 73]);
        // Positions do not change.
        let flowing = format!("<p>{}</p>", [full.as_str(); 4].join(" "));
        assert_eq!(section.length, parse("", &flowing).length);
    }

    #[test]
    fn splits_text_into_styled_runs() {
        let section = parse("", "<p>one <i>two <b>three</b></i><sup>4</sup> </p>");
        let runs = runs(&section);
        let texts: Vec<&str> = runs.iter().map(|(text, _)| *text).collect();
        assert_eq!(texts, ["one ", "two ", "three", "4"]);
        assert!(!runs[0].1.italic);
        assert!(runs[1].1.italic && !runs[1].1.bold);
        assert!(runs[2].1.italic && runs[2].1.bold);
        assert_eq!(runs[3].1.raise, Raise::Super);
    }

    #[test]
    fn joins_runs_of_the_same_style() {
        let section = parse("", "<p>one <span>two</span> three<i> </i></p>");
        assert_eq!(runs(&section).len(), 1);
    }

    #[test]
    fn line_breaks() {
        assert_eq!(outline("", "<p>one <br/> two<br/></p>"), ["one\ntwo"]);
        assert_eq!(outline("", "<p>one</p><p><br/></p>"), ["one", ""]);
    }

    #[test]
    fn text_beside_blocks_becomes_paragraphs() {
        let body = "<div>one <p>two</p> three</div>";
        assert_eq!(outline("", body), ["one", "two", "three"]);
    }

    #[test]
    fn table_cells_become_paragraphs() {
        let body = "<table><tr><td>one</td><td>two</td></tr></table>";
        assert_eq!(outline("", body), ["one", "two"]);
    }

    /// The table, row, column and span of the cell of each block.
    fn cells(body: &str) -> Vec<Option<(u32, u32, u32, u16)>> {
        let place = |block: &Block| {
            let cell = block.cell?;
            Some((cell.table, cell.row, cell.column, cell.span))
        };
        parse("", body).blocks.iter().map(place).collect()
    }

    #[test]
    fn blocks_know_their_table_cell() {
        let body = "<p>a</p>
            <table><caption>b</caption>
              <tr><th colspan='2'>c</th><td><p>d</p><p>e</p></td></tr>
              <tr><td/><td>f</td><td>g</td></tr></table>
            <table><tr><td>h</td></tr></table>";
        let expected = [
            None,
            None,
            Some((1, 1, 0, 2)),
            Some((1, 1, 2, 1)),
            Some((1, 1, 2, 1)),
            Some((1, 2, 1, 1)),
            Some((1, 2, 2, 1)),
            Some((2, 3, 0, 1)),
        ];
        assert_eq!(cells(body), expected);
    }

    #[test]
    fn a_table_inside_a_cell_is_part_of_it() {
        let inner = "<table><tr><td>b</td><td>c</td></tr></table>";
        let body = format!("<table><tr><td>a{inner}</td><td>d</td></tr></table>");
        let (first, second) = (Some((1, 1, 0, 1)), Some((1, 1, 1, 1)));
        assert_eq!(cells(&body), [first, first, first, second]);
    }

    #[test]
    fn a_table_with_cells_over_several_rows_is_one_cell() {
        let body = "<table><tr><td rowspan='2'>a</td><td>b</td></tr>
            <tr><td>c</td></tr></table>";
        let cells = cells(body);
        assert!(cells[0].is_some() && cells.iter().all(|cell| *cell == cells[0]));
        let body = body.replace('2', "1");
        assert_eq!(self::cells(&body)[1], Some((1, 1, 1, 1)));
    }

    /// Each block with its mark before it.
    fn marked(css: &str, body: &str) -> Vec<String> {
        let describe = |block: Block| {
            let text = match block.content {
                Content::Text(text) => text.text,
                Content::Image { .. } => "image".to_owned(),
                Content::Rule => "rule".to_owned(),
            };
            match block.marker {
                Some(mark) => format!("{} {text}", mark.text),
                None => text,
            }
        };
        parse(css, body).blocks.into_iter().map(describe).collect()
    }

    #[test]
    fn list_items_have_bullets_or_numbers() {
        let body = "<ul><li>a</li></ul><ol><li>b</li><li>c</li></ol>";
        assert_eq!(marked("", body), ["\u{2022} a", "1. b", "2. c"]);
        let body = "<ol start='5'><li>a</li><li value='9'>b</li><li>c</li></ol>";
        assert_eq!(marked("", body), ["5. a", "9. b", "10. c"]);
        // A list in a list counts on its own, and a hidden item does not count.
        let body = "<ol><li>a<ol><li>b</li></ol></li><li class='no'>x</li><li>c</li></ol>";
        let css = ".no { display: none }";
        assert_eq!(marked(css, body), ["1. a", "1. b", "2. c"]);
    }

    #[test]
    fn only_items_that_are_shown_as_list_items_have_marks() {
        // Books with bullets in their text show the items as blocks.
        let css = ".plain li { display: block }";
        let body = "<ul class='plain'><li>a</li></ul><ul><li>b</li></ul>";
        assert_eq!(marked(css, body), ["a", "\u{2022} b"]);
    }

    #[test]
    fn numbers_that_letters_cannot_say_are_digits() {
        let body = "<ol type='I'><li value='3999'>a</li><li>b</li><li value='0'>c</li>
            <li value='-3'>d</li><li value='2000000000'>e</li></ol>";
        assert_eq!(
            marked("", body),
            ["MMMCMXCIX. a", "4000. b", "0. c", "-3. d", "2000000000. e"]
        );
        // Letters go on as in browsers, so they stay short.
        let body = "<ol type='a'><li value='27'>a</li><li>b</li><li value='703'>c</li>
            <li value='0'>d</li></ol>";
        assert_eq!(marked("", body), ["aa. a", "ab. b", "aaa. c", "0. d"]);
    }

    #[test]
    fn numbers_can_be_letters_or_roman() {
        let body = "<ol type='a'><li>a</li><li value='26'>z</li><li>aa</li></ol>";
        assert_eq!(marked("", body), ["a. a", "z. z", "aa. aa"]);
        let body = "<ol type='I'><li value='4'>a</li><li value='9'>b</li>
            <li value='40'>c</li><li value='1994'>d</li></ol>";
        assert_eq!(marked("", body), ["IV. a", "IX. b", "XL. c", "MCMXCIV. d"]);
        assert_eq!(
            marked("", "<ol type='i'><li value='8'>a</li></ol>"),
            ["viii. a"]
        );
    }

    #[test]
    fn a_mark_goes_before_the_first_text_of_its_item() {
        let body = "<ul><li><p>&#160;</p><p>a</p><p>b</p></li><li><img src='i'/>c</li></ul>";
        assert_eq!(
            marked("", body),
            ["\u{a0}", "\u{2022} a", "b", "image", "\u{2022} c"]
        );
        // An item without text does not leave its mark to what follows.
        let body = "<ul><li><img src='i'/></li></ul><p>a</p>";
        assert_eq!(marked("", body), ["image", "a"]);
        let body = "<ul><li>a</li></ul>";
        assert_eq!(marked("li { list-style: none }", body), ["a"]);
    }

    #[test]
    fn a_list_with_marks_has_room_for_them() {
        let insets = |css, body: &str| -> Vec<f32> {
            let blocks = parse(css, body).blocks.into_iter();
            blocks.map(|block| block.list_inset).collect()
        };
        let body = "<p>a</p><ul><li>b<ul><li>c</li></ul></li></ul><p>d</p>";
        assert_eq!(insets("", body), [0.0, 1.6, 3.2, 0.0]);
        assert_eq!(insets("li { list-style: none }", body), [0.0; 4]);
        // In the text size, also without a list around the item.
        let css = "ul { font-size: 0.5em }";
        assert_eq!(insets(css, "<ul><li>a</li></ul><li>b</li>"), [0.8, 1.6]);
        // That of the items, as their marks have it.
        let body = "<ol start='100'><li>a</li></ol>";
        assert_eq!(insets("li { font-size: 2em }", body), [4.0]);
        // All items of a list have the room that the longest number takes.
        let body = "<ol start='99'><li>a</li><li>b</li></ol>";
        assert_eq!(insets("", body), [2.0, 2.0]);
    }

    #[test]
    fn rules_and_images() {
        let body = r##"<p>a<img src="../i/a%20b.png"/>b</p><hr/><img alt="no source"/>
            <svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink">
            <title>Cover</title><image xlink:href="c.jpg"/><image href="d.jpg"/></svg>"##;
        assert_eq!(
            outline("", body),
            [
                "a",
                "image i/a b.png",
                "b",
                "rule",
                "image text/c.jpg",
                "image text/d.jpg"
            ]
        );
    }

    /// What each picture of a page wants of its size.
    fn wanted(css: &str, body: &str) -> Vec<Wanted> {
        let blocks = parse(css, body).blocks.into_iter();
        blocks
            .filter_map(|block| match block.content {
                Content::Image { wanted, .. } => Some(wanted),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn pictures_want_the_size_that_the_book_gives_them() {
        let body = "<img src='a'/><img src='b' class='wide'/><img src='c' height='32'/>
            <svg xmlns:xlink='http://www.w3.org/1999/xlink'><image xlink:href='d'/></svg>";
        let base = |base| Some(Length { base, percent: 0.0 });
        let percent = |percent| Some(Length { base: 0.0, percent });
        let expected = [
            Wanted::default(),
            Wanted {
                width: percent(100.0),
                ..Wanted::default()
            },
            Wanted {
                height: base(2.0),
                ..Wanted::default()
            },
            Wanted {
                fills: true,
                ..Wanted::default()
            },
        ];
        assert_eq!(wanted(".wide { width: 100% }", body), expected);
    }

    #[test]
    fn measures_the_pictures_of_a_book() {
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, 3, 2);
        encoder.set_color(png::ColorType::Grayscale);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&[0; 6])
            .unwrap();
        // JPEG files with comments before their size, which are longer than the
        // parts that are read first.
        let jpeg = include_bytes!("../test-pictures/gray.jpg");
        let comment = [b"\xff\xfe\x9c\x42".as_slice(), &[0; 40_000]].concat();
        let long = [&jpeg[..2], &comment, &jpeg[2..]].concat();
        let longer = [&jpeg[..2], &comment, &comment, &jpeg[2..]].concat();
        let body = "<img src='a.png'/><img src='b.jpg'/><img src='gone.png'/>
            <img src='c.svg'/><img src='empty.jpg'/><img src='d.jpg'/>";
        let epub = TestEpub::illustrated(
            body,
            &[
                ("OEBPS/a.png", &png),
                ("OEBPS/b.jpg", &long),
                ("OEBPS/c.svg", b"<svg width='9' height='9'/>"),
                ("OEBPS/empty.jpg", b""),
                ("OEBPS/d.jpg", &longer),
            ],
        );
        let book = Book::open(&epub.path).unwrap();
        let mut section = Section::read(&book, &book.spine[0].path).unwrap();
        let sizes = |section: &Section| -> Vec<_> {
            let blocks = section.blocks.iter();
            blocks
                .filter_map(|block| match block.content {
                    Content::Image { size, .. } => Some(size),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(sizes(&section), [None; 6]);
        section.measure_pictures(&book);
        let square = Some((32, 32));
        assert_eq!(
            sizes(&section),
            [Some((3, 2)), square, None, None, None, square]
        );
    }

    #[test]
    fn reads_no_more_of_a_file_than_its_header_can_need() {
        let parts = |file: &[u8]| {
            let mut parts = Vec::new();
            picture_size(|part| {
                parts.push(part);
                Some(file[..part.min(file.len())].to_vec())
            });
            parts
        };
        let zeros = vec![0; 100_000];
        assert_eq!(parts(&zeros), [4096]);
        // Only a JPEG can have its size far into the file.
        let jpeg = [b"\xff\xd8".as_slice(), &zeros].concat();
        assert_eq!(parts(&jpeg), [4096, 65536, usize::MAX]);
        assert_eq!(parts(&jpeg[..5000]), [4096, 65536]);
    }

    #[test]
    fn skips_hidden_elements() {
        let section = parse(".x { display: none }", "<p>a</p><p id='h' class='x'>b</p>");
        assert_eq!(section.blocks.len(), 1);
        assert_eq!(section.length, 1);
        assert!(section.anchors.is_empty());
    }

    #[test]
    fn breaks_pages_only_between_blocks() {
        let css = ".b { page-break-before: always } .a { page-break-after: always }";
        let body = "<div class='b'><p class='b'>one</p></div><p class='a'>two</p>
            <p class='a'/><p class='b'>three</p><p class='a'>four</p>";
        assert_eq!(outline(css, body), ["one", "two", "| three", "four"]);
        let body = "<p class='a'>one</p><p>two</p>";
        assert_eq!(outline(css, body), ["one", "| two"]);
    }

    #[test]
    fn a_line_break_can_break_the_page() {
        let css = ".b { page-break-before: always } .a { page-break-after: always }";
        let body = "<p>one</p><br class='b'/><p>two<br class='a'/>three</p>";
        assert_eq!(outline(css, body), ["one", "| two", "| three"]);
    }

    #[test]
    fn collapses_margins_of_nested_elements() {
        let css = "div { margin: 3em 0 } p { margin: 1em 0 2em }";
        let body = "<div><p>one</p><p>two</p></div><p>three</p>";
        assert_eq!(
            vertical_margins(css, body),
            [(3.0, 2.0), (1.0, 3.0), (1.0, 2.0)]
        );
    }

    #[test]
    fn margins_of_empty_elements_collapse_into_the_next_block() {
        let css = "p { margin: 0 } .gap { margin: 1em 0 4em } .up { margin-top: -1em }";
        let body = "<p>one</p><p class='gap'/><p>two</p><p class='up'>three</p>";
        assert_eq!(
            vertical_margins(css, body),
            [(0.0, 0.0), (4.0, 0.0), (0.0, 0.0)]
        );
    }

    #[test]
    fn side_margins_add_up() {
        let css =
            "div { margin-left: 1em; margin-right: 5% } p { margin-left: 2em; margin-right: 10% }";
        let section = parse(css, "<div><p>one</p>two</div>");
        assert_eq!(section.blocks[0].margin_left.base, 3.0);
        assert_eq!(section.blocks[0].margin_right.percent, 15.0);
        assert_eq!(section.blocks[1].margin_left.base, 1.0);
    }

    /// The space between each block and the one before it, in base font sizes,
    /// as layout takes it: the larger of the margins that meet.
    fn spaces(css: &str, body: &str) -> Vec<f32> {
        let margins = vertical_margins(css, body);
        let mut below = 0.0;
        margins
            .into_iter()
            .map(|(top, bottom)| {
                let space = f32::max(top, below);
                below = bottom;
                space
            })
            .collect()
    }

    #[test]
    fn padding_adds_to_margins_and_does_not_collapse() {
        let css = "p { margin: 1em 0 } .top { padding-top: 2em }";
        let body = "<p>one</p><p class='top'>two</p><p>three</p>";
        assert_eq!(spaces(css, body), [1.0, 3.0, 1.0]);
        // The margins inside a padded element stay inside of it.
        let css = "p { margin: 1em 0 } div { margin: 3em 0; padding: 2em 0 4em }";
        let body = "<p>one</p><div><p>two</p></div><p>three</p>";
        assert_eq!(spaces(css, body), [1.0, 6.0, 8.0]);
        // Padding of an element without text makes room too.
        let css = "p { margin: 1em 0 } .gap { padding-top: 2em }";
        let body = "<p>one</p><div class='gap'/><p>two</p>";
        assert_eq!(spaces(css, body), [1.0, 4.0]);
        let css = "p { margin: 0 } div { padding: 1em 0 }";
        let body = "<p>one</p><div><div><p>two</p></div></div><p>three</p>";
        assert_eq!(spaces(css, body), [0.0, 2.0, 2.0]);
    }

    #[test]
    fn side_padding_adds_to_side_margins() {
        let css = "div { margin-left: 1em; padding: 0 5% 0 2em } span { padding: 1em }";
        let section = parse(css, "<div><p><span>one</span></p></div><span>two</span>");
        assert_eq!(section.blocks[0].margin_left.base, 3.0);
        assert_eq!(section.blocks[0].margin_right.percent, 5.0);
        // Padding within a line is left out.
        assert_eq!(section.blocks[1].margin_left.base, 0.0);
        assert_eq!(section.blocks[1].margin_top.base, 0.0);
    }

    /// The drop cap of the first block, if it has one.
    fn cap(css: &str, body: &str) -> Option<String> {
        let section = parse(css, body);
        let Content::Text(text) = &section.blocks[0].content else {
            panic!("the first block is not text");
        };
        Some(text.text[..text.cap].to_owned()).filter(|cap| !cap.is_empty())
    }

    #[test]
    fn a_large_letter_that_floats_at_the_start_is_a_drop_cap() {
        let css = ".cap { float: left; font-size: 3em } u { font-size: 3em }
            .float { float: left } .large { font-size: 1.2em }";
        let caps = [
            ("<p><b class='cap'>T</b>he</p>", "T"),
            ("<p><b class='cap'>\u{201c}T</b>he</p>", "\u{201c}T"),
            ("<p> <b class='cap'> I </b> was</p>", "I"),
            // The size can be that of an element inside.
            ("<p><b class='float'><u>T</u></b>he</p>", "T"),
        ];
        for (body, expected) in caps {
            assert_eq!(cap(css, body).as_deref(), Some(expected), "{body}");
        }
        let others = [
            // A word, and a letter that is not large, or that does not float.
            "<p><b class='cap'>The</b> man</p>",
            "<p><b class='float large'>T</b>he</p>",
            "<p><u>T</u>he</p>",
            // Not at the start, or with nothing beside it.
            "<p>and <b class='cap'>T</b>he</p>",
            "<p><b class='cap'>T</b> </p>",
            // Lines that do not start at the left, or are not running text.
            "<p style='text-align: center'><b class='cap'>T</b>he</p>",
            "<h2><b class='cap'>T</b>he</h2>",
            "<table><tr><td><b class='cap'>T</b>he</td></tr></table>",
        ];
        for body in others {
            assert_eq!(cap(css, body), None, "{body}");
        }
    }

    /// simplecss 0.2.2 cannot read them, which `vendor/simplecss` changes.
    #[test]
    fn a_class_name_can_have_any_letter() {
        for letter in ["å", "é", "\u{a0}", "ö", "ж"] {
            let css = format!(".x, .n{letter}n, .y {{ text-align: center }}");
            for class in ["x", &format!("n{letter}n"), "y"] {
                let section = parse(&css, &format!("<p class='{class}'>a</p>"));
                assert_eq!(section.blocks[0].align, Align::Center, "{class}");
            }
        }
    }

    #[test]
    fn a_drop_cap_keeps_its_letters_when_lines_are_joined() {
        let css = ".cap { float: left; font-size: 3em }";
        // One of the two spaces in the cap goes with the line breaks.
        for next in ["h", "\u{e9}"] {
            let body = format!(
                "<pre><b class='cap'>\"  T</b>{next}ere was a man in the village who had seen \
                 all of it before now\nand nobody believed him when he said it. He went on\n\
                 home.</pre>"
            );
            assert_eq!(cap(css, &body).as_deref(), Some("\" T"), "{next}");
        }
    }

    /// Each link as the text that shows it, the place that it leads to and
    /// whether it is raised, for each block with text.
    fn links(body: &str) -> Vec<Vec<(String, String, bool)>> {
        let describe = |text: &Text, link: &TextLink| {
            let anchor = link.target.anchor.as_deref().unwrap_or("-");
            let target = format!("{}#{anchor}", link.target.path);
            (
                text.text[link.range.clone()].to_owned(),
                target,
                link.is_raised,
            )
        };
        let blocks = parse("", body).blocks;
        let texts = blocks.iter().filter_map(|block| match &block.content {
            Content::Text(text) => Some(text),
            _ => None,
        });
        texts
            .map(|text| text.links.iter().map(|link| describe(text, link)).collect())
            .collect()
    }

    fn link(text: &str, target: &str) -> (String, String, bool) {
        (text.to_owned(), target.to_owned(), false)
    }

    #[test]
    fn a_link_covers_a_range_of_its_paragraph() {
        // Within a word, over two runs, and two that touch each other.
        let found = links(
            "<p>ab<a href='two.xhtml#x'>cd</a>ef
             <a href='#y'>one <i>two</i></a><a href='#z'>three</a></p>",
        );
        assert_eq!(
            found,
            [[
                link("cd", "text/two.xhtml#x"),
                link("one two", "text/one.xhtml#y"),
                link("three", "text/one.xhtml#z"),
            ]]
        );
    }

    #[test]
    fn a_link_leaves_out_the_spaces_that_are_not_shown() {
        let found = links("<p>see <a href='#x'>here </a> </p>");
        assert_eq!(found, [[link("here", "text/one.xhtml#x")]]);
    }

    #[test]
    fn a_link_knows_whether_it_is_raised() {
        let found = links(
            "<p>a<a href='#1'><sup>1</sup></a> b<sup><a href='#2'>2</a></sup>
             c<a href='#3'><sub>3</sub></a></p>",
        );
        let raised: Vec<bool> = found[0].iter().map(|(_, _, raised)| *raised).collect();
        assert_eq!(raised, [true, true, false]);
    }

    #[test]
    fn each_paragraph_of_a_link_gets_its_part() {
        let found = links("<a href='#x'><p>one</p><p>two</p></a><p>three</p>");
        let target = "text/one.xhtml#x";
        assert_eq!(
            found,
            [vec![link("one", target)], vec![link("two", target)], vec![]]
        );
    }

    #[test]
    fn links_out_of_the_book_and_links_without_text_are_left_out() {
        let found = links(
            "<p><a href='http://example.com/a#b'>out</a> <a href='mailto:a@b.c'>mail</a>
             <a href='#x'></a><a href='#x'> </a><a href='#x'>&#160;</a><a id='y'>no link</a>
             <a href='#fn:1'>in</a></p>",
        );
        assert_eq!(found, [[link("in", "text/one.xhtml#fn:1")]]);
    }

    #[test]
    fn an_empty_text_node_changes_nothing() {
        let section = parse("", "<p>ab<i><![CDATA[]]></i>c</p>");
        assert_eq!(outline("", "<p>ab<i><![CDATA[]]></i>c</p>"), ["abc"]);
        let shown: String = runs(&section).iter().map(|&(text, _)| text).collect();
        assert_eq!(shown, "abc");
    }

    #[test]
    fn an_empty_text_node_in_a_link_changes_nothing() {
        let body = "<p>ab<a href='#x'><![CDATA[]]></a>c</p>";
        assert_eq!(outline("", body), ["abc"]);
        assert_eq!(links(body), [[]]);
    }

    #[test]
    fn an_anchor_inside_a_link_does_not_end_it() {
        let css = "a { text-decoration: underline }";
        let body = "<p>word<a href='#n'><a id='r'></a>1</a> on</p>";
        assert_eq!(outline(css, body), ["word1 on"]);
        assert_eq!(links(body), [[link("1", "text/one.xhtml#n")]]);
        let section = parse(css, body);
        let Content::Text(text) = &section.blocks[0].content else {
            panic!("the first block is not text");
        };
        // The mark has no line, as other links have none.
        assert_eq!(text.decorated, []);
        let anchor = &section.anchors[0];
        assert_eq!((anchor.id.as_str(), anchor.position), ("r", 4));
    }

    #[test]
    fn a_link_keeps_its_letters_where_lines_are_joined() {
        // The two halves of the word lose the line break between them.
        let line = line(70);
        let body = format!("<pre>{line}\n{line} well-\nknown <a href='#x'>word</a>\n{line}</pre>");
        assert!(outline("", &body)[0].contains("well-known word"));
        let found = links(&body);
        assert_eq!(found, [[link("word", "text/one.xhtml#x")]]);
    }

    #[test]
    fn changes_the_case_of_text_as_the_book_asks() {
        let css = ".up { text-transform: uppercase } .low { text-transform: lowercase }";
        let body = "<p class='up'>Stra\u{df}e <span class='low'>AND \u{c5}</span></p><p>x</p>";
        let section = parse(css, body);
        assert_eq!(outline(css, body), ["STRASSE and \u{e5}", "x"]);
        // Both letters that a sharp s becomes count.
        assert_eq!(section.blocks[1].position, 11);
        assert_eq!(section.length, 12);
    }

    #[test]
    fn blocks_carry_paragraph_style_and_heading_level() {
        let css = "p { text-align: justify; text-indent: 1em }";
        let section = parse(css, "<h2><span>one</span></h2><p>two</p>");
        assert_eq!(section.blocks[0].heading, Some(2));
        assert_eq!(section.blocks[1].heading, None);
        assert_eq!(section.blocks[1].align, Align::Justify);
        assert_eq!(section.blocks[1].indent.base, 1.0);
    }

    #[test]
    fn heading_levels() {
        let body = "<h1>1</h1><h2>2</h2><h3>3</h3><h4>4</h4><h5>5</h5><h6>6</h6>";
        let levels: Vec<_> = parse("", body).blocks.iter().map(|b| b.heading).collect();
        assert_eq!(levels, [1, 2, 3, 4, 5, 6].map(Some));
        assert_eq!(parse("", "<h2><p>2</p></h2>").blocks[0].heading, Some(2));
    }

    #[test]
    fn positions_count_characters_without_white_space() {
        let body = "<h1 id='a'>\u{c5}n&nbsp;e</h1><p>two <a name='b'>three</a></p>
            <img src='c'/><p id='d'/>";
        let section = parse("", body);
        let positions: Vec<usize> = section.blocks.iter().map(|b| b.position).collect();
        assert_eq!(positions, [0, 3, 11]);
        let anchors: Vec<_> = section
            .anchors
            .iter()
            .map(|anchor| (anchor.id.as_str(), anchor.position))
            .collect();
        assert_eq!(anchors, [("a", 0), ("b", 6), ("d", 11)]);
        assert_eq!(section.length, 11);
    }

    #[test]
    fn reads_a_section_with_its_style_sheets() {
        let head = r#"<link rel="stylesheet" href="../a.css"/><link rel="icon" href="i.css"/>
            <link rel="Stylesheet" href="gone.css"/><style>p { text-align: right }</style>"#;
        let page = format!("<html><head>{head}</head><body><p>One</p></body></html>");
        let epub = TestEpub::book(
            r#"<item id="a" href="text/one.xhtml"/>"#,
            r#"<itemref idref="a"/>"#,
            &[
                ("OEBPS/text/one.xhtml", &page),
                ("OEBPS/a.css", "p { text-align: center; text-indent: 2em }"),
            ],
        );
        let book = Book::open(&epub.path).unwrap();
        let section = Section::read(&book, &book.spine[0].path).unwrap();
        assert_eq!(section.blocks[0].align, Align::Right);
        assert_eq!(section.blocks[0].indent.base, 2.0);
    }

    #[test]
    fn leaves_out_a_style_sheet_for_print() {
        let head = r#"<link rel="stylesheet" media="print" href="print.css"/>
            <style media="all">p { text-indent: 2em }</style>
            <style media=" Print ">p { text-indent: 3em }</style>"#;
        let page = format!("<html><head>{head}</head><body><p>One</p></body></html>");
        let load_sheet = |_: &str| Some("p { text-align: right }".to_owned());
        let section = Section::parse(&page, "one.xhtml", &[], load_sheet).unwrap();
        assert_eq!(section.blocks[0].align, Align::Left);
        assert_eq!(section.blocks[0].indent.base, 2.0);
    }

    #[test]
    fn recognises_calibres_jacket_page() {
        let head = |meta| format!("<html><head>{meta}</head></html>");
        let is_jacket = |meta| {
            let section = Section::parse(&head(meta), "one.xhtml", &[], |_| None);
            section.unwrap().is_jacket
        };
        assert!(is_jacket("<meta name='calibre-content' content='jacket'/>"));
        assert!(!is_jacket("<meta name='cover' content='jacket'/>"));
    }

    #[test]
    fn the_main_size_covers_most_of_the_text() {
        let section = parse("small { font-size: 50% }", "<p><small>A</small> word</p>");
        let Content::Text(text) = &section.blocks[0].content else {
            panic!("not text");
        };
        assert_eq!(text.main_size(), 1.0);
    }

    #[test]
    fn reports_a_malformed_file() {
        let result = Section::parse("<html><p></html>", "one.xhtml", &[], |_| None);
        assert!(matches!(result, Err(Error::Xml { path, .. }) if path == "one.xhtml"));
    }
}
