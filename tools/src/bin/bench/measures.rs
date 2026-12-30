//! The measurements themselves.

use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use engine::blocks::Section;
use engine::epub::Book;
use engine::layout::{Layout, MainStyle};
use engine::reader::{Place, Reader, Turn};
use engine::settings::Settings;
use engine::text::{Family, Shaper, built_in, families, with_family};
use tools::report::Report;
use tools::stats::Results;
use tools::{clock, system};

use crate::books::Books;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const RUNS: usize = 20;
/// For results without a limit.
pub const FEW_RUNS: usize = 3;
/// Page turns for the time to draw the next page, and for the memory.
const PAGES: usize = 200;
const MEMORY_PAGES: usize = 50;

/// The default family.
const BUILT_IN_FONT: &str = "Amaron";

pub struct Bench {
    results: File,
    /// The folder of the results file.
    folder: PathBuf,
    /// The folder with the user's fonts.
    fonts: PathBuf,
    /// The file for the cache of a book.
    cache: PathBuf,
}

/// What to call a result, and its limit.
struct Name<'a> {
    text: &'a str,
    unit: &'static str,
    limit: Option<f64>,
}

fn ms<'a>(text: &'a str, limit: impl Into<Option<f64>>) -> Name<'a> {
    Name {
        text,
        unit: "ms",
        limit: limit.into(),
    }
}

impl Bench {
    pub fn new(results: &Path, fonts: &Path) -> io::Result<Self> {
        Ok(Bench {
            results: OpenOptions::new().create(true).append(true).open(results)?,
            folder: results.parent().unwrap_or(Path::new("")).to_owned(),
            fonts: fonts.to_owned(),
            cache: env::temp_dir().join("treader-bench.cache"),
        })
    }

    pub fn run(&mut self, books: &Path, chapter: &Path) -> Result<()> {
        let size = Settings::default().size;
        self.line(&format!("text size {size} px, font {BUILT_IN_FONT}"))?;
        self.show("reading the books")?;
        let books = Books::read(books)?;
        let (short, long) = (books.short.as_path(), books.long.as_path());
        // A book that cannot be read fails in the measures, which say why.
        let short_middle = middle(short).unwrap_or_default();
        let long_middle = middle(long).unwrap_or_default();

        self.heading("The short book, the long book and the long chapter")?;
        let font = BUILT_IN_FONT;
        let name = "First page ready, short book";
        self.first_page(name, 250.0, short, short_middle, font, None)?;
        let name = "First page ready, long book";
        self.first_page(name, None, long, long_middle, font, None)?;
        self.next_page("Draw the next page", short, short_middle, font)?;

        // The first page of a book is usually its cover, a whole page of
        // picture.
        for (text, book) in [
            ("Draw the first page, short book", short),
            ("Draw the first page, long book", long),
        ] {
            self.measure(&ms(text, None), RUNS, |_| {
                let mut reader = Reader::open(book, Place::default(), Settings::default())?;
                Ok(time(|| reader.draw()))
            })?;
        }

        let name = "New font size, short book";
        self.new_size(name, short, font, |_| Ok(short_middle))?;
        // At its end, where all of it is laid out again.
        let name = "New font size, long chapter";
        self.new_size(name, chapter, font, end_of_file)?;
        self.lay_out_chapter("Lay out the long chapter", chapter, font)?;
        for (text, limit, book, runs) in [
            ("Short book, processor time", Some(3000.0), short, RUNS),
            ("Long book, processor time", None, long, FEW_RUNS),
        ] {
            self.measure(&ms(text, limit), runs, |bench| {
                let font = bench.open_font(font)?;
                let start = clock::processor();
                lay_out(book, font)?;
                Ok(milliseconds(clock::processor() - start))
            })?;
        }

        for (text, limit, book, place, runs) in [
            ("short book", Some(25.0), short, short_middle, RUNS),
            ("long chapter", None, chapter, Place::default(), FEW_RUNS),
        ] {
            let name = format!("Peak memory, {text}");
            self.peak_memory(&name, limit, "memory", book, place, runs)?;
        }

        self.heading("Opening books for the first time, without a cache")?;
        self.openings(&books.openings)?;

        self.heading("The same with the user's own font")?;
        match own_font(&self.fonts) {
            None => self.line("NOT MEASURED: the fonts folder has no font")?,
            Some(font) => {
                let font = font.as_str();
                // The plugin does this at each opening, and the first page
                // includes it.
                let name = format!("Find, read and hash the files of {font}");
                self.measure(&ms(&name, None), RUNS, |bench| {
                    let start = Instant::now();
                    bench.open_font(font)?;
                    Ok(milliseconds(start.elapsed()))
                })?;
                let name = format!("First page ready, short book, {font}");
                self.first_page(&name, 250.0, short, short_middle, font, None)?;
                let name = format!("Draw the next page, {font}");
                self.next_page(&name, short, short_middle, font)?;
                let name = format!("New font size, short book, {font}");
                self.new_size(&name, short, font, |_| Ok(short_middle))?;
                let name = format!("New font size, long chapter, {font}");
                self.new_size(&name, chapter, font, end_of_file)?;
                let name = format!("Lay out the long chapter, {font}");
                self.lay_out_chapter(&name, chapter, font)?;
            }
        }

        self.heading("Background work, and opening with the cache from it")?;
        let reopen = [("short book", short_middle)];
        self.background("short book", short, short_middle, &reopen)?;
        let reopen = [
            ("long book", long_middle),
            ("long book, at the start", Place::default()),
        ];
        self.background("long book", long, long_middle, &reopen)?;
        let busiest = books.busiest.as_path();
        // Reading all of a large book takes a while.
        self.show("reading the book with the most work")?;
        let busiest_middle = middle(busiest).unwrap_or_default();
        self.background("book with the most work", busiest, busiest_middle, &[])?;

        self.heading("A file that names a book, as those that guard an opening")?;
        self.line("A first opening writes and deletes two, `opening` and `counting`.")?;
        self.guard_file(long)
    }

