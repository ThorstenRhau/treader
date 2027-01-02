//! Reads one StarDict dictionary of the user's from a folder on the drive.
//!
//! A dictionary is four files with one name. `.ifo` says what the others hold.
//! `.idx` has the headwords in StarDict's order, each with the place of its
//! definition. `.syn` has other forms of the words in the same order, each with
//! the number of its headword. `.dict.dz` has the definitions, deflated in
//! chunks. `docs/integration.md` has the format and where it is from.
//!
//! The files are large and the devices have little memory, so nothing here
//! holds a whole file. A lookup seeks in them. For that, each index gets a side
//! file at its first use, `.idx.treader` and `.syn.treader`, with the place of
//! each entry as a big-endian `u32`.

use std::cmp::{Ordering, Reverse};
use std::fmt::Display;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Seek, Write};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::inflate_flags::{
    TINFL_FLAG_HAS_MORE_INPUT, TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF,
};
use miniz_oxide::inflate::core::{DecompressorOxide, decompress};

use crate::dictionary::Lookup;

/// How many headwords a touched word shows: its own first, and of the others
/// those with the longest definitions. In the user's dictionary a common word
/// has a long definition, and the rare and dialect words that share a form with
/// it have short ones.
const MOST: usize = 3;
/// How many entries of an index with the same word are read. In the user's
/// dictionary at most 54 entries of `.syn` have the same bytes, and 55 when the
/// letters of ASCII are folded.
const MOST_SAME: usize = 64;
/// The longest headword or form, with the zero byte that ends it. No name of a
/// file is longer either.
const LONGEST_WORD: u64 = 256;
/// The largest definition, 64 KiB. The longest one in the user's dictionary
/// has 10 150 bytes. The text of the panel takes long to make from a much
/// larger one that is full of `<` or `&`: 13 s on the Mac for 1 MiB.
const LARGEST: u32 = 1 << 16;
/// The flags of a gzip header for an extra field, a name and a comment.
const EXTRA: u8 = 4;
const NAME: u8 = 8;
const COMMENT: u8 = 16;

/// The dictionary in a folder. It is opened at the first lookup and then stays
/// open, and so does the reason if there is none.
pub struct StarDict {
    folder: PathBuf,
    opened: Option<Result<Files, String>>,
}

impl StarDict {
    /// For the first `.ifo` file, by path, that is in `folder` or in a folder
    /// directly inside it. Nothing is read yet.
    pub fn new(folder: PathBuf) -> Self {
        StarDict {
            folder,
            opened: None,
        }
    }

    /// The headwords for some forms of a word, each with its definition. Each
    /// form gives:
    ///
    /// - the headword with exactly these bytes, and the headwords that the
    ///   forms with exactly these bytes name. So "ran" gives "ran" and "run";
    /// - or else the same two with the letters of ASCII folded to one case,
    ///   where "Mill" and "mill" are both found.
    ///
    /// Of all of them, each once, three are returned. First come the forms' own
    /// headwords, then those that only the list of forms names, and in each
    /// group the longest definition comes first. Those of the same length keep
    /// the order in which they were found. A dictionary that is not there or
    /// cannot be read gives the reason.
    pub fn look_up(&mut self, forms: &[String]) -> Lookup {
        let folder = &self.folder;
        match self.opened.get_or_insert_with(|| Files::open(folder)) {
            Ok(files) => files.look_up(forms),
            Err(why) => Err(why.clone()),
        }
    }
}

/// The open files of a dictionary.
struct Files {
    words: Index,
    forms: Option<Index>,
    definitions: Chunks,
}

impl Files {
    fn open(folder: &Path) -> Result<Self, String> {
        let ifo = find(folder)
            .ok_or_else(|| format!("no StarDict dictionary in {}", folder.display()))?;
        let text = fs::read_to_string(&ifo).map_err(|error| wrong(&ifo, error))?;
        if text.lines().next() != Some("StarDict's dict ifo file") {
            return Err(wrong(&ifo, "not a StarDict .ifo file"));
        }
        let value = |key: &str| {
            let mut values = text.lines().filter_map(|line| line.split_once('='));
            let (_, value) = values.find(|(name, _)| *name == key)?;
            Some(value.trim())
        };
        let read_only = |key: &str, default: &str, read: &[&str]| {
            let found = value(key).unwrap_or(default);
            if read.contains(&found) {
                return Ok(());
            }
            let read = read.join(" or ");
            let why = format!("{key} is \"{found}\", and tReader reads only {read}");
            Err(wrong(&ifo, why))
        };
        // No file has 4 GB, since a place in one is a `u32`.
        let number = |key: &str| match value(key).map(str::parse::<u32>) {
            Some(Ok(number)) => Ok(Some(u64::from(number))),
            Some(Err(_)) => Err(wrong(&ifo, format!("{key} is no number"))),
            None => Ok(None),
        };
        let needed = |key: &str| number(key)?.ok_or_else(|| wrong(&ifo, format!("no {key}")));
        read_only("version", "", &["2.4.2", "3.0.0"])?;
        read_only("sametypesequence", "", &["h"])?;
        read_only("idxoffsetbits", "32", &["32"])?;

        let name = ifo.with_extension("");
        let idx = with(&name, ".idx");
        let size = fs::metadata(&idx)
            .map_err(|error| wrong(&idx, error))?
            .len();
        let (said, words) = (needed("idxfilesize")?, needed("wordcount")?);
        if size != said {
            let why = format!("has {size} bytes, and the .ifo file says {said}");
            return Err(wrong(&idx, why));
        }
        // Before the side files, which take a while to write.
        let definitions = Chunks::open(with(&name, ".dict.dz"))?;
        let forms = match number("synwordcount")? {
            Some(count) => Some(Index::open(with(&name, ".syn"), count, 4)?),
            None => None,
        };
        Ok(Files {
            words: Index::open(idx, words, 8)?,
            forms,
            definitions,
        })
    }

    fn look_up(&self, forms: &[String]) -> Lookup {
        let mut numbers: Vec<(u64, bool)> = Vec::new();
        for form in forms {
            for (number, is_own) in self.headwords(form.as_bytes())? {
                match numbers.iter_mut().find(|(found, _)| *found == number) {
                    // Another form's own headword may have been named before.
                    Some((_, own)) => *own |= is_own,
                    None => numbers.push((number, is_own)),
                }
            }
        }
        let entries: Result<Vec<_>, String> = numbers
            .into_iter()
            .map(|(number, is_own)| Ok((is_own, self.words.entry(number)?)))
            .collect();
        let mut entries = entries?;
        // The size of a definition is in its entry, so only those that are
        // shown are inflated. The sort keeps the order of equal sizes.
        entries.sort_by_key(|(is_own, (_, place))| Reverse((*is_own, be32(&place[4..]))));
        let defined = entries.into_iter().take(MOST).map(|(_, (word, place))| {
            let text = self.definitions.read(be32(&place), be32(&place[4..]))?;
            Ok((String::from_utf8_lossy(&word).into_owned(), text))
        });
        defined.collect()
    }

