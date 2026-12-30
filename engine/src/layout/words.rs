//! Which word of a page a touch means, for the dictionary, and where the words
//! of a match are, for the search.

use std::ops::Range;

use super::{Area, Layout, Page, Unit};
use crate::blocks::Content;

/// What one part of a line shows.
pub(super) struct Part {
    pub x: Range<Unit>,
    /// Its bytes in the text of the paragraph.
    pub text: Range<usize>,
}

/// The place of such a part on a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageWord {
    pub area: Area,
    /// The number of its block in the section, and its bytes in that text.
    block: u32,
    start: u32,
    end: u32,
}

/// How far beside a part a touch may be, in pixels.
const REACH: u16 = 8;

impl Part {
    /// The part in a block and on a line, in pixels.
    pub(super) fn on_page(self, block: usize, line: &Range<Unit>) -> PageWord {
        PageWord {
            area: Area::around(self.x, line.clone()),
            block: block as u32,
            start: self.text.start as u32,
            end: self.text.end as u32,
        }
    }
}

impl Page {
    /// The part of a line at a point, the nearest one within a short reach.
    pub fn word_at(&self, x: u16, y: u16) -> Option<&PageWord> {
        let beside = |area: Area| {
            let past_end = x.saturating_sub(area.x + area.width);
            area.x.saturating_sub(x).max(past_end)
        };
        self.words
            .iter()
            .filter(|part| (part.area.y..part.area.y + part.area.height).contains(&y))
            .min_by_key(|part| beside(part.area))
            .filter(|part| beside(part.area) <= REACH)
    }

    /// The areas of the parts of lines that hold some of these bytes in the text
    /// of a block.
    pub fn areas_of(&self, block: usize, text: &Range<usize>) -> Vec<Area> {
        let holds = |part: &&PageWord| {
            part.block as usize == block
                && (part.start as usize) < text.end
                && text.start < part.end as usize
        };
        self.words
            .iter()
            .filter(holds)
            .map(|part| part.area)
            .collect()
    }
}

impl Layout {
    /// The word of a part of a line, as a dictionary has it. None for a part
    /// without a letter.
    pub fn word(&self, at: &PageWord) -> Option<String> {
        let block = &self.section.blocks[at.block as usize];
        let Content::Text(text) = &block.content else {
            unreachable!("only text has words");
        };
        word_around(&text.text, at.start as usize..at.end as usize)
    }
}

/// The word around the first letter in some bytes of a paragraph. It can start
/// before them and end after them, as a word does that a line or a change of
/// style divides.
fn word_around(text: &str, shown: Range<usize>) -> Option<String> {
    let at = shown.start + text[shown].find(char::is_alphabetic)?;
    // With soft hyphens and the accents that stand apart from their letter.
    let is_part = |c: char| {
        c.is_alphabetic() || matches!(c, '\'' | '\u{2019}' | '\u{ad}' | '\u{300}'..='\u{36f}')
    };
    let start = text[..at].trim_end_matches(is_part).len();
    if text[..start].ends_with(char::is_numeric) {
        return None; // As the "st" of "21st".
    }
    let end = text.len() - text[at..].trim_start_matches(is_part).len();
    let word = text[start..end]
        .replace('\u{ad}', "")
        .replace('\u{2019}', "'");
    let word = word.trim_matches('\'');
    Some(word.strip_suffix("'s").unwrap_or(word).to_owned())
}

#[cfg(test)]
mod tests {
    use super::super::MainStyle;
    use super::super::tests::{all_pages, shaper, unfinished};
    use super::*;
    use crate::blocks::Section;
    use crate::settings::Settings;

    fn pages(css: &str, body: &str) -> (Layout, Vec<Page>) {
        let mut layout = unfinished(css, body);
        let pages = all_pages(&mut layout, &mut shaper());
        (layout, pages)
    }

    /// The word of each part of the first page, or "-" for none.
    fn words(css: &str, body: &str) -> Vec<String> {
        let (layout, pages) = pages(css, body);
        let word = |part| layout.word(part).unwrap_or_else(|| "-".to_owned());
        pages[0].words.iter().map(word).collect()
    }

    fn press(layout: &Layout, page: &Page, x: u16, y: u16) -> Option<String> {
        page.word_at(x, y).and_then(|part| layout.word(part))
    }

    #[test]
    fn a_word_comes_without_the_signs_around_it() {
        let body = "<p>‘Stop,’ she said: “Wait!” (Not now.)</p>";
        assert_eq!(
            words("", body),
            ["Stop", "she", "said", "Wait", "Not", "now"]
        );
    }

    #[test]
    fn a_match_has_the_areas_of_the_parts_that_hold_some_of_it() {
        // The change of style divides "miller" after 8 bytes.
        let (_, pages) = pages("", "<p>the mill<b>er</b> went</p><p>the mill</p>");
        let areas = |block, text| {
            let areas = pages[0].areas_of(block, &text);
            let place = |area| pages[0].words.iter().position(|part| part.area == area);
            areas.into_iter().filter_map(place).collect::<Vec<_>>()
        };
        assert_eq!(areas(0, 4..8), [1], "without what starts at its end");
        assert_eq!(areas(0, 8..10), [2], "without what ends at its start");
        assert_eq!(areas(0, 2..9), [0, 1, 2]);
        assert_eq!(areas(1, 5..6), [5]);
    }

