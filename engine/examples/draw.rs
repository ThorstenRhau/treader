//! Measures how long drawing takes, on a page of a book and the page after it:
//!
//! ```text
//! draw <book.epub> <spine item> <page>
//! ```
//!
//! Items and pages count from 0. The same variables as in `render` replace
//! the default settings.

mod common;

use std::env;
use std::error::Error;
use std::hint::black_box;
use std::time::Instant;

use engine::draw::{GrayImage, Painter};
use engine::layout::Page;
use engine::settings::Settings;
use engine::text::Shaper;

const RUNS: usize = 20;

/// How much slower the Clara draws a page of text than the Mac, about. See
/// "The factors measured" in `docs/measurements.md`.
const CLARA: f64 = 60.0;

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [path, item, page] = &arguments[..] else {
        return Err("usage: draw <book.epub> <spine item> <page>".into());
    };
    let settings = common::settings();
    let page: usize = page.parse()?;
    let (book, mut layout, mut shaper) = common::open(path, item.parse()?, settings)?;
    if page + 1 >= layout.page_count() {
        return Err(format!("the item has {} pages", layout.page_count()).into());
    }
    let blank = Page::default();
    let first = layout.page(page, &mut shaper);
    let next = layout.page(page + 1, &mut shaper);
    println!("{} glyphs, then {}", glyphs(&first), glyphs(&next));

    // Drawing finds the faces ready, because layout has loaded them.
    let fresh = || {
        let mut shaper = common::shaper(&book);
        for run in first.text.iter().chain(&next.text) {
            shaper.load(run.face);
        }
        (Painter::default(), shaper)
    };
    let read = |path: &str| book.read(path).ok();
    let after = |page: &Page| {
        let (mut painter, mut shaper) = fresh();
        let mut image = GrayImage::new(settings.screen);
        painter.draw(page, settings.thickness, &mut shaper, read, &mut image);
        (painter, shaper)
    };
    let measure =
        |page, prepare: &dyn Fn() -> (Painter, Shaper)| measure(settings, page, read, prepare);

    let clear = measure(&blank, &fresh);
    let warm = measure(&first, &|| after(&first));
    let next_warm = measure(&next, &|| after(&next));
    let next = measure(&next, &|| after(&first));
    let empty = measure(&first, &fresh);

    println!("medians of {RUNS} runs:       the Mac    the Clara, estimated");
    print("page, warm cache", warm);
    print("  clearing the image", clear);
    print("  adding the glyphs", warm - clear);
    print("next page", next);
    print("  as with a warm cache", next_warm);
    print("  new glyphs", next - next_warm);
    print("page, empty cache", empty);
    print("  as with a warm cache", warm);
    print("  new glyphs", empty - warm);
    Ok(())
}

fn glyphs(page: &Page) -> usize {
    page.text.iter().map(|run| run.glyphs.len()).sum()
}

/// The median time in milliseconds to draw a page after `prepare`.
fn measure(
    settings: Settings,
    page: &Page,
    read: impl Fn(&str) -> Option<Vec<u8>> + Copy,
    prepare: &dyn Fn() -> (Painter, Shaper),
) -> f64 {
    let mut image = GrayImage::new(settings.screen);
    let mut times = [(); RUNS].map(|_| {
        let (mut painter, mut shaper) = prepare();
        let start = Instant::now();
        painter.draw(page, settings.thickness, &mut shaper, read, &mut image);
        let time = start.elapsed();
        black_box(&image);
        time.as_secs_f64() * 1e3
    });
    times.sort_by(f64::total_cmp);
    (times[RUNS / 2 - 1] + times[RUNS / 2]) / 2.0
}

fn print(name: &str, ms: f64) {
    println!("{name:<26} {ms:>7.3} ms {:>10.1} ms", ms * CLARA);
}
