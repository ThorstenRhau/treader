//! Reads single entries of a zip file without loading the rest.

use std::collections::HashMap;
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::Path;

use miniz_oxide::inflate::{TINFLStatus, decompress_slice_iter_to_slice};

use crate::Error;
use crate::cache::hash;

const END_RECORD: usize = 22;
const LONGEST_COMMENT: usize = 65_535;
const LOCAL_HEADER: usize = 30;
const DIRECTORY_HEADER: usize = 46;
/// More than any file in a real book, and little enough for the devices.
const LARGEST: usize = 64 << 20;

pub struct Archive {
    file: File,
    entries: HashMap<String, Entry>,
    /// Of the zip directory, which has a checksum of every file.
    pub hash: u64,
}

struct Entry {
    header: usize,
    compressed_size: usize,
    size: usize,
    deflated: bool,
}

impl Archive {
    /// Reads the zip directory, which lists the entries at the end of the file.
    pub fn open(path: &Path) -> Result<Self, Error> {
        let file = File::open(path)?;
        let file_size = file.metadata()?.len() as usize;
        let tail_size = file_size.min(END_RECORD + LONGEST_COMMENT);
        let tail = read_at(&file, file_size - tail_size, tail_size)?;
        let end = tail
            .windows(END_RECORD)
            .rposition(|bytes| bytes.starts_with(b"PK\x05\x06"))
            .ok_or(Error::Format("no zip directory"))?;
        let directory = read_at(&file, u32_at(&tail, end + 16), u32_at(&tail, end + 12))?;
        Ok(Archive {
            file,
            entries: parse_directory(&directory)?,
            hash: hash(&directory),
        })
    }

    /// A folder cannot be read as a file.
    #[cfg(test)]
    pub fn lose_file(&mut self) {
        self.file = File::open("/").unwrap();
    }

    pub fn read(&self, path: &str) -> Result<Vec<u8>, Error> {
        let (entry, data) = self.find(path)?;
        let bytes = read_at(&self.file, data, entry.compressed_size)?;
        if !entry.deflated {
            return Ok(bytes);
        }
        let mut inflated = buffer(entry.size)?;
        inflate(&bytes, &mut inflated).map_err(|_| damaged())?;
        Ok(inflated)
    }

    /// The first `length` bytes of an entry, or all of a shorter one, without
    /// reading the rest of it.
    pub fn read_start(&self, path: &str, length: usize) -> Result<Vec<u8>, Error> {
        let (entry, data) = self.find(path)?;
        // Deflate makes data that it cannot compress only a little longer.
        let compressed = match entry.deflated {
            true => entry.compressed_size.min(length.saturating_mul(2)),
            false => entry.compressed_size.min(length),
        };
        let bytes = read_at(&self.file, data, compressed)?;
        if !entry.deflated {
            return Ok(bytes);
        }
        let mut start = buffer(entry.size.min(length))?;
        match inflate(&bytes, &mut start) {
            // There is more of the entry than was asked for.
            Ok(()) | Err(TINFLStatus::HasMoreOutput) => Ok(start),
            Err(_) => Err(damaged()),
        }
    }

    /// An entry and where its data starts.
    fn find(&self, path: &str) -> Result<(&Entry, usize), Error> {
        let entry = self
            .entries
            .get(path)
            .ok_or_else(|| Error::Missing(path.to_owned()))?;
        let header = read_at(&self.file, entry.header, LOCAL_HEADER)?;
        let data = entry.header + LOCAL_HEADER + u16_at(&header, 26) + u16_at(&header, 28);
        Ok((entry, data))
    }

    /// The paths of all entries, in no order.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// The size of an entry in bytes, or 0 if there is none.
    pub fn size(&self, path: &str) -> usize {
        self.entries.get(path).map_or(0, |entry| entry.size)
    }

    /// Reads UTF-8 text, without its byte order mark.
    pub fn read_text(&self, path: &str) -> Result<String, Error> {
        let bytes = self.read(path)?;
        let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
        Ok(String::from_utf8_lossy(text).into_owned())
    }
}

/// Fills `out` with what the compressed bytes hold.
fn inflate(bytes: &[u8], out: &mut [u8]) -> Result<(), TINFLStatus> {
    decompress_slice_iter_to_slice(out, [bytes].into_iter(), false, true).map(|_| ())
}

fn damaged() -> Error {
    Error::Format("damaged compressed data")
}