    /// The numbers of the headwords for one form: its own, then those that it
    /// has as a form of other words, each with whether it is its own. With the
    /// bytes as they are, or else with the letters of ASCII folded.
    fn headwords(&self, form: &[u8]) -> Result<Vec<(u64, bool)>, String> {
        for is_folded in [false, true] {
            let own = self.words.find(form, is_folded)?;
            let mut headwords: Vec<_> = own.into_iter().map(|number| (number, true)).collect();
            if let Some(forms) = &self.forms {
                for number in forms.find(form, is_folded)? {
                    headwords.push((u64::from(be32(&forms.entry(number)?.1)), false));
                }
            }
            if !headwords.is_empty() {
                return Ok(headwords);
            }
        }
        Ok(Vec::new())
    }
}

/// The first `.ifo` file, by path, in a folder or in a folder directly inside
/// it. Names that start with a dot are skipped: macOS leaves a file `._name`
/// beside each file and folder that it copies to the drive.
fn find(folder: &Path) -> Option<PathBuf> {
    let listed = |folder: &Path| {
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        let is_shown = |path: &PathBuf| {
            let name = path.file_name().unwrap_or_default();
            !name.as_encoded_bytes().starts_with(b".")
        };
        entries
            .map(|entry| entry.path())
            .filter(is_shown)
            .collect::<Vec<_>>()
    };
    let inside = |path: PathBuf| match path.is_dir() {
        true => listed(&path),
        false => vec![path],
    };
    let files = listed(folder).into_iter().flat_map(inside);
    files
        .filter(|path| path.extension().is_some_and(|ending| ending == "ifo"))
        .min()
}

/// A path with more at its end.
fn with(path: &Path, ending: &str) -> PathBuf {
    let mut path = path.as_os_str().to_owned();
    path.push(ending);
    path.into()
}

/// A reason that names the file.
fn wrong(path: &Path, what: impl Display) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    format!("{name}: {what}")
}

fn be32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// The bytes up to a zero byte, which is read too.
fn word(reader: &mut impl BufRead) -> io::Result<Vec<u8>> {
    let mut word = Vec::new();
    reader.take(LONGEST_WORD).read_until(0, &mut word)?;
    match word.pop() {
        Some(0) => Ok(word),
        _ => Err(io::Error::other("a word has no end")),
    }
}

/// The word of an entry of an index, and the bytes of its numbers.
type Indexed = (Vec<u8>, Vec<u8>);

/// `.idx` or `.syn`: words in StarDict's order, each with a zero byte and its
/// numbers after it.
struct Index {
    path: PathBuf,
    file: File,
    /// Of the file, in bytes.
    size: u64,
    /// The side file: where each entry starts.
    offsets: File,
    /// How many entries there are.
    count: u64,
    /// How many bytes the numbers of an entry have.
    numbers: usize,
}

impl Index {
    /// Writes the side file if it is not there, or not for `count` entries and
    /// an index of this size.
    fn open(path: PathBuf, count: u64, numbers: usize) -> Result<Self, String> {
        let open = |path: &Path| File::open(path).map_err(|error| wrong(path, error));
        let file = open(&path)?;
        let size = file.metadata().map_err(|error| wrong(&path, error))?.len();
        let side = with(&path, ".treader");
        if !read_end(&side).is_ok_and(|end| end == (4 * count, size)) {
            write_offsets(&path, &side, count, numbers)?;
        }
        let offsets = open(&side)?;
        Ok(Index {
            path,
            file,
            size,
            offsets,
            count,
            numbers,
        })
    }

    /// An entry, counted from 0.
    fn entry(&self, number: u64) -> Result<Indexed, String> {
        if number >= self.count {
            return Err(wrong(&self.path, format!("has no entry {number}")));
        }
        let failed = |error: io::Error| wrong(&self.path, error);
        let mut offset = [0; 4];
        self.offsets
            .read_exact_at(&mut offset, 4 * number)
            .map_err(failed)?;
        let offset = u64::from(u32::from_be_bytes(offset));
        let most = LONGEST_WORD + self.numbers as u64;
        let mut entry = vec![0; most.min(self.size.saturating_sub(offset)) as usize];
        self.file
            .read_exact_at(&mut entry, offset)
            .map_err(failed)?;
        let end = entry.iter().position(|&byte| byte == 0);
        let numbers = end.and_then(|end| entry.get(end + 1..end + 1 + self.numbers));
        let Some(numbers) = numbers.map(<[u8]>::to_vec) else {
            return Err(wrong(&self.path, format!("entry {number} is damaged")));
        };
        entry.truncate(end.unwrap_or_default());
        Ok((entry, numbers))
    }

    /// The numbers of the entries whose word has exactly these bytes, or these
    /// bytes when the letters of ASCII are folded, at most [`MOST_SAME`]. They
    /// follow each other, because StarDict orders the words by their folded
    /// bytes first and then by the bytes as they are.
    fn find(&self, word: &[u8], is_folded: bool) -> Result<Vec<u64>, String> {
        let (mut first, mut end) = (0, self.count);
        while first < end {
            let middle = first + (end - first) / 2;
            match compare(&self.entry(middle)?.0, word, is_folded) {
                Ordering::Less => first = middle + 1,
                _ => end = middle,
            }
        }
        let mut found = Vec::new();
        for number in (first..self.count).take(MOST_SAME) {
            if compare(&self.entry(number)?.0, word, is_folded) != Ordering::Equal {
                break;
            }
            found.push(number);
        }
        Ok(found)
    }
}

/// StarDict's order of two words: by their bytes with the letters of ASCII
/// folded to small ones and, unless only the folded bytes count, by the bytes
/// as they are when those are equal.
fn compare(one: &[u8], other: &[u8], is_folded: bool) -> Ordering {
    let by_folded = one
        .iter()
        .map(u8::to_ascii_lowercase)
        .cmp(other.iter().map(u8::to_ascii_lowercase));
    match is_folded {
        true => by_folded,
        false => by_folded.then_with(|| one.cmp(other)),
    }
}

/// Where the last number of a side file is, and that number: the size of the
/// index that it was made for.
fn read_end(side: &Path) -> io::Result<(u64, u64)> {
    let file = File::open(side)?;
    let at = file.metadata()?.len().saturating_sub(4);
    let mut end = [0; 4];
    file.read_exact_at(&mut end, at)?;
    Ok((at, be32(&end).into()))
}

/// Writes the side file of an index: where each entry starts and where the last
/// one ends, as a big-endian `u32`. The side file gets its name when it is whole
/// and on the drive, so one that is there was written to its end. A file that
/// could not be written to its end is removed.
fn write_offsets(path: &Path, side: &Path, count: u64, numbers: usize) -> Result<(), String> {
    let new = with(side, ".new");
    let renamed = || fs::rename(&new, side).map_err(|error| wrong(&new, error));
    let written = read_offsets(path, &new, count, numbers).and_then(|()| renamed());
    if written.is_err() {
        let _ = fs::remove_file(&new);
    }
    written
}

