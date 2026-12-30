//! What the user chooses for all books, and the file that keeps it, with one
//! named value on each line, such as `size pt = 9`.

use std::io::{self, ErrorKind};
use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::{fs, iter};

use crate::places::write_file;
use crate::settings::{Margins, Settings};
use crate::text::{Family, built_in, with_family};
use crate::ui::progress;

/// The name of the font in the file.
const FONT: &str = "font";
/// The font without a choice, which is the first built-in one.
const DEFAULT_FONT: &str = "Amaron";

/// A number of the settings that the user steps down and up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// The text size, counted in half points here and in whole pixels in the
    /// [`Settings`]. A point is 1/72 inch, as in Kobalt, so 9 is 38 pixels at
    /// 300 dpi.
    Size,
    Thickness,
    LineSpacing,
    /// The one of the sides, see [`Margins::around`].
    Margins,
    /// The turns of a page from one flash to the next.
    Refresh,
}

impl Setting {
    const ALL: [Setting; 5] = [
        Setting::Size,
        Setting::Thickness,
        Setting::LineSpacing,
        Setting::Margins,
        Setting::Refresh,
    ];

    /// The name in the file.
    fn name(self) -> &'static str {
        match self {
            // Not "size", which older versions kept in pixels.
            Setting::Size => "size pt",
            Setting::Thickness => "thickness",
            Setting::LineSpacing => "line spacing",
            Setting::Margins => "margins",
            Setting::Refresh => "full refresh",
        }
    }

    /// The lowest and highest value, and one step. With line spacing below
    /// 110 percent, the lines of many pages touch, which the user accepts.
    fn range(self) -> (RangeInclusive<u16>, u16) {
        match self {
            // 6 to 17 pt.
            Setting::Size => (12..=34, 1),
            Setting::Thickness => (0..=6, 1),
            Setting::LineSpacing => (90..=170, 5),
            Setting::Margins => (16..=80, 8),
            Setting::Refresh => (1..=20, 1),
        }
    }

    pub fn value(self, settings: &Settings) -> u16 {
        match self {
            // The nearest half point, of 1/144 inch.
            Setting::Size => {
                let dpi = u32::from(settings.screen.dpi);
                ((u32::from(settings.size) * 144 + dpi / 2) / dpi) as u16
            }
            Setting::Thickness => settings.thickness.into(),
            Setting::LineSpacing => settings.line_spacing,
            Setting::Margins => settings.margins.left,
            Setting::Refresh => settings.turns_per_flash,
        }
    }

    /// The value must be in the range.
    fn set(self, settings: &mut Settings, value: u16) {
        match self {
            Setting::Size => {
                let dpi = u32::from(settings.screen.dpi);
                settings.size = ((u32::from(value) * dpi + 72) / 144) as u16;
            }
            Setting::Thickness => settings.thickness = value as u8,
            Setting::LineSpacing => settings.line_spacing = value,
            Setting::Margins => settings.margins = Margins::around(value),
            Setting::Refresh => settings.turns_per_flash = value,
        }
    }

    /// A value as the file and the panel write it: the size in points.
    pub fn shown(self, value: u16) -> String {
        match self {
            Setting::Size => (f32::from(value) / 2.0).to_string(),
            _ => value.to_string(),
        }
    }

    /// The value that the file writes so, if it is one.
    fn parse(self, text: &str) -> Option<u16> {
        match self {
            // Only whole and half points, so that writing changes no size.
            Setting::Size => {
                let halves = text.parse::<f32>().ok()? * 2.0;
                (halves.fract() == 0.0).then_some(halves as u16)
            }
            _ => text.parse().ok(),
        }
    }

    /// Goes one step down or up, but not past an end of the range. Returns
    /// false if nothing changed.
    pub fn step(self, settings: &mut Settings, up: bool) -> bool {
        let (range, step) = self.range();
        let value = self.value(settings);
        let next = match up {
            true => value.saturating_add(step),
            false => value.saturating_sub(step),
        };
        let next = next.clamp(*range.start(), *range.end());
        if next == value {
            return false;
        }
        self.set(settings, next);
        true
    }
}

/// A setting with two values, which a button changes to the other one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    Justify,
    Hyphenate,
    /// The progress box below the text.
    Progress,
}

impl Switch {
    pub const ALL: [Switch; 3] = [Switch::Justify, Switch::Hyphenate, Switch::Progress];

