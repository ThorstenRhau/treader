//! The user's own family, from the `fonts` folder of the reader. What a file
//! holds is read from the font, not guessed from its name.

use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

use harfrust::font::Source;
use skrifa::Tag;
use skrifa::raw::tables::{fvar::Fvar, name::Name, os2::Os2, os2::SelectionFlags};
use skrifa::raw::types::NameId;
use skrifa::raw::{FontData, FontRead, FontRef, TableProvider};

use super::font::{Family, built_in, literata, source_serif};

/// A file with a font.
struct FontFile {
    path: PathBuf,
    /// The family names that the font answers to, the one it is listed by
    /// first. Never empty.
    names: Vec<String>,
    /// Covers all weights.
    variable: bool,
    italic: bool,
    bold: bool,
    /// False if the end of the file is missing.
    whole: bool,
}

/// The families to shape with, and the place among them of the one called
/// `name`, in any case. A built-in one is used where it is. Otherwise the
/// user's own family is read from `folder` and added after them. The error
/// says why that cannot be done.
pub fn with_family(name: &str, folder: &Path) -> Result<(Vec<Family>, usize), String> {
    let mut families = built_in();
    let is_wanted = |built_in: &Family| built_in.name.eq_ignore_ascii_case(name);
    if let Some(place) = families.iter().position(is_wanted) {
        return Ok((families, place));
    }
    families.push(own(name, folder)?);
    let place = families.len() - 1;
    Ok((families, place))
}

/// The names of the families that can be used: the built-in ones, then the
/// user's own from `folder` in alphabetical order. An own one is there if it
/// has all its styles, also if a file of it turns out to be damaged.
pub fn families(folder: &Path) -> Vec<String> {
    OwnFonts::find(folder).families()
}

/// The fonts in the user's folder, as one search of it found them.
pub(crate) struct OwnFonts(Vec<FontFile>);

impl OwnFonts {
    pub(crate) fn find(folder: &Path) -> Self {
        OwnFonts(fonts_in(folder).unwrap_or_default())
    }

    /// See [`families`].
    pub(crate) fn families(&self) -> Vec<String> {
        let files = &self.0;
        let mut own: Vec<&String> = files.iter().map(|file| &file.names[0]).collect();
        own.sort_by_cached_key(|name| (name.to_lowercase(), name.to_string()));
        own.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        let mut names: Vec<String> = built_in().into_iter().map(|family| family.name).collect();
        own.retain(|name| {
            let is_built_in = names.iter().any(|other| other.eq_ignore_ascii_case(name));
            !is_built_in && styles(files, name).is_some()
        });
        names.extend(own.into_iter().cloned());
        names
    }

    /// The family to draw one of those names in, bold for the current one, or
    /// None to draw it in Amaron. Of an own family only one upright file is
    /// read, and none if it cannot be read or is damaged. The caller drops the
    /// family before it asks for the next one.
    pub(crate) fn preview(&self, name: &str, bold: bool) -> Option<Family> {
        match name {
            "Amaron" => return None,
            "Literata" => return Some(literata()),
            "Source Serif 4" => return Some(source_serif()),
            _ => {}
        }
        let styles = styles(&self.0, name)?;
        // A variable family has two files, and the upright one has all weights.
        let file = styles[if bold && styles.len() == 4 { 2 } else { 0 }];
        let font = Source::from(read_font(file).ok()?);
        // It stands for the italic too, which a name does not need.
        Family::variable(font.clone(), font)
    }
}

/// What the files of a folder hold, without those that are no fonts.
/// Subfolders are not searched.
fn fonts_in(folder: &Path) -> io::Result<Vec<FontFile>> {
    let entries = fs::read_dir(folder)?;
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    // Of two files with the same style, always the same one is taken.
    paths.sort();
    Ok(paths.into_iter().filter_map(describe).collect())
}

/// The files that make up the family called `name`: two variable ones, upright
/// and italic, or else four static ones, which are regular, italic, bold and
/// bold italic.
fn styles<'a>(files: &'a [FontFile], name: &str) -> Option<Vec<&'a FontFile>> {
    let find = |variable: bool, italic: bool, bold: bool| {
        files.iter().find(|file| {
            file.is_called(name)
                && (file.variable, file.italic) == (variable, italic)
                && (variable || file.bold == bold)
        })
    };
    let variable = || Some(vec![find(true, false, false)?, find(true, true, false)?]);
    variable().or_else(|| {
        Some(vec![
            find(false, false, false)?,
            find(false, true, false)?,
            find(false, false, true)?,
            find(false, true, true)?,
        ])
    })
}

