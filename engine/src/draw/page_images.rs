//! Compares whole pages with approved images in `engine/page-images`.

use std::fs::{self, File};
use std::io::{BufReader, BufWriter};
use std::path::Path;

use super::*;
use crate::blocks::{Content, Section};
use crate::chapters::Chapter;
use crate::layout::{Layout, MainStyle};
use crate::light::Light;
use crate::places::Bookmark;
use crate::reader::{Place, Reader};
use crate::search::{Found, Match};
use crate::settings::{Margins, Settings};
use crate::test_epub::TestEpub;
use crate::test_fonts::{LITERATA, SOURCE_SERIF};
use crate::text::{Family, amaron, literata};
use crate::ui::found::{self, Bar};
use crate::ui::list::{self, List, Previews};
use crate::ui::menu::{self, Pages};
use crate::ui::pad::{self, Key, Pad};
use crate::ui::{Canvas, definition, keyboard, look, notice, progress};

const CSS: &str = "
    h2 { text-align: center }
    .caps { font-variant: small-caps }
    .c { text-align: center }
    hr { margin: 1em 4em }";

const STYLES: &str = "<h2>The Mill</h2>
    <p>The river ran <i>slowly</i> past the <b>old mill</b>, and
    <b><i>nobody</i></b> in the <span class='caps'>Village</span> could
    remember<sup>2</sup> a summer that had been so extraordinarily quiet.</p>";

const BOXES: &str = "<p>one line above</p><hr/><p>and one below</p><img src='a.png'/>";

fn settings() -> Settings {
    let mut settings = Settings {
        margins: Margins {
            top: 8,
            right: 16,
            bottom: 8,
            left: 16,
        },
        ..Settings::default()
    };
    settings.screen.width = 480;
    settings.screen.height = 500;
    settings
}

fn draw(family: Family, body: &str) -> GrayImage {
    draw_with(settings(), family, body, |_| None)
}

/// Draws the first page, with `read` giving the files of the pictures.
fn draw_with(
    settings: Settings,
    family: Family,
    body: &str,
    read: impl Fn(&str) -> Option<Vec<u8>>,
) -> GrayImage {
    let section = Section::from_html(CSS, body);
    draw_section(settings, vec![family], section, read)
}

fn draw_section(
    settings: Settings,
    families: Vec<Family>,
    mut section: Section,
    read: impl Fn(&str) -> Option<Vec<u8>>,
) -> GrayImage {
    for block in &mut section.blocks {
        if let Content::Image { path, size, .. } = &mut block.content {
            *size = read(path).and_then(|bytes| picture::size(&bytes));
        }
    }
    let main = MainStyle::of(&section.blocks);
    let mut layout = Layout::new(section, main, settings);
    let mut shaper = Shaper::new(families, "en");
    let page = layout.page_at(0, &mut shaper).unwrap();
    let page = layout.page(page, &mut shaper);
    let mut image = GrayImage::new(settings.screen);
    Painter::default().draw(&page, settings.thickness, &mut shaper, read, &mut image);
    image
}

/// Compares a page with the approved image. If they differ, it saves the new
/// one, for somebody to look at and to copy over the approved one.
fn check(name: &str, image: GrayImage) {
    let engine = Path::new(env!("CARGO_MANIFEST_DIR"));
    let approved = engine.join("page-images").join(name);
    if read_png(&approved).as_ref() == Some(&image) {
        return;
    }
    let folder = engine.with_file_name("target").join("page-images");
    fs::create_dir_all(&folder).unwrap();
    let new = folder.join(name);
    write_png(&new, &image);
    panic!("the page differs from {approved:?}, look at {new:?}");
}

/// None if there is no image yet.
fn read_png(path: &Path) -> Option<GrayImage> {
    let file = BufReader::new(File::open(path).ok()?);
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    Some(GrayImage {
        width: info.width as usize,
        height: info.height as usize,
        pixels,
    })
}

fn write_png(path: &Path, image: &GrayImage) {
    let file = BufWriter::new(File::create(path).unwrap());
    let mut encoder = png::Encoder::new(file, image.width as u32, image.height as u32);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&image.pixels).unwrap();
}

#[test]
fn styles_in_a_static_font() {
    check("amaron.png", draw(amaron(), STYLES));
}