    /// The name in the file.
    fn name(self) -> &'static str {
        match self {
            Switch::Justify => "alignment",
            Switch::Hyphenate => "hyphenation",
            Switch::Progress => "progress box",
        }
    }

    /// The values in the file, the one for off first.
    fn values(self) -> [&'static str; 2] {
        match self {
            Switch::Justify => ["left", "justified"],
            Switch::Hyphenate | Switch::Progress => ["off", "on"],
        }
    }

    pub fn is_on(self, settings: &Settings) -> bool {
        match self {
            Switch::Justify => settings.justify,
            Switch::Hyphenate => settings.hyphenate,
            Switch::Progress => settings.strip > 0,
        }
    }

    fn set(self, settings: &mut Settings, is_on: bool) {
        match self {
            Switch::Justify => settings.justify = is_on,
            Switch::Hyphenate => settings.hyphenate = is_on,
            Switch::Progress => settings.strip = if is_on { progress::STRIP } else { 0 },
        }
    }

    pub fn flip(self, settings: &mut Settings) {
        self.set(settings, !self.is_on(settings));
    }
}

/// The user's font, and where all that the user chooses is kept. All else is
/// in the [`Settings`].
pub struct Choices {
    /// The file.
    pub file: PathBuf,
    /// The folder with the user's own fonts.
    pub fonts: PathBuf,
    /// The family that the user chose. Another is shown if it cannot be read.
    pub font: String,
}

impl Choices {
    /// Reads the file into the settings, where a missing, unknown or impossible
    /// value leaves the one that is there. Also returns the families to shape
    /// with, and why the chosen one is not among them if it cannot be used.
    /// Then the settings name the first one.
    pub fn load(
        file: PathBuf,
        fonts: PathBuf,
        settings: &mut Settings,
    ) -> (Self, Vec<Family>, Option<String>) {
        let (text, mut problem) = match fs::read(&file) {
            // Some editors on a PC write bytes that are no text here, and they
            // damage only their own line.
            Ok(bytes) => (String::from_utf8_lossy(&bytes).into_owned(), None),
            Err(error) if error.kind() == ErrorKind::NotFound => (String::new(), None),
            Err(error) => (String::new(), Some(error.to_string())),
        };
        let font = read(&text, settings).unwrap_or(DEFAULT_FONT).to_owned();
        let families = match with_family(&font, &fonts) {
            Ok((families, family)) => {
                settings.family = family;
                families
            }
            Err(why) => {
                problem = Some(why);
                settings.family = 0;
                built_in()
            }
        };
        let choices = Choices { file, fonts, font };
        (choices, families, problem)
    }

    /// Writes the font and what the user can change of the settings.
    pub fn write(&self, settings: Settings) -> io::Result<()> {
        let font = format!("{FONT} = {}\n", self.font);
        let numbers = Setting::ALL.map(|setting| {
            let value = setting.shown(setting.value(&settings));
            format!("{} = {value}\n", setting.name())
        });
        let switches = Switch::ALL.map(|switch| {
            let value = switch.values()[usize::from(switch.is_on(&settings))];
            format!("{} = {value}\n", switch.name())
        });
        let text: String = iter::once(font).chain(numbers).chain(switches).collect();
        write_file(&self.file, text.as_bytes())
    }
}

