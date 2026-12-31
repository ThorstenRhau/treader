//! Finds the chapters of a book. Many books have no table of contents, or one
//! that names only a few places, so there are other sources.

use std::collections::HashMap;

use crate::blocks::{Content, Section};
use crate::epub::Book;
use crate::reader::Place;

/// Headings from `h1` to this level are chapters.
const LOWEST_HEADING: u8 = 3;
/// The most characters in a paragraph that can be a title, and in the name of
/// a spine file.
const LONGEST_TITLE: usize = 60;
/// More title-like paragraphs than this are page numbers.
const MOST_TITLES: usize = 100;
/// Converted books are often cut into a few files at places without meaning.
const FEWEST_FILES: usize = 10;

#[rustfmt::skip]
const ONES: [&str; 19] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
#[rustfmt::skip]
const TENS: [&str; 8] = [
    "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    pub title: String,
    /// 0 for the outermost chapters.
    pub level: u8,
    pub place: Place,
}

/// Where the chapters come from, the best source first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Contents,
    Headings,
    /// Paragraphs such as "Chapter 1" or "IV".
    Titles,
    Files,
}

/// Collects the chapters and the length of each spine file, in any order of
/// the files.
pub struct Finder {
    /// The number of characters in each spine file. None before it was read.
    pub lengths: Vec<Option<u32>>,
    contents: Vec<Entry>,
    headings: Vec<Chapter>,
    titles: Vec<Chapter>,
    files: Vec<Chapter>,
}

/// An entry of the table of contents.
struct Entry {
    /// At the start of its file until that is read.
    chapter: Chapter,
    anchor: Option<String>,
}

impl Finder {
    pub fn new(book: &Book) -> Self {
        let entries = book.toc.iter().filter_map(|entry| {
            let target = entry.target.as_ref()?;
            let item = book
                .spine
                .iter()
                .position(|item| item.path == target.path)?;
            Some(Entry {
                chapter: Chapter {
                    title: entry.title.clone(),
                    level: entry.level as u8,
                    place: Place::new(item, 0),
                },
                anchor: target.anchor.clone(),
            })
        });
        Finder {
            lengths: vec![None; book.spine.len()],
            contents: entries.collect(),
            headings: Vec::new(),
            titles: Vec::new(),
            files: Vec::new(),
        }
    }

    /// Adds what is in a spine file.
    pub fn add(&mut self, item: usize, section: &Section) {
        self.lengths[item] = Some(section.length as u32);
        self.find_anchors(item, section);
        // The page that Calibre adds has headings of its own.
        if section.is_jacket {
            return;
        }
        let mut is_first = true;
        for (index, block) in section.blocks.iter().enumerate() {
            let Content::Text(text) = &block.content else {
                continue;
            };
            let heading = block.heading.filter(|&level| level <= LOWEST_HEADING);
            // Most paragraphs are long, and to copy them all takes time.
            let mut letters = text.text.chars().filter(|c| !c.is_whitespace());
            let is_long = letters.nth(LONGEST_TITLE).is_some();
            if is_long && heading.is_none() && !is_first {
                continue;
            }
            let words: Vec<&str> = text.text.split_whitespace().collect();
            let title = words.join(" ");
            if title.is_empty() {
                continue;
            }
            let chapter = |title: &str, level| Chapter {
                title: title.to_owned(),
                level,
                place: Place {
                    item,
                    position: block.position,
                    pictures: section.pictures_before(index, block.position),
                },
            };
            if is_first {
                // A file as a chapter starts with its pictures.
                let mut file = chapter(first_words(&title), 0);
                file.place.pictures = 0;
                self.files.push(file);
            }
            if let Some(level) = heading {
                self.headings.push(chapter(&title, level - 1));
            }
            if is_title(&title) {
                self.titles.push(chapter(&title, 0));
            }
            is_first = false;
        }
    }

