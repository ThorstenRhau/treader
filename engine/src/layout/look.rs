//! Applies the user's settings. They replace the look of the book's ordinary
//! paragraphs, and everything else in the book is seen relative to those.

use super::{PIXEL, Unit};
use crate::blocks::{Block, Content, Section, Wanted, most_common};
use crate::epub::Book;
use crate::settings::Settings;
use crate::style::{Align, Length, TextStyle};
use crate::text::{Face, optical_size};

/// The height of a blank line in the book, as a gap between blocks.
const BLANK_LINE: f32 = 1.2;

/// How many files show what the book's ordinary paragraphs look like. The
/// largest one alone can be an index or notes, with more markup than text.
const MAIN_STYLE_FILES: usize = 5;

/// If less than this percentage of the text in those files has the most common
/// size, the files disagree, as when the largest ones are letters or notes in
/// another size. Then this many more files are read.
const CLEAR_SHARE: usize = 75;
const MORE_FILES: usize = 15;

/// The book's own style for its ordinary paragraphs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MainStyle {
    pub size: f32,
    pub indent: Length,
    pub margin_left: Length,
    pub margin_right: Length,
    /// The space between two such paragraphs.
    pub gap: Length,
}

/// A block that shows something. Blank lines only add to the gap above it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Visible {
    /// The place in the section's blocks.
    pub block: usize,
    pub gap: Length,
    /// The gap above or below a table with columns, in which empty cells take
    /// no room.
    pub gap_beside_columns: Length,
    pub page_break: bool,
    /// White space shifts a line after the first one, as in verse. Found once,
    /// because it takes a walk over all the text.
    pub is_aligned_by_hand: bool,
}

/// The settings together with the book's main style.
#[derive(Clone, Copy)]
pub struct Look {
    pub settings: Settings,
    main: MainStyle,
}

/// The place and shape of a paragraph's lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParagraphStyle {
    pub align: Align,
    /// From the left page margin to the text.
    pub left: Unit,
    pub width: Unit,
    /// Of the first line. Negative if the other lines are indented instead.
    pub indent: Unit,
    /// White space at the start of the text does not show. In many books it is
    /// an indent made by hand, and the user's setting replaces indents.
    pub skips_white_space: bool,
    pub hyphenate: bool,
}

impl MainStyle {
    /// Looks for the most common paragraph style in the largest spine files,
    /// other than Calibre's jacket page.
    pub fn find(book: &Book) -> Self {
        let mut files = book
            .spine_by_size()
            .into_iter()
            .filter_map(|path| Section::read(book, path).ok())
            .filter(|section| !section.is_jacket)
            .map(|section| section.blocks);
        let mut blocks: Vec<Block> = files.by_ref().take(MAIN_STYLE_FILES).flatten().collect();
        if main_size(&blocks).is_some_and(|(_, share)| share < CLEAR_SHARE) {
            blocks.extend(files.take(MORE_FILES).flatten());
        }
        Self::of(&blocks)
    }

    /// The paragraph style with the most characters, of those with the most
    /// common text size.
    pub fn of(blocks: &[Block]) -> Self {
        let visible = visible_blocks(blocks);
        let size = main_size(blocks).map(|(size, _)| size);
        let styles = visible.iter().filter_map(|visible| {
            let block = &blocks[visible.block];
            Some((Self::of_block(block)?, block))
        });
        let weighted = styles
            .filter(|(style, _)| Some(style.size) == size)
            .map(|(style, block)| (style, block.text_length()));
        let Some(main) = most_common(weighted) else {
            return Self::default();
        };

        let is_main = |place: &Visible| Self::of_block(&blocks[place.block]) == Some(main);
        let gaps = visible
            .windows(2)
            .filter(|pair| is_main(&pair[0]) && is_main(&pair[1]))
            .map(|pair| (pair[1].gap, 1));
        // A single paragraph has no gap, but its margins tell the intention.
        let first = visible.iter().find(|place| is_main(place));
        let margins = first.map(|place| {
            let block = &blocks[place.block];
            block.margin_top.max(block.margin_bottom)
        });
        MainStyle {
            gap: most_common(gaps).or(margins).unwrap_or_default(),
            ..main
        }
    }

    /// Everything but the gap. None for images and rules.
    fn of_block(block: &Block) -> Option<Self> {
        let Content::Text(text) = &block.content else {
            return None;
        };
        Some(MainStyle {
            size: text.main_size(),
            indent: block.indent,
            margin_left: block.margin_left,
            margin_right: block.margin_right,
            gap: Length::default(),
        })
    }
}

