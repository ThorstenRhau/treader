//! The books to measure, and how long it takes to open one for the first time.

use std::fs;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::time::Instant;

use engine::blocks::Section;
use engine::chapters::Finder;
use engine::draw::{GrayImage, Painter};
use engine::epub::Book;
use engine::index::Index;
use engine::layout::Layout;
use engine::reader::Place;
use engine::settings::Settings;
use engine::text::{Shaper, built_in};
use tools::report::Report;
use tools::stats::Results;
use tools::system;

use crate::measures::{Bench, FEW_RUNS, Result, milliseconds, parse_place};

/// The file with the books has these lines:
///
/// ```text
/// <short book>
/// <long book>
/// <book with the most background work>
/// <why>: <spine item> <position> <book to open for the first time>
/// ...
/// ```
///
/// Items and positions count from 0, and `0 0` is the start of a book.
pub struct Books {
    pub short: PathBuf,
    pub long: PathBuf,
    pub busiest: PathBuf,
    pub openings: Vec<Opening>,
}

#[derive(Debug, PartialEq)]
pub struct Opening {
    /// Why this book is measured.
    why: String,
    place: Place,
    book: PathBuf,
}

impl Books {
    pub fn read(file: &Path) -> Result<Self> {
        Self::parse(&fs::read_to_string(file)?)
    }

    fn parse(text: &str) -> Result<Self> {
        let mut lines = text.lines();
        let mut book = || lines.next().map(PathBuf::from).ok_or("too few books");
        Ok(Books {
            short: book()?,
            long: book()?,
            busiest: book()?,
            openings: lines.map(Opening::parse).collect::<Result<_>>()?,
        })
    }
}

impl Opening {
    fn parse(line: &str) -> Result<Self> {
        let error = || format!("not \"why: item position book\": {line}");
        let (why, rest) = line.split_once(": ").ok_or_else(error)?;
        let mut parts = rest.splitn(3, ' ');
        let mut part = || parts.next().ok_or_else(error);
        Ok(Opening {
            why: why.into(),
            place: parse_place(part()?, part()?)?,
            book: part()?.into(),
        })
    }
}

impl Bench {
    /// Opens each book a few times, each time in a new process and without a
    /// cache. A book that fails gives one line, and the next one follows.
    pub fn openings(&mut self, openings: &[Opening]) -> Result<()> {
        for (number, opening) in (1..).zip(openings) {
            let title = opening.book.file_stem().unwrap_or_default();
            let name = format!(
                "Opening {number} of {}, {}: {}",
                openings.len(),
                opening.why,
                title.to_string_lossy()
            );
            let result = self.opening(&name, opening);
            self.go_on(&name, result)?;
        }
        Ok(())
    }

    fn opening(&mut self, name: &str, opening: &Opening) -> Result<()> {
        self.show(name)?;
        // Read and parse, layout, drawing and the peak memory.
        let mut parts: [Vec<f64>; 4] = Default::default();
        let mut totals = Vec::new();
        let mut slept = 0;
        for _ in 0..FEW_RUNS {
            let (output, has_slept) = self.child("open", &opening.book, opening.place)?;
            slept += has_slept as usize;
            let numbers: Vec<f64> = output
                .split_whitespace()
                .map(str::parse)
                .collect::<std::result::Result<_, _>>()?;
            let numbers: [f64; 4] = numbers.try_into().map_err(|_| "not four numbers")?;
            totals.push(numbers[..3].iter().sum::<f64>());
            for (part, number) in parts.iter_mut().zip(numbers) {
                part.push(number);
            }
        }
        // The first run may have read the book from storage.
        let first = totals[0];
        self.write(Report {
            name: format!("{name}, total"),
            unit: "ms",
            limit: None,
            results: Results::new(totals),
            slept,
        })?;
        let [parse, layout, draw, memory] = parts.map(|part| Results::new(part).median());
        self.line(&format!(
            "       read and parse {parse:.0} ms, layout {layout:.0} ms, drawing {draw:.0} ms; \
             the first run {first:.0} ms; peak memory {memory:.1} MiB"
        ))
    }
}

/// Runs in a new process. Does what `Reader::open` and `draw` do, in their
/// steps, and prints how long reading and parsing, layout and drawing took,
/// and the peak memory, which is 0 where it is not known.
pub fn open(path: &Path, item: &str, position: &str) -> Result<()> {
    let start = Instant::now();
    let place = parse_place(item, position)?;
    let book = Book::open(path)?;
    let index = Index::new(&book);
    let mut finder = Finder::new(&book);
    let settings = Settings::default();
    // A reader has three page images from the start, and this draws into one.
    // They count in the peak memory.
    let mut images = black_box([(); 3].map(|()| GrayImage::new(settings.screen)));
    let mut parsing = start.elapsed();
    let start = Instant::now();
    let mut shaper = Shaper::new(built_in(), &book.language);
    let mut layout_time = start.elapsed();
    let mut position = place.position;
    // A file without text is passed over, as a reader does.
    for (number, item) in book.spine.iter().enumerate().skip(place.item) {
        let start = Instant::now();
        let mut section = Section::read(&book, &item.path)?;
        finder.add(number, &section);
        section.measure_pictures(&book);
        parsing += start.elapsed();

        let start = Instant::now();
        let mut layout = Layout::new(section, index.main, settings);
        let page = layout.page_after_pictures(position, 0, &mut shaper);
        layout_time += start.elapsed();
        position = 0;
        let Some(page) = page else {
            continue;
        };

        let start = Instant::now();
        let page = layout.page(page, &mut shaper);
        let read = |path: &str| book.read(path).ok();
        let image = &mut images[1];
        Painter::default().draw(&page, settings.thickness, &mut shaper, read, image);
        let drawing = start.elapsed();

        let [parsing, layout, drawing] = [parsing, layout_time, drawing].map(milliseconds);
        let memory = system::peak_memory().unwrap_or(0.0);
        println!("{parsing} {layout} {drawing} {memory}");
        return Ok(());
    }
    Err("no text".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_books_and_why_they_are_opened() {
        let books =
            Books::parse("/a.epub\n/b.epub\n/c.epub\nbig cover: 2 30 /d e: f.epub\n").unwrap();
        assert_eq!(books.busiest, Path::new("/c.epub"));
        let opening = Opening {
            why: "big cover".into(),
            place: Place::new(2, 30),
            book: "/d e: f.epub".into(),
        };
        assert_eq!(books.openings, [opening]);
        assert!(Books::parse("/a.epub\n/b.epub\n").is_err());
        assert!(Books::parse("/a\n/b\n/c\n/d.epub\n").is_err());
    }
}