/// Reads a family into memory. Its files are not mapped, because the drive goes
/// away when USB connects.
fn own(name: &str, folder: &Path) -> Result<Family, String> {
    let files = fonts_in(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    if !files.iter().any(|file| file.is_called(name)) {
        let folder = folder.display();
        return Err(format!("no font of the family {name} in {folder}"));
    }
    let styles = styles(&files, name).ok_or_else(|| {
        format!(
            "{name} needs an upright and an italic variable font, or a regular, italic, \
             bold and bold italic one"
        )
    })?;

    let mut hasher = DefaultHasher::new();
    let mut read = |file: &FontFile| {
        let bytes = read_font(file)?;
        bytes.hash(&mut hasher);
        Ok::<_, String>(bytes)
    };
    let family = match styles[..] {
        [upright, italic] => Family::variable(read(upright)?, read(italic)?),
        _ => Family::fixed([
            read(styles[0])?,
            read(styles[1])?,
            read(styles[2])?,
            read(styles[3])?,
        ]),
    };
    let mut family = family.ok_or_else(|| format!("a font of the family {name} is broken"))?;
    family.own = hasher.finish();
    family.name = styles[0].names[0].clone();
    Ok(family)
}

/// The bytes of a file whose font can be used. The error says why not.
fn read_font(file: &FontFile) -> Result<Vec<u8>, String> {
    let path = file.path.display();
    if !file.whole {
        return Err(format!("{path} is cut off"));
    }
    let bytes = fs::read(&file.path).map_err(|error| format!("{path}: {error}"))?;
    match counts_its_glyphs(&bytes) {
        true => Ok(bytes),
        false => Err(format!("{path} is broken")),
    }
}

/// Whether a font says that it has at least as many glyphs as it has widths.
/// A damaged one may say fewer, or nothing, and its text would not show.
pub(crate) fn counts_its_glyphs(bytes: &[u8]) -> bool {
    let Ok(font) = FontRef::new(bytes) else {
        return false;
    };
    let widths = font.data_for_tag(Tag::new(b"hmtx"));
    let (Ok(maxp), Ok(hhea), Some(widths)) = (font.maxp(), font.hhea(), widths) else {
        return false;
    };
    // Each of the first glyphs takes 4 bytes there, and each other one 2.
    let long = usize::from(hhea.number_of_h_metrics());
    let short = widths.len().saturating_sub(4 * long) / 2;
    usize::from(maxp.num_glyphs()) >= long + short
}

impl FontFile {
    fn is_called(&self, name: &str) -> bool {
        self.names
            .iter()
            .any(|own| own.to_lowercase() == name.to_lowercase())
    }
}

/// Reads only the tables that say which font a file holds, so that a folder
/// with many fonts is quick to search. None if it is no font with a family
/// name.
fn describe(path: PathBuf) -> Option<FontFile> {
    let file = File::open(&path).ok()?;
    let length = file.metadata().ok()?.len();
    let read = |offset: u64, size: usize| {
        let mut bytes = vec![0; size];
        file.read_exact_at(&mut bytes, offset).ok().map(|()| bytes)
    };

    // TrueType, or OpenType with CFF outlines. Nothing else is a font here,
    // such as the `._` files that macOS leaves.
    let header = read(0, 12)?;
    if !matches!(&header[..4], [0, 1, 0, 0] | b"OTTO") {
        return None;
    }
    let count = u16::from_be_bytes([header[4], header[5]]);
    let directory = read(12, usize::from(count) * 16)?;
    // Of each table its tag, checksum, offset and length.
    let tables = directory.as_chunks::<16>().0.iter().map(|record| {
        let fields = record.as_chunks::<4>().0;
        let number = |field: usize| u64::from(u32::from_be_bytes(fields[field]));
        (fields[0], number(2), number(3))
    });
    let is_inside = |offset: u64, size: u64| offset + size <= length;
    let table = |tag: &[u8; 4]| {
        let (_, offset, size) = tables.clone().find(|table| table.0 == *tag)?;
        read(offset, is_inside(offset, size).then_some(size as usize)?)
    };

    let variable = table(b"fvar").is_some_and(|bytes| {
        let fvar = Fvar::read(FontData::new(&bytes));
        fvar.and_then(|fvar| fvar.axes().map(|axes| axes.to_vec()))
            .is_ok_and(|axes| axes.iter().any(|axis| axis.axis_tag() == Tag::new(b"wght")))
    });
    let bytes = table(b"name")?;
    let names = family_names(Name::read(FontData::new(&bytes)).ok()?, variable);
    if names.is_empty() {
        return None;
    }
    let os2 = table(b"OS/2")?;
    let style = Os2::read(FontData::new(&os2)).ok()?.fs_selection();
    let whole = tables
        .clone()
        .all(|(_, offset, size)| is_inside(offset, size));
    Some(FontFile {
        path,
        names,
        variable,
        italic: style.contains(SelectionFlags::ITALIC),
        bold: style.contains(SelectionFlags::BOLD),
        whole,
    })
}

/// The first family name groups the four styles of static fonts. A variable
/// font may have the name of the family only in the second, which then comes
/// first. Of names in several languages, the English one does.
fn family_names(table: Name, variable: bool) -> Vec<String> {
    /// The number of American English on Windows.
    const ENGLISH: u16 = 0x409;
    let mut found: Vec<_> = table
        .name_record()
        .iter()
        .filter_map(|record| {
            let id = record.name_id();
            let is_typographic = variable && id == NameId::TYPOGRAPHIC_FAMILY_NAME;
            let is_family = id == NameId::FAMILY_NAME || is_typographic;
            if !is_family || !record.is_unicode() {
                return None;
            }
            let name = record.string(table.string_data()).ok()?.to_string();
            // `settings.txt` keeps no spaces around a value.
            let name = name.trim().to_owned();
            let order = (!is_typographic, record.language_id() != ENGLISH);
            Some((order, name)).filter(|(_, name)| !name.is_empty())
        })
        .collect();
    found.sort_by_key(|(order, _)| *order);
    found.into_iter().map(|(_, name)| name).collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::test_fonts::{AMARON, LITERATA, renamed, with_glyphs};
    use crate::text::{Face, Shaper};

    /// A folder with font files, deleted when dropped.
    struct Folder(PathBuf);

    impl Folder {
        fn new(files: &[(&str, &[u8])]) -> Self {
            static COUNT: AtomicUsize = AtomicUsize::new(0);
            let count = COUNT.fetch_add(1, Ordering::Relaxed);
            let name = format!("treader-fonts-{}-{count}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            for (name, bytes) in files {
                fs::write(folder.join(name), bytes).unwrap();
            }
            Folder(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    /// The width of a word in each style of the family called `name`.
    fn widths(name: &str, folder: &Path) -> [i32; 4] {
        let (families, family) = with_family(name, folder).unwrap();
        let mut shaper = Shaper::new(families, "en");
        [(false, 400), (true, 400), (false, 700), (true, 700)].map(|(italic, weight)| {
            let face = shaper.load(Face {
                family,
                italic,
                weight,
                optical_size: 11,
                small_caps: false,
            });
            shaper.word(face, "example").width
        })
    }

    fn error(name: &str, folder: &Path) -> String {
        with_family(name, folder).err().unwrap()
    }

    /// Amaron as an own family with the name Ownfnt, under file names that say
    /// nothing or the wrong thing.
    fn four() -> [(&'static str, Vec<u8>); 4] {
        let names = ["d.TTF", "Ownfnt-Regular.ttf", "a.ttf", "b.otf"];
        std::array::from_fn(|style| (names[style], renamed(AMARON[style], "Amaron", "Ownfnt")))
    }

    fn folder_of(files: &[(&str, Vec<u8>)]) -> Folder {
        let files: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (*n, &b[..])).collect();
        Folder::new(&files)
    }

    #[test]
    fn finds_four_static_fonts_by_what_they_say() {
        let folder = folder_of(&four());
        assert_eq!(widths("Ownfnt", &folder.0), widths("Amaron", &folder.0));
        let (families, family) = with_family("ownFNT", &folder.0).unwrap();
        assert_eq!((families.len(), family), (4, 3));
    }

    /// The file with the choices keeps no spaces around a value.
    #[test]
    fn a_family_name_has_no_spaces_around_it() {
        let files = AMARON.map(|font| renamed(font, "Amaron", "Ownfn "));
        let names = ["1.ttf", "2.ttf", "3.ttf", "4.ttf"];
        let files: Vec<_> = names.into_iter().zip(files).collect();
        assert!(with_family("Ownfn", &folder_of(&files).0).is_ok());
    }

    #[test]
    fn finds_two_variable_fonts() {
        let [upright, italic] = LITERATA.map(|font| renamed(font, "Literata", "Otherata"));
        // A static font of the family does not take their place.
        let regular = renamed(AMARON[0], "Amaron", "Others");
        let files = [("1.ttf", italic), ("2.ttf", upright), ("0.ttf", regular)];
        let folder = folder_of(&files);
        assert_eq!(widths("Otherata", &folder.0), widths("Literata", &folder.0));
    }

    /// Pages that were counted in the old font do not fit then.
    #[test]
    fn a_change_in_any_font_file_is_noticed() {
        let hash = |name: &str, files: &[(&str, Vec<u8>)]| {
            let (families, _) = with_family(name, &folder_of(files).0).unwrap();
            Shaper::new(families, "en").own_fonts()
        };
        let old = hash("Ownfnt", &four());
        assert_eq!(hash("Ownfnt", &four()), old);
        assert_eq!(hash("Amaron", &four()), 0);
        for file in 0..4 {
            let mut files = four();
            *files[file].1.last_mut().unwrap() ^= 1;
            assert_ne!(hash("Ownfnt", &files), old);
        }
    }

    #[test]
    fn a_built_in_family_is_not_read_again() {
        let (families, family) = with_family("source serif 4", Path::new("/none")).unwrap();
        assert_eq!((families.len(), family), (3, 2));
    }

    #[test]
    fn says_why_a_family_cannot_be_used() {
        let folder = folder_of(&four());
        assert!(error("Nothing", &folder.0).starts_with("no font of the family Nothing in "));
        assert!(error("Ownfnt", Path::new("/none")).starts_with("/none: "));

        let folder = folder_of(&four()[..3]);
        assert!(error("Ownfnt", &folder.0).starts_with("Ownfnt needs "));

        // A copy that was broken off.
        let mut files = four();
        let cut = files[2].1.len() - 100;
        files[2].1.truncate(cut);
        let folder = folder_of(&files);
        assert!(error("Ownfnt", &folder.0).ends_with("a.ttf is cut off"));
    }

    #[test]
    fn a_font_with_a_wrong_number_of_glyphs_is_broken() {
        // Too few for the widths that it has, or no number at all.
        for count in [None, Some(0), Some(30), Some(1000)] {
            let mut files = four();
            files[2].1 = with_glyphs(&files[2].1, count);
            let folder = folder_of(&files);
            let why = error("Ownfnt", &folder.0);
            assert!(why.ends_with("a.ttf is broken"), "{count:?}: {why}");
        }
    }

    #[test]
    fn lists_the_built_in_families_and_then_the_complete_own_ones() {
        let renamed_amaron = |to: &str, styles: usize| {
            let files = (0..styles).map(|style| {
                let name = format!("{to}-{style}.ttf");
                (name, renamed(AMARON[style], "Amaron", to))
            });
            files.collect::<Vec<_>>()
        };
        let [upright, italic] = LITERATA.map(|font| renamed(font, "Literata", "Variable"));
        let mut files = [
            renamed_amaron("Zfonts", 4),
            // One style is missing.
            renamed_amaron("Threes", 3),
            renamed_amaron("abcdef", 4),
            // A family of a built-in name cannot be chosen.
            renamed_amaron("AMARON", 4),
        ]
        .concat();
        files.push(("v.ttf".into(), upright));
        files.push(("v-italic.ttf".into(), italic));
        // Not a font, and a cut one, whose family is still listed.
        files.push(("note.txt".into(), b"no font".to_vec()));
        let cut = files[0].1.len() - 100;
        files[0].1.truncate(cut);
        let named: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (n.as_str(), &b[..])).collect();
        let folder = Folder::new(&named);
        // Fonts in folders inside it are not seen.
        let inner = folder.0.join("inner");
        fs::create_dir(&inner).unwrap();
        for (style, font) in AMARON.iter().enumerate() {
            let font = renamed(font, "Amaron", "Hidden");
            fs::write(inner.join(format!("{style}.ttf")), font).unwrap();
        }

        let expected = [
            "Amaron",
            "Literata",
            "Source Serif 4",
            "abcdef",
            "Variable",
            "Zfonts",
        ];
        assert_eq!(families(&folder.0), expected);
        for name in expected {
            let found = with_family(name, &folder.0);
            match name {
                "Zfonts" => assert!(found.err().unwrap().ends_with("is cut off")),
                _ => {
                    let (families, family) = found.unwrap();
                    assert_eq!(families[family].name, name);
                }
            }
        }
        // By the name in any case, and it keeps the one that the font gives.
        let (families, family) = with_family("VARIABLE", &folder.0).unwrap();
        assert_eq!(families[family].name, "Variable");
    }

    #[test]
    fn lists_only_the_built_in_families_without_a_folder() {
        let names = ["Amaron", "Literata", "Source Serif 4"];
        assert_eq!(families(Path::new("/none")), names);
    }

    #[test]
    fn what_is_no_font_is_passed_over() {
        // macOS leaves such a file beside each one that it copies.
        let apple = [&[0, 5, 0x16, 7][..], &[0; 100]].concat();
        let others = [("._a.ttf", apple), ("empty.ttf", Vec::new())];
        let folder = folder_of(&[&four()[..], &others].concat());
        assert_eq!(widths("Ownfnt", &folder.0), widths("Amaron", &folder.0));
    }
}
