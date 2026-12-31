//! Keeps what was found out about a book in a small file, so that the next time
//! it opens without that work. A file that does not fit or is damaged counts as
//! no cache.
//!
//! All numbers are little endian. The version `u32` and the hash of the zip
//! directory `u64` come first. Then the index: nine `f32` of the main style, the
//! number of spine files and the length of each, the number of chapters and for
//! each its level, file, position, pictures, bytes in its title, and title.
//! Then the looks, the newest first: the hash `u64`, and for each spine file
//! the number of pages and the block, line, position and pictures of each
//! start. The hash of all that `u64` is the end. Numbers without a type here
//! are `u32`.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::Path;

use crate::chapters::Chapter;
use crate::index::{Index, PageTable};
use crate::layout::{MainStyle, PageStart};
use crate::places::write_file;
use crate::reader::Place;
use crate::settings::Settings;
use crate::style::Length;
use crate::text::Shaper;

/// Raise this whenever a book gets other page starts or chapters than before,
/// also through a new version of a built-in font, or the format changes. A test
/// below notices most of these changes.
const VERSION: u32 = 10;

/// The complete page tables of some looks, each with the hash of its look.
pub type Looks = Vec<(u64, PageTable)>;

/// It may change with a new version of Rust. Then all caches are made again.
pub fn hash(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// The hash of everything that decides where the pages of a book start.
pub fn look(settings: Settings, shaper: &Shaper) -> u64 {
    // These move no text.
    let settings = Settings {
        thickness: 0,
        turns_per_flash: 0,
        ..settings
    };
    hash((settings, shaper.own_fonts()))
}

/// `book` is the hash of the book's zip directory.
pub fn read(file: &Path, book: u64) -> Option<(Index, Looks)> {
    parse(&fs::read(file).ok()?, book)
}

pub fn write(file: &Path, book: u64, index: &Index, looks: &Looks) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    write_file(file, &to_bytes(book, index, looks))
}

fn to_bytes(book: u64, index: &Index, looks: &Looks) -> Vec<u8> {
    fn add(bytes: &mut Vec<u8>, number: usize) {
        bytes.extend((number as u32).to_le_bytes());
    }
    let mut bytes = VERSION.to_le_bytes().to_vec();
    bytes.extend(book.to_le_bytes());

    let main = &index.main;
    bytes.extend(main.size.to_le_bytes());
    for length in [main.indent, main.margin_left, main.margin_right, main.gap] {
        bytes.extend(length.base.to_le_bytes());
        bytes.extend(length.percent.to_le_bytes());
    }
    add(&mut bytes, index.lengths.len());
    for &length in &index.lengths {
        bytes.extend(length.to_le_bytes());
    }
    add(&mut bytes, index.chapters.len());
    for chapter in &index.chapters {
        add(&mut bytes, chapter.level.into());
        add(&mut bytes, chapter.place.item);
        add(&mut bytes, chapter.place.position);
        add(&mut bytes, chapter.place.pictures);
        add(&mut bytes, chapter.title.len());
        bytes.extend(chapter.title.as_bytes());
    }

    for (look, table) in looks {
        bytes.extend(look.to_le_bytes());
        for starts in table.0.iter().flatten() {
            add(&mut bytes, starts.len());
            for start in starts {
                for number in [start.block, start.line, start.position, start.pictures] {
                    bytes.extend(number.to_le_bytes());
                }
            }
        }
    }
    let sum = hash(&bytes);
    bytes.extend(sum.to_le_bytes());
    bytes
}

