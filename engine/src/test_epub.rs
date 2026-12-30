//! Builds tiny EPUB files for tests.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use miniz_oxide::deflate::compress_to_vec;

/// A zip file in the temporary folder, deleted when dropped.
pub struct TestEpub {
    pub path: PathBuf,
}

impl TestEpub {
    /// Writes the files, alternating between stored and deflated entries.
    pub fn new(files: &[(&str, &str)]) -> Self {
        let files = files.iter().map(|&(name, text)| (name, text.as_bytes()));
        Self::from_bytes(&zip(&files.collect::<Vec<_>>()))
    }

    /// A book whose spine files have the given texts, in this order, and are
    /// named `OEBPS/0`, `OEBPS/1` and so on.
    pub fn files(files: &[&str]) -> Self {
        Self::guided(files, "", "<html/>")
    }

    /// Like [`files`](Self::files), with the elements of the guide in the
    /// package file and the text of the nav document, `OEBPS/nav`.
    pub fn guided(files: &[&str], guide: &str, nav: &str) -> Self {
        let names: Vec<_> = (0..files.len()).map(|n| format!("OEBPS/{n}")).collect();
        let each = |f: fn(usize) -> String| (0..files.len()).map(f).collect::<String>();
        let entries = names.iter().map(String::as_str).zip(files.iter().copied());
        let items = each(|n| format!(r#"<item id="i{n}" href="{n}"/>"#));
        Self::package(
            &format!(r#"{items}<item id="nav" href="nav" properties="nav"/>"#),
            &each(|n| format!(r#"<itemref idref="i{n}"/>"#)),
            guide,
            &entries.chain([("OEBPS/nav", nav)]).collect::<Vec<_>>(),
        )
    }

    /// A book with one chapter, `OEBPS/a`, and files beside it, such as
    /// pictures.
    // The C interface includes this file and has no need for it.
    #[allow(dead_code)]
    pub fn illustrated(body: &str, pictures: &[(&str, &[u8])]) -> Self {
        Self::identified("", body, pictures)
    }

    /// Like [`illustrated`](Self::illustrated), with identifiers in the package
    /// file.
    #[allow(dead_code)]
    pub fn identified(identifiers: &str, body: &str, others: &[(&str, &[u8])]) -> Self {
        let chapter = format!("<html><body>{body}</body></html>");
        let container = r#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
            <rootfiles><rootfile full-path="OEBPS/book.opf"/></rootfiles></container>"#;
        let package = format!(
            r#"<package xmlns="http://www.idpf.org/2007/opf">
            <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">{identifiers}</metadata>
            <manifest><item id="a" href="a"/></manifest>
            <spine><itemref idref="a"/></spine></package>"#
        );
        let mut files = vec![
            ("META-INF/container.xml", container.as_bytes()),
            ("OEBPS/book.opf", package.as_bytes()),
            ("OEBPS/a", chapter.as_bytes()),
        ];
        files.extend(others);
        Self::from_bytes(&zip(&files))
    }

    pub fn from_bytes(bytes: &[u8]) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("treader-test-{}-{number}.epub", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::write(&path, bytes).unwrap();
        TestEpub { path }
    }

    /// A book whose package file is `OEBPS/book.opf`, with the given manifest
    /// and spine elements. The manifest item "ncx" is the NCX.
    #[allow(dead_code)]
    pub fn book(manifest: &str, spine: &str, files: &[(&str, &str)]) -> Self {
        Self::package(manifest, spine, "", files)
    }

    fn package(manifest: &str, spine: &str, guide: &str, files: &[(&str, &str)]) -> Self {
        let container = r#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
            <rootfiles><rootfile full-path="OEBPS/book.opf"/></rootfiles></container>"#;
        let package = format!(
            r#"<package xmlns="http://www.idpf.org/2007/opf">
            <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
            <dc:title>A Title</dc:title><dc:language>en-GB</dc:language></metadata>
            <manifest>{manifest}</manifest><spine toc="ncx">{spine}</spine>
            <guide>{guide}</guide></package>"#
        );
        let mut all = vec![
            ("META-INF/container.xml", container),
            ("OEBPS/book.opf", &package),
        ];
        all.extend(files);
        Self::new(&all)
    }
}

impl Drop for TestEpub {
    fn drop(&mut self) {
        fs::remove_file(&self.path).unwrap();
    }
}

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut directory = Vec::new();
    for (index, (name, content)) in files.iter().enumerate() {
        let (method, data) = if index % 2 == 0 {
            (0u16, content.to_vec())
        } else {
            (8, compress_to_vec(content, 6))
        };
        let offset = out.len() as u32;

        // The checksums stay zero, because the reader does not check them.
        let mut common = vec![20, 0, 0, 0];
        common.extend(method.to_le_bytes());
        common.extend([0; 8]);
        common.extend((data.len() as u32).to_le_bytes());
        common.extend((content.len() as u32).to_le_bytes());
        common.extend((name.len() as u16).to_le_bytes());

        // The local header has an extra field that the directory lacks.
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        out.extend(4u16.to_le_bytes());
        out.extend(name.as_bytes());
        out.extend([0; 4]);
        out.extend(data);

        directory.extend(b"PK\x01\x02\x14\x00");
        directory.extend(&common);
        directory.extend([0; 12]);
        directory.extend(offset.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let count = (files.len() as u16).to_le_bytes();
    let start = out.len() as u32;
    out.extend(&directory);
    out.extend(b"PK\x05\x06\x00\x00\x00\x00");
    out.extend(count);
    out.extend(count);
    out.extend((directory.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend(b"\x07\x00comment");
    out
}
