//! What the reader for a PocketBook uses: the firmware it is for, the rules of
//! reading, the progress in the library, InkView and the device's SQLite.

pub mod firmware;
pub mod host;
pub mod inkview;
pub mod progress;
pub mod sqlite;

#[cfg(test)]
#[path = "../../engine/src/test_epub.rs"]
mod test_epub;
#[cfg(test)]
mod test_library;
