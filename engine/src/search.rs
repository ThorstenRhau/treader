//! Finds words in a book. Case, accents, apostrophes and punctuation do not
//! matter, and if nothing matches exactly, places with a few other letters are
//! offered.

use std::ops::Range;

use crate::blocks::{Content, Section};
use crate::epub::Book;
use crate::reader::Place;

/// The search stops at this many matches.
pub const MOST: usize = 100;
/// The most characters that can be searched for. A bit of a `u64` stands for
/// each.
pub const LONGEST: usize = 60;
/// The most errors of a similar match.
const MOST_ERRORS: usize = 2;
/// The words around a match, in characters: how far before it they start at
/// most, and how many there are. A row of the list on the PocketBook Q has room
/// for about 30, and the match has to be among them.
const BEFORE: usize = 16;
const AROUND: usize = 90;

/// What a search found, in the order of the book.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub matches: Vec<Match>,
    /// The book has no exact match, and these are similar to the words.
    pub is_similar: bool,
    /// The search stopped at [`MOST`] matches, and there may be more.
    pub is_cut: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// Of its first character. It has the number of the spine file.
    pub place: Place,
    /// The number of its block in the section, and its bytes in that text.
    pub block: usize,
    pub range: Range<usize>,
    /// The words around it, for a list.
    pub words: String,
}

/// A search that goes through the spine files one by one.
pub struct Search {
    /// The words as they are compared.
    words: String,
    /// For each ASCII character, the bits of its places in the words.
    masks: [u64; 128],
    /// The most errors of a similar match. 0 if none are wanted.
    errors: usize,
    exact: Vec<Match>,
    similar: Vec<Match>,
    /// The text of the last block.
    folded: Folded,
}

impl Search {
    /// None if the words have no letter or digit. They have at most
    /// [`LONGEST`] characters.
    pub fn new(words: &str) -> Option<Self> {
        let mut folded = Folded::default();
        folded.fill(words);
        let words = folded.text.trim().to_owned();
        let mut masks = [0; 128];
        for (place, character) in words.chars().enumerate() {
            if let Some(mask) = masks.get_mut(character as usize) {
                *mask |= 1 << place;
            }
        }
        let errors = match words.chars().count() {
            0 => return None,
            1..=3 => 0,
            4..=7 => 1,
            _ => MOST_ERRORS,
        };
        Some(Search {
            words,
            masks,
            errors,
            exact: Vec::new(),
            similar: Vec::new(),
            folded,
        })
    }

    /// Looks for exact matches alone, to measure what the similar ones cost.
    pub fn without_similar(self) -> Self {
        Search { errors: 0, ..self }
    }

    /// Goes through the whole book. A file that cannot be read is skipped.
    pub fn run(mut self, book: &Book) -> Found {
        for (item, file) in book.spine.iter().enumerate() {
            if let Ok(section) = Section::read(book, &file.path)
                && !self.add(item, &section)
            {
                break;
            }
        }
        self.finish()
    }

    /// Looks through a spine file. Returns false once there are enough matches.
    fn add(&mut self, item: usize, section: &Section) -> bool {
        for (index, block) in section.blocks.iter().enumerate() {
            let Content::Text(text) = &block.content else {
                continue;
            };
            self.folded.fill(&text.text);
            let folded = &self.folded;
            let found = |range| {
                let range = folded.range(range, &text.text);
                let before = text.text[..range.start].chars();
                let before = before.filter(|c| !c.is_whitespace()).count();
                let position = block.position + before;
                Match {
                    place: Place {
                        item,
                        position,
                        pictures: section.pictures_before(index, position),
                    },
                    block: index,
                    words: words_around(&text.text, range.start),
                    range,
                }
            };
            let exact = folded.text.match_indices(&self.words);
            let exact = exact.map(|(start, words)| found(start..start + words.len()));
            self.exact.extend(exact.take(MOST - self.exact.len()));
            if self.exact.len() == MOST {
                return false;
            }
            if self.errors > 0 && self.exact.is_empty() && self.similar.len() < MOST {
                let similar = self.similar_in(&folded.text).into_iter().map(found);
                let similar: Vec<_> = similar.take(MOST - self.similar.len()).collect();
                self.similar.extend(similar);
            }
        }
        true
    }

    fn finish(self) -> Found {
        let is_similar = self.exact.is_empty();
        let matches = if is_similar { self.similar } else { self.exact };
        Found {
            is_cut: matches.len() == MOST,
            is_similar,
            matches,
        }
    }