/// Reads an index as a stream and writes where its entries start to `new`. An
/// index with another number of entries than the `.ifo` file says, or with
/// words in another order than StarDict's, is a reason: a search would not
/// find words that are there.
fn read_offsets(path: &Path, new: &Path, count: u64, numbers: usize) -> Result<(), String> {
    let read = |error: io::Error| wrong(path, error);
    let written = |error: io::Error| wrong(new, error);
    let mut entries = BufReader::new(File::open(path).map_err(read)?);
    let mut offsets = BufWriter::new(File::create(new).map_err(written)?);
    let (mut at, mut found, mut before) = (0u64, 0u64, Vec::new());
    while !entries.fill_buf().map_err(read)?.is_empty() {
        offsets
            .write_all(&(at as u32).to_be_bytes())
            .map_err(written)?;
        let word = word(&mut entries).map_err(read)?;
        entries.read_exact(&mut [0; 8][..numbers]).map_err(read)?;
        if compare(&before, &word, false) == Ordering::Greater {
            let why = format!("entry {found} is not in StarDict's order");
            return Err(wrong(path, why));
        }
        at += (word.len() + 1 + numbers) as u64;
        found += 1;
        before = word;
    }
    if found != count {
        let why = format!("has {found} entries, and the .ifo file says {count}");
        return Err(wrong(path, why));
    }
    offsets
        .write_all(&(at as u32).to_be_bytes())
        .map_err(written)?;
    let file = offsets
        .into_inner()
        .map_err(|error| written(error.into_error()))?;
    file.sync_all().map_err(written)
}

/// `.dict.dz`: the definitions as a gzip file whose data was flushed after
/// every `length` bytes, so that each such chunk can be inflated alone. This is
/// the format of the program `dictzip`.
struct Chunks {
    path: PathBuf,
    file: File,
    /// Of a chunk when it is inflated. Only the last one may be shorter.
    length: usize,
    /// Where each chunk starts in the file, and where the last one ends.
    starts: Vec<u64>,
}

impl Chunks {
    fn open(path: PathBuf) -> Result<Self, String> {
        let failed = |error: io::Error| wrong(&path, error);
        let not_dictzip = || wrong(&path, "not a dictzip file");
        let file = File::open(&path).map_err(failed)?;
        let mut reader = BufReader::new(&file);
        // The marks of gzip, the method, the flags, six bytes that say nothing
        // here, and the length of the extra field.
        let mut header = [0; 12];
        reader.read_exact(&mut header).map_err(failed)?;
        let flags = header[3];
        let has_others = flags & !(EXTRA | NAME | COMMENT) != 0;
        if header[..3] != [31, 139, 8] || flags & EXTRA == 0 || has_others {
            return Err(not_dictzip());
        }
        let mut extra = vec![0; usize::from(u16::from_le_bytes([header[10], header[11]]))];
        reader.read_exact(&mut extra).map_err(failed)?;
        let (length, sizes) = chunk_sizes(&extra).ok_or_else(not_dictzip)?;
        for text in [NAME, COMMENT] {
            if flags & text != 0 {
                word(&mut reader).map_err(failed)?;
            }
        }
        let mut at = reader.stream_position().map_err(failed)?;
        let mut starts = vec![at];
        for size in sizes {
            at += size;
            starts.push(at);
        }
        Ok(Chunks {
            path,
            file,
            length,
            starts,
        })
    }

    /// The text at a place in the inflated data. Only its chunks are read.
    fn read(&self, offset: u32, size: u32) -> Result<String, String> {
        let none = || {
            let why = format!("has no definition of {size} bytes at {offset}");
            wrong(&self.path, why)
        };
        let (start, length) = (u64::from(offset), self.length as u64);
        let end = start + u64::from(size);
        if size > LARGEST || end > (self.starts.len() as u64 - 1) * length {
            return Err(none());
        }
        let first = start / length;
        let mut inflated = Vec::new();
        for number in first..end.div_ceil(length) {
            inflated.extend(self.chunk(number as usize)?);
        }
        let from = (start - first * length) as usize;
        let text = inflated.get(from..from + size as usize).ok_or_else(none)?;
        Ok(String::from_utf8_lossy(text).into_owned())
    }

    /// A chunk, inflated.
    fn chunk(&self, number: usize) -> Result<Vec<u8>, String> {
        let (start, end) = (self.starts[number], self.starts[number + 1]);
        let mut deflated = vec![0; (end - start) as usize];
        self.file
            .read_exact_at(&mut deflated, start)
            .map_err(|error| wrong(&self.path, error))?;
        // Room for one byte more than a chunk has. Without it the inflater
        // stops at a full chunk before it has read the chunk's end.
        let mut inflated = vec![0; self.length + 1];
        let flags = TINFL_FLAG_HAS_MORE_INPUT | TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
        let mut inflater = DecompressorOxide::new();
        let (status, _, length) = decompress(&mut inflater, &deflated, &mut inflated, 0, flags);
        // A chunk was flushed and not ended, so the inflater wants more when
        // the chunk is used up. That is the good end. In the user's dictionary
        // the last chunk is like the others and the end of the stream follows
        // it, and Kobalt also reads files whose last chunk ends the stream.
        let has_ended = matches!(status, TINFLStatus::NeedsMoreInput | TINFLStatus::Done);
        let is_last = number + 2 == self.starts.len();
        if !has_ended || (length != self.length && !is_last) {
            return Err(wrong(&self.path, format!("chunk {number} is damaged")));
        }
        inflated.truncate(length);
        Ok(inflated)
    }
}

/// The length of an inflated chunk and the deflated size of each chunk, from
/// the extra field of a gzip header. Its part with the name `RA` has them as
/// little-endian `u16`: the version 1, the length, the count and the sizes.
fn chunk_sizes(mut extra: &[u8]) -> Option<(usize, Vec<u64>)> {
    while let [first, second, low, high, rest @ ..] = extra {
        let length = usize::from(u16::from_le_bytes([*low, *high]));
        let (part, after) = rest.split_at_checked(length)?;
        if [*first, *second] == *b"RA" {
            let (pairs, _) = part.as_chunks::<2>();
            let numbers: Vec<u16> = pairs.iter().map(|&pair| u16::from_le_bytes(pair)).collect();
            let [1, length, count, sizes @ ..] = &numbers[..] else {
                return None;
            };
            let is_whole = *length > 0 && sizes.len() == usize::from(*count);
            let sizes = sizes.iter().map(|&size| u64::from(size)).collect();
            return is_whole.then_some((usize::from(*length), sizes));
        }
        extra = after;
    }
    None
}

#[cfg(test)]
mod tests {
    use miniz_oxide::deflate::compress_to_vec;

    use super::*;
    use crate::dictionary;
    use crate::test_stardict::{flushed, gzip, write};

    /// Made-up words. "Mill" and "mill" differ only in the case of a letter.
    const WORDS: [(&str, &str); 8] = [
        ("weir", "<div><i>n.</i> a low wall across a river</div>"),
        (
            "mill",
            "<div><i>n.</i> a house where corn is ground between two stones</div>",
        ),
        ("Mill", "<div>a village on the river, below the weir</div>"),
        ("leaf", "<div><i>n.</i> a flat green part of a tree</div>"),
        ("leave", "<div><i>v.</i> to go away from the mill</div>"),
        ("mend", "<div><i>v.</i> to make whole again</div>"),
        ("miller's", "<div>of the one who keeps the mill</div>"),
        ("ärm", "<div>a word with a letter that ASCII lacks</div>"),
    ];
    /// "leaves" names two headwords, and one of them twice.
    const FORMS: [(&str, &str); 5] = [
        ("weirs", "weir"),
        ("leaves", "leave"),
        ("leaves", "leaf"),
        ("leaves", "leave"),
        ("mended", "mend"),
    ];
    /// Less than most of the definitions, so that they span chunks.
    const CHUNK: usize = 50;

