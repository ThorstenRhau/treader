//! Measures the limits in section 10 of `docs/design.md`, and what else
//! reading takes:
//!
//! ```text
//! bench <books> <book with one long chapter> <fonts folder> <results>
//! ```
//!
//! [`books::Books`] describes the file with the books. It adds a line for each
//! result to the results file. Beside that file it also writes and deletes a
//! small one, and it keeps the cache of a book in the temporary folder for a
//! while. Each line on standard output says what runs now. If nobody reads
//! them any more, it ends.
//!
//! It starts itself again as `bench first-page`, `bench memory`,
//! `bench background-memory` and `bench open`, because these need a fresh
//! process.

mod books;
mod measures;

use std::error::Error;
use std::path::Path;
use std::time::Instant;
use std::{env, process};

use measures::Bench;

fn main() {
    let start = Instant::now();
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    if let Err(error) = run(&arguments, start) {
        eprintln!("bench: {error}");
        process::exit(1);
    }
}

fn run(arguments: &[&str], start: Instant) -> Result<(), Box<dyn Error>> {
    match *arguments {
        [
            "first-page",
            book,
            item,
            position,
            font,
            fonts,
            ref cache @ ..,
        ] => {
            let cache = cache.first().map(Path::new);
            let font = (font, Path::new(fonts));
            measures::first_page(Path::new(book), item, position, font, cache, start)
        }
        ["memory", book, item, position] => measures::memory(Path::new(book), item, position),
        ["background-memory", book, item, position] => {
            measures::background_memory(Path::new(book), item, position)
        }
        ["open", book, item, position] => books::open(Path::new(book), item, position),
        [books, chapter, fonts, results] => {
            let [books, chapter, fonts, results] = [books, chapter, fonts, results].map(Path::new);
            Bench::new(results, fonts)?.run(books, chapter)
        }
        _ => Err("usage: bench <books> <long chapter> <fonts folder> <results>".into()),
    }
}
