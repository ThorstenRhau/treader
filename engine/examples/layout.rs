//! Lays out every EPUB under the folder in `TREADER_LIBRARY` and prints counts
//! and times. It prints no titles, paths or text.
//!
//! `TREADER_SETTINGS` names a file like the reader's `settings.txt`, whose
//! values replace the defaults, except the font, which only `TREADER_FAMILY`
//! chooses. `TREADER_WIDTH`, `TREADER_HEIGHT` and `TREADER_SIZE` replace those,
//! and `TREADER_JUSTIFY` turns justification on.

mod common;

use std::io;
use std::ops::Range;
use std::path::Path;
use std::time::{Duration, Instant};

use common::shaper;
use engine::Error;
use engine::blocks::Section;
use engine::epub::Book;
use engine::layout::{Layout, MainStyle, Quality};
use engine::settings::Settings;

/// Lengths of an ordinary novel and of a long chapter, in characters without
/// white space. With white space they are about a fifth longer.
const NOVEL: Range<usize> = 400_000..500_000;
const LONG_CHAPTER: Range<usize> = 200_000..240_000;

#[derive(Default)]
struct Totals {
    books: usize,
    characters: usize,
    pages: usize,
    quality: Quality,
    time: Duration,
    slowest: Duration,
    novels: Vec<Times>,
    first_pages: Vec<Duration>,
    chapters: Vec<Times>,
}

#[derive(Default, Clone, Copy)]
struct Times {
    /// Reading, applying the CSS, shaping and breaking.
    layout: Duration,
    new_size: Duration,
}

fn main() -> io::Result<()> {
    let settings = common::settings();
    let mut totals = Totals::default();
    for path in common::library()? {
        // The library example reports errors.
        let _ = add_book(&path, settings, &mut totals);
    }

    let quality = totals.quality;
    let counts = [
        ("books", totals.books),
        ("characters without white space", totals.characters),
        ("pages", totals.pages),
        ("lines", quality.lines),
        ("lines with spaces over 2 times normal", quality.loose),
        ("lines with spaces over 3 times normal", quality.very_loose),
        ("lines that are too wide", quality.too_wide),
        ("lines that end with a hyphen", quality.hyphens),
        ("the same after another one", quality.consecutive_hyphens),
        ("ms in total", totals.time.as_millis() as usize),
        (
            "ms for the slowest book",
            totals.slowest.as_millis() as usize,
        ),
    ];
    for (name, count) in counts {
        println!("{count:>12} {name}");
    }
    println!("\nMedians of {} novels:", totals.novels.len());
    print_times(&totals.novels);
    println!(
        "{:>12.2?} from opening to the first page of the longest file",
        median(totals.first_pages.into_iter())
    );
    println!("\nMedians of {} long chapters:", totals.chapters.len());
    print_times(&totals.chapters);
    Ok(())
}

fn print_times(times: &[Times]) {
    let layout = median(times.iter().map(|times| times.layout));
    let new_size = median(times.iter().map(|times| times.new_size));
    println!("{layout:>12.2?} first layout");
    println!("{new_size:>12.2?} new size");
}

fn median(times: impl Iterator<Item = Duration>) -> Duration {
    let mut times: Vec<Duration> = times.collect();
    times.sort();
    times.get(times.len() / 2).copied().unwrap_or_default()
}

fn add_book(path: &Path, settings: Settings, totals: &mut Totals) -> Result<(), Error> {
    let first_page = time_first_page(path, settings)?;
    let larger = Settings {
        size: settings.size + 4,
        ..settings
    };

    let start = Instant::now();
    let book = Book::open(path)?;
    let main = MainStyle::find(&book);
    let mut shaper = shaper(&book);
    let mut times = Times {
        layout: start.elapsed(),
        ..Times::default()
    };
    let mut characters = 0;
    for item in &book.spine {
        let start = Instant::now();
        let Ok(mut section) = Section::read(&book, &item.path) else {
            continue;
        };
        section.measure_pictures(&book);
        let length = section.length;
        let mut layout = Layout::new(section, main, settings);
        while layout.advance(&mut shaper) {}
        let first = start.elapsed();

        totals.pages += layout.page_count();
        totals.quality.add(&layout.quality(&mut shaper));

        let start = Instant::now();
        layout.restart(larger);
        while layout.advance(&mut shaper) {}
        let chapter = Times {
            layout: first,
            new_size: start.elapsed(),
        };
        if LONG_CHAPTER.contains(&length) {
            totals.chapters.push(chapter);
        }
        characters += length;
        times.layout += chapter.layout;
        times.new_size += chapter.new_size;
    }

    totals.books += 1;
    totals.characters += characters;
    totals.time += times.layout;
    totals.slowest = totals.slowest.max(times.layout);
    if NOVEL.contains(&characters) {
        totals.novels.push(times);
        totals.first_pages.push(first_page);
    }
    Ok(())
}

/// The time to open a book at the start of its longest file.
fn time_first_page(path: &Path, settings: Settings) -> Result<Duration, Error> {
    let start = Instant::now();
    let book = Book::open(path)?;
    let main = MainStyle::find(&book);
    let mut shaper = shaper(&book);
    let mut section = Section::read(&book, book.spine_by_size()[0])?;
    section.measure_pictures(&book);
    let mut layout = Layout::new(section, main, settings);
    if let Some(page) = layout.page_at(0, &mut shaper) {
        layout.page(page, &mut shaper);
    }
    Ok(start.elapsed())
}