    /// Finds the entries of the table of contents that lead into a file. One
    /// with an unknown anchor stays at its start.
    fn find_anchors(&mut self, item: usize, section: &Section) {
        let entries = self.contents.iter_mut();
        let mut entries = entries
            .filter(|entry| entry.chapter.place.item == item && entry.anchor.is_some())
            .peekable();
        if entries.peek().is_none() {
            return;
        }
        let anchors = section.anchors.iter().rev();
        let places: HashMap<&str, (usize, usize)> = anchors
            .map(|anchor| (anchor.id.as_str(), (anchor.position, anchor.pictures)))
            .collect();
        for entry in entries {
            let found = entry.anchor.as_deref().and_then(|id| places.get(id));
            let place = &mut entry.chapter.place;
            (place.position, place.pictures) = found.copied().unwrap_or_default();
        }
    }

    /// The chapters in reading order, after all files were added. Only one of
    /// those at the same place counts.
    pub fn finish(self) -> (Option<Source>, Vec<Chapter>) {
        let lengths = self.lengths.iter();
        let ends: Vec<usize> = lengths
            .scan(0, |end, length| {
                *end += length.unwrap_or(0) as usize;
                Some(*end)
            })
            .collect();
        let contents = self.contents.into_iter().map(|entry| entry.chapter);
        let sources = [
            (Source::Contents, contents.collect(), 2..=usize::MAX),
            (Source::Headings, self.headings, 2..=usize::MAX),
            (Source::Titles, self.titles, 2..=MOST_TITLES),
            (Source::Files, self.files, FEWEST_FILES..=usize::MAX),
        ];
        let mut incomplete = None;
        for (source, mut chapters, count) in sources {
            chapters.sort_by_key(|chapter| chapter.place);
            chapters.dedup_by_key(|chapter| chapter.place);
            if !count.contains(&chapters.len()) {
                continue;
            }
            if cover(&chapters, &ends) {
                return (Some(source), chapters);
            }
            incomplete = incomplete.or(Some((source, chapters)));
        }
        match incomplete {
            Some((source, chapters)) => (Some(source), chapters),
            None => (None, Vec::new()),
        }
    }
}

/// Whether no part longer than half of the book is without a chapter start.
/// `ends` has the number of characters up to the end of each file.
fn cover(chapters: &[Chapter], ends: &[usize]) -> bool {
    let total = ends[ends.len() - 1];
    let before = |item: usize| item.checked_sub(1).map_or(0, |item| ends[item]);
    let starts = chapters
        .iter()
        .map(|chapter| before(chapter.place.item) + chapter.place.position);
    let mut last = 0;
    starts.chain([total]).all(|start| {
        let part = start - last;
        last = start;
        part * 2 <= total
    })
}

/// As many of the first words as a title has room for.
fn first_words(text: &str) -> &str {
    match text.char_indices().nth(LONGEST_TITLE) {
        Some((end, _)) => match text[..end].rfind(' ') {
            Some(space) => &text[..space],
            None => &text[..end],
        },
        None => text,
    }
}

/// Whether a paragraph looks like the title of a chapter.
fn is_title(text: &str) -> bool {
    const QUOTES: [char; 6] = ['"', '\'', '“', '”', '‘', '’'];
    if text.chars().count() > LONGEST_TITLE || text.contains(QUOTES) {
        return false;
    }
    let text = text.to_lowercase();
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    match words[..] {
        ["chapter" | "part" | "book", number, ..] => is_number(&[number]),
        ["prologue" | "epilogue" | "prelude" | "interlude", ..] => words.len() <= 6,
        _ => is_number(&words),
    }
}