#[test]
fn styles_in_a_variable_font() {
    check("literata.png", draw(literata(), STYLES));
}

/// A heading and text in two families of a book, each with one upright file, so
/// that the italic word is slanted.
#[test]
fn the_fonts_of_a_book() {
    let names = ["text".to_owned(), "title".to_owned()];
    let css = "h2 { text-align: center; font-family: title } p { font-family: text }";
    let body = "<h2>The Weir</h2><p>Below the weir the water ran <i>slowly</i> into
        the deep pool, where the miller kept a small boat.</p>";
    let section = Section::from_html_of_book(&names, css, body);
    let only = |file: &[u8]| {
        let file = Some(file.to_vec());
        Family::of_book([file, None, None, None]).unwrap()
    };
    let families = vec![amaron(), only(SOURCE_SERIF[0]), only(LITERATA[0])];
    let image = draw_section(settings(), families, section, |_| None);
    check("book-fonts.png", image);
}

#[test]
fn a_rule_and_an_image() {
    check("boxes.png", draw(amaron(), BOXES));
}

#[test]
fn the_progress_box_below_a_page() {
    let mut image = draw(amaron(), STYLES);
    let area = progress::area(&settings());
    progress::draw(&mut image, area, 0.4, &[0.1, 0.35, 0.7]);
    check("progress.png", image);
}

/// Draws a part of the UI over an image and compares that.
fn check_ui(name: &str, settings: Settings, mut image: GrayImage, draw: impl FnOnce(&mut Canvas)) {
    draw(&mut Canvas {
        image: &mut image,
        painter: &mut Painter::default(),
        shaper: &mut Shaper::new(vec![amaron()], "en"),
        settings,
    });
    check(name, image);
}

/// A page with its progress box, as wide as the Clara, which the panels are
/// made for.
fn page_below_a_panel(settings: Settings) -> GrayImage {
    let mut image = draw_with(settings, amaron(), STYLES, |_| None);
    let area = progress::area(&settings);
    progress::draw(&mut image, area, 69.0 / 520.0, &[0.1, 0.35, 0.7]);
    image
}

#[test]
fn the_menu_over_a_page() {
    let mut settings = settings();
    (settings.screen.width, settings.screen.height) = (1072, 640);
    let mut info = menu::Info {
        chapter: "In which the miller, his daughter and a stranger from over the \
                  hills talk about the river until late in the night"
            .into(),
        pages_left: Some(47),
        pages: Pages::Counted(69, 520),
        percent: 13,
        minutes: 65,
        can_go_back: false,
        has_contents: true,
        is_refused: false,
    };
    for (name, can_go_back) in [("menu.png", false), ("menu-back.png", true)] {
        info.can_go_back = can_go_back;
        let page = page_below_a_panel(settings);
        check_ui(name, settings, page, |canvas| menu::draw(&info, canvas));
    }
}

#[test]
fn the_notice_of_a_light_over_a_page() {
    let mut settings = settings();
    settings.screen.width = 1072;
    let page = page_below_a_panel(settings);
    check_ui("notice.png", settings, page, |canvas| {
        notice::draw(Light::Brightness, 45, canvas);
    });
}

#[test]
fn the_panels_for_the_look_over_a_page() {
    let settings = Settings::default();
    let text = |unreadable: Option<&str>| look::Info::Text {
        font: "Source Serif 4".into(),
        unreadable: unreadable.map(String::from),
    };
    for (name, info) in [
        ("text-panel.png", text(None)),
        ("text-panel-message.png", text(Some("KF Bitter"))),
        ("layout-panel.png", look::Info::Layout),
    ] {
        let page = page_below_a_panel(settings);
        check_ui(name, settings, page, |canvas| look::draw(&info, canvas));
    }
}

#[test]
fn the_layout_panel_without_a_box_and_with_wide_margins() {
    let settings = Settings {
        margins: Margins::around(80),
        strip: 0,
        justify: true,
        hyphenate: false,
        turns_per_flash: 1,
        ..Settings::default()
    };
    let page = draw_with(settings, amaron(), STYLES, |_| None);
    check_ui("layout-panel-no-box.png", settings, page, |canvas| {
        look::draw(&look::Info::Layout, canvas);
    });
}