impl Default for MainStyle {
    fn default() -> Self {
        MainStyle {
            size: 1.0,
            indent: Length::default(),
            margin_left: Length::default(),
            margin_right: Length::default(),
            gap: Length::default(),
        }
    }
}

/// The text size with the most characters, and the percentage that has it.
fn main_size(blocks: &[Block]) -> Option<(f32, usize)> {
    let texts = blocks.iter().filter_map(|block| match &block.content {
        Content::Text(text) => Some((text.main_size(), block.text_length())),
        _ => None,
    });
    let sizes: Vec<(f32, usize)> = texts.collect();
    let size = most_common(sizes.iter().copied())?;
    let all: usize = sizes.iter().map(|(_, length)| length).sum();
    let same = sizes.iter().filter(|(other, _)| *other == size);
    let same: usize = same.map(|(_, length)| length).sum();
    Some((size, same * 100 / all.max(1)))
}

pub fn visible_blocks(blocks: &[Block]) -> Vec<Visible> {
    let mut visible = Vec::new();
    let mut margin = Length::default();
    // Those outside of tables are also counted alone.
    let (mut blank_lines, mut blank_lines_outside) = (0.0, 0.0);
    let mut page_break = false;
    for (place, block) in blocks.iter().enumerate() {
        margin = margin.max(block.margin_top);
        page_break |= block.page_break;
        if block.is_blank() {
            blank_lines += 1.0;
            if block.cell.is_none() {
                blank_lines_outside += 1.0;
            }
            margin = margin.max(block.margin_bottom);
            continue;
        }
        let with_blank = |lines: f32| {
            margin.plus(Length {
                base: lines * BLANK_LINE,
                percent: 0.0,
            })
        };
        visible.push(Visible {
            block: place,
            gap: with_blank(blank_lines),
            gap_beside_columns: with_blank(blank_lines_outside),
            page_break,
            is_aligned_by_hand: is_aligned_by_hand(block),
        });
        margin = Length::default().max(block.margin_bottom);
        (blank_lines, blank_lines_outside) = (0.0, 0.0);
        page_break = false;
    }
    visible
}

impl Look {
    pub fn new(settings: Settings, main: MainStyle) -> Self {
        Look { settings, main }
    }

    /// The size of text whose size in the book is `size`.
    pub fn size(&self, size: f32) -> Unit {
        self.length(Length {
            base: size,
            percent: 0.0,
        })
    }

    pub fn length(&self, length: Length) -> Unit {
        let base = length.base / self.main.size * self.settings.size as f32;
        let percent = length.percent / 100.0 * self.settings.text_width() as f32;
        ((base + percent) * PIXEL as f32).round() as Unit
    }

    /// The size of a picture on the page, in its shape and no larger than
    /// `room`. All are widths and heights in pixels, those of `picture` in its
    /// own.
    pub fn picture_size(
        &self,
        picture: (u32, u32),
        wanted: Wanted,
        room: (u16, u16),
    ) -> (u16, u16) {
        // One pixel of a picture is 1/16 of the text size, as in browsers.
        let natural = |pixels: u32| u64::from(pixels) * u64::from(self.settings.size) / 16;
        // A percentage is one of the room.
        let length = |length: Length, whole: u16| {
            let base = self.length(Length {
                percent: 0.0,
                ..length
            });
            let pixels = base as f32 / PIXEL as f32 + length.percent / 100.0 * f32::from(whole);
            pixels.round() as u64
        };
        // A block with a width around the picture takes the place of the page.
        let room = match wanted.within {
            Some(within) => {
                // Its percentage is one of the text width, not of the room,
                // which the block's own margins have already narrowed.
                let width = length(within, self.settings.text_width());
                let width = width.clamp(1, room.0.max(1).into());
                (width as u16, room.1)
            }
            None => room,
        };
        let (width, height) = match wanted {
            Wanted { fills: true, .. } => (u64::from(room.0), u64::from(room.1)),
            Wanted {
                width: None,
                height: None,
                ..
            } => (natural(picture.0), natural(picture.1)),
            Wanted { width, height, .. } => (
                width.map_or(room.0.into(), |width| length(width, room.0)),
                height.map_or(room.1.into(), |height| length(height, room.1)),
            ),
        };
        let bound = (
            width.min(room.0.into()).max(1),
            height.min(room.1.into()).max(1),
        );
        let (width, height) = fit((picture.0.into(), picture.1.into()), bound);
        (width as u16, height as u16)
    }

