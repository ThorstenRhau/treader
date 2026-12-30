//! What a link leads to: a note, which can be shown where the reader is, or
//! another place.

use std::ops::Range;

use crate::blocks::{Block, Content, Section, TextLink};
use crate::epub::{Link, SpineItem};

/// A longer note is an ordinary link. It is mostly the last note of a file,
/// with a licence after it.
const LONGEST_NOTE: usize = 1500;
/// The first blocks of a note, up to this many characters together, never end
/// it. In some books a paragraph of its own has the number.
const NUMBER_LENGTH: usize = 6;

/// Whether a link in a block looks like the mark of a note.
pub fn is_mark(block: &Block, link: &TextLink) -> bool {
    let Content::Text(text) = &block.content else {
        return false;
    };
    let label = &text.text[link.range.clone()];
    // A mark follows its text. A number that is a whole paragraph and not
    // raised is mostly that of a chapter, which leads to the contents.
    let is_heading = !link.is_raised && text.text.trim() == label.trim();
    !is_heading && is_note_label(label)
}

fn is_note_label(label: &str) -> bool {
    let label = label.trim_matches(|c: char| c.is_whitespace() || "[](){}.".contains(c));
    let all_of = |set: &str| label.chars().all(|c| set.contains(c));
    match label.chars().count() {
        1 => true,
        2..=4 => all_of("0123456789") || all_of("*†‡§¶") || all_of("ivxlIVXL"),
        _ => false,
    }
}

/// The blocks of the note that a link leads to, or None if it is an ordinary
/// link. The link is in `block` of the spine file `item`, and `target` is the
/// file that it leads to.
pub fn note(
    spine: &[SpineItem],
    item: usize,
    block: &Block,
    link: &TextLink,
    target: &Section,
) -> Option<Range<usize>> {
    if !is_mark(block, link) {
        return None;
    }
    let number = |path: &str| spine.iter().position(|item| item.path == path);
    let to = number(&link.target.path)?;
    let at = position_of(target, &link.target)?;
    // Notes come after their marks.
    if (to, at) <= (item, block.position) {
        return None;
    }
    let leads_back = |other: &TextLink| {
        number(&other.target.path).is_some_and(|file| {
            file < to || file == to && position_of(target, &other.target).is_some_and(|p| p < at)
        })
    };

    let has_text = |block: &Block| matches!(block.content, Content::Text(_)) && !block.is_blank();
    let first = target
        .blocks
        .iter()
        .rposition(|block| block.position <= at && has_text(block))?;
    let links_back = |block: &Block| {
        let back = |other: &TextLink| other.target.path == spine[item].path && leads_back(other);
        links(block).iter().any(back)
    };
    if !link.is_raised && !target.blocks[first..].iter().take(2).any(links_back) {
        return None;
    }

    // The note ends before a heading, something that a link can point to, such
    // as the next note, or a link back to the text.
    let start = target.blocks[first].position;
    let position = |index: usize| {
        let block = target.blocks.get(index);
        block.map_or(target.length, |block| block.position)
    };
    let has_anchor = |positions: Range<usize>| {
        let next = target
            .anchors
            .partition_point(|anchor| anchor.position < positions.start);
        let next = target.anchors.get(next);
        next.is_some_and(|anchor| positions.contains(&anchor.position))
    };
    let ends_note = |index: &usize| {
        let block = &target.blocks[*index];
        let positions = block.position..position(index + 1).max(block.position + 1);
        block.heading.is_some()
            || block.position - start > NUMBER_LENGTH
                && (has_anchor(positions) || links(block).iter().any(leads_back))
    };
    let count = target.blocks.len();
    let end = (first + 1..count).find(ends_note).unwrap_or(count);
    (position(end) - start <= LONGEST_NOTE).then_some(first..end)
}

/// Where the element that a link names is in a file.
fn position_of(section: &Section, link: &Link) -> Option<usize> {
    let id = link.anchor.as_ref()?;
    let anchor = section.anchors.iter().find(|anchor| anchor.id == *id)?;
    Some(anchor.position)
}