#[test]
fn the_font_list() {
    let mut names: Vec<String> = ["Amaron", "Literata", "Source Serif 4"]
        .map(String::from)
        .into();
    names.extend((1..=12).map(|number| format!("Own family {number}")));
    let settings = Settings::default();
    let mut previews = Previews::new(Path::new(""));
    let list = List::fonts(&names, 0, "Source Serif 4", &mut previews, settings);
    let image = GrayImage::new(settings.screen);
    check_ui("fonts.png", settings, image, |canvas| {
        list::draw(&list, canvas);
    });
}

#[test]
fn the_number_pad() {
    let settings = Settings::default();
    let mut pad = Pad::new(4168);
    for digit in [6, 2, 0, 5] {
        pad.press(Key::Digit(digit));
    }
    pad.go();
    let image = GrayImage::new(settings.screen);
    check_ui("pad.png", settings, image, |canvas| pad::draw(&pad, canvas));
}

#[test]
fn the_keyboard() {
    for (name, settings, words) in [
        ("keyboard.png", Settings::default(), "the mill in 1984"),
        // More than the line has room for, so that its end is shown.
        (
            "keyboard-narrow.png",
            narrow(),
            "the river ran slowly past the old mill in the summer",
        ),
    ] {
        let mut keyboard = keyboard::tests::typed(words);
        keyboard.refuse();
        let page = page_below_a_panel(settings);
        check_ui(name, settings, page, |canvas| {
            keyboard::draw(&keyboard, canvas);
        });
    }
}

#[test]
fn the_list_of_matches() {
    let words = [
        "The river ran slowly past the old mill",
        "\u{2026}what the miller\u{2019}s daughter found below the weir in autumn",
        "\u{2026}and the Mill was quiet.",
    ];
    let matches = |count: usize| {
        let words = words.iter().cycle().take(count).enumerate();
        words.map(|(number, words)| Match {
            place: Place::new(number, 0),
            block: 0,
            range: 0..4,
            words: (*words).into(),
        })
    };
    let about = |place: Place| {
        let chapter = [
            "The Mill",
            "The Stranger and the return of the old ferryman",
        ];
        (
            Some(place.item * 47 + 1),
            Some(chapter[place.item % 2].into()),
        )
    };
    for (name, settings, count, is_similar) in [
        ("matches.png", Settings::default(), 100, false),
        ("matches-narrow.png", narrow(), 20, true),
    ] {
        let found = Found {
            matches: matches(count).collect(),
            is_similar,
            is_cut: count == 100,
        };
        let list = List::matches(&found, 0, Some(2), about);
        let image = GrayImage::new(settings.screen);
        check_ui(name, settings, image, |canvas| list::draw(&list, canvas));
    }
}

/// The bar below a match and, on a narrow screen, above one that is at the end
/// of its page.
#[test]
fn a_match_on_its_page() {
    let paragraph = "<p>The river ran slowly past the old mill, and nobody in the
        village could remember a summer that had been so quiet.</p>";
    let file = format!("<html><body>{}</body></html>", paragraph.repeat(20));
    let epub = TestEpub::files(&[&file]);
    for (name, settings, number) in [
        ("found.png", Settings::default(), 2),
        ("found-narrow.png", narrow(), 7),
    ] {
        let mut reader = Reader::open(&epub.path, Place::default(), settings).unwrap();
        let found = reader.search("past the old mill and nobody").unwrap();
        let marked = reader.areas_of(&found.matches[number]);
        assert!(!marked.is_empty());
        let bar = Bar {
            number,
            count: found.matches.len(),
            is_similar: false,
            is_cut: false,
            marked,
        };
        reader.draw();
        let image = reader.draw_over_page(|canvas| found::draw(&bar, canvas));
        check(name, image);
    }
}

#[test]
fn the_contents() {
    contents_over_a_screen("contents.png", Settings::default());
}

/// The settings for the PocketBook Q, whose screen is narrow.
fn narrow() -> Settings {
    let mut settings = Settings::default();
    settings.screen.width = 788;
    settings.screen.height = 1576;
    settings
}

#[test]
fn the_contents_on_a_narrow_screen() {
    contents_over_a_screen("contents-narrow.png", narrow());
}

