//! Writes tiny StarDict dictionaries for tests.

use std::fs;
use std::path::Path;

use miniz_oxide::deflate::core::CompressorOxide;
use miniz_oxide::deflate::stream::deflate;
use miniz_oxide::{DataFormat, MZFlush};

/// Writes `<name>.ifo`, `.idx`, `.syn` and `.dict.dz` into a folder, which it
/// makes. `words` are headwords with their definitions, and `forms` are other
/// forms with their headwords. The definitions are deflated in chunks of
/// `chunk` bytes.
pub fn write(
    folder: &Path,
    name: &str,
    words: &[(&str, &str)],
    forms: &[(&str, &str)],
    chunk: usize,
) {
    // StarDict's order. Forms with the same letters keep their order.
    let key = |word: &str| (word.to_ascii_lowercase(), word.to_owned());
    let (mut words, mut forms) = (words.to_vec(), forms.to_vec());
    words.sort_by_key(|(word, _)| key(word));
    forms.sort_by_key(|(form, _)| key(form));

    let (mut idx, mut dict, mut syn) = (Vec::new(), Vec::new(), Vec::new());
    for (word, definition) in &words {
        idx.extend(word.as_bytes());
        idx.push(0);
        idx.extend((dict.len() as u32).to_be_bytes());
        idx.extend((definition.len() as u32).to_be_bytes());
        dict.extend(definition.as_bytes());
    }
    for (form, headword) in &forms {
        let number = words.iter().position(|(word, _)| word == headword);
        syn.extend(form.as_bytes());
        syn.push(0);
        syn.extend((number.unwrap() as u32).to_be_bytes());
    }
    let ifo = format!(
        "StarDict's dict ifo file\nversion=2.4.2\nbookname=Made up\nwordcount={}\n\
         synwordcount={}\nidxfilesize={}\nsametypesequence=h\n",
        words.len(),
        forms.len(),
        idx.len()
    );
    fs::create_dir_all(folder).unwrap();
    let files = [
        ("ifo", ifo.into_bytes()),
        ("idx", idx),
        ("syn", syn),
        ("dict.dz", dictzip(&dict, chunk)),
    ];
    for (ending, bytes) in files {
        fs::write(folder.join(format!("{name}.{ending}")), bytes).unwrap();
    }
}

/// A dictzip file as the user's dictionary has it: every chunk is flushed, the
/// last one too, and the block that ends the stream follows them.
fn dictzip(data: &[u8], chunk: usize) -> Vec<u8> {
    let parts: Vec<_> = data.chunks(chunk).collect();
    let (chunks, end) = flushed(&parts);
    gzip(chunk, &chunks, &end)
}

/// Each part deflated as a chunk of its own, which is flushed and has no end,
/// and the block that ends the stream.
pub fn flushed(parts: &[&[u8]]) -> (Vec<Vec<u8>>, Vec<u8>) {
    let mut compressor = CompressorOxide::default();
    compressor.set_format_and_level(DataFormat::Raw, 6);
    let mut deflated = |data: &[u8], flush| {
        let mut out = vec![0; data.len() * 2 + 64];
        let result = deflate(&mut compressor, data, &mut out, flush);
        result.status.unwrap();
        assert_eq!(result.bytes_consumed, data.len());
        out.truncate(result.bytes_written);
        out
    };
    let chunks = parts.iter().map(|part| deflated(part, MZFlush::Full));
    let chunks = chunks.collect();
    (chunks, deflated(&[], MZFlush::Finish))
}

/// The gzip file around chunks that are deflated: the header with their sizes
/// and a name, the chunks, what ends the stream, and a checksum and a length,
/// which tReader does not read.
pub fn gzip(chunk: usize, chunks: &[Vec<u8>], end: &[u8]) -> Vec<u8> {
    let mut file = vec![31, 139, 8, 4 | 8, 0, 0, 0, 0, 0, 3];
    let numbers = [1, chunk, chunks.len()];
    let numbers = numbers.into_iter().chain(chunks.iter().map(Vec::len));
    let field: Vec<u8> = numbers
        .flat_map(|number| (number as u16).to_le_bytes())
        .collect();
    file.extend((field.len() as u16 + 4).to_le_bytes());
    file.extend(b"RA");
    file.extend((field.len() as u16).to_le_bytes());
    file.extend(field);
    file.extend(b"made-up.dict\0");
    file.extend(chunks.concat());
    file.extend(end);
    file.extend([0; 8]);
    file
}