fn parse_directory(directory: &[u8]) -> Result<HashMap<String, Entry>, Error> {
    let damaged = || Error::Format("damaged zip directory");
    let mut entries = HashMap::new();
    let mut rest = directory;
    while rest.starts_with(b"PK\x01\x02") {
        let (header, after) = rest
            .split_at_checked(DIRECTORY_HEADER)
            .ok_or_else(damaged)?;
        let name_size = u16_at(header, 28);
        let name = after.get(..name_size).ok_or_else(damaged)?;
        let entry = Entry {
            header: u32_at(header, 42),
            compressed_size: u32_at(header, 20),
            size: u32_at(header, 24),
            deflated: u16_at(header, 10) == 8,
        };
        entries.insert(String::from_utf8_lossy(name).into_owned(), entry);
        let end = name_size + u16_at(header, 30) + u16_at(header, 32);
        rest = after.get(end..).ok_or_else(damaged)?;
    }
    Ok(entries)
}

fn read_at(file: &File, offset: usize, size: usize) -> Result<Vec<u8>, Error> {
    let mut bytes = buffer(size)?;
    file.read_exact_at(&mut bytes, offset as u64)?;
    Ok(bytes)
}

/// The zip file claims the size, so a damaged one can claim any.
fn buffer(size: usize) -> Result<Vec<u8>, Error> {
    match size > LARGEST {
        true => Err(Error::Format("a file is too large")),
        false => Ok(vec![0; size]),
    }
}

fn u16_at(bytes: &[u8], at: usize) -> usize {
    u16::from_le_bytes([bytes[at], bytes[at + 1]]) as usize
}

