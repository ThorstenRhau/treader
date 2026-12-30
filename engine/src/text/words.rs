//! Splits a paragraph into words, the pieces between places where a line may
//! break.

use std::ops::Range;

/// What follows a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gap {
    Space,
    /// A space where the line must not break.
    NoBreakSpace,
    /// Nothing visible, but the line may break here, as after a dash.
    Break,
    /// Nothing at all: the word continues in another style.
    Join,
    /// The word continues in another style, and may be hyphenated here.
    Hyphen,
    /// A forced line break, or the end of the paragraph.
    Line,
}

/// The byte range of each word, and what follows it. Words are empty between
/// two spaces and in an empty text.
pub fn words(text: &str) -> impl Iterator<Item = (Range<usize>, Gap)> {
    let mut next = Some(0);
    std::iter::from_fn(move || {
        let start = next?;
        let mut has_letter = false;
        for (at, c) in text[start..].char_indices() {
            let at = start + at;
            let after = at + c.len_utf8();
            let (end, gap) = match c {
                ' ' | '\t' | '\r' => (at, Gap::Space),
                '\n' => (at, Gap::Line),
                '\u{a0}' => (at, Gap::NoBreakSpace),
                '\u{200b}' => (at, Gap::Break),
                _ if has_letter && may_break_after(c, &text[after..]) => (after, Gap::Break),
                _ => {
                    has_letter |= c.is_alphanumeric();
                    continue;
                }
            };
            next = Some(after);
            return Some((start..end, gap));
        }
        next = None;
        Some((start..text.len(), Gap::Line))
    })
}

/// Whether a line may break between a hyphen, dash or ellipsis and the rest
/// of the text. Closing quotes and the like stay with the dash before them,
/// and so does the second part of a number such as 555-0100.
fn may_break_after(c: char, rest: &str) -> bool {
    let next = rest.chars().next().unwrap_or(' ');
    let is_dash = |c| matches!(c, '-' | '\u{2010}' | '\u{2013}' | '\u{2014}' | '\u{2026}');
    let number = c == '-' && next.is_ascii_digit();
    let letter_follows = || {
        rest.chars()
            .take_while(|c| !c.is_whitespace())
            .any(char::is_alphanumeric)
    };
    is_dash(c) && !is_dash(next) && !number && letter_follows()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Words separated by a sign for each gap.
    fn split(text: &str) -> String {
        words(text)
            .map(|(range, gap)| {
                let sign = match gap {
                    Gap::Space => "_",
                    Gap::NoBreakSpace => "~",
                    Gap::Break => "|",
                    Gap::Line => "$",
                    Gap::Join | Gap::Hyphen => unreachable!(),
                };
                format!("{}{sign}", &text[range])
            })
            .collect()
    }

    #[test]
    fn splits_at_spaces_and_line_breaks() {
        assert_eq!(split("one two\nthree"), "one_two$three$");
        assert_eq!(split("a  b"), "a__b$");
        assert_eq!(split(""), "$");
    }

    #[test]
    fn marks_non_breaking_spaces() {
        assert_eq!(split("10\u{a0}km"), "10~km$");
    }

    #[test]
    fn may_break_after_hyphens_and_dashes() {
        assert_eq!(split("well-known"), "well-|known$");
        assert_eq!(split("this\u{2014}that"), "this\u{2014}|that$");
        assert_eq!(split("1914\u{2013}1918"), "1914\u{2013}|1918$");
        assert_eq!(split("well\u{2026}maybe"), "well\u{2026}|maybe$");
        assert_eq!(split("a\u{200b}b"), "a|b$");
        assert_eq!(split("said\u{2014}\u{201c}No"), "said\u{2014}|\u{201c}No$");
    }

    #[test]
    fn keeps_dashes_with_what_belongs_to_them() {
        for text in [
            "\u{201c}But\u{2014}\u{201d}",
            "\u{2014}and",
            "-5",
            "555-0100",
        ] {
            assert_eq!(split(text), format!("{text}$"));
        }
        assert_eq!(split("a--b"), "a--|b$");
    }

    #[test]
    fn keeps_non_breaking_hyphens_together() {
        assert_eq!(split("a\u{2011}b"), "a\u{2011}b$");
    }
}