    /// A folder like `system/treader/dictionary`, which is not there yet.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("treader-stardict-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            Folder(folder)
        }

        /// With the made-up dictionary in a folder inside it.
        fn made_up(name: &str) -> Self {
            let folder = Folder::new(name);
            write(&folder.0.join("made-up"), "made-up", &WORDS, &FORMS, CHUNK);
            folder
        }

        fn stardict(&self) -> Asked {
            Asked(StarDict::new(self.0.clone()))
        }

        /// A file of the made-up dictionary.
        fn file(&self, ending: &str) -> PathBuf {
            self.0.join(format!("made-up/made-up.{ending}"))
        }

        /// What a lookup in a dictionary that is opened for it gives.
        fn look_up(&self, form: &str) -> Lookup {
            self.stardict().look_up(form)
        }

        /// The reason why there is no dictionary.
        fn reason(&self) -> String {
            self.look_up("weir").unwrap_err()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// A dictionary that most tests ask for one form at a time.
    struct Asked(StarDict);

    impl Asked {
        fn look_up(&mut self, form: &str) -> Lookup {
            self.all(&[form])
        }

        /// What some forms give together.
        fn all(&mut self, forms: &[&str]) -> Lookup {
            let forms: Vec<_> = forms.iter().map(|form| form.to_string()).collect();
            self.0.look_up(&forms)
        }
    }

    fn headwords(lookup: Lookup) -> Vec<String> {
        let entries = lookup.unwrap();
        entries.into_iter().map(|(headword, _)| headword).collect()
    }

    fn definition(word: &str) -> String {
        let found = WORDS.iter().find(|(headword, _)| *headword == word);
        found.unwrap().1.to_owned()
    }

    #[test]
    fn a_headword_is_found_with_its_definition() {
        let folder = Folder::made_up("headword");
        let mut stardict = folder.stardict();
        for (word, definition) in WORDS {
            let found = stardict.look_up(word);
            assert_eq!(found, Ok(vec![(word.to_owned(), definition.to_owned())]));
        }
    }

    #[test]
    fn a_word_that_is_not_there_gives_nothing() {
        let folder = Folder::made_up("nothing");
        for word in ["", "a", "lea", "leafs", "millers", "weirz", "\u{e4}rmel"] {
            assert_eq!(folder.look_up(word), Ok(Vec::new()), "{word}");
        }
    }

    #[test]
    fn a_form_gives_the_headwords_that_it_names_each_once() {
        let folder = Folder::made_up("form");
        let mut stardict = folder.stardict();
        let weir = ("weir".to_owned(), definition("weir"));
        assert_eq!(stardict.look_up("weirs"), Ok(vec![weir]));
        assert_eq!(headwords(stardict.look_up("mended")), ["mend"]);
        // The longer definition first.
        assert!(definition("leaf").len() > definition("leave").len());
        assert_eq!(headwords(stardict.look_up("leaves")), ["leaf", "leave"]);
    }

    /// "ran" has a short entry of its own, and three of the headwords that it
    /// is a form of have longer ones. "ranne" has no entry of its own. Three
    /// definitions have the same length.
    fn ran(name: &str) -> Folder {
        let folder = Folder::new(name);
        let words = [
            ("ran", "a coil"),
            ("Ran", "a name"),
            ("rin", "a coin"),
            ("ren", "to run, in a dialect"),
            ("ron", "a run of water"),
            ("run", "to move fast on foot, with one foot off the ground"),
        ];
        let forms = [
            ("ran", "rin"),
            ("ran", "run"),
            ("ran", "ren"),
            ("ran", "run"),
            ("ran", "ron"),
            ("ranne", "rin"),
            ("ranne", "ran"),
            ("ranne", "ren"),
            ("ranne", "run"),
        ];
        write(&folder.0, "ran", &words, &forms, CHUNK);
        folder
    }

    #[test]
    fn the_own_entry_comes_first_and_three_are_shown() {
        let folder = ran("own-first");
        // Three of the others, "run", "ren" and "ron", are longer than the own
        // one.
        let found = folder.stardict().look_up("ran").unwrap();
        assert_eq!(found[0], ("ran".to_owned(), "a coil".to_owned()));
        assert_eq!(headwords(Ok(found)), ["ran", "run", "ren"]);
        // Several forms give their headwords together, each once.
        let shown = |forms: &[&str]| headwords(folder.stardict().all(forms));
        assert_eq!(shown(&["ran", "Ran"]), ["ran", "Ran", "run"]);
        assert_eq!(shown(&["Ran", "ran"]), ["Ran", "ran", "run"]);
        assert_eq!(shown(&["Ran", "rin"]), ["Ran", "rin"]);
        assert_eq!(shown(&["run", "RUN", "run"]), ["run"]);
        assert_eq!(shown(&["rain", "ren"]), ["ren"]);
        assert_eq!(shown(&[]), [""; 0]);
    }

    #[test]
    fn without_an_own_entry_the_longest_come_first() {
        let folder = ran("no-own");
        assert_eq!(
            headwords(folder.look_up("ranne")),
            ["run", "ren", "rin"],
            "of \"rin\" and \"ran\", of the same length, the one found first"
        );
    }

    #[test]
    fn both_own_entries_come_before_a_longer_one() {
        let folder = Folder::new("two-own");
        let words = [
            ("rose", "a flower"),
            ("Rose", "a name of a woman"),
            ("rise", "to go up, as the sun does in the morning"),
        ];
        // "rose" names "Rose" too, which stays an entry of its own.
        let forms = [("rose", "rise"), ("rose", "Rose")];
        write(&folder.0, "two", &words, &forms, CHUNK);
        let found = folder.stardict().all(&["rose", "Rose"]);
        assert_eq!(headwords(found), ["Rose", "rose", "rise"]);
    }

    #[test]
    fn an_own_entry_with_folded_letters_comes_first_too() {
        let folder = Folder::new("own-folded");
        let words = [("weir", "a low wall"), ("wear", "to have on the body")];
        write(&folder.0, "weir", &words, &[("weir", "wear")], CHUNK);
        assert_eq!(headwords(folder.look_up("WEIR")), ["weir", "wear"]);
    }

    #[test]
    fn every_headword_that_a_form_names_is_weighed_up_to_64() {
        let folder = Folder::new("named");
        // Each word has a longer definition than the one before.
        let names: Vec<String> = (0..70).map(|number| format!("w{number:02}")).collect();
        let texts: Vec<String> = (1..=70).map(|length| "x".repeat(length)).collect();
        let mut words: Vec<_> = names.iter().map(String::as_str).zip(&texts).collect();
        // Its own entry, as long as that of "w08".
        words.push(("walls", &texts[8]));
        let words: Vec<_> = words
            .iter()
            .map(|(name, text)| (*name, text.as_str()))
            .collect();
        let named = |form, most| names[..most].iter().map(move |name| (form, name.as_str()));
        let forms: Vec<_> = named("walls", 10).chain(named("ws", 70)).collect();
        write(&folder.0, "named", &words, &forms, CHUNK);
        let mut stardict = folder.stardict();
        assert_eq!(
            headwords(stardict.look_up("walls")),
            ["walls", "w09", "w08"]
        );
        // Only the first 64 entries with the same form are read.
        assert_eq!(headwords(stardict.look_up("ws")), ["w63", "w62", "w61"]);
    }

    #[test]
    fn the_same_bytes_are_found_before_folded_letters() {
        let folder = Folder::new("order");
        let words = [("mill", "one"), ("Mill", "two"), ("mills", "three")];
        let forms = [
            ("mills", "mill"),
            ("mill", "mill"),
            ("MILL", "mills"),
            ("Milled", "mill"),
        ];
        write(&folder.0, "order", &words, &forms, CHUNK);
        let mut stardict = folder.stardict();
        // A form that names its own headword shows it once.
        assert_eq!(headwords(stardict.look_up("mill")), ["mill"]);
        assert_eq!(headwords(stardict.look_up("Mill")), ["Mill"]);
        // A headword that is a form of another word too.
        assert_eq!(headwords(stardict.look_up("mills")), ["mills", "mill"]);
        // A form as it is written, before the headwords with folded letters.
        assert_eq!(headwords(stardict.look_up("MILL")), ["mills"]);
        // Folded, every headword that is the same then, in StarDict's order,
        // and before the longer one that a form names, which is the same when
        // folded.
        assert_eq!(
            headwords(stardict.look_up("mILL")),
            ["Mill", "mill", "mills"]
        );
        assert_eq!(headwords(stardict.look_up("MILLS")), ["mills", "mill"]);
        assert_eq!(headwords(stardict.look_up("milled")), ["mill"]);
    }

    #[test]
    fn only_the_letters_of_ascii_are_folded() {
        let folder = Folder::made_up("folded");
        let mut stardict = folder.stardict();
        assert_eq!(headwords(stardict.look_up("WEIR")), ["weir"]);
        assert_eq!(headwords(stardict.look_up("Leaves")), ["leaf", "leave"]);
        assert_eq!(headwords(stardict.look_up("\u{e4}RM")), ["ärm"]);
        assert_eq!(stardict.look_up("\u{c4}rm"), Ok(Vec::new()));
    }

    #[test]
    fn the_forms_of_a_touched_word_are_asked_together() {
        let folder = Folder::made_up("turn");
        let mut stardict = folder.stardict();
        assert!(definition("mill").len() > definition("Mill").len());
        for (word, shown) in [
            ("\u{c4}RM", &["ärm"][..]),
            ("Miller's", &["miller's"]),
            ("Mill", &["mill", "Mill"]),
            ("MILL", &["mill", "Mill"]),
            ("Leaves", &["leaf", "leave"]),
        ] {
            let found = dictionary::ask(word, |forms| stardict.0.look_up(forms));
            assert_eq!(headwords(found), shown, "{word}");
        }
    }

    #[test]
    fn a_definition_is_read_from_its_chunks_whatever_their_length() {
        let longest = WORDS.iter().map(|(_, text)| text.len()).max().unwrap();
        let all: usize = WORDS.iter().map(|(_, text)| text.len()).sum();
        // One byte, less than a definition, as long as one, a last chunk of
        // one byte, all in one chunk and room to spare.
        for chunk in [1, 7, CHUNK, longest, all - 1, all, 1000] {
            let folder = Folder::new(&format!("chunks-{chunk}"));
            write(&folder.0, "chunks", &WORDS, &FORMS, chunk);
            let mut stardict = folder.stardict();
            for (word, definition) in WORDS {
                let found = stardict.look_up(word);
                let entry = (word.to_owned(), definition.to_owned());
                assert_eq!(found, Ok(vec![entry]), "{word} in chunks of {chunk}");
            }
        }
    }

    #[test]
    fn a_last_chunk_that_ends_the_stream_is_read_too() {
        let folder = Folder::made_up("ended");
        // The definitions in the order of their headwords, as one chunk that
        // is deflated to its end.
        let mut words = WORDS.to_vec();
        words.sort_by_key(|(word, _)| (word.to_ascii_lowercase(), *word));
        let text: String = words.iter().map(|(_, text)| *text).collect();
        let ended = compress_to_vec(text.as_bytes(), 6);
        fs::write(folder.file("dict.dz"), gzip(1000, &[ended], &[])).unwrap();
        let mut stardict = folder.stardict();
        for (word, definition) in WORDS {
            let found = stardict.look_up(word);
            assert_eq!(found, Ok(vec![(word.to_owned(), definition.to_owned())]));
        }
    }

    #[test]
    fn a_word_ends_at_a_zero_byte_and_has_at_most_255_bytes() {
        let read = |bytes: &[u8]| word(&mut &bytes[..]).ok();
        assert_eq!(read(b"weir\0mill\0"), Some(b"weir".to_vec()));
        assert_eq!(read(b"\0"), Some(Vec::new()));
        let long = |length: usize| [&vec![b'a'; length][..], &[0]].concat();
        assert_eq!(read(&long(255)), Some(vec![b'a'; 255]));
        assert_eq!(read(&long(256)), None);
        assert_eq!(read(b"weir"), None);
        assert_eq!(read(b""), None);
    }

    #[test]
    fn the_side_files_are_written_once_and_used_again() {
        let folder = Folder::made_up("side");
        assert_eq!(headwords(folder.look_up("weirs")), ["weir"]);
        let (words, forms) = (folder.file("idx.treader"), folder.file("syn.treader"));
        let mut side = fs::read(&words).unwrap();
        assert_eq!(side.len(), 4 * WORDS.len() + 4);
        assert_eq!(fs::read(&forms).unwrap().len(), 4 * FORMS.len() + 4);
        assert!(!folder.file("idx.treader.new").exists());
        assert!(!folder.file("syn.treader.new").exists());

        // A side file for an index of this size is taken as it is. Here every
        // entry is said to start where the first one does, "leaf".
        side[..4 * WORDS.len()].fill(0);
        fs::write(&words, side).unwrap();
        let mut stardict = folder.stardict();
        assert_eq!(stardict.look_up("weir"), Ok(Vec::new()));
        assert_eq!(headwords(stardict.look_up("leaf")), ["leaf"; 3]);
    }

    #[test]
    fn a_side_file_of_another_size_is_written_again() {
        let folder = Folder::made_up("size");
        let good = |ending: &str| {
            assert_eq!(headwords(folder.look_up("weirs")), ["weir"]);
            fs::read(folder.file(ending)).unwrap()
        };
        let (words, forms) = (good("idx.treader"), good("syn.treader"));
        fs::write(folder.file("idx.treader"), &words[4..]).unwrap();
        assert_eq!(good("idx.treader"), words);
        fs::write(folder.file("syn.treader"), [&forms[..], &[0; 4]].concat()).unwrap();
        assert_eq!(good("syn.treader"), forms);
        fs::remove_file(folder.file("syn.treader")).unwrap();
        assert_eq!(good("syn.treader"), forms);
    }

    /// It has the same name and the same number of entries.
    #[test]
    fn a_new_edition_gets_new_side_files() {
        let folder = Folder::new("edition");
        for first in ["dam", "damm"] {
            let words = [
                (first, "a wall"),
                ("mill", "grinds"),
                ("weir", "a low wall"),
            ];
            write(&folder.0, "d", &words, &[], CHUNK);
            for word in [first, "mill", "weir"] {
                assert_eq!(headwords(folder.look_up(word)), [word]);
            }
        }
    }

    #[test]
    fn the_dictionary_is_opened_once_and_stays_open() {
        let folder = Folder::made_up("open");
        let mut stardict = folder.stardict();
        assert_eq!(headwords(stardict.look_up("weir")), ["weir"]);
        fs::remove_dir_all(&folder.0).unwrap();
        assert_eq!(headwords(stardict.look_up("leaves")), ["leaf", "leave"]);

        // And the reason stays, if there is none.
        let mut none = folder.stardict();
        let why = none.look_up("weir").unwrap_err();
        write(&folder.0, "late", &WORDS, &FORMS, CHUNK);
        assert_eq!(none.look_up("weir"), Err(why));
    }

    #[test]
    fn without_a_dictionary_the_reason_names_the_folder() {
        let folder = Folder::new("none");
        let why = format!("no StarDict dictionary in {}", folder.0.display());
        assert_eq!(folder.reason(), why);
        // A folder without an `.ifo` file, also two folders down.
        fs::create_dir_all(folder.0.join("a/b")).unwrap();
        fs::write(folder.0.join("made-up.idx"), "").unwrap();
        fs::write(folder.0.join("a/b/made-up.ifo"), "").unwrap();
        assert_eq!(folder.reason(), why);
    }

    #[test]
    fn the_dictionary_is_the_first_by_path_in_the_folder_or_in_a_folder_inside_it() {
        let folder = Folder::new("first");
        let weir = |text: &'static str| [("weir", text)];
        let found = || {
            let (_, text) = folder.look_up("weir").unwrap().remove(0);
            text
        };
        write(&folder.0, "n", &weir("in the folder, n"), &[], CHUNK);
        assert_eq!(found(), "in the folder, n");
        write(&folder.0.join("o"), "a", &weir("inside o"), &[], CHUNK);
        assert_eq!(found(), "in the folder, n");
        write(&folder.0.join("m"), "z", &weir("inside m"), &[], CHUNK);
        assert_eq!(found(), "inside m");
        write(&folder.0, "b", &weir("in the folder, b"), &[], CHUNK);
        assert_eq!(found(), "in the folder, b");
    }

    #[test]
    fn what_macos_leaves_beside_copied_files_is_skipped() {
        let folder = Folder::made_up("dots");
        // Beside the folder, beside the file, and a hidden folder.
        fs::write(folder.0.join("._made-up"), "Mac OS X").unwrap();
        fs::write(folder.0.join("._a.ifo"), "Mac OS X").unwrap();
        fs::write(
            folder.file("ifo").with_file_name("._made-up.ifo"),
            "Mac OS X",
        )
        .unwrap();
        write(
            &folder.0.join(".Trashes"),
            "a",
            &[("weir", "x")],
            &[],
            CHUNK,
        );
        assert_eq!(headwords(folder.look_up("weir")), ["weir"]);
        assert_eq!(folder.look_up("weir").unwrap()[0].1, definition("weir"));
    }

    /// Changes the `.ifo` file of the made-up dictionary.
    fn change(folder: &Folder, from: &str, to: &str) {
        let ifo = fs::read_to_string(folder.file("ifo")).unwrap();
        assert!(ifo.contains(from), "{from}");
        fs::write(folder.file("ifo"), ifo.replace(from, to)).unwrap();
    }

    #[test]
    fn an_ifo_file_that_says_something_else_gives_a_reason() {
        let size = fs::read(Folder::made_up("ifo").file("idx")).unwrap().len();
        let (said, wrong_size) = (
            format!("idxfilesize={size}"),
            format!("made-up.idx: has {size} bytes, and the .ifo file says 12"),
        );
        for (number, (from, to, why)) in [
            (
                "StarDict's",
                "Stardict's",
                "made-up.ifo: not a StarDict .ifo file",
            ),
            (
                "version=2.4.2",
                "version=2.4.1",
                "made-up.ifo: version is \"2.4.1\", and tReader reads only 2.4.2 or 3.0.0",
            ),
            (
                "version=2.4.2\n",
                "",
                "made-up.ifo: version is \"\", and tReader reads only 2.4.2 or 3.0.0",
            ),
            (
                "sametypesequence=h",
                "sametypesequence=m",
                "made-up.ifo: sametypesequence is \"m\", and tReader reads only h",
            ),
            (
                "version=2.4.2",
                "version=3.0.0\nidxoffsetbits=64",
                "made-up.ifo: idxoffsetbits is \"64\", and tReader reads only 32",
            ),
            ("\nwordcount=8", "", "made-up.ifo: no wordcount"),
            (
                "\nwordcount=8",
                "\nwordcount=many",
                "made-up.ifo: wordcount is no number",
            ),
            (
                "\nwordcount=8",
                "\nwordcount=18446744073709551615",
                "made-up.ifo: wordcount is no number",
            ),
            (
                "\nwordcount=8",
                "\nwordcount=7",
                "made-up.idx: has 8 entries, and the .ifo file says 7",
            ),
            (
                "synwordcount=5",
                "synwordcount=6",
                "made-up.syn: has 5 entries, and the .ifo file says 6",
            ),
            (said.as_str(), "", "made-up.ifo: no idxfilesize"),
            (said.as_str(), "idxfilesize=12", wrong_size.as_str()),
        ]
        .into_iter()
        .enumerate()
        {
            let folder = Folder::made_up(&format!("ifo-{number}"));
            change(&folder, from, to);
            assert_eq!(folder.reason(), why);
        }
    }

    #[test]
    fn the_newer_version_and_32_bits_said_aloud_are_read() {
        let folder = Folder::made_up("newer");
        change(
            &folder,
            "version=2.4.2",
            "version=3.0.0\r\nidxoffsetbits=32\r",
        );
        assert_eq!(headwords(folder.look_up("weirs")), ["weir"]);
    }

    #[test]
    fn a_dictionary_without_other_forms_is_read() {
        let folder = Folder::made_up("no-forms");
        change(&folder, "synwordcount=5\n", "");
        fs::remove_file(folder.file("syn")).unwrap();
        assert_eq!(headwords(folder.look_up("Weir")), ["weir"]);
        assert_eq!(folder.look_up("weirs"), Ok(Vec::new()));
        assert!(!folder.file("syn.treader").exists());
    }

    #[test]
    fn a_file_that_is_missing_or_not_as_it_should_be_gives_a_reason() {
        let missing = |ending: &str| {
            let folder = Folder::made_up(&format!("missing-{ending}"));
            fs::remove_file(folder.file(ending)).unwrap();
            folder.reason()
        };
        for ending in ["idx", "syn", "dict.dz"] {
            let why = missing(ending);
            assert!(why.starts_with(&format!("made-up.{ending}: ")), "{why}");
        }

        let with = |ending: &str, bytes: &[u8]| {
            let folder = Folder::made_up(&format!("damaged-{ending}-{}", bytes.len()));
            fs::write(folder.file(ending), bytes).unwrap();
            folder.reason()
        };
        let folder = Folder::made_up("damaged");
        let read = |ending: &str| fs::read(folder.file(ending)).unwrap();
        let (idx, syn, dict) = (read("idx"), read("syn"), read("dict.dz"));
        // The same size, and the last word has no end.
        let mut endless = idx.clone();
        endless
            .iter_mut()
            .rev()
            .take(60)
            .for_each(|byte| *byte = b'a');
        assert_eq!(with("idx", &endless), "made-up.idx: a word has no end");
        // An entry that is cut.
        let why = with("syn", &syn[..syn.len() - 2]);
        assert!(why.starts_with("made-up.syn: "), "{why}");

        let not_dictzip = "made-up.dict.dz: not a dictzip file";
        assert_eq!(with("dict.dz", &[b'x'; 40]), not_dictzip);
        // A gzip file without chunks, and one with a flag that dictzip does
        // not set.
        let plain = [
            &[31, 139, 8, 4, 0, 0, 0, 0, 0, 3, 4, 0][..],
            b"XY\0\0",
            &[0; 20],
        ]
        .concat();
        assert_eq!(with("dict.dz", &plain), not_dictzip);
        let mut flagged = dict.clone();
        flagged[3] |= 2;
        assert_eq!(with("dict.dz", &flagged), not_dictzip);
        // Chunks of no length.
        let mut empty = dict.clone();
        empty[18..20].fill(0);
        assert_eq!(with("dict.dz", &empty), not_dictzip);
        // Cut in the header.
        for length in [0, 5, 12, 20] {
            let why = with("dict.dz", &dict[..length]);
            assert!(why.starts_with("made-up.dict.dz: "), "{why}");
        }
    }

    #[test]
    fn a_cut_file_of_definitions_gives_a_reason_at_the_lookup() {
        let folder = Folder::made_up("cut");
        let dict = fs::read(folder.file("dict.dz")).unwrap();
        fs::write(folder.file("dict.dz"), &dict[..dict.len() / 2]).unwrap();
        let mut stardict = folder.stardict();
        // The first definition is whole and the last is not.
        assert_eq!(headwords(stardict.look_up("leaf")), ["leaf"]);
        let why = stardict.look_up("ärm").unwrap_err();
        assert!(why.starts_with("made-up.dict.dz: "), "{why}");
        assert_eq!(headwords(stardict.look_up("leaf")), ["leaf"]);
    }

    #[test]
    fn a_damaged_chunk_gives_a_reason() {
        let folder = Folder::made_up("chunk");
        let damaged = Err("made-up.dict.dz: chunk 0 is damaged".to_owned());
        // The chunks have 50 bytes, and the file says 60.
        let mut dict = fs::read(folder.file("dict.dz")).unwrap();
        assert_eq!(dict[18..20], [50, 0]);
        dict[18] = 60;
        fs::write(folder.file("dict.dz"), &dict).unwrap();
        assert_eq!(folder.look_up("leaf"), damaged);
        // Or 40, less than they have.
        dict[18] = 40;
        fs::write(folder.file("dict.dz"), dict).unwrap();
        assert_eq!(folder.look_up("leaf"), damaged);
        // One chunk, the last one, that is no deflate data.
        let chunk = vec![0xff; 20];
        fs::write(folder.file("dict.dz"), gzip(1000, &[chunk], &[])).unwrap();
        assert_eq!(folder.look_up("leaf"), damaged);
    }

    #[test]
    fn a_definition_has_at_most_64_kibibytes() {
        let folder = Folder::new("largest");
        let (largest, larger) = ("x".repeat(1 << 16), "y".repeat((1 << 16) + 1));
        let words = [("large", largest.as_str()), ("larger", larger.as_str())];
        write(&folder.0, "large", &words, &[], 60_000);
        let mut stardict = folder.stardict();
        let found = stardict.look_up("large").unwrap();
        assert!(found[0].1 == largest);
        let why = "large.dict.dz: has no definition of 65537 bytes at 65536";
        assert_eq!(stardict.look_up("larger"), Err(why.to_owned()));
    }

    /// The words of an index, in its order.
    fn words_of(index: &[u8], numbers: usize) -> Vec<String> {
        let mut words = Vec::new();
        let mut rest = index;
        while let Some(end) = rest.iter().position(|&byte| byte == 0) {
            words.push(String::from_utf8_lossy(&rest[..end]).into_owned());
            rest = &rest[end + 1 + numbers..];
        }
        words
    }

    #[test]
    fn the_letters_of_ascii_are_folded_to_small_ones_for_the_order() {
        // "_" is between "Z" and "a", so it comes before the letters only
        // when they are folded to small ones. Kobalt folds so, and the user's
        // dictionary has this order.
        let order = ["Mill_race", "mill_race", "millRace", "millrace", "mill~"];
        let folder = Folder::new("fold");
        let words = order.map(|word| (word, word));
        let forms = [("mill_r", "mill_race"), ("millr", "millrace")];
        write(&folder.0, "fold", &words, &forms, CHUNK);
        let idx = fs::read(folder.0.join("fold.idx")).unwrap();
        assert_eq!(words_of(&idx, 8), order);
        let mut stardict = folder.stardict();
        for word in order {
            assert_eq!(stardict.look_up(word), Ok(vec![(word.into(), word.into())]));
        }
        assert_eq!(headwords(stardict.look_up("mill_r")), ["mill_race"]);
        assert_eq!(headwords(stardict.look_up("MILL_R")), ["mill_race"]);
        assert_eq!(headwords(stardict.look_up("MILLR")), ["millrace"]);
        assert_eq!(
            headwords(stardict.look_up("MILL_RACE")),
            ["Mill_race", "mill_race"]
        );
    }

    #[test]
    fn an_index_in_another_order_gives_a_reason_and_leaves_no_side_file() {
        let no_side_file = |folder: &Folder, ending: &str| {
            let names = [format!("{ending}.treader"), format!("{ending}.treader.new")];
            names.iter().all(|name| !folder.file(name).exists())
        };
        // The made-up words in the order of their bytes: "Mill" comes first,
        // before "leaf".
        let folder = Folder::made_up("unordered");
        let mut words = WORDS.to_vec();
        words.sort();
        let entries = words
            .iter()
            .map(|(word, _)| [word.as_bytes(), &[0; 9]].concat());
        fs::write(folder.file("idx"), entries.collect::<Vec<_>>().concat()).unwrap();
        let written = words_of(&fs::read(folder.file("idx")).unwrap(), 8);
        assert_eq!(written[..2], ["Mill", "leaf"]);
        let why = "made-up.idx: entry 1 is not in StarDict's order";
        assert_eq!(folder.reason(), why);
        assert!(no_side_file(&folder, "idx"));

        // Two forms the other way round. Forms that are the same may follow
        // each other, as "leaves" does in the made-up dictionary.
        let folder = Folder::made_up("unordered-forms");
        let syn = fs::read(folder.file("syn")).unwrap();
        assert_eq!(words_of(&syn, 4)[3..], ["mended", "weirs"]);
        let (rest, weirs) = syn.split_at(syn.len() - 10);
        let (leaves, mended) = rest.split_at(rest.len() - 11);
        fs::write(folder.file("syn"), [leaves, weirs, mended].concat()).unwrap();
        let why = "made-up.syn: entry 4 is not in StarDict's order";
        assert_eq!(folder.reason(), why);
        assert!(no_side_file(&folder, "syn"));

        // "mill" before "Mill": the same when folded, and then by the bytes.
        let folder = Folder::made_up("unordered-case");
        let mut idx = fs::read(folder.file("idx")).unwrap();
        let at = idx.windows(5).position(|bytes| bytes == b"Mill\0").unwrap();
        assert_eq!(idx[at + 13..at + 18], *b"mill\0");
        idx[at] = b'm';
        idx[at + 13] = b'M';
        fs::write(folder.file("idx"), idx).unwrap();
        let why = "made-up.idx: entry 4 is not in StarDict's order";
        assert_eq!(folder.reason(), why);

        // And an index with another number of entries, or one that is cut.
        let folder = Folder::made_up("no-side-file");
        change(&folder, "\nwordcount=8", "\nwordcount=9");
        assert!(folder.reason().starts_with("made-up.idx: has 8 entries"));
        assert!(no_side_file(&folder, "idx"));
        change(&folder, "\nwordcount=9", "\nwordcount=8");
        let idx = fs::read(folder.file("idx")).unwrap();
        let mut endless = idx.clone();
        endless
            .iter_mut()
            .rev()
            .take(60)
            .for_each(|byte| *byte = b'a');
        fs::write(folder.file("idx"), endless).unwrap();
        assert_eq!(folder.reason(), "made-up.idx: a word has no end");
        assert!(no_side_file(&folder, "idx"));
        // The index as it was is read, and gets its side file.
        fs::write(folder.file("idx"), idx).unwrap();
        assert_eq!(headwords(folder.look_up("weirs")), ["weir"]);
        assert!(folder.file("idx.treader").exists());
        assert!(!folder.file("idx.treader.new").exists());
    }

    #[test]
    fn a_headword_of_255_bytes_is_found() {
        let folder = Folder::new("longest-word");
        let (long, longer) = ("a".repeat(255), "b".repeat(256));
        let words = [("a", "one"), (long.as_str(), "long"), ("b", "two")];
        let forms = [(long.as_str(), "b")];
        write(&folder.0, "long", &words, &forms, CHUNK);
        let mut stardict = folder.stardict();
        assert_eq!(headwords(stardict.look_up(&long)), [long.as_str(), "b"]);
        assert_eq!(headwords(stardict.look_up("b")), ["b"]);
        // One byte more is no word.
        let folder = Folder::new("too-long-word");
        write(&folder.0, "long", &[(longer.as_str(), "x")], &[], CHUNK);
        assert_eq!(
            folder.look_up("a"),
            Err("long.idx: a word has no end".into())
        );
    }

    #[test]
    fn a_comment_and_another_part_of_the_extra_field_are_passed_over() {
        let folder = Folder::made_up("comment");
        let dict = fs::read(folder.file("dict.dz")).unwrap();
        let length = usize::from(u16::from_le_bytes([dict[10], dict[11]]));
        let (extra, rest) = dict[12..].split_at(length);
        let name = rest.iter().position(|&byte| byte == 0).unwrap() + 1;
        // A part with three bytes before the one named `RA`, and a comment
        // after the name.
        let other = [&b"XY"[..], &[3, 0], b"abc"].concat();
        let mut file = dict[..10].to_vec();
        file[3] |= COMMENT;
        file.extend(((length + other.len()) as u16).to_le_bytes());
        file.extend([&other[..], extra, &rest[..name]].concat());
        file.extend(b"A made-up comment.\0");
        file.extend(&rest[name..]);
        fs::write(folder.file("dict.dz"), file).unwrap();
        let mut stardict = folder.stardict();
        for (word, definition) in WORDS {
            let found = stardict.look_up(word);
            assert_eq!(found, Ok(vec![(word.to_owned(), definition.to_owned())]));
        }
    }

    #[test]
    fn a_short_chunk_before_the_last_is_damage() {
        let folder = Folder::made_up("short");
        // "leaf" has the first 48 bytes of the definitions.
        assert_eq!(definition("leaf").len(), 48);
        let text = [b'x'; 80];
        let (short, end) = flushed(&[&text[..30]]);
        let (two, _) = flushed(&[&text[..30], &text[30..]]);
        // The first of two chunks has 30 bytes of 50.
        fs::write(folder.file("dict.dz"), gzip(50, &two, &end)).unwrap();
        let damaged = "made-up.dict.dz: chunk 0 is damaged";
        assert_eq!(folder.look_up("leaf"), Err(damaged.to_owned()));
        // The last chunk may be short, and then has no room for this one.
        fs::write(folder.file("dict.dz"), gzip(50, &short, &end)).unwrap();
        let none = "made-up.dict.dz: has no definition of 48 bytes at 0";
        assert_eq!(folder.look_up("leaf"), Err(none.to_owned()));
    }

    #[test]
    fn numbers_that_point_outside_the_files_give_a_reason() {
        let folder = Folder::made_up("outside");
        let change_end = |ending: &str, end: &[u8]| {
            let mut bytes = fs::read(folder.file(ending)).unwrap();
            let start = bytes.len() - end.len();
            bytes[start..].copy_from_slice(end);
            fs::write(folder.file(ending), bytes).unwrap();
        };
        // The last form, "weirs", names a headword that is not there.
        change_end("syn", &[0, 0, 0, 8]);
        assert_eq!(
            folder.look_up("weirs"),
            Err("made-up.idx: has no entry 8".into())
        );
        // The last headword, "ärm", has its definition after the end, is
        // larger than any, or starts in the last chunk and goes on after it.
        let all: usize = WORDS.iter().map(|(_, text)| text.len()).sum();
        for (offset, size) in [
            (1 << 20, 4),
            (0, u32::MAX),
            (u32::MAX, u32::MAX),
            (all as u32 - 4, 9),
        ] {
            change_end("idx", &[offset.to_be_bytes(), size.to_be_bytes()].concat());
            let why = format!("made-up.dict.dz: has no definition of {size} bytes at {offset}");
            assert_eq!(folder.look_up("ärm"), Err(why));
        }
        // A definition without text is none: at the start, where a chunk
        // ends, and at the start of a file without chunks.
        let nothing = Ok(vec![("ärm".to_owned(), String::new())]);
        change_end("idx", &[0, 0, 0, 50, 0, 0, 0, 0]);
        assert_eq!(folder.look_up("ärm"), nothing);
        change_end("idx", &[0; 8]);
        assert_eq!(folder.look_up("ärm"), nothing);
        fs::write(folder.file("dict.dz"), gzip(CHUNK, &[], &[])).unwrap();
        assert_eq!(folder.look_up("ärm"), nothing);
    }
}