fn u32_at(bytes: &[u8], at: usize) -> usize {
    u16_at(bytes, at) | u16_at(bytes, at + 2) << 16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_epub::TestEpub;

    #[test]
    fn reads_stored_and_deflated_entries() {
        let long = "deflate me ".repeat(1000);
        let epub = TestEpub::new(&[("stored", "plain"), ("dir/deflated", &long)]);
        let archive = Archive::open(&epub.path).unwrap();

        assert_eq!(archive.read("stored").unwrap(), b"plain");
        assert_eq!(archive.read_text("dir/deflated").unwrap(), long);
    }

    #[test]
    fn reads_the_start_of_stored_and_deflated_entries() {
        let text: String = (0..3000).map(|number| number.to_string()).collect();
        let short = "short ".repeat(20);
        // The entries take turns at being stored and deflated.
        let files = [("a", &text), ("b", &text), ("c", &short), ("d", &short)];
        let epub = TestEpub::new(&files.map(|(name, content)| (name, content.as_str())));
        let archive = Archive::open(&epub.path).unwrap();

        for (name, content) in files {
            for length in [4096, usize::MAX] {
                let start = archive.read_start(name, length).unwrap();
                let length = content.len().min(length);
                assert_eq!(start, content.as_bytes()[..length], "{name}");
            }
        }
        assert!(matches!(
            archive.read_start("gone", 9),
            Err(Error::Missing(_))
        ));
    }

    #[test]
    fn an_entry_that_holds_more_than_it_claims_is_damaged() {
        let text = "deflate me ".repeat(1000);
        let epub = TestEpub::new(&[("stored", ""), ("deflated", &text)]);
        let mut bytes = std::fs::read(&epub.path).unwrap();
        // Claim 100 bytes in the directory, which is what counts.
        let last = bytes.windows(4).rposition(|at| at == b"PK\x01\x02");
        let size = last.unwrap() + 24;
        bytes[size..size + 4].copy_from_slice(&100u32.to_le_bytes());
        let epub = TestEpub::from_bytes(&bytes);
        let archive = Archive::open(&epub.path).unwrap();

        assert!(matches!(archive.read("deflated"), Err(Error::Format(_))));
        // A start of it is all that is asked for here.
        let start = archive.read_start("deflated", 40).unwrap();
        assert_eq!(start, text.as_bytes()[..40]);
    }

    /// A book whose last entry, `deflated`, has `text`, with another number at
    /// `at` in its directory entry: 20 for the compressed size, 24 for the size.
    fn claiming(text: &str, at: usize, change: impl Fn(u32) -> u32) -> TestEpub {
        let epub = TestEpub::new(&[("stored", ""), ("deflated", text)]);
        let mut bytes = std::fs::read(&epub.path).unwrap();
        let at = at + bytes.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
        let number = change(u32_at(&bytes, at) as u32);
        bytes[at..at + 4].copy_from_slice(&number.to_le_bytes());
        TestEpub::from_bytes(&bytes)
    }

    #[test]
    fn an_entry_that_holds_less_than_it_claims_is_filled_with_zeros() {
        let text = "deflate me ".repeat(100);
        let epub = claiming(&text, 24, |size| size + 1000);
        let archive = Archive::open(&epub.path).unwrap();
        let mut expected = text.into_bytes();
        expected.resize(expected.len() + 1000, 0);

        assert_eq!(archive.read("deflated").unwrap(), expected);
        let start = archive.read_start("deflated", 1500).unwrap();
        assert_eq!(start, expected[..1500]);
    }

    #[test]
    fn a_cut_entry_is_damaged() {
        let text = "deflate me ".repeat(1000);
        for missing in [1, 10, 40] {
            let epub = claiming(&text, 20, |size| size - missing);
            let archive = Archive::open(&epub.path).unwrap();

            assert!(matches!(archive.read("deflated"), Err(Error::Format(_))));
        }
    }

    #[test]
    fn reads_the_start_of_a_large_entry_from_the_start_of_its_input() {
        // Text that deflates badly, so that most of the input is not read.
        let mut seed = 1u32;
        let text: String = (0..200_000)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                char::from(b'!' + (seed >> 24) as u8 % 90)
            })
            .collect();
        let epub = claiming(&text, 24, |size| size);
        let archive = Archive::open(&epub.path).unwrap();
        for length in [100, 4096, 70_000] {
            let start = archive.read_start("deflated", length).unwrap();
            assert_eq!(start, text.as_bytes()[..length], "{length}");
        }

        // An input that ends before the start is whole.
        let epub = claiming(&text, 20, |_| 1000);
        let archive = Archive::open(&epub.path).unwrap();
        assert!(matches!(
            archive.read_start("deflated", 4096),
            Err(Error::Format(_))
        ));
        let start = archive.read_start("deflated", 100).unwrap();
        assert_eq!(start, text.as_bytes()[..100]);
    }

    #[test]
    fn names_a_missing_entry() {
        let epub = TestEpub::new(&[]);
        let archive = Archive::open(&epub.path).unwrap();
        assert!(matches!(archive.read("gone"), Err(Error::Missing(path)) if path == "gone"));
    }

    #[test]
    fn rejects_a_file_that_is_no_zip() {
        for bytes in [&b"short"[..], &[b'x'; 100_000]] {
            let epub = TestEpub::from_bytes(bytes);
            assert!(matches!(
                Archive::open(&epub.path),
                Err(Error::Format("no zip directory"))
            ));
        }
    }

    /// On the device, memory for the claimed size may not exist, and Rust then
    /// ends the whole process.
    #[test]
    fn rejects_a_claimed_size_without_making_room_for_it() {
        let zip = std::fs::read(&TestEpub::new(&[("a", "a"), ("b", "text")]).path).unwrap();
        let entry = zip.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
        let end = zip.windows(4).rposition(|w| w == b"PK\x05\x06").unwrap();
        let claim = |at: usize| {
            let mut zip = zip.clone();
            zip[at..at + 4].copy_from_slice(&3_000_000_000u32.to_le_bytes());
            let epub = TestEpub::from_bytes(&zip);
            Archive::open(&epub.path).and_then(|archive| archive.read("b"))
        };
        // The compressed size, the size, and the size of the zip directory.
        for at in [entry + 20, entry + 24, end + 12] {
            assert!(matches!(
                claim(at),
                Err(Error::Format("a file is too large"))
            ));
        }
    }

    #[test]
    fn reports_a_damaged_directory() {
        let zip = std::fs::read(&TestEpub::new(&[("a", "a"), ("b", "text")]).path).unwrap();
        let entry = zip.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
        let end = zip.windows(4).rposition(|w| w == b"PK\x05\x06").unwrap();
        let assert_damaged = |zip: &[u8]| {
            let epub = TestEpub::from_bytes(zip);
            assert!(matches!(
                Archive::open(&epub.path),
                Err(Error::Format("damaged zip directory"))
            ));
        };
        // One wrong bit in the length of the name, the extra data or the comment.
        for at in [28, 30, 32] {
            let mut zip = zip.clone();
            zip[entry + at + 1] ^= 0x40;
            assert_damaged(&zip);
        }
        // A directory that ends within the last entry: in its name, or before.
        let size = u32_at(&zip, end + 12);
        for missing in [1, 20] {
            let mut zip = zip.clone();
            let size = (size - missing) as u32;
            zip[end + 12..end + 16].copy_from_slice(&size.to_le_bytes());
            assert_damaged(&zip);
        }
    }

    #[test]
    fn reports_damaged_data() {
        let name = "META-INF/a";
        let mut epub = std::fs::read(&TestEpub::new(&[("a", "a"), (name, "text")]).path).unwrap();
        let data = epub.windows(name.len()).position(|w| w == name.as_bytes());
        epub[data.unwrap() + name.len() + 4] = 0xff;

        let epub = TestEpub::from_bytes(&epub);
        let archive = Archive::open(&epub.path).unwrap();
        assert!(matches!(archive.read(name), Err(Error::Format(_))));
    }
}