    #[test]
    fn an_apostrophe_stays_inside_a_word_and_a_final_s_goes() {
        let body = "<p>don’t don't children’s children's it’s James’ ’em</p>";
        let expected = [
            "don't", "don't", "children", "children", "it", "James", "em",
        ];
        assert_eq!(words("", body), expected);
    }

    #[test]
    fn accents_stay_and_soft_hyphens_go() {
        let body = "<p>böckerna bo\u{308}cker exten\u{ad}sive</p>";
        assert_eq!(words("", body), ["böckerna", "bo\u{308}cker", "extensive"]);
    }

    #[test]
    fn dashes_and_slashes_divide_words() {
        let body = "<p>mother-in-law and/or well…known</p>";
        let expected = ["mother", "in", "law", "and", "well", "known"];
        assert_eq!(words("", body), expected);
    }

    #[test]
    fn numbers_and_note_marks_are_no_words() {
        let body = "<p>1984 * river<sup>1</sup> 12,5</p>";
        assert_eq!(words("", body), ["-", "-", "river", "-", "-"]);
    }

    #[test]
    fn the_letters_of_a_number_are_no_word() {
        let body = "<p>21st 1920s ’60s 2nd 10km £5m 21<sup>st</sup></p>";
        let found = words("", body);
        assert!(found.iter().all(|word| word == "-"), "{found:?}");
    }

    #[test]
    fn a_word_in_several_styles_is_whole_from_each_part() {
        let body = "<p>extra<b>ord</b>inary</p>";
        assert_eq!(words("", body), ["extraordinary"; 3]);
    }

    #[test]
    fn a_word_in_a_link_or_a_table_or_a_centred_line_is_found() {
        assert_eq!(words("", "<p><a href='#x'>river</a></p>"), ["river"]);
        let table = "<table><tr><td>name</td><td>value</td></tr></table>";
        assert_eq!(words("", table), ["name", "value"]);
        for align in ["right", "center"] {
            let css = format!("p {{ text-align: {align} }}");
            let (layout, pages) = pages(&css, "<p>mill</p>");
            let area = pages[0].words[0].area;
            assert!(area.x > 400, "{align}");
            let pressed = press(&layout, &pages[0], area.x + 2, area.y + 2);
            assert_eq!(pressed.as_deref(), Some("mill"));
        }
    }

    #[test]
    fn the_rest_of_a_word_with_a_drop_cap_gives_the_whole_word() {
        let css = ".cap { float: left; font-size: 3em }";
        let text = "he river ran slowly past the old mill. ".repeat(4);
        let body = format!("<p><span class='cap'>T</span>{text}</p>");
        assert_eq!(words(css, &body)[..2], ["The", "river"]);
        // The large letter itself is no part of a line.
        let (layout, pages) = pages(css, &body);
        assert_eq!(press(&layout, &pages[0], 66, 90), None);
    }

    #[test]
    fn a_hyphenated_word_is_whole_from_both_halves_also_over_a_page() {
        // Narrow, so that many lines and pages end inside of a word.
        let mut settings = Settings::for_tests();
        settings.screen.width = 301;
        let body = format!("<p>{}</p>", "incomprehensibility ".repeat(120));
        let section = Section::from_html("", &body);
        let main = MainStyle::of(&section.blocks);
        let mut layout = Layout::new(section, main, settings);
        let pages = all_pages(&mut layout, &mut shaper());
        let parts: Vec<_> = pages.iter().flat_map(|page| &page.words).collect();
        assert!(parts.len() > 120);
        for part in parts {
            assert_eq!(layout.word(part).as_deref(), Some("incomprehensibility"));
        }
        let Content::Text(text) = &layout.section.blocks[0].content else {
            unreachable!();
        };
        let starts_inside = |page: &Page| {
            let start = page.words[0].start as usize;
            text.text[..start].ends_with(char::is_alphabetic)
        };
        assert!(pages.iter().any(starts_inside));
    }

    #[test]
    fn a_point_means_the_part_on_its_line_within_a_short_reach() {
        let (layout, pages) = pages("", "<p>one two</p>");
        let [one, two] = [pages[0].words[0].area, pages[0].words[1].area];
        let at = |x, y| press(&layout, &pages[0], x, y);
        let middle = one.y + one.height / 2;
        assert_eq!(at(one.x + one.width / 2, middle).as_deref(), Some("one"));
        assert_eq!(at(two.x + 1, middle).as_deref(), Some("two"));
        assert_eq!(at(one.x - 8, middle).as_deref(), Some("one"));
        assert_eq!(at(one.x - 9, middle), None);
        assert_eq!(at(two.x + two.width + 20, middle), None);
        assert_eq!(at(one.x + 2, one.y - 1), None);
        assert_eq!(at(one.x + 2, one.y + one.height), None);
    }
}