    fn first_page(
        &mut self,
        text: &str,
        limit: impl Into<Option<f64>>,
        book: &Path,
        place: Place,
        font: &str,
        cache: Option<&Path>,
    ) -> Result<()> {
        let mut with_start = Vec::new();
        let fonts = self.fonts.clone();
        let is_measured = self.measure(&ms(text, limit), RUNS, |_| {
            let mut line = String::new();
            let start = Instant::now();
            let mut command = start_again("first-page", book, place)?;
            command.arg(font).arg(&fonts).args(cache);
            let mut child = command.stdout(Stdio::piped()).spawn()?;
            let mut output = BufReader::new(child.stdout.take().ok_or("the output is piped")?);
            output.read_line(&mut line)?;
            with_start.push(milliseconds(start.elapsed()));
            if !child.wait()?.success() {
                return Err("bench first-page failed".into());
            }
            Ok(line.trim().parse()?)
        })?;
        if !is_measured {
            return Ok(());
        }
        self.write(Report {
            name: "  the same with starting the process".into(),
            unit: "ms",
            limit: None,
            results: Results::new(with_start),
            slept: 0,
        })
    }

    /// Everything that is done once after opening a book, its memory, and how
    /// fast the book then opens with its cache at the places in `reopen`.
    fn background(
        &mut self,
        text: &str,
        book: &Path,
        place: Place,
        reopen: &[(&str, Place)],
    ) -> Result<()> {
        let name = format!("Background work, processor time, {text}");
        let mut steps = Vec::new();
        self.measure(&ms(&name, None), FEW_RUNS, |bench| {
            let mut reader = Reader::open(book, place, Settings::default())?;
            reader.draw();
            let start = clock::processor();
            let mut is_done = false;
            while !is_done {
                steps.push(time(|| is_done = !reader.step()));
            }
            let time = milliseconds(clock::processor() - start);
            reader.save_cache(&bench.cache)?;
            Ok(time)
        })?;
        if !steps.is_empty() {
            let steps = Results::new(steps);
            self.line(&format!(
                "       its steps: median {:.2} ms, 95 percent up to {:.1} ms, the longest \
                 {:.1} ms",
                steps.median(),
                steps.percentile_95(),
                steps.largest()
            ))?;
        }
        let name = format!("Peak memory with the background work, {text}");
        self.peak_memory(&name, None, "background-memory", book, place, FEW_RUNS)?;
        let cache = self.cache.clone();
        for &(text, place) in reopen {
            let name = format!("First page ready with a cache, {text}");
            self.first_page(&name, None, book, place, BUILT_IN_FONT, Some(&cache))?;
        }
        // There is none if the background work failed.
        let _ = fs::remove_file(cache);
        Ok(())
    }