    /// The similar places in a folded text, without overlap.
    fn similar_in(&self, text: &str) -> Vec<Range<usize>> {
        let mut found = Vec::new();
        let mut from = 0;
        while let Some(end) = self.similar_end(&text[from..]) {
            let end = from + end;
            let start = from + self.similar_start(&text[from..end]);
            let words = &text[start..end];
            let start = end - words.trim_start().len();
            found.push(start..start + words.trim().len());
            from = end;
        }
        found
    }

    /// Where the first similar place ends. This is the method of Wu and Manber:
    /// a bit of `rows[errors]` says that the words up to there match what ends
    /// at the character, with so many errors.
    fn similar_end(&self, text: &str) -> Option<usize> {
        let last = 1 << (self.words.chars().count() - 1);
        let mut rows: [u64; MOST_ERRORS + 1] = [0b00, 0b01, 0b11];
        let mut best: Option<((usize, bool), usize)> = None;
        // A place has an end after several of its characters. The best one
        // comes soon after the first, so only this many worse ones are passed.
        let mut rest = self.errors;
        for (at, character) in text.char_indices() {
            let mask = self.mask(character);
            let mut fewer = rows[0];
            rows[0] = (rows[0] << 1 | 1) & mask;
            for errors in 1..=self.errors {
                let before = rows[errors];
                let same = (before << 1 | 1) & mask;
                let (added, changed, left_out) = (fewer, fewer << 1 | 1, rows[errors - 1] << 1);
                rows[errors] = same | added | changed | left_out;
                fewer = before;
            }
            let end = at + character.len_utf8();
            let mut found = rows[..=self.errors].iter();
            let errors = found.position(|row| row & last != 0);
            let rank = errors.map(|errors| (errors, is_letter(text[end..].chars().next())));
            match (rank, best) {
                (Some(rank), None) => best = Some((rank, end)),
                (Some(rank), Some((other, _))) if rank < other => best = Some((rank, end)),
                (_, Some(_)) => {
                    rest -= 1;
                    if rest == 0 {
                        break;
                    }
                }
                (None, None) => {}
            }
        }
        best.map(|(_, end)| end)
    }

    /// Where the similar place starts that ends with a text: where the fewest
    /// errors are, best at the start of a word.
    fn similar_start(&self, text: &str) -> usize {
        let length = self.words.chars().count();
        // The errors between the text so far and each end of the words.
        let mut row: Vec<usize> = (0..=length).collect();
        let starts = text.char_indices().rev().take(length + self.errors);
        let ranked = starts.map(|(at, character)| {
            let mut diagonal = row[0];
            row[0] += 1;
            for (index, other) in self.words.chars().rev().enumerate() {
                let changed = diagonal + usize::from(other != character);
                diagonal = row[index + 1];
                row[index + 1] = changed.min(diagonal + 1).min(row[index] + 1);
            }
            let is_inside = is_letter(text[..at].chars().next_back());
            ((row[length], is_inside), at)
        });
        let best = ranked.min_by_key(|&(rank, _)| rank);
        best.expect("a similar place has characters").1
    }

    /// The bits of the places of a character in the words.
    fn mask(&self, character: char) -> u64 {
        match self.masks.get(character as usize) {
            Some(&mask) => mask,
            None => {
                let places = self.words.chars().enumerate();
                let same = places.filter(|&(_, other)| other == character);
                same.map(|(place, _)| 1 << place).sum()
            }
        }
    }
}

/// Whether a word goes on with what is beside it in a folded text.
fn is_letter(beside: Option<char>) -> bool {
    beside.is_some_and(|character| character != ' ')
}

/// A text as it is compared: lower case, without accents and apostrophes, and
/// with one space for all that is neither a letter nor a digit.
#[derive(Default)]
struct Folded {
    text: String,
    /// For each byte, where the character that it comes from starts.
    origins: Vec<u32>,
}

impl Folded {
    /// Replaces what is in it, and keeps the memory.
    fn fill(&mut self, text: &str) {
        self.text.clear();
        self.origins.clear();
        let shown = text.char_indices().filter(|&(_, c)| !is_dropped(c));
        for (at, character) in shown {
            if character.is_ascii_alphanumeric() {
                self.push(character.to_ascii_lowercase(), at);
            } else if character.is_alphanumeric() {
                for lower in character.to_lowercase().filter(|&c| !is_dropped(c)) {
                    match base(lower) {
                        "" => self.push(lower, at),
                        letters => letters.chars().for_each(|letter| self.push(letter, at)),
                    }
                }
            } else if !self.text.ends_with(' ') {
                self.push(' ', at);
            }
        }
    }