/// Puts the values of a file into the settings, and returns the font that it
/// names.
fn read<'a>(text: &'a str, settings: &mut Settings) -> Option<&'a str> {
    let mut font = None;
    // Some editors on a PC start a file with a byte order mark.
    for line in text.trim_start_matches('\u{feff}').lines() {
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let (name, value) = (name.trim(), value.trim());
        if name.eq_ignore_ascii_case(FONT) && !value.is_empty() {
            font = Some(value);
        }
        for setting in Setting::ALL {
            let number = setting.parse(value);
            if name.eq_ignore_ascii_case(setting.name())
                && let Some(number) = number.filter(|number| setting.range().0.contains(number))
            {
                setting.set(settings, number);
            }
        }
        for switch in Switch::ALL {
            let mut values = switch.values().into_iter();
            if name.eq_ignore_ascii_case(switch.name())
                && let Some(place) = values.position(|known| value.eq_ignore_ascii_case(known))
            {
                switch.set(settings, place == 1);
            }
        }
    }
    font
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn read_new(text: &str) -> (Option<&str>, u16, u16) {
        let mut settings = Settings::default();
        let font = read(text, &mut settings);
        (font, settings.size, settings.line_spacing)
    }

    #[test]
    fn reads_named_values_in_any_order_and_case() {
        let text = "\u{feff}Line Spacing=140\r\n  SIZE PT   =  10.5 \r\nfont = KF Bitter\r\n";
        assert_eq!(read_new(text), (Some("KF Bitter"), 44, 140));
        assert_eq!(read_new("size pt = 9.5"), (None, 40, 125));
    }

    #[test]
    fn a_wrong_value_gives_the_default_for_that_value_only() {
        let wrong = [
            "", "5.5", "17.5", "9.25", "large", "9 pt", "-9", "nan", "inf", "70000",
        ];
        for size in wrong {
            let text = format!("size pt = {size}\nline spacing = 150\nfont = Literata");
            assert_eq!(read_new(&text), (Some("Literata"), 38, 150), "{size}");
        }
        for spacing in ["", "89", "171", "150%"] {
            let text = format!("size pt = 10.5\nline spacing = {spacing}\nfont =  ");
            assert_eq!(read_new(&text), (None, 44, 125), "{spacing}");
        }
        assert_eq!(read_new("Literata\n44\nmargin = 40\n\n="), (None, 38, 125));
    }

    #[test]
    fn a_size_in_pixels_from_an_older_version_is_ignored() {
        assert_eq!(read_new("size = 44"), (None, 38, 125));
        assert_eq!(read_new("size = 9"), (None, 38, 125));
    }

    #[test]
    fn a_size_in_points_has_the_pixels_of_the_screen() {
        for (dpi, points, pixels) in [
            (300, "6", 25),
            (300, "8.5", 35),
            (300, "9", 38),
            (300, "17", 71),
            (212, "9", 27),
        ] {
            let mut settings = Settings::default();
            settings.screen.dpi = dpi;
            read(&format!("size pt = {points}"), &mut settings);
            assert_eq!(settings.size, pixels, "{points} pt at {dpi} dpi");
            let size = Setting::Size;
            assert_eq!(size.shown(size.value(&settings)), points);
        }
    }

    /// Settings with all that the user can change different from the defaults.
    fn changed() -> Settings {
        Settings {
            size: 46,
            thickness: 3,
            line_spacing: 145,
            margins: Margins::around(40),
            turns_per_flash: 1,
            justify: true,
            hyphenate: false,
            strip: 0,
            ..Settings::default()
        }
    }

    #[test]
    fn reads_every_value_of_the_panels() {
        let text = "size pt = 11\nThickness = 3\nline spacing = 145\nmargins = 40\n\
            full refresh = 1\nalignment = Justified\nHYPHENATION = off\nprogress box = Off";
        let mut settings = Settings::default();
        read(text, &mut settings);
        assert_eq!(settings, changed());
        // And back.
        let text = "alignment = left\nhyphenation = ON\nprogress box = on";
        read(text, &mut settings);
        assert_eq!(
            (settings.justify, settings.hyphenate, settings.strip),
            (false, true, progress::STRIP)
        );
    }

    #[test]
    fn a_wrong_line_of_the_layout_leaves_that_value() {
        let wrong = [
            ("thickness", "7"),
            ("thickness", "-1"),
            ("margins", "15"),
            ("margins", "81"),
            ("margins", "24 px"),
            ("full refresh", "0"),
            ("full refresh", "21"),
            ("alignment", "center"),
            ("alignment", "on"),
            ("hyphenation", ""),
            ("progress box", "1"),
        ];
        for (name, value) in wrong {
            let mut settings = changed();
            read(&format!("{name} = {value}\nsize pt = 10.5"), &mut settings);
            let expected = Settings {
                size: 44,
                ..changed()
            };
            assert_eq!(settings, expected, "{name} = {value}");
        }
    }

    #[test]
    fn a_file_with_three_lines_leaves_all_else() {
        let mut settings = Settings::default();
        let font = read(
            "font = Literata\nsize pt = 10.5\nline spacing = 130\n",
            &mut settings,
        );
        let expected = Settings {
            size: 44,
            line_spacing: 130,
            ..Settings::default()
        };
        assert_eq!((font, settings), (Some("Literata"), expected));
    }

    #[test]
    fn steps_up_and_down_and_stops_at_the_ends() {
        let cases = [
            // In half points: 6 to 17 pt.
            (Setting::Size, 12, 34, 1),
            (Setting::Thickness, 0, 6, 1),
            (Setting::LineSpacing, 90, 170, 5),
            (Setting::Margins, 16, 80, 8),
            (Setting::Refresh, 1, 20, 1),
        ];
        for (setting, lowest, highest, step) in cases {
            for (up, end) in [(true, highest), (false, lowest)] {
                let mut settings = Settings::default();
                let start = setting.value(&settings);
                assert!(setting.step(&mut settings, up));
                assert_eq!(setting.value(&settings).abs_diff(start), step);
                while setting.step(&mut settings, up) {}
                assert_eq!(setting.value(&settings), end);
            }
        }
        // Half a point is about two pixels.
        let mut settings = Settings::default();
        let sizes = [true, true, false, false, false].map(|up| {
            Setting::Size.step(&mut settings, up);
            settings.size
        });
        assert_eq!(sizes, [40, 42, 40, 38, 35]);
    }

    #[test]
    fn margins_are_half_as_wide_at_the_top_and_bottom() {
        let mut settings = Settings::default();
        assert!(Setting::Margins.step(&mut settings, true));
        let margins = Margins {
            top: 16,
            right: 32,
            bottom: 16,
            left: 32,
        };
        assert_eq!(settings.margins, margins);
    }

    #[test]
    fn a_switch_goes_to_and_fro() {
        for switch in Switch::ALL {
            let mut settings = Settings::default();
            let is_on = switch.is_on(&settings);
            switch.flip(&mut settings);
            assert_ne!(switch.is_on(&settings), is_on);
            switch.flip(&mut settings);
            assert_eq!(settings, Settings::default());
        }
        // The box takes its room from the text.
        let mut settings = Settings::default();
        Switch::Progress.flip(&mut settings);
        assert_eq!(settings.strip, 0);
        assert!(settings.text_height() > Settings::default().text_height());
    }

    /// A file in the temporary folder, deleted when dropped.
    struct File(PathBuf);

    impl File {
        fn new(name: &str) -> Self {
            let name = format!("treader-choices-{name}-{}.txt", std::process::id());
            File(std::env::temp_dir().join(name))
        }

        fn load(&self, settings: &mut Settings) -> (Choices, usize, Option<String>) {
            let (choices, families, problem) =
                Choices::load(self.0.clone(), PathBuf::from("/none"), settings);
            (choices, families.len(), problem)
        }
    }

    impl Drop for File {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn writes_what_it_reads() {
        let file = File::new("write");
        let choices = Choices {
            file: file.0.clone(),
            fonts: PathBuf::new(),
            font: "Source Serif 4".into(),
        };
        choices.write(changed()).unwrap();
        assert_eq!(
            fs::read_to_string(&file.0).unwrap(),
            "font = Source Serif 4\nsize pt = 11\nthickness = 3\nline spacing = 145\n\
             margins = 40\nfull refresh = 1\nalignment = justified\nhyphenation = off\n\
             progress box = off\n"
        );
        let mut settings = Settings::default();
        let (read, families, problem) = file.load(&mut settings);
        assert_eq!(
            (read.font.as_str(), families, problem),
            ("Source Serif 4", 3, None)
        );
        let expected = Settings {
            family: 2,
            ..changed()
        };
        assert_eq!(settings, expected);
    }

    #[test]
    fn without_a_file_all_is_the_default() {
        let mut settings = Settings::default();
        let (choices, families, problem) = File::new("none").load(&mut settings);
        assert_eq!(
            (choices.font.as_str(), families, problem),
            ("Amaron", 3, None)
        );
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn a_family_that_cannot_be_read_gives_amaron_and_keeps_its_name() {
        let file = File::new("comic");
        fs::write(&file.0, "font = Comic\nsize pt = 10.5").unwrap();
        let mut settings = Settings::default();
        let (choices, families, problem) = file.load(&mut settings);
        assert_eq!((choices.font.as_str(), families), ("Comic", 3));
        assert!(problem.unwrap().starts_with("/none: "));
        assert_eq!((settings.family, settings.size), (0, 44));
    }

    #[test]
    fn a_byte_that_is_no_text_leaves_the_other_lines() {
        let file = File::new("latin");
        // An "é" as Latin-1 has it.
        let bytes = b"font = Literata\n# caf\xe9\nsize pt = 12\n";
        fs::write(&file.0, bytes).unwrap();
        let mut settings = Settings::default();
        let (choices, _, problem) = file.load(&mut settings);
        assert_eq!((choices.font.as_str(), problem), ("Literata", None));
        assert_eq!(Setting::Size.shown(Setting::Size.value(&settings)), "12");
    }

    #[test]
    fn says_why_the_file_cannot_be_read() {
        // A folder is no file.
        let folder = std::env::temp_dir();
        let mut settings = Settings::default();
        let (.., problem) = Choices::load(folder, Path::new("").into(), &mut settings);
        assert!(problem.is_some());
        assert_eq!(settings, Settings::default());
    }
}