    fn peak_memory(
        &mut self,
        text: &str,
        limit: Option<f64>,
        command: &str,
        book: &Path,
        place: Place,
        runs: usize,
    ) -> Result<()> {
        let name = Name {
            text,
            unit: "MiB",
            limit,
        };
        self.measure(&name, runs, |bench| {
            let (output, _) = bench.child(command, book, place)?;
            Ok(output.trim().parse()?)
        })?;
        Ok(())
    }

    /// Turns many pages, from chapter to chapter. Only the drawing counts,
    /// because the chapters are laid out in the background before.
    fn next_page(&mut self, text: &str, book: &Path, place: Place, font: &str) -> Result<()> {
        let result = self.turn_pages(text, book, place, font);
        self.go_on(text, result)?;
        Ok(())
    }

    fn turn_pages(&mut self, text: &str, book: &Path, place: Place, font: &str) -> Result<()> {
        self.show(text)?;
        let mut place = Place {
            position: 0,
            ..place
        };
        let (families, settings) = self.open_font(font)?;
        let mut reader = Reader::open_with(book, place, settings, families, None)?;
        reader.finish_layout();
        reader.draw();
        let mut times = Vec::new();
        let mut slept = 0;
        while times.len() < PAGES {
            let asleep = clock::asleep();
            loop {
                let time = time(|| reader.prepare());
                if !reader.turn(Turn::Next) {
                    break;
                }
                times.push(time);
            }
            place.item += 1;
            reader.go_to(place)?;
            reader.finish_layout();
            times.push(time(|| reader.draw()));
            slept += has_slept_since(asleep) as usize;
        }
        let results = Results::new(times);
        let (most, slowest) = (results.percentile_95(), results.largest());
        self.write(Report {
            name: text.into(),
            unit: "ms",
            limit: Some(15.0),
            results,
            slept,
        })?;
        self.line(&format!(
            "       95 percent took up to {most:.1} ms, the slowest {slowest:.1} ms"
        ))
    }

    /// Makes the text one pixel larger, until the current page is drawn again.
    fn new_size(
        &mut self,
        text: &str,
        book: &Path,
        font: &str,
        place: impl Fn(&Path) -> Result<Place>,
    ) -> Result<()> {
        // A book that cannot be read fails below, which says why.
        let place = place(book).unwrap_or_default();
        self.measure(&ms(text, 150.0), RUNS, |bench| {
            let (families, settings) = bench.open_font(font)?;
            let mut reader = Reader::open_with(book, place, settings, families, None)?;
            reader.draw();
            Ok(time(|| {
                reader.change(Settings {
                    size: settings.size + 1,
                    ..settings
                });
                reader.draw();
            }))
        })?;
        Ok(())
    }

    fn lay_out_chapter(&mut self, text: &str, chapter: &Path, font: &str) -> Result<()> {
        self.measure(&ms(text, 1000.0), RUNS, |bench| {
            let font = bench.open_font(font)?;
            let start = Instant::now();
            lay_out(chapter, font)?;
            Ok(milliseconds(start.elapsed()))
        })?;
        Ok(())
    }