    /// The face for text in a style and at a size.
    pub fn face(&self, style: &TextStyle, size: Unit) -> Face {
        let Settings {
            screen,
            family,
            weight,
            ..
        } = self.settings;
        let points = size as f32 / PIXEL as f32 * 72.0 / screen.dpi as f32;
        Face {
            family,
            italic: style.italic,
            weight: if style.bold { weight + 300 } else { weight },
            optical_size: optical_size(points),
            small_caps: style.small_caps,
        }
    }

    /// The height in pixels of a line of text. Large text gets the same space
    /// between the lines as ordinary text.
    pub fn line_height(&self, size: Unit) -> u16 {
        let settings = &self.settings;
        let body = settings.size as i32 * PIXEL;
        let height = size + size.min(body) * (settings.line_spacing as i32 - 100) / 100;
        ((height + PIXEL / 2) / PIXEL) as u16
    }

    /// The gap in pixels above a block. The gap between ordinary paragraphs
    /// disappears, because the indent replaces it, and a larger one stays. It
    /// takes at most half of the page, so that the block is still on it.
    pub fn gap(&self, gap: Length, above: Option<&Block>, block: &Block) -> u16 {
        let line = self.line_height(self.settings.size as i32 * PIXEL) as i32;
        let stands_apart =
            |block: &Block| block.heading.is_some() || !matches!(block.content, Content::Text(_));
        let gap = self.length(gap) / PIXEL;
        let ordinary = self.length(self.main.gap) / PIXEL;
        let gap = if stands_apart(block) || above.is_some_and(stands_apart) {
            gap.max(line / 2)
        } else if gap > ordinary + line / 4 {
            gap
        } else {
            0
        };
        gap.min(self.settings.text_height() as i32 / 2) as u16
    }

    /// `gap` is the gap above in the book, `above` the block before it, and
    /// `by_hand` that of [`Visible::is_aligned_by_hand`].
    pub fn paragraph(
        &self,
        block: &Block,
        gap: Length,
        above: Option<&Block>,
        by_hand: bool,
    ) -> ParagraphStyle {
        let is_heading = block.heading.is_some();
        let align = match block.align {
            Align::Center | Align::Right => block.align,
            _ if self.settings.justify && !is_heading => Align::Justify,
            _ => Align::Left,
        };
        // Deeply nested lists and quotes would leave no room on a narrow
        // screen, so the text keeps at least half of the width.
        let full_width = self.settings.text_width() as i32 * PIXEL;
        let room = full_width / 2;
        let is_flowing = matches!(align, Align::Left | Align::Justify) && !is_heading;
        let hangs = is_flowing && block.indent != self.main.indent && self.length(block.indent) < 0;
        let is_new_paragraph =
            is_flowing && !hangs && !by_hand && self.is_new_paragraph(block, gap);
        // The mark of a list item or a drop cap shows where the text starts, so
        // it has no indent.
        let has_cap = matches!(&block.content, Content::Text(text) if text.cap > 0);
        let indent = if block.marker.is_some() || has_cap {
            0
        } else if hangs {
            self.length(block.indent).max(-room)
        } else if is_new_paragraph && self.follows_text(block, gap, above) {
            self.settings.indent as i32 * self.settings.size as i32 * PIXEL / 100
        } else {
            0
        };
        let inset = |margin, main| self.length(margin) - self.length(main);
        let left = inset(block.margin_left, self.main.margin_left)
            .max(self.size(block.list_inset))
            .max(-indent)
            .clamp(0, room);
        let right = inset(block.margin_right, self.main.margin_right).clamp(0, room - left);
        ParagraphStyle {
            align,
            left,
            width: full_width - left - right,
            indent,
            skips_white_space: is_new_paragraph,
            hyphenate: self.settings.hyphenate && is_flowing,
        }
    }

    /// Whether a block starts a paragraph in the book. A book that indents its
    /// paragraphs leaves the indent out on purpose. In a book that has gaps
    /// instead, a missing gap means lines that belong together, such as verse.
    fn is_new_paragraph(&self, block: &Block, gap: Length) -> bool {
        if self.length(self.main.indent) > 0 {
            self.length(block.indent) > 0
        } else {
            let line = self.line_height(self.settings.size as i32 * PIXEL) as i32 * PIXEL;
            self.length(gap) >= self.length(self.main.gap) - line / 4
        }
    }

