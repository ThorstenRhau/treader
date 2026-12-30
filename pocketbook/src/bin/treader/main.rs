//! tReader on a PocketBook. The launcher `treader.app` starts it:
//!
//! ```text
//! treader <our folder> [<argument>...]
//! ```
//!
//! The book is the first argument that names an EPUB file. The exit status is 3
//! if InkView does not load. Once the screen is open, InkView makes every exit
//! status 0.

mod events;
mod open;
mod run;
mod shown;
#[cfg(test)]
#[path = "../../../../engine/src/test_epub.rs"]
mod test_epub;
#[cfg(test)]
#[path = "../../test_library.rs"]
mod test_library;
#[cfg(test)]
#[path = "../../../../engine/src/test_stardict.rs"]
mod test_stardict;

use std::env;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;

use pocketbook::inkview::InkView;

/// The launcher keeps what was printed in `stderr.log`.
const NO_INKVIEW: u8 = 3;

fn main() -> ExitCode {
    let arguments: Vec<OsString> = env::args_os().skip(1).collect();
    let (folder, arguments) = arguments
        .split_first()
        .expect("the launcher passes our folder");
    let view = match InkView::load() {
        Ok(view) => view,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::from(NO_INKVIEW);
        }
    };
    run::run(view, Path::new(folder), open::book_of(arguments));
    // Reached only if InkView's loop returns.
    ExitCode::SUCCESS
}