    fn push(&mut self, character: char, origin: usize) {
        self.text.push(character);
        self.origins.resize(self.text.len(), origin as u32);
    }

    /// The bytes in the original text for some in this one.
    fn range(&self, folded: Range<usize>, original: &str) -> Range<usize> {
        let last = self.origins[folded.end - 1] as usize;
        let length = original[last..].chars().next().map_or(0, char::len_utf8);
        self.origins[folded.start] as usize..last + length
    }
}

/// The kinds of apostrophe, the soft hyphen and the characters without a width,
/// and accents that stand apart from their letter.
fn is_dropped(character: char) -> bool {
    matches!(
        character,
        '\'' | '\u{2018}' | '\u{2019}' | '\u{2bc}'
            | '\u{ad}' | '\u{200b}'..='\u{200d}' | '\u{2060}'
            | '\u{300}'..='\u{36f}'
    )
}

/// The plain letters for a small Latin letter with a mark, or a joined one.
/// Empty for any other character.
fn base(character: char) -> &'static str {
    match character {
        'à'..='å' | 'ā' | 'ă' | 'ą' | 'ǎ' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'ð' | 'ď' | 'đ' => "d",
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' | 'ǐ' => "i",
        'ĳ' => "ij",
        'ĵ' => "j",
        'ķ' | 'ĸ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' | 'ŉ' | 'ŋ' => "n",
        'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' | 'ǒ' => "o",
        'œ' => "oe",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' | 'ſ' | 'ș' => "s",
        'ß' => "ss",
        'ţ' | 'ť' | 'ŧ' | 'ț' => "t",
        'þ' => "th",
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' | 'ǔ' | 'ǖ' | 'ǘ' | 'ǚ' | 'ǜ' => {
            "u"
        }
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        _ => "",
    }
}