    /// Whether a block comes right after ordinary text, so that only an indent
    /// shows where it starts. There is always a gap below a heading, an image
    /// or a rule.
    fn follows_text(&self, block: &Block, gap: Length, above: Option<&Block>) -> bool {
        above.is_some_and(|above| {
            matches!(above.align, Align::Left | Align::Justify)
                && self.gap(gap, Some(above), block) == 0
        })
    }
}

/// The largest size with the shape of `picture` that is inside of `bound`.
fn fit((width, height): (u64, u64), bound: (u64, u64)) -> (u64, u64) {
    let rounded = |part: u64, whole: u64| ((part + whole / 2) / whole).max(1);
    if bound.0 * height <= bound.1 * width {
        (bound.0, rounded(height * bound.0, width))
    } else {
        (rounded(width * bound.1, height), bound.1)
    }
}

/// Whether white space shifts a line after the first one, as in verse. Another
/// start of the first line would then change the shape of the whole.
fn is_aligned_by_hand(block: &Block) -> bool {
    let Content::Text(text) = &block.content else {
        return false;
    };
    let is_shifted = |line: &str| line.starts_with(char::is_whitespace) && !line.trim().is_empty();
    text.text.split('\n').skip(1).any(is_shifted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_epub::TestEpub;

    const P: &str = "<p>An ordinary paragraph of the book.</p>";

    fn main_style(css: &str, body: &str) -> MainStyle {
        MainStyle::of(&Section::from_html(css, body).blocks)
    }

    /// The gap above and the style of each visible block, with 50 px text in
    /// lines of 70 px that are 1000 px wide.
    fn paragraphs(css: &str, body: &str) -> Vec<(u16, ParagraphStyle)> {
        let section = Section::from_html(css, body);
        let look = Look::new(settings(), MainStyle::of(&section.blocks));
        let mut above = None;
        visible_blocks(&section.blocks)
            .iter()
            .map(|visible| {
                let block = &section.blocks[visible.block];
                let gap = look.gap(visible.gap, above, block);
                let by_hand = visible.is_aligned_by_hand;
                let style = look.paragraph(block, visible.gap, above, by_hand);
                above = Some(block);
                (gap, style)
            })
            .collect()
    }

    fn settings() -> Settings {
        let mut settings = Settings {
            size: 50,
            indent: 100,
            ..Settings::for_tests()
        };
        settings.screen.width = 1000 + settings.margins.left + settings.margins.right;
        settings
    }

    fn gaps(css: &str, body: &str) -> Vec<u16> {
        let paragraphs = paragraphs(css, body);
        paragraphs.into_iter().map(|(gap, _)| gap).collect()
    }

    /// In pixels.
    fn indents(css: &str, body: &str) -> Vec<i32> {
        let paragraphs = paragraphs(css, body);
        paragraphs
            .into_iter()
            .map(|(_, style)| style.indent / PIXEL)
            .collect()
    }

    #[test]
    fn the_main_style_has_the_most_characters() {
        let css = ".s { font-size: 0.8em; text-indent: 2em; margin: 0 5% }";
        let body = "<h1>Heading</h1><p>Short</p><p>Short</p>
            <p class='s'>This is the longest paragraph <i>of them all</i>.</p>";
        let main = main_style(css, body);
        assert_eq!(main.size, 0.8);
        assert_eq!(main.indent.base, 1.6);
        assert_eq!(main.margin_left.percent, 5.0);
    }

    #[test]
    fn the_main_size_counts_in_all_paragraph_styles() {
        // Quotes are the longest style, but most text is larger.
        let css = "p { font-size: 1em } .i { text-indent: 2em } .q { font-size: 0.8em }";
        let body = format!(
            "<p>{}</p><p class='i'>{}</p><p class='q'>{}</p>",
            "text ".repeat(2),
            "text ".repeat(3),
            "text ".repeat(4)
        );
        let main = main_style(css, &body);
        assert_eq!((main.size, main.indent.base), (1.0, 2.0));
    }

    #[test]
    fn more_files_decide_if_the_largest_ones_disagree() {
        let size_of = |sizes: &[&str]| {
            let pages = sizes.iter().enumerate().map(|(index, size)| {
                let text = "text ".repeat(40 - index);
                format!("<html><body style='font-size: {size}'>{text}</body></html>")
            });
            let pages: Vec<_> = pages.collect();
            let pages: Vec<_> = pages.iter().map(String::as_str).collect();
            let epub = TestEpub::files(&pages);
            MainStyle::find(&Book::open(&epub.path).unwrap()).size
        };
        let (small, large) = ("0.9em", "1em");
        let mixed = [small, small, small, large, large, large, large, large];
        assert_eq!(size_of(&mixed), 1.0);
        // Without a doubt, five files are enough.
        let clear = [small, small, small, small, small, large, large, large];
        assert_eq!(size_of(&[clear, [large; 8]].concat()), 0.9);
    }

    #[test]
    fn the_main_gap_is_the_usual_one() {
        let css = "p { margin: 0.5em 0 } .apart { margin-top: 3em }";
        let body = format!("{P}<p class='apart'>An ordinary paragraph.</p>{P}{P}");
        assert_eq!(main_style(css, &body).gap.base, 0.5);
        assert_eq!(main_style(css, P).gap.base, 0.5);
        assert_eq!(main_style(css, "<hr/>"), MainStyle::default());
    }

    #[test]
    fn the_main_style_is_that_of_the_text_and_not_of_a_jacket_or_an_index() {
        let page = |head: &str, size: &str, text: &str| {
            format!("<html><head>{head}</head><body style='font-size: {size}'>{text}</body></html>")
        };
        let meta = "<meta name='calibre-content' content='jacket'/>";
        let jacket = page(meta, "3em", &"a jacket ".repeat(100));
        let chapter = page("", "0.9em", &"a chapter ".repeat(20));
        // Its links make it the larger file.
        let index = page("", "2em", &"<a href='2'>1</a> ".repeat(20));
        let epub = TestEpub::files(&[&jacket, &index, &chapter]);
        let book = Book::open(&epub.path).unwrap();
        assert_eq!(MainStyle::find(&book).size, 0.9);
    }

    #[test]
    fn the_main_text_gets_the_users_size() {
        let css = "p { font-size: 0.8em } h1 { font-size: 1.6em } h1, p { margin: 0 }";
        let section = Section::from_html(css, &format!("<h1>One</h1>{P}"));
        let look = Look::new(settings(), MainStyle::of(&section.blocks));
        assert_eq!(look.size(0.8), 50 * PIXEL);
        assert_eq!(look.size(1.6), 100 * PIXEL);
    }

    #[test]
    fn large_text_has_no_wider_gaps_between_lines() {
        let look = Look::new(settings(), MainStyle::default());
        assert_eq!(look.line_height(50 * PIXEL), 70);
        assert_eq!(look.line_height(100 * PIXEL), 120);
        assert_eq!(look.line_height(30 * PIXEL), 42);
    }

    #[test]
    fn faces_follow_the_style_and_size() {
        let look = Look::new(settings(), MainStyle::default());
        let style = TextStyle {
            font: 0,
            size: 1.0,
            bold: true,
            italic: true,
            small_caps: true,
            raise: crate::style::Raise::None,
        };
        let face = look.face(&style, 50 * PIXEL);
        assert_eq!((face.weight, face.optical_size), (700, 11));
        assert!(face.italic && face.small_caps);
        assert_eq!(look.face(&style, 120 * PIXEL).optical_size, 36);
    }

    #[test]
    fn ordinary_gaps_become_indents_and_larger_ones_stay() {
        let css = ".apart { margin-top: 3em }";
        let body = format!("{P}{P}<p class='apart'>After a scene break.</p>{P}");
        assert_eq!(gaps(css, &body), [0, 0, 150, 0]);
        assert_eq!(indents(css, &body), [0, 50, 0, 50]);
    }

    #[test]
    fn blank_lines_are_scene_breaks_unless_they_are_everywhere() {
        let css = "p { margin: 0; text-indent: 1em }";
        let body = format!("{P}{P}<p>&#160;</p>{P}<p><br/></p>");
        assert_eq!(gaps(css, &body), [0, 0, 60]);
        assert_eq!(indents(css, &body), [0, 50, 0]);
        let body = [P; 4].join("<p>&#160;</p>");
        assert_eq!(gaps(css, &body), [0, 0, 0, 0]);
    }

    #[test]
    fn the_first_paragraph_after_a_heading_or_rule_has_no_indent() {
        let css = "p { margin: 0; text-indent: 2em } .c { text-align: center }";
        let body = format!("{P}<h2>Two</h2>{P}{P}<hr/>{P}<p class='c'>* * *</p>{P}");
        assert_eq!(indents(css, &body), [0, 0, 0, 50, 0, 0, 0, 0]);
    }

    #[test]
    fn headings_images_and_rules_stand_apart() {
        let css = "* { margin: 0 !important }";
        let body = format!("{P}<h2>Two</h2>{P}<img src='a'/>{P}<hr/>{P}");
        assert_eq!(gaps(css, &body)[1..], [35; 6]);
    }

    #[test]
    fn missing_indents_can_be_on_purpose() {
        let css = "p { margin: 0; text-indent: 1em } .first { text-indent: 0 }";
        let body = format!("{P}{P}<p class='first'>First.</p>{P}");
        assert_eq!(indents(css, &body), [0, 50, 0, 50]);

        let css = ".verse { margin: 0 }";
        let line = "<p class='verse'>A line</p>";
        let body = format!("{P}{P}{line}{line}{P}");
        assert_eq!(indents(css, &body), [0, 50, 50, 0, 50]);
    }

    #[test]
    fn keeps_alignment_insets_and_hanging_indents() {
        let css = "body { margin: 0 5% } .c { text-align: center } .r { text-align: right }
            .quote { margin: 0 10% 0 2em } .hanging { margin-left: 2em; text-indent: -1em }";
        let body = format!(
            "{P}<p class='c'>centred</p><p class='r'>right</p>
            <p class='quote'>quote</p><p class='hanging'>hanging</p><h2>heading</h2>"
        );
        let styles: Vec<_> = paragraphs(css, &body)
            .into_iter()
            .map(|(_, style)| style)
            .collect();
        let aligns: Vec<_> = styles.iter().map(|style| style.align).collect();
        use Align::*;
        assert_eq!(aligns, [Justify, Center, Right, Justify, Justify, Left]);
        let hyphenate: Vec<_> = styles.iter().map(|style| style.hyphenate).collect();
        assert_eq!(hyphenate, [true, false, false, true, true, false]);

        assert_eq!((styles[0].left, styles[0].width), (0, 1000 * PIXEL));
        let quote = (styles[3].left / PIXEL, styles[3].width / PIXEL);
        assert_eq!(quote, (100, 800));
        let hanging = (styles[4].left / PIXEL, styles[4].indent / PIXEL);
        assert_eq!(hanging, (100, -50));
    }

    #[test]
    fn the_user_can_turn_off_justification_and_hyphenation() {
        let css = "p { text-align: justify } .c { text-align: center }
            .r { text-align: right }";
        let body = format!("{P}<p class='c'>centred</p><p class='r'>right</p>");
        let section = Section::from_html(css, &body);
        let settings = Settings {
            justify: false,
            hyphenate: false,
            ..settings()
        };
        let look = Look::new(settings, MainStyle::default());
        let styles = section
            .blocks
            .iter()
            .map(|block| look.paragraph(block, Length::default(), None, false));
        let expected = [Align::Left, Align::Center, Align::Right].map(|align| (align, false));
        assert!(
            styles
                .map(|style| (style.align, style.hyphenate))
                .eq(expected)
        );
    }

    #[test]
    fn a_hanging_indent_stays_on_the_page() {
        let css = ".hanging { text-indent: -1em }";
        let body = format!("{P}<p class='hanging'>hanging</p>");
        let style = paragraphs(css, &body)[1].1;
        assert_eq!((style.left, style.indent), (50 * PIXEL, -50 * PIXEL));

        let css = ".hanging { margin-left: 20em; text-indent: -20em }";
        let style = paragraphs(css, &body)[1].1;
        assert_eq!((style.left, style.indent), (500 * PIXEL, -500 * PIXEL));
    }

    #[test]
    fn insets_leave_half_of_the_width() {
        let css = ".deep { margin: 0 8em 0 8em }";
        let body = format!("{P}<p class='deep'>deep</p>");
        let style = paragraphs(css, &body)[1].1;
        assert_eq!((style.left, style.width), (400 * PIXEL, 500 * PIXEL));
    }

    #[test]
    fn page_breaks_on_blank_lines_move_to_the_next_block() {
        let css = ".b { page-break-before: always }";
        let section = Section::from_html(css, "<p>a</p><p class='b'>&#160;</p><p>b</p>");
        let visible = visible_blocks(&section.blocks);
        assert_eq!(visible.len(), 2);
        assert!(visible[1].page_break);
    }
}