fn parse(bytes: &[u8], book: u64) -> Option<(Index, Looks)> {
    // Damaged page starts could show a wrong page or end in a panic.
    let (mut bytes, sum) = bytes.split_last_chunk()?;
    if hash(bytes) != u64::from_le_bytes(*sum) {
        return None;
    }
    let bytes = &mut bytes;
    if number(bytes)? != VERSION || u64::from_le_bytes(take(bytes)?) != book {
        return None;
    }

    let main = MainStyle {
        size: f32::from_le_bytes(take(bytes)?),
        indent: length(bytes)?,
        margin_left: length(bytes)?,
        margin_right: length(bytes)?,
        gap: length(bytes)?,
    };
    let lengths = list(bytes, number)?;
    let chapters = list(bytes, |bytes| {
        let level = number(bytes)? as u8;
        let place = Place {
            item: number(bytes)? as usize,
            position: number(bytes)? as usize,
            pictures: number(bytes)? as usize,
        };
        let length = number(bytes)? as usize;
        let title = bytes.split_off(..length)?;
        Some(Chapter {
            title: String::from_utf8(title.to_vec()).ok()?,
            level,
            place,
        })
    })?;

    let mut looks = Looks::new();
    while !bytes.is_empty() {
        let look = u64::from_le_bytes(take(bytes)?);
        let mut starts = || {
            list(bytes, |bytes| {
                Some(PageStart {
                    block: number(bytes)?,
                    line: number(bytes)?,
                    position: number(bytes)?,
                    pictures: number(bytes)?,
                })
            })
        };
        let files = lengths.iter().map(|_| Some(Some(starts()?)));
        looks.push((look, PageTable(files.collect::<Option<_>>()?)));
    }
    let index = Index {
        main,
        lengths,
        chapters,
    };
    Some((index, looks))
}

fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    bytes.split_off(..N)?.try_into().ok()
}

fn number(bytes: &mut &[u8]) -> Option<u32> {
    take(bytes).map(u32::from_le_bytes)
}

fn length(bytes: &mut &[u8]) -> Option<Length> {
    Some(Length {
        base: f32::from_le_bytes(take(bytes)?),
        percent: f32::from_le_bytes(take(bytes)?),
    })
}

