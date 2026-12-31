//! Measures a search through a whole book: `search <book.epub> <words>`. Prints
//! only counts and times, never text of the book.

use std::hint::black_box;
use std::mem::size_of;
use std::path::Path;
use std::time::Instant;

use engine::blocks::Section;
use engine::epub::Book;
use engine::search::{Found, Match, Search};

const RUNS: usize = 21;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [path, words] = args.as_slice() else {
        panic!("usage: search <book.epub> <words>");
    };
    // The error can name a file of the book, and that its title.
    let Ok(book) = Book::open(Path::new(path)) else {
        panic!("the book does not open");
    };
    let search = || Search::new(words).expect("the words have a letter or digit");
    let exact = || search().without_similar().run(&book);
    let both = || search().run(&book);

    let found = both();
    let kind = if found.is_similar { "similar" } else { "exact" };
    let count = found.matches.len();
    println!(
        "{count} {kind} matches, stopped at the limit: {}",
        found.is_cut
    );
    println!("{} bytes for the result", bytes(&found));

    let read = median(|| {
        for file in &book.spine {
            let _ = black_box(Section::read(&book, &file.path));
        }
    });
    println!("{read:.2} ms to read and parse all files");
    let time = median(|| drop(black_box(exact())));
    println!("{time:.2} ms with exact matching");
    let time = median(|| drop(black_box(both())));
    println!("{time:.2} ms with exact and similar matching");
}

/// The memory that the matches take.
fn bytes(found: &Found) -> usize {
    let words = found.matches.iter().map(|found| found.words.capacity());
    found.matches.capacity() * size_of::<Match>() + words.sum::<usize>()
}

/// The median time in milliseconds.
fn median(work: impl Fn()) -> f64 {
    let mut times: Vec<f64> = (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            work();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[RUNS / 2]
}
