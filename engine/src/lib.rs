//! The tReader engine: turns an EPUB into pages, without any device code.
//!
//! It reads a book ([`epub`]), applies its CSS ([`style`]), turns each spine
//! file into a flat list of blocks ([`blocks`]), shapes their words ([`text`]),
//! arranges them on pages ([`layout`]) as the user wants ([`settings`]) and
//! draws the pages ([`draw`]). [`links`] tells a note from another link. A
//! [`reader`] keeps one spine file open for turning pages, and learns in the
//! background how many pages ([`index`]) and which chapters ([`chapters`]) the
//! book has. A [`session`] is a whole book with its saved place, as the user
//! reads it on a device, with the menu and other panels of [`ui`]. The fonts
//! that a book carries are in [`embedded`]. The [`dictionary`] has the
//! definition of a word, for one of these panels. [`firmware`] says whether
//! tReader runs on a device at all.

pub mod blocks;
pub mod cache;
pub mod chapters;
pub mod choices;
pub mod dictionary;
pub mod draw;
pub mod embedded;
pub mod epub;
mod error;
pub mod error_log;
pub mod firmware;
pub mod index;
pub mod layout;
pub mod light;
pub mod links;
mod places;
pub mod reader;
pub mod search;
pub mod session;
pub mod settings;
mod stopwatch;
pub mod style;
#[cfg(test)]
mod test_epub;
#[cfg(test)]
mod test_fonts;
#[cfg(test)]
mod test_stardict;
pub mod text;
pub mod ui;
mod xml;

pub use error::Error;