/// A number and as many items.
fn list<T>(bytes: &mut &[u8], item: impl Fn(&mut &[u8]) -> Option<T>) -> Option<Vec<T>> {
    (0..number(bytes)?).map(|_| item(bytes)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::Reader;
    use crate::test_epub::TestEpub;
    use crate::text::amaron;

    fn index() -> Index {
        let length = |base, percent| Length { base, percent };
        Index {
            main: MainStyle {
                size: 1.125,
                indent: length(1.5, 0.0),
                margin_left: length(0.0, 5.0),
                margin_right: length(0.0, 4.0),
                gap: length(0.5, 0.25),
            },
            lengths: vec![3, 0],
            chapters: vec![Chapter {
                title: "Första".into(),
                level: 1,
                place: Place::new(1, 70_000),
            }],
        }
    }

    fn table(line: u32) -> PageTable {
        let second = PageStart {
            block: 1,
            line,
            position: 3,
            pictures: 2,
        };
        PageTable(vec![
            Some(vec![PageStart::default(), second]),
            Some(Vec::new()),
        ])
    }

    #[test]
    fn reads_back_what_it_wrote() {
        let looks = vec![(8, table(5)), (u64::MAX, table(6))];
        let bytes = to_bytes(7, &index(), &looks);
        assert_eq!(parse(&bytes, 7), Some((index(), looks)));
        assert_eq!(parse(&bytes, 8), None, "another book");
        let sum = bytes.len() - 8;
        let mut newer = bytes[..sum].to_vec();
        newer[0] += 1;
        newer.extend(hash(&newer).to_le_bytes());
        assert_eq!(parse(&newer, 7), None, "another version");
    }

    #[test]
    fn a_damaged_file_does_not_count() {
        let bytes = to_bytes(7, &index(), &vec![(8, table(5))]);
        for place in 0..bytes.len() {
            assert_eq!(parse(&bytes[..place], 7), None, "cut at {place}");
            for bit in 0..8 {
                let mut damaged = bytes.clone();
                damaged[place] ^= 1 << bit;
                assert_eq!(parse(&damaged, 7), None, "bit {bit} at {place}");
            }
        }
    }

    #[test]
    fn thicker_strokes_and_another_count_to_a_flash_are_no_other_look() {
        let settings = Settings::default();
        let thick = Settings {
            thickness: 3,
            turns_per_flash: 1,
            ..settings
        };
        let large = Settings {
            size: 39,
            ..settings
        };
        let shaper = Shaper::new(Vec::new(), "en");
        let look = |settings| look(settings, &shaper);
        assert_eq!(look(thick), look(settings));
        assert_ne!(look(large), look(settings));
        let of_book = Settings {
            book_fonts: true,
            ..settings
        };
        assert_ne!(look(of_book), look(settings));
    }

    #[test]
    fn another_own_font_is_another_look() {
        let looks = [0, 1, 2].map(|own| {
            let mut family = amaron();
            family.own = own;
            look(Settings::default(), &Shaper::new(vec![family], "en"))
        });
        assert!(looks[0] != looks[1] && looks[1] != looks[2]);
    }

    /// Books keep their old pages if `VERSION` stays the same.
    #[test]
    fn the_version_belongs_to_these_page_starts() {
        const SEEN: u64 = 0x672c_6370_df49_c291;
        let text = "The river ran slowly past the old mill, and nobody in the village could
            remember a summer that had been so extraordinarily quiet. ";
        let long = format!("<p>{}</p>", text.repeat(4)).repeat(5);
        let cell = format!("<td>{}</td>", text.repeat(3));
        let row = format!("<tr>{cell}{cell}</tr>");
        // Short cells stand in columns.
        let columns = "<tr><td>Mill</td><td>old</td></tr>".repeat(12);
        let cap = "<p><span style='float: left; font-size: 3em'>T</span>";
        let capped = format!("{cap}{}</p>", text.repeat(2)).repeat(4);
        // Scene breaks, where some page would start without their rule.
        let scenes = "<p>Quiet.</p><p>* * *</p>".repeat(30);
        // Many dashes, and words in two styles, in paragraphs of many lengths.
        let words = [
            "Tomorrow",
            "Yes",
            "AWAY",
            "to",
            "un<i>believ</i>able",
            "Vale",
        ];
        let dashed: String = (0..80_usize)
            .map(|n| {
                let word = |i| {
                    let dash = ['\u{2014}', '\u{2026}', ' '][(i + n) % 3];
                    format!("{}{dash}", words[(i * i + n) % words.len()])
                };
                format!("<p>{}</p>", (0..n % 29 + 6).map(word).collect::<String>())
            })
            .collect();
        // Paragraphs of made-up prose that all differ, so that some of them
        // break in another way when the limits for justified lines change.
        let plain = [
            "a",
            "of",
            "the",
            "I",
            "so",
            "river",
            "quiet",
            "extraordinarily",
            "mill",
            "remember",
            "grandmother",
            "village",
            "incomprehensibilities",
            "to",
            "understanding",
            "old",
        ];
        let mut seed = 1_u32;
        let mut random = move |below: usize| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as usize % below
        };
        let varied: String = (0..600)
            .map(|_| {
                let count = random(40) + 8;
                let words: Vec<_> = (0..count).map(|_| plain[random(plain.len())]).collect();
                format!("<p>{}.</p>", words.join(" "))
            })
            .collect();
        // Tables of two equal cells, some with texts too long for columns.
        let pairs: String = (30..70)
            .map(|count| {
                let cell = format!("<td>{}</td>", "so ".repeat(count));
                format!("<table><tr>{cell}{cell}</tr></table>")
            })
            .collect();
        let body = format!(
            "<h1>One</h1>{long}<img src='a.jpg'/><p>Caption</p>{long}<h2>Two</h2>{long}
            <table>{}</table><hr/>{long}<table>{columns}</table>{capped}{scenes}{dashed}{varied}
            {pairs}",
            row.repeat(4)
        );
        let picture = include_bytes!("../test-pictures/gray.jpg");
        let epub = TestEpub::illustrated(&body, &[("OEBPS/a.jpg", picture)]);
        // Also justified, on narrow screens with many breaks to choose from. Each
        // width notices changes to other limits.
        let justified = |width| {
            let mut settings = Settings {
                justify: true,
                ..Settings::default()
            };
            settings.screen.width = width;
            settings
        };
        let mut index = None;
        let looks: Looks = [Settings::default(), justified(700), justified(450)]
            .into_iter()
            .enumerate()
            .map(|(look, settings)| {
                let mut reader = Reader::open(&epub.path, Place::default(), settings).unwrap();
                while reader.step() {}
                index = Some(reader.index().clone());
                (look as u64, reader.known_looks().remove(0).1)
            })
            .collect();
        let bytes = to_bytes(0, &index.unwrap(), &looks);
        // Without the version, and the sum that depends on it.
        let seen = &bytes[size_of_val(&VERSION)..bytes.len() - 8];
        assert_eq!(
            hash(seen),
            SEEN,
            "Books are laid out in another way than before, or the cache has another \
             format. Raise VERSION and write the new hash here."
        );
    }
}