fn links(block: &Block) -> &[TextLink] {
    match &block.content {
        Content::Text(text) => &text.links,
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARK: &str = "<p>Text<a id='r' href='#n'><sup>1</sup></a> goes on.</p>";

    /// The note that the first link of the first file leads to, with " / "
    /// between its blocks.
    fn note_of(first: &str, second: &str) -> Option<String> {
        let spine = ["text/one.xhtml", "text/two.xhtml"].map(|path| SpineItem {
            path: path.to_owned(),
            linear: true,
        });
        let sections = [first, second].map(|body| Section::from_html("", body));
        let block = sections[0]
            .blocks
            .iter()
            .find(|block| !links(block).is_empty());
        let block = block.expect("the first file has a link");
        let link = &links(block)[0];
        let target = &sections[usize::from(link.target.path == spine[1].path)];
        let blocks = note(&spine, 0, block, link, target)?;
        let texts = target.blocks[blocks]
            .iter()
            .filter_map(|block| match &block.content {
                Content::Text(text) => Some(text.text.as_str()),
                _ => None,
            });
        Some(texts.collect::<Vec<_>>().join(" / "))
    }

    fn after_mark(notes: &str) -> Option<String> {
        note_of(&format!("{MARK}{notes}"), "")
    }

    #[test]
    fn knows_the_labels_of_notes() {
        for label in [
            "12", "[12]", "(3).", " 7 ", "*", "**", "†", "iv", "XII", "a", "[a]",
        ] {
            assert!(is_note_label(label), "{label}");
        }
        for label in ["Chapter 1", "2001 AD", "", "[]", "12345", "ab", "1a", "1*"] {
            assert!(!is_note_label(label), "{label}");
        }
    }

    #[test]
    fn a_note_ends_before_the_next_thing_to_point_to() {
        let notes = "<p id='n'><a href='#r'>1</a> The note.</p><p>More of it.</p>
                     <p id='m'><a href='#r'>2</a> The next one.</p>";
        assert_eq!(after_mark(notes).unwrap(), "1 The note. / More of it.");
        // The anchor can be inside the next block.
        let notes = "<p id='n'>1 The note.</p><p>Then <a id='m'></a>another.</p>";
        assert_eq!(after_mark(notes).unwrap(), "1 The note.");
    }

    #[test]
    fn a_note_can_have_its_number_in_a_paragraph_of_its_own() {
        let notes = "<p id='n'><a href='#r'>[12]</a></p><p id='x'>The note.</p><p id='m'>No.</p>";
        assert_eq!(after_mark(notes).unwrap(), "[12] / The note.");
    }

    #[test]
    fn a_note_ends_before_a_heading_a_link_back_or_the_end_of_the_file() {
        let note = "<p id='n'>1 The note.</p>";
        let expected = Some("1 The note.".to_owned());
        assert_eq!(after_mark(note), expected);
        assert_eq!(after_mark(&format!("{note}<h2>Two</h2>")), expected);
        let back = format!("{note}<p><a href='#r'>Back</a></p>");
        assert_eq!(after_mark(&back), expected);
    }

    #[test]
    fn a_link_that_is_not_raised_needs_a_link_back() {
        let mark = "<p id='r'>See <a href='#n'>1</a>.</p>";
        let found = |notes: &str| note_of(&format!("{mark}{notes}"), "");
        assert_eq!(found("<p id='n'>A chapter.</p>"), None);
        assert!(found("<p id='n'><a href='#r'>1</a> Note.</p>").is_some());
        // In the second block, but not in the third.
        let back = "<p><a href='#r'>Back</a></p>";
        assert!(found(&format!("<p id='n'>Note.</p>{back}")).is_some());
        assert_eq!(found(&format!("<p id='n'>Note.</p><p>So.</p>{back}")), None);
    }

    #[test]
    fn a_number_on_its_own_line_is_a_note_only_if_raised() {
        // The number of a chapter that leads to its entry in the contents.
        let entry = "<p id='n'><a href='#r'>Chapter 1</a></p>";
        let found = |mark: &str| note_of(&format!("<p id='r'>{mark}</p><p>Once.</p>{entry}"), "");
        assert_eq!(found("<a href='#n'>1</a>"), None);
        assert!(found("<sup><a href='#n'>1</a></sup>").is_some());
    }

    #[test]
    fn a_long_note_is_an_ordinary_link() {
        let note = |words: usize| format!("<p id='n'>{}</p>", "word ".repeat(words));
        assert!(after_mark(&note(375)).is_some());
        assert_eq!(after_mark(&note(376)), None);
    }

    #[test]
    fn a_note_can_be_in_a_later_file() {
        let mark = "<p id='r'>Text<a href='two.xhtml#n'>1</a></p>";
        let notes = "<p id='n'><a href='one.xhtml#r'>1</a> The note.</p>";
        assert_eq!(note_of(mark, notes).unwrap(), "1 The note.");
    }

    #[test]
    fn only_a_later_place_that_is_there_has_a_note() {
        // From a note back to its mark.
        let back = "<p id='r'>Text.</p><p id='n'><a href='#r'><sup>1</sup></a> Note.</p>";
        assert_eq!(note_of(back, ""), None);
        assert_eq!(after_mark("<p id='other'>1 Note.</p>"), None);
        let gone = "<p><a href='three.xhtml#n'><sup>1</sup></a></p>";
        assert_eq!(note_of(gone, ""), None);
    }
}