/// Whether words in small letters are a number of a chapter.
fn is_number(words: &[&str]) -> bool {
    match words {
        [word] => {
            let is_decimal = word.len() <= 3 && word.bytes().all(|b| b.is_ascii_digit());
            let is_roman = word.chars().all(|c| "ivxl".contains(c));
            is_decimal || is_roman || ONES.contains(word) || TENS.contains(word)
        }
        [tens, ones] => TENS.contains(tens) && ONES[..9].contains(ones),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_epub::TestEpub;

    const TEXT: &str = "<p>The river ran slowly past the old mill in the summer.</p>";

    /// The source and the chapters of a book. The entries of its table of
    /// contents are a title and a target, and its files are named by number.
    fn chapters(
        toc: &[(&str, &str)],
        files: &[&str],
    ) -> (Option<Source>, Vec<(String, usize, usize)>) {
        let (source, chapters) = found_in(toc, files);
        let short = |chapter: Chapter| {
            let place = chapter.place;
            (chapter.title, place.item, place.position)
        };
        (source, chapters.into_iter().map(short).collect())
    }

    /// The same with the whole chapters.
    fn found_in(toc: &[(&str, &str)], files: &[&str]) -> (Option<Source>, Vec<Chapter>) {
        let names: Vec<_> = (0..files.len()).map(|n| format!("OEBPS/{n}")).collect();
        let each = |f: fn(usize) -> String| (0..files.len()).map(f).collect::<String>();
        let points = toc.iter().map(|(title, target)| {
            format!(
                "<navPoint><navLabel><text>{title}</text></navLabel>
                <content src='{target}'/></navPoint>"
            )
        });
        let ncx = format!("<ncx><navMap>{}</navMap></ncx>", points.collect::<String>());
        let pages: Vec<_> = files
            .iter()
            .map(|body| format!("<html><body>{body}</body></html>"))
            .collect();
        let pages = pages.iter().map(String::as_str);
        let mut entries: Vec<_> = names.iter().map(String::as_str).zip(pages).collect();
        entries.push(("OEBPS/toc.ncx", &ncx));
        let epub = TestEpub::book(
            &(each(|n| format!(r#"<item id="i{n}" href="{n}"/>"#))
                + r#"<item id="ncx" href="toc.ncx"/>"#),
            &each(|n| format!(r#"<itemref idref="i{n}"/>"#)),
            &entries,
        );
        let book = Book::open(&epub.path).unwrap();
        let mut finder = Finder::new(&book);
        for (number, item) in book.spine.iter().enumerate().rev() {
            finder.add(number, &Section::read(&book, &item.path).unwrap());
        }
        finder.finish()
    }

    fn found(title: &str, item: usize, position: usize) -> (String, usize, usize) {
        (title.to_owned(), item, position)
    }

    #[test]
    fn an_entry_behind_a_picture_has_it_before_its_place() {
        let toc = [("One", "0"), ("Two", "1#x")];
        let files = [TEXT, &format!("<img src='p'/><p id='x'>Two</p>{TEXT}")];
        let (source, chapters) = found_in(&toc, &files);
        assert_eq!(source, Some(Source::Contents));
        let pictures: Vec<_> = chapters.iter().map(|c| c.place.pictures).collect();
        assert_eq!(pictures, [0, 1]);
    }

    #[test]
    fn entries_at_pictures_in_a_row_are_all_chapters() {
        let toc = [("C", "0#c"), ("A", "0#a"), ("B", "0#b"), ("B too", "0#b")];
        let map = |id| format!("<div id='{id}'><img src='p'/></div>");
        let (_, chapters) = found_in(&toc, &[&["a", "b", "c"].map(map).concat()]);
        let titles: Vec<_> = chapters.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, ["A", "B", "C"]);
    }

    #[test]
    fn knows_paragraphs_that_look_like_titles() {
        for title in [
            "Chapter 1",
            "CHAPTER XII: A Title",
            "Part Two",
            "Prologue",
            "Epilogue: ten years later",
            "Twenty-One",
            "forty",
            "______IV______",
            "7.",
        ] {
            assert!(is_title(title), "{title}");
        }
        for text in [
            "“Three.”",
            "I'm",
            "Part of it",
            "1234",
            "Chapter",
            "One two",
            "The old mill",
            "* * *",
            "Prologue to a very long and dull story",
            "Chapter 1, in which the river runs past the old mill, and nobody cares",
        ] {
            assert!(!is_title(text), "{text}");
        }
    }

    #[test]
    fn a_table_of_contents_that_covers_the_book_comes_first() {
        let files = [
            &format!("<h1>Start</h1>{TEXT}<p id='b'>x</p>{TEXT}"),
            &TEXT.repeat(2),
        ];
        let toc = [("A", "0"), ("B", "0#b"), ("C", "1")];
        let (source, chapters) = chapters(&toc, &files.map(String::as_str));
        assert_eq!(source, Some(Source::Contents));
        let expected = [found("A", 0, 0), found("B", 0, 48), found("C", 1, 0)];
        assert_eq!(chapters, expected);
    }

    #[test]
    fn broken_entries_and_those_out_of_order_do_no_harm() {
        let toc = [
            ("End", "2"),
            ("No file", "9"),
            ("No anchor", "1#gone"),
            ("The same place", "1"),
            ("Start", "0"),
        ];
        let (_, chapters) = chapters(&toc, &[TEXT; 3]);
        let expected = [
            found("Start", 0, 0),
            found("No anchor", 1, 0),
            found("End", 2, 0),
        ];
        assert_eq!(chapters, expected);
    }

    #[test]
    fn headings_replace_a_table_of_front_matter() {
        let front = "<p>By somebody</p>";
        let text = format!("<h2>One</h2>{TEXT}<h4>No chapter</h4><h2>Two</h2>{TEXT}");
        let toc = [("Title", "0"), ("Copyright", "1")];
        let (source, chapters) = chapters(&toc, &[front, front, &text]);
        assert_eq!(source, Some(Source::Headings));
        assert_eq!(chapters, [found("One", 2, 0), found("Two", 2, 55)]);
    }

    #[test]
    fn titles_count_unless_they_are_page_numbers() {
        let numbers = |count: usize| -> String {
            let page = |number| format!("<p>{number}</p>{TEXT}");
            (1..=count).map(page).collect()
        };
        let (source, titles) = chapters(&[], &[&numbers(100)]);
        assert_eq!((source, titles.len()), (Some(Source::Titles), 100));
        assert_eq!(chapters(&[], &[&numbers(101)]), (None, Vec::new()));
    }

    #[test]
    fn many_files_are_chapters_and_a_few_are_not() {
        let long = format!("<p>{}</p>", "The old mill ".repeat(9));
        let (source, files) = chapters(&[], &[long.as_str(); 10]);
        assert_eq!((source, files.len()), (Some(Source::Files), 10));
        let title = "The old mill The old mill The old mill The old mill The old";
        assert_eq!(files[9], found(title, 9, 0));
        assert_eq!(chapters(&[], &[long.as_str(); 9]), (None, Vec::new()));
        // Files without text do not count.
        let files = [&[""], &[long.as_str(); 9][..]].concat();
        assert_eq!(chapters(&[], &files), (None, Vec::new()));
    }

    #[test]
    fn an_incomplete_source_is_better_than_none() {
        let toc = [("Title", "0"), ("Copyright", "1")];
        let long = TEXT.repeat(9);
        let (source, chapters) = chapters(&toc, &[TEXT, TEXT, &long]);
        assert_eq!((source, chapters.len()), (Some(Source::Contents), 2));
    }

    #[test]
    fn calibres_page_about_the_book_has_no_chapters() {
        let section = Section {
            is_jacket: true,
            ..Section::from_html("", "<h1>One</h1>")
        };
        let epub = TestEpub::illustrated("", &[]);
        let mut finder = Finder::new(&Book::open(&epub.path).unwrap());
        finder.add(0, &section);
        assert_eq!(finder.lengths, [Some(3)]);
        assert!(finder.headings.is_empty() && finder.titles.is_empty());
    }
}