#[test]
fn the_bookmarks() {
    let bookmark = |(item, words): (usize, &str)| Bookmark {
        place: Place::new(item, 0),
        words: words.into(),
    };
    let set = [
        "The river ran slowly past the old mill, and nobody in the village",
        "A summer that had been so quiet",
    ];
    let set: Vec<_> = set.into_iter().enumerate().map(bookmark).collect();
    let about = |place: Place| (Some(place.item * 97 + 1), Some("The Mill".into()));
    for (name, settings, bookmarks) in [
        ("bookmarks.png", Settings::default(), &set[..]),
        ("bookmarks-none.png", Settings::default(), &[]),
        ("bookmarks-none-narrow.png", narrow(), &[]),
    ] {
        let list = List::bookmarks(bookmarks, 0, true, about);
        let image = GrayImage::new(settings.screen);
        check_ui(name, settings, image, |canvas| list::draw(&list, canvas));
    }
}

#[test]
fn the_menu_on_a_narrow_screen() {
    let settings = narrow();
    let info = menu::Info {
        chapter: "The Mill".into(),
        pages_left: Some(47),
        pages: Pages::Counted(69, 520),
        percent: 13,
        minutes: 65,
        can_go_back: true,
        has_contents: true,
        is_refused: false,
    };
    let page = page_below_a_panel(settings);
    check_ui("menu-narrow.png", settings, page, |canvas| {
        menu::draw(&info, canvas);
    });
}

#[test]
fn the_tabs_of_the_settings_on_a_narrow_screen() {
    let settings = narrow();
    let text = look::Info::Text {
        font: "Source Serif 4".into(),
        unreadable: None,
    };
    for (name, info) in [
        ("text-panel-narrow.png", text),
        ("layout-panel-narrow.png", look::Info::Layout),
    ] {
        let page = page_below_a_panel(settings);
        check_ui(name, settings, page, |canvas| look::draw(&info, canvas));
    }
}

#[test]
fn a_definition_over_a_page() {
    let (_epub, mut reader) = definition::tests::reader(Settings::default());
    let text = definition::tests::definition(&mut reader, 2, 0);
    let image = reader.draw_over_page(|canvas| definition::draw(&text, canvas));
    check("definition.png", image);
}

#[test]
fn the_second_part_of_a_long_definition_on_a_narrow_screen() {
    let (_epub, mut reader) = definition::tests::reader(narrow());
    let text = definition::tests::definition(&mut reader, 30, 1);
    let image = reader.draw_over_page(|canvas| definition::draw(&text, canvas));
    check("definition-narrow.png", image);
}

fn contents_over_a_screen(name: &str, settings: Settings) {
    let titles = [
        ("Part One", 0),
        ("The Mill", 1),
        ("The River", 1),
        (
            "What the miller's daughter found below the weir in the autumn",
            2,
        ),
        ("", 2),
        ("The Village", 1),
        ("Part Two", 0),
        (
            "The Stranger and the unexpected return of the old ferryman",
            0,
        ),
    ];
    let chapter = |(item, (title, level)): (usize, (&str, u8))| Chapter {
        title: title.into(),
        level,
        place: Place::new(item, 0),
    };
    let chapters: Vec<_> = titles
        .into_iter()
        .cycle()
        .take(20)
        .enumerate()
        .map(chapter)
        .collect();
    let page_of = |chapter: &Chapter| Some(chapter.place.item * 97 + 1);
    let contents = List::contents(&chapters, 0, Some(3), page_of);
    let image = GrayImage::new(settings.screen);
    check_ui(name, settings, image, |canvas| {
        list::draw(&contents, canvas);
    });
}

/// The grays from black to white, crossed by a thin line.
fn ramp() -> Vec<u8> {
    let (width, height) = (128, 40);
    let pixels: Vec<u8> = (0..height)
        .flat_map(|y| {
            (0..width).map(move |x| match x / 3 == y {
                true => 0,
                false => (x * 255 / (width - 1)) as u8,
            })
        })
        .collect();
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Grayscale);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();
    bytes
}

#[test]
fn a_picture_and_its_caption() {
    let body = "<p>The mill as it was.</p><p><img src='a.png' width='400'/></p>
        <p class='c'>All grays, from black to white</p>";
    let ramp = ramp();
    let read = move |_: &str| Some(ramp.clone());
    check("picture.png", draw_with(settings(), amaron(), body, read));
}
