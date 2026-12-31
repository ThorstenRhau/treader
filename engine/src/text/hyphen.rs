//! Finds the places where a word may be hyphenated.

use hypher::Lang;

/// The shortest run of letters that is hyphenated.
const SHORTEST: usize = 5;

/// The patterns for a language tag, or None if there are none. Books without
/// a language count as English, which nearly all of them are.
pub fn language(tag: &str) -> Option<Lang> {
    match tag.split('-').next().unwrap_or_default() {
        "" | "und" | "eng" => Some(Lang::English),
        code => Lang::from_iso(code.as_bytes().try_into().ok()?),
    }
}

/// The byte offsets where a hyphen may go. Soft hyphens in the text are the
/// author's choice and replace the patterns.
pub fn points(word: &str, language: Option<Lang>) -> Vec<usize> {
    const SOFT_HYPHEN: char = '\u{ad}';
    if word.contains(SOFT_HYPHEN) {
        // One before the first letter only says that the word stays whole.
        let first = word.find(char::is_alphanumeric).unwrap_or(word.len());
        return word
            .match_indices(SOFT_HYPHEN)
            .map(|(at, hyphen)| at + hyphen.len())
            .filter(|&at| at > first && at < word.len())
            .collect();
    }
    let mut points = Vec::new();
    let Some(language) = language else {
        return points;
    };
    let mut start = 0;
    for letters in word.split(|c: char| !c.is_alphabetic()) {
        if letters.chars().count() >= SHORTEST {
            let mut at = start;
            for syllable in hypher::hyphenate(letters, language) {
                at += syllable.len();
                if at < start + letters.len() {
                    points.push(at);
                }
            }
        }
        let separator = word[start + letters.len()..].chars().next();
        start += letters.len() + separator.map_or(0, char::len_utf8);
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hyphenate(word: &str, tag: &str) -> String {
        let mut word = word.to_owned();
        for at in points(&word.clone(), language(tag)).into_iter().rev() {
            word.insert(at, '|');
        }
        word
    }

    #[test]
    fn uses_the_language_of_the_book() {
        assert_eq!(hyphenate("extensive", "en-gb"), "ex|ten|sive");
        assert_eq!(hyphenate("sjukhuset", "sv"), "sjuk|hu|set");
        assert_eq!(hyphenate("sjukhuset", "ja"), "sjukhuset");
    }

    #[test]
    fn a_missing_language_counts_as_english() {
        for tag in ["", "und", "eng", "en-us"] {
            assert_eq!(hyphenate("extensive", tag), "ex|ten|sive", "{tag}");
        }
    }

    #[test]
    fn looks_only_at_letters() {
        assert_eq!(
            hyphenate("\u{201c}Extensive\u{2019}s,\u{201d}", "en"),
            "\u{201c}Ex|ten|sive\u{2019}s,\u{201d}"
        );
        assert_eq!(hyphenate("into", "en"), "into");
        assert_eq!(hyphenate("12345678", "en"), "12345678");
    }

    #[test]
    fn soft_hyphens_replace_the_patterns() {
        assert_eq!(
            hyphenate("exten\u{ad}sive\u{ad}", "en"),
            "exten\u{ad}|sive\u{ad}"
        );
    }

    /// Nothing but a hyphen would stay on the line.
    #[test]
    fn a_soft_hyphen_before_the_word_is_no_place_for_a_hyphen() {
        for word in ["\u{ad}extensive", "\u{201c}\u{ad}extensive"] {
            assert_eq!(hyphenate(word, "en"), word);
        }
        assert_eq!(
            hyphenate("\u{ad}exten\u{ad}sive", "en"),
            "\u{ad}exten\u{ad}|sive"
        );
    }
}