    /// Writes and deletes a small file, as the plugin does with the name of a
    /// book that it opens, and again with that of one that it counts. The name
    /// of the file is another, so that the plugin never sees it.
    fn guard_file(&mut self, book: &Path) -> Result<()> {
        let file = self.folder.join("bench.guard");
        let name = book.as_os_str().as_encoded_bytes();
        let mut deletions = Vec::new();
        self.measure(&ms("Write and sync a guard file", None), RUNS, |_| {
            let start = Instant::now();
            File::create(&file).and_then(|mut file| {
                file.write_all(name)?;
                file.sync_all()
            })?;
            let written = milliseconds(start.elapsed());
            let start = Instant::now();
            fs::remove_file(&file)?;
            deletions.push(milliseconds(start.elapsed()));
            Ok(written)
        })?;
        if deletions.is_empty() {
            return Ok(());
        }
        self.write(Report {
            name: "Delete a guard file".into(),
            unit: "ms",
            limit: None,
            results: Results::new(deletions),
            slept: 0,
        })
    }

    /// The families and settings to read with, as the plugin makes them for the
    /// name of a font.
    fn open_font(&self, name: &str) -> Result<(Vec<Family>, Settings)> {
        font(name, &self.fonts)
    }

    /// Runs `run` some times and writes what it returns. False if it failed.
    fn measure(
        &mut self,
        name: &Name,
        runs: usize,
        run: impl FnMut(&mut Self) -> Result<f64>,
    ) -> Result<bool> {
        let result = self.repeat(name, runs, run);
        Ok(self.go_on(name.text, result)?.is_some())
    }

    fn repeat(
        &mut self,
        name: &Name,
        runs: usize,
        mut run: impl FnMut(&mut Self) -> Result<f64>,
    ) -> Result<()> {
        let mut results = Vec::new();
        let mut slept = 0;
        self.show(name.text)?;
        for _ in 0..runs {
            let asleep = clock::asleep();
            results.push(run(self)?);
            slept += has_slept_since(asleep) as usize;
        }
        self.write(Report {
            name: name.text.into(),
            unit: name.unit,
            limit: name.limit,
            results: Results::new(results),
            slept,
        })
    }

    /// Notes a failure in the results and goes on. The run ends only if nobody
    /// reads the messages any more.
    pub fn go_on<T>(&mut self, name: &str, result: Result<T>) -> Result<Option<T>> {
        let error = match result {
            Ok(value) => return Ok(Some(value)),
            Err(error) => error,
        };
        let is_closed = |error: &io::Error| error.kind() == io::ErrorKind::BrokenPipe;
        if error.downcast_ref().is_some_and(is_closed) {
            return Err(error);
        }
        self.line(&format!("FAILED {name}: {error}"))?;
        Ok(None)
    }

    pub fn write(&mut self, report: Report) -> Result<()> {
        self.line(&report.line())
    }

    pub fn line(&mut self, line: &str) -> Result<()> {
        writeln!(self.results, "{line}")?;
        Ok(())
    }

    fn heading(&mut self, text: &str) -> Result<()> {
        self.line(&format!("\n== {text}"))
    }

    /// Says what happens.
    pub fn show(&mut self, text: &str) -> io::Result<()> {
        writeln!(io::stdout(), "{text}")
    }

    /// Runs this program again for a place in a book. Returns what it printed,
    /// and whether the device slept meanwhile.
    pub fn child(&mut self, command: &str, book: &Path, place: Place) -> Result<(String, bool)> {
        let asleep = clock::asleep();
        let output = start_again(command, book, place)?.output()?;
        if !output.status.success() {
            // One line, also for a panic.
            let why = String::from_utf8_lossy(&output.stderr);
            let why: Vec<&str> = why
                .lines()
                .filter(|line| !line.is_empty() && !line.starts_with("note:"))
                .collect();
            return Err(format!("{} ({})", why.join(" "), output.status).into());
        }
        let output = String::from_utf8(output.stdout)?;
        Ok((output, has_slept_since(asleep)))
    }
}

/// Runs in a new process. `start` is the start of `main`. Prints how long the
/// first page took, as soon as it is ready.
pub fn first_page(
    book: &Path,
    item: &str,
    position: &str,
    (name, fonts): (&str, &Path),
    cache: Option<&Path>,
    start: Instant,
) -> Result<()> {
    let place = parse_place(item, position)?;
    let (families, settings) = font(name, fonts)?;
    let mut reader = Reader::open_with(book, place, settings, families, cache)?;
    reader.draw();
    println!("{}", milliseconds(start.elapsed()));
    Ok(())
}