/// The words around a place in a paragraph, from the start of a word shortly
/// before it.
fn words_around(text: &str, at: usize) -> String {
    let before = &text[..at];
    let nearest = before.char_indices().rev().take(BEFORE).last();
    let nearest = nearest.map_or(0, |(start, _)| start);
    let spaces = before.char_indices().filter(|(_, c)| c.is_whitespace());
    let mut starts = spaces.map(|(space, c)| space + c.len_utf8());
    let start = match nearest {
        0 => 0,
        // In a longer word, the start of that.
        _ => match starts.clone().find(|&start| start >= nearest) {
            Some(start) => start,
            None => starts.next_back().unwrap_or(0),
        },
    };
    let ellipsis = if start > 0 { "\u{2026}" } else { "" };
    let words: String = text[start..].chars().take(AROUND).collect();
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("{ellipsis}{words}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_epub::TestEpub;

    fn folded(text: &str) -> String {
        let mut folded = Folded::default();
        folded.fill(text);
        folded.text
    }

    /// Looks through one file with this body.
    fn find(body: &str, words: &str) -> (Section, Found) {
        let section = Section::from_html("", body);
        let mut search = Search::new(words).unwrap();
        search.add(0, &section);
        (section, search.finish())
    }

    /// The text of each match, as it stands in the file.
    fn texts(body: &str, words: &str) -> Vec<String> {
        let (section, found) = find(body, words);
        let text = |found: &Match| match &section.blocks[found.block].content {
            Content::Text(text) => text.text[found.range.clone()].to_owned(),
            _ => unreachable!(),
        };
        found.matches.iter().map(text).collect()
    }

    #[test]
    fn folds_case_marks_apostrophes_and_punctuation() {
        for (text, expected) in [
            ("Jonathan", "jonathan"),
            ("ÅÄÖ åäö Çà É Ñ ü", "aao aao ca e n u"),
            ("Łódź Šárka ĞIŞ", "lodz sarka gis"),
            ("Æsir œuvre Straße", "aesir oeuvre strasse"),
            ("e\u{301}te\u{301}", "ete"),
            ("İstanbul", "istanbul"),
            ("Știință Țară, nǐ hǎo Lǔ Pǒ", "stiinta tara ni hao lu po"),
            ("lǖ lǘ lǚ lǜ", "lu lu lu lu"),
            // The kinds of apostrophe, and the characters without a width.
            ("a'b c\u{2019}d e\u{2018}f g\u{2bc}h", "ab cd ef gh"),
            ("a\u{200b}b c\u{200c}d e\u{200d}f g\u{2060}h", "ab cd ef gh"),
            // Made-up words, each with another row of the table.
            (
                "Þorin ĳver ŵen ġala Ķum ŧor ŷl",
                "thorin ijver wen gala kum tor yl",
            ),
            ("extra\u{ad}ordinary", "extraordinary"),
            (
                "well-known, \u{2014} \u{201c}so\u{201d}\nto",
                "well known so to",
            ),
            ("Ωmega 1984", "ωmega 1984"),
        ] {
            assert_eq!(folded(text), expected, "{text}");
        }
    }

    #[test]
    fn words_without_a_letter_are_no_search() {
        for words in ["", "  ", "\u{2019}", "?! \u{2014}"] {
            assert!(Search::new(words).is_none(), "{words}");
        }
        assert_eq!(Search::new(" The  mill, ").unwrap().words, "the mill");
    }

    #[test]
    fn finds_words_in_any_case_with_any_marks() {
        let body = "<p>Jonathan met JONATHAN, and Jo\u{ad}nathan\u{2019}s café.</p>";
        let all = ["Jonathan", "JONATHAN", "Jo\u{ad}nathan"];
        assert_eq!(texts(body, "jonathan"), all);
        assert_eq!(texts(body, "Cafe"), ["café"]);
        assert_eq!(texts(body, "jonathans"), ["Jo\u{ad}nathan\u{2019}s"]);
        assert_eq!(texts(body, "nat"), ["nat", "NAT", "nat"]);
        let (_, found) = find("<p>the mil\u{200b}ler\u{2018}s cat</p>", "millers");
        assert_eq!((found.matches.len(), found.is_similar), (1, false));
    }

    #[test]
    fn a_phrase_goes_over_line_breaks_styles_and_punctuation() {
        let body = "<p>Jonathan <i>opens</i>\n the<br/>door, at \u{201c}that\u{201d}</p>";
        let words = "jonathan opens the door at that";
        let expected = "Jonathan opens the\ndoor, at \u{201c}that";
        assert_eq!(texts(body, words), [expected]);
        let body = "<p>A well-known man</p>";
        assert_eq!(texts(body, "well known"), ["well-known"]);
    }

    #[test]
    fn finds_numbers_alone_and_in_a_phrase() {
        let body = "<p>On 4 May 1984, mill no. 7 burned.</p><p>In 1985 not.</p>";
        assert_eq!(texts(body, "1984"), ["1984"]);
        assert_eq!(texts(body, "198"), ["198", "198"]);
        assert_eq!(texts(body, "may 1984 mill"), ["May 1984, mill"]);
        assert_eq!(texts(body, "no 7 burned"), ["no. 7 burned"]);
    }

    #[test]
    fn a_match_is_within_one_block() {
        let body = "<p>the old</p><p>mill</p>";
        assert!(texts(body, "old mill").is_empty());
        let table = "<h2>The mill</h2><table><tr><td>a mill</td><td>no</td></tr></table>";
        assert_eq!(texts(table, "mill").len(), 2);
    }

    #[test]
    fn matches_do_not_overlap() {
        assert_eq!(texts("<p>aaaaa</p>", "aa").len(), 2);
    }

    #[test]
    fn stops_at_the_limit() {
        for (count, matches, is_cut) in [(99, 99, false), (100, 100, true), (250, 100, true)] {
            for body in [
                "<p>one mill</p>".repeat(count),
                format!("<p>{}</p>", "one mill ".repeat(count)),
            ] {
                for (words, is_similar) in [("mill", false), ("mull", true)] {
                    let (_, found) = find(&body, words);
                    let found = (found.matches.len(), found.is_cut, found.is_similar);
                    assert_eq!(found, (matches, is_cut, is_similar));
                }
            }
        }
    }

    #[test]
    fn a_match_has_its_place() {
        let (_, found) = find("<p>One two</p><p>the old m\u{ad}ill</p>", "ill");
        // "Onetwo", "theold", "m" and the soft hyphen, which counts too.
        assert_eq!(found.matches[0].place, Place::new(0, 6 + 6 + 2));
        assert_eq!(found.matches[0].block, 1);
    }

    #[test]
    fn a_match_after_pictures_is_after_them() {
        let (_, found) = find("<img src='a'/><hr/><p>One mill, one weir</p>", "one");
        let places = found.matches.iter().map(|found| found.place);
        let pictures: Vec<_> = places.map(|at| (at.position, at.pictures)).collect();
        assert_eq!(pictures, [(0, 2), (8, 0)]);
    }

    #[test]
    fn a_match_has_the_words_around_it() {
        let around = |body: &str| {
            let (_, found) = find(&format!("<p>{body}</p>"), "mill");
            found.matches[0].words.clone()
        };
        assert_eq!(around("The mill was old."), "The mill was old.");
        assert_eq!(around("Mill<br/>and weir"), "Mill and weir");
        // From "past" on it would be 19 characters.
        assert_eq!(
            around("The river ran slowly past the quiet old mill."),
            "\u{2026}the quiet old mill."
        );
        // Within a word that is longer than that.
        let long = "x".repeat(40);
        let expected = format!("\u{2026}{long}mill");
        assert_eq!(around(&format!("A {long}mill")), expected);
        assert_eq!(around(&format!("{long}mill")), format!("{long}mill"));
        let words = around(&format!("The mill {}", "and so on ".repeat(30)));
        assert!((85..=90).contains(&words.chars().count()), "{words}");
    }

    #[test]
    fn similar_words_are_offered_only_without_an_exact_match() {
        let similar = "<p>Then Jonathan came.</p>";
        let (_, found) = find(similar, "jonathon");
        assert!(found.is_similar && !found.is_cut);
        assert_eq!(texts(similar, "jonathon"), ["Jonathan"]);
        let both = format!("{similar}<p>And Jonathon.</p>{similar}");
        assert!(!find(&both, "jonathon").1.is_similar);
        assert_eq!(texts(&both, "jonathon"), ["Jonathon"]);
        // The first file has only a similar one.
        let mut search = Search::new("jonathon").unwrap();
        search.add(0, &Section::from_html("", similar));
        search.add(1, &Section::from_html("", "<p>Jonathon</p>"));
        let found = search.finish();
        assert_eq!((found.matches.len(), found.is_similar), (1, false));
        assert_eq!(found.matches[0].place, Place::new(1, 0));
    }

    #[test]
    fn a_similar_match_is_the_whole_of_what_is_similar() {
        for (text, words, expected) in [
            // A letter changed, left out and added, also at the ends.
            ("the Jonathan came", "konathan", "Jonathan"),
            ("the Jonathan came", "jonathax", "Jonathan"),
            ("the Jonathan came", "jonathqan", "Jonathan"),
            ("the Jonathan came", "xjonathan", "Jonathan"),
            ("the Jonathan came", "jonathanx", "Jonathan"),
            ("the Jonathan came", "jnathxan", "Jonathan"),
            ("the Jonathan came", "jonatan", "Jonathan"),
            ("a door", "doar", "door"),
            // The first letters are left out at the start of a paragraph.
            ("oors are open", "doors", "oors"),
            ("nathan came", "jonathan", "nathan"),
            ("he opens the door", "opans the dor", "opens the door"),
            ("his élan vital", "elen vital", "élan vital"),
            ("ein Ωmxga da", "ωmega", "Ωmxga"),
        ] {
            let body = format!("<p>{text}</p>");
            assert_eq!(texts(&body, words), [expected], "{words}");
        }
        let twice = "<p>Jonathan, Jonathan</p>";
        assert_eq!(texts(twice, "jonathon"), ["Jonathan", "Jonathan"]);
    }

    #[test]
    fn short_words_may_have_fewer_errors() {
        for (text, words, is_found) in [
            ("art", "arx", false),
            ("mall", "mill", true),
            ("male", "mill", false),
            ("jonathan", "junethan", true),
            ("jonathan", "junethen", false),
        ] {
            let found = !texts(&format!("<p>{text}</p>"), words).is_empty();
            assert_eq!(found, is_found, "{text} {words}");
        }
    }

    #[test]
    fn the_longest_words_have_room() {
        let words = "abcdefghi ".repeat(6).trim_end().to_owned();
        let body = format!("<p>{words}s</p>");
        for last in ["s", "x"] {
            let words = format!("{words}{last}");
            assert_eq!(words.len(), LONGEST);
            assert_eq!(texts(&body, &words).len(), 1);
        }
    }

    #[test]
    fn goes_through_the_files_of_a_book_past_a_broken_one() {
        let page = |text: &str| format!("<html><body><p>{text}</p></body></html>");
        let epub = TestEpub::files(&[&page("The weir"), "<html", &page("A weir")]);
        let book = Book::open(&epub.path).unwrap();
        let found = Search::new("weir").unwrap().run(&book);
        let places: Vec<_> = found.matches.iter().map(|found| found.place).collect();
        assert_eq!(places, [Place::new(0, 3), Place::new(2, 1)]);
        let count = |search: Search| search.run(&book).matches.len();
        assert_eq!(count(Search::new("wear").unwrap()), 2);
        assert_eq!(count(Search::new("wear").unwrap().without_similar()), 0);
    }
}