/// Runs in a new process. Reads like a user would, and prints the peak memory.
pub fn memory(book: &Path, item: &str, position: &str) -> Result<()> {
    let mut place = parse_place(item, position)?;
    let settings = Settings::default();
    let mut reader = Reader::open(book, place, settings)?;
    reader.draw();
    reader.prepare();
    for _ in 0..MEMORY_PAGES {
        if !reader.turn(Turn::Next) {
            place = Place::new(place.item + 1, 0);
            reader.go_to(place)?;
            reader.draw();
        }
        reader.prepare();
    }
    reader.change(Settings {
        size: settings.size + 1,
        ..settings
    });
    reader.draw();
    reader.prepare();
    print_peak_memory()
}

/// Runs in a new process. Does all the work after opening a book, and prints
/// the peak memory.
pub fn background_memory(book: &Path, item: &str, position: &str) -> Result<()> {
    let place = parse_place(item, position)?;
    let mut reader = Reader::open(book, place, Settings::default())?;
    reader.draw();
    while reader.step() {}
    print_peak_memory()
}

fn print_peak_memory() -> Result<()> {
    println!("{}", system::peak_memory().ok_or("not on this system")?);
    Ok(())
}

/// This program again, with a command for a place in a book.
fn start_again(command: &str, book: &Path, place: Place) -> io::Result<Command> {
    let mut again = Command::new(env::current_exe()?);
    again
        .arg(command)
        .arg(book)
        .args([place.item.to_string(), place.position.to_string()]);
    Ok(again)
}

/// The user's own family in the fonts folder: the first by the alphabet.
fn own_font(fonts: &Path) -> Option<String> {
    families(fonts).into_iter().nth(built_in().len())
}

fn font(name: &str, fonts: &Path) -> Result<(Vec<Family>, Settings)> {
    let (families, family) = with_family(name, fonts)?;
    let settings = Settings {
        family,
        ..Settings::default()
    };
    Ok((families, settings))
}

pub fn parse_place(item: &str, position: &str) -> Result<Place> {
    Ok(Place::new(item.parse()?, position.parse()?))
}

/// The place with as many characters before it as after it.
fn middle(path: &Path) -> Result<Place> {
    let book = Book::open(path)?;
    let lengths: Vec<usize> = book
        .spine
        .iter()
        .map(|item| Section::read(&book, &item.path).map_or(0, |section| section.length))
        .collect();
    let mut position = lengths.iter().sum::<usize>() / 2;
    for (item, length) in lengths.into_iter().enumerate() {
        if position < length {
            return Ok(Place::new(item, position));
        }
        position -= length;
    }
    // A book without text has no middle.
    Ok(Place::default())
}

/// The last page of the first file.
fn end_of_file(path: &Path) -> Result<Place> {
    let book = Book::open(path)?;
    let first = book.spine.first().ok_or("no text")?;
    let section = Section::read(&book, &first.path)?;
    Ok(Place::new(0, section.length.saturating_sub(1)))
}

/// Lays out a whole book with the families and settings.
fn lay_out(path: &Path, (families, settings): (Vec<Family>, Settings)) -> Result<()> {
    let book = Book::open(path)?;
    let main = MainStyle::find(&book);
    let mut shaper = Shaper::new(families, &book.language);
    for item in &book.spine {
        let mut section = Section::read(&book, &item.path)?;
        section.measure_pictures(&book);
        let mut layout = Layout::new(section, main, settings);
        while layout.advance(&mut shaper) {}
    }
    Ok(())
}

fn time(work: impl FnOnce()) -> f64 {
    let start = Instant::now();
    work();
    milliseconds(start.elapsed())
}

pub fn milliseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1e3
}

/// Reading the two clocks one after the other gives a tiny difference.
fn has_slept_since(asleep: Duration) -> bool {
    clock::asleep().saturating_sub(asleep) > Duration::from_millis(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_without_fonts_has_no_own_font() {
        assert_eq!(own_font(Path::new("/nonexistent/fonts")), None);
    }
}
