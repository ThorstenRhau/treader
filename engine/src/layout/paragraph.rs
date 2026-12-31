//! One paragraph: its shaped words, where its lines break, and the place of
//! each glyph.

use std::borrow::Cow;
use std::ops::Range;
use std::rc::Rc;

use super::decorations::{Font, Rules};
use super::lines::{Point, Shape, Spread};
use super::links::Span;
use super::look::{Look, ParagraphStyle};
use super::words::Part;
use super::{Area, Glyph, GlyphRun, PIXEL, Quality, Unit};
use crate::blocks::{Marker, Text};
use crate::settings::Margins;
use crate::style::{Align, Raise, TextStyle};
use crate::text::{Gap, Ink, Metrics, Shaper, Word, words};

/// The size of small capitals made from capitals, in percent.
const SMALL_CAPS_SIZE: i32 = 80;

/// The space after a list mark, in percent of its text size.
const MARKER_GAP: i32 = 40;

/// How far raised and lowered text moves, in percent of its own size.
const SUPERSCRIPT_RAISE: i32 = 40;
const SUBSCRIPT_DROP: i32 = 20;

/// How many lines a drop cap is high, for each time that its size in the book
/// is the one of the text.
const CAP_LINES: f32 = 0.75;

/// The space between a drop cap and the text, in percent of the text size.
const CAP_GAP: i32 = 20;

pub struct Paragraph {
    /// The face of each run of the text.
    faces: Vec<usize>,
    cap: Option<Cap>,
    /// Known when the lines are broken.
    cap_fit: Option<CapFit>,
    /// The size in the book of most of the text, which takes a walk over all
    /// runs.
    main_size: f32,
    /// The text without the drop cap.
    pieces: Vec<Piece>,
    pub lines: Vec<Line>,
}

/// What a paragraph needs to know for breaking and placing its lines. The text
/// is not blank.
pub struct Context<'a> {
    pub text: &'a Text,
    pub look: &'a Look,
    pub style: ParagraphStyle,
}

/// A word, or the part of one that has a single style.
struct Piece {
    word: Rc<Word>,
    start: u32,
    end: u32,
    run: u16,
    /// The text is shown in capitals in place of small capitals.
    is_small: bool,
    gap: Gap,
    /// The width with the hyphen, if `gap` is [`Gap::Hyphen`].
    hyphenated: i32,
    /// What the next piece moves by when it is on the same line.
    kern: i32,
}

/// A drop cap: a large letter that stands beside the first lines.
struct Cap {
    word: Rc<Word>,
    ink: Ink,
}

/// The size of a drop cap. The top of the letter is level with the capitals of
/// the first line, and it stands on the baseline of the last one.
#[derive(Clone, Copy)]
struct CapFit {
    scale: Scale,
    /// The number of lines that the letter is high.
    height: usize,
    /// The number of lines beside it. A letter such as Q can reach so far
    /// below its last line that the next one has to leave room too.
    lines: usize,
    /// From the start of the lines to the origin of the letter.
    x: Unit,
    /// How much of these lines the letter takes, with the space after it.
    width: Unit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    start: Place,
    /// The first place that is not on the line.
    end: Place,
    /// A hyphen is added at the end.
    pub hyphen: bool,
    /// The last line before a forced break or the end of the paragraph.
    pub is_last: bool,
}

/// A byte offset in one of the pieces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Place {
    piece: u32,
    offset: u32,
}

/// Where the inside of a piece may be broken.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Split {
    Nowhere,
    AtHyphens,
    /// Only for text that would not fit on a line.
    Anywhere,
}

/// Turns font units into layout units for one size of a font.
#[derive(Clone, Copy)]
struct Scale {
    size: Unit,
    /// Has 16 bits after the point.
    factor: i64,
}

/// How large the text of a run is.
struct RunScale {
    /// Of the run's own face.
    metrics: Metrics,
    size: Unit,
    /// Of the capitals that stand in for small ones.
    small_size: Unit,
}

/// The part of a piece that is on a line.
struct Fragment {
    word: Rc<Word>,
    run: usize,
    scale: Scale,
    /// The kerning with the next fragment.
    kern: Unit,
    /// The width of the space after it.
    space: Unit,
    /// The bytes of the text that it shows.
    text: Range<usize>,
}

/// The parts of a line and how they are spaced.
struct FilledLine {
    fragments: Vec<Fragment>,
    /// From the left edge of the text area to the first glyph.
    x: Unit,
    /// The normal width of all spaces together.
    spaces: Unit,
    spread: Spread,
    is_too_wide: bool,
}

impl Paragraph {
    /// Shapes the text. The lines are not broken yet.
    pub fn new(context: &Context, shaper: &mut Shaper) -> Self {
        let text = context.text;
        let faces = load_faces(context, shaper);
        let mut paragraph = Paragraph {
            cap: (text.cap > 0).then(|| Cap::new(text, &faces, shaper)),
            cap_fit: None,
            faces,
            main_size: text.main_size(),
            pieces: Vec::new(),
            lines: Vec::new(),
        };
        let start = context.text_start();
        let mut run = 0;
        for (range, gap) in words(&text.text[start..]) {
            let range = range.start + start..range.end + start;
            while run + 1 < text.runs.len() && text.runs[run].range.end <= range.start {
                run += 1;
            }
            let last = last_alike(text, &paragraph.faces, run);
            let has_one_style = range.end <= text.runs[last].range.end
                && !paragraph.imitates_small_caps(text, run, shaper);
            if has_one_style || range.is_empty() {
                let word = shaper.word(paragraph.faces[run], &text.text[range.clone()]);
                paragraph.pieces.push(Piece {
                    word,
                    start: range.start as u32,
                    end: range.end as u32,
                    run: run as u16,
                    is_small: false,
                    gap,
                    hyphenated: 0,
                    kern: 0,
                });
            } else {
                paragraph.add_mixed_word(text, range, gap, run, shaper);
            }
        }
        paragraph.kern_breaks(text, shaper);
        paragraph
    }

    /// A line may break after a hyphen, dash or ellipsis, so the text there is
    /// two pieces. When they share a line, they are kerned as one word, unless
    /// they differ in face or size.
    fn kern_breaks(&mut self, text: &Text, shaper: &mut Shaper) {
        for next in 1..self.pieces.len() {
            let [before, after] = [&self.pieces[next - 1], &self.pieces[next]];
            let face_and_size = |piece: &Piece| {
                let style = text.runs[piece.run as usize].style;
                (piece.word.face, style.size, piece.is_small)
            };
            // A zero-width space lies between its two pieces, which stay apart.
            let meet = before.gap == Gap::Break && before.end == after.start;
            if meet && face_and_size(before) == face_and_size(after) {
                let both = &text.text[before.start as usize..after.end as usize];
                let word = shaper.shape(before.word.face, &shown_text(both, before.is_small), &[]);
                let kern = word.width - before.word.width - after.word.width;
                self.pieces[next - 1].kern = kern;
            }
        }
    }

    /// Whether the font lacks the small capitals that a run asks for.
    fn imitates_small_caps(&self, text: &Text, run: usize, shaper: &Shaper) -> bool {
        text.runs[run].style.small_caps && !shaper.metrics(self.faces[run]).has_small_caps
    }

    /// Adds a word that has several styles as several pieces. It is
    /// hyphenated as one word, and each part keeps its style.
    fn add_mixed_word(
        &mut self,
        text: &Text,
        word: Range<usize>,
        gap: Gap,
        first_run: usize,
        shaper: &mut Shaper,
    ) {
        let hyphens = shaper.hyphens(&text.text[word.clone()]);
        let mut next = first_run;
        while let Some(run) = text.runs.get(next) {
            let (index, last) = (next, last_alike(text, &self.faces, next));
            next = last + 1;
            let part = run.range.start.max(word.start)..text.runs[last].range.end.min(word.end);
            if part.is_empty() {
                break;
            }
            let splits_case = self.imitates_small_caps(text, index, shaper);
            for (part, is_small) in split_case(&text.text, part, splits_case) {
                let (start, end) = (part.start - word.start, part.end - word.start);
                let inside: Vec<usize> = hyphens
                    .iter()
                    .filter(|&&at| at > start && at < end)
                    .map(|at| at - start)
                    .collect();
                let shown = shown_text(&text.text[part.clone()], is_small);
                let is_last = part.end == word.end;
                let word = shaper.shape_complete(self.faces[index], &shown, &inside);
                let gap = if is_last {
                    gap
                } else if hyphens.contains(&end) && shaper.metrics(word.face).has_hyphen {
                    Gap::Hyphen
                } else {
                    Gap::Join
                };
                let hyphenated = match gap {
                    Gap::Hyphen => shaper.shape(word.face, &format!("{shown}-"), &[]).width,
                    _ => 0,
                };
                self.pieces.push(Piece {
                    word: word.into(),
                    start: part.start as u32,
                    end: part.end as u32,
                    run: index as u16,
                    is_small,
                    gap,
                    hyphenated,
                    kern: 0,
                });
            }
        }
    }

    /// Whether the shaped words are also right for another look.
    pub fn suits(&self, context: &Context, shaper: &mut Shaper) -> bool {
        self.pieces[0].start as usize == context.text_start()
            && self.faces == load_faces(context, shaper)
    }

    pub fn break_lines(&mut self, context: &Context, shaper: &Shaper) {
        let Some(cap) = &self.cap else {
            self.lines = self.lines_beside(None, context, shaper);
            return;
        };
        let run = &context.text.runs[self.pieces[0].run as usize];
        let metrics = shaper.metrics(self.faces[self.pieces[0].run as usize]);
        let scale = Scale::new(context.look.size(run.style.size), metrics);
        let capitals = scale.apply(metrics.capital_height);
        // A lower letter if the text is too short, or if it leaves the lines
        // too little room. A letter of one line looks like ordinary text.
        for height in (1..=cap_lines(context.text)).rev() {
            let fit = cap.fit(height, capitals, context, shaper);
            let lines = self.lines_beside(Some(fit), context, shaper);
            let has_room = lines.len() >= fit.lines && fit.width <= context.style.width / 3;
            if height == 1 || has_room {
                (self.lines, self.cap_fit) = (lines, Some(fit));
                return;
            }
        }
    }

    /// Breaks the lines beside and below a drop cap, if there is one.
    fn lines_beside(&self, cap: Option<CapFit>, context: &Context, shaper: &Shaper) -> Vec<Line> {
        let mut lines = Vec::new();
        let scales = self.scales(context, shaper);
        let shape = context.shape(0);
        let split = match context.style.hyphenate {
            true => Split::AtHyphens,
            false => Split::Nowhere,
        };
        let mut start = 0;
        // Each round handles the text up to a forced line break.
        for pieces in self.pieces.split_inclusive(|piece| piece.gap == Gap::Line) {
            let mut breaks = Breaks {
                pieces,
                shaper,
                scales: &scales,
                max_hang: context.max_hang(),
                max_hang_left: context.max_hang_left(),
                indent: if start == 0 { context.style.indent } else { 0 },
                splits: vec![split; pieces.len()],
                points: Vec::new(),
                places: Vec::new(),
            };
            // The points where lines start and end.
            let mut ends = vec![0];
            if let Some(cap) = cap.filter(|cap| lines.len() < cap.lines) {
                // A quote must not hang into the letter.
                breaks.max_hang_left = 0;
                let beside = breaks.break_lines(&context.shape(cap.width), 0);
                ends.extend(beside.into_iter().take(cap.lines - lines.len()));
                breaks.max_hang_left = context.max_hang_left();
            }
            let from = ends[ends.len() - 1];
            if from == 0 || from + 1 < breaks.points.len() {
                ends.extend(breaks.break_lines(&shape, from));
            }
            let absolute = |place: Place| Place {
                piece: place.piece + start,
                ..place
            };
            lines.extend(ends.windows(2).map(|ends| Line {
                start: absolute(breaks.places[ends[0]]),
                end: absolute(breaks.places[ends[1]]),
                hyphen: breaks.points[ends[1]].hyphen,
                is_last: ends[1] + 1 == breaks.points.len(),
            }));
            start += pieces.len() as u32;
        }
        lines
    }

    /// The number of lines beside a drop cap, which stay together.
    pub fn lines_beside_cap(&self) -> usize {
        self.cap_fit.map_or(0, |cap| cap.lines)
    }

    fn scales(&self, context: &Context, shaper: &Shaper) -> Vec<RunScale> {
        (0..self.faces.len())
            .map(|run| self.run_scale(run, context, shaper))
            .collect()
    }

    fn run_scale(&self, run: usize, context: &Context, shaper: &Shaper) -> RunScale {
        let metrics = shaper.metrics(self.faces[run]);
        let size = context.look.size(context.text.runs[run].style.size);
        RunScale {
            metrics,
            size,
            small_size: size * SMALL_CAPS_SIZE / 100,
        }
    }

    /// The width of the longest line if only the book's own breaks end lines.
    pub fn natural_width(&self, context: &Context, shaper: &Shaper) -> Unit {
        let scales = self.scales(context, shaper);
        let (mut line, mut longest) = (0, 0);
        for piece in &self.pieces {
            let run = &scales[piece.run as usize];
            let scale = run.of(piece, shaper);
            line += scale.apply(piece.word.width);
            longest = longest.max(line);
            line += scale.apply(piece.kern);
            match piece.gap {
                Gap::Space | Gap::NoBreakSpace => line += run.space(),
                Gap::Line => line = 0,
                Gap::Break | Gap::Join | Gap::Hyphen => {}
            }
        }
        longest
    }

    /// Whether a line ends inside of a word without a hyphen, because the word
    /// is too wide for the line.
    pub fn cuts_words(&self) -> bool {
        let ends_inside = |line: &Line| line.end.offset > 0 && !line.hyphen;
        self.lines.iter().any(ends_inside)
    }

    /// The byte offset in the text where a line starts. The first one starts
    /// with the drop cap.
    pub fn line_start(&self, line: usize) -> usize {
        if line == 0 {
            return 0;
        }
        let place = self.lines[line].start;
        (self.pieces[place.piece as usize].start + place.offset) as usize
    }

    /// The size in the book of the largest text on a line. It is at least the
    /// size of most of the paragraph.
    pub fn line_size(&self, text: &Text, line: usize) -> f32 {
        let line = &self.lines[line];
        self.pieces[line.start.piece as usize..=line.last_piece()]
            .iter()
            .map(|piece| text.runs[piece.run as usize].style.size)
            .fold(self.main_size, f32::max)
    }

    fn fill_line(&self, line: usize, context: &Context, shaper: &mut Shaper) -> FilledLine {
        let indent = if line == 0 { context.style.indent } else { 0 };
        let cap = self.cap_fit.filter(|cap| line < cap.lines);
        let cap_width = cap.map_or(0, |cap| cap.width);
        let shape = context.shape(cap_width);
        let line = &self.lines[line];
        let fragments = self.fragments(line, context, shaper);
        let (first, last) = (&fragments[0], &fragments[fragments.len() - 1]);
        let max_hang = context.max_hang();
        let max_hang_left = match cap.is_some() || indent > 0 {
            true => 0,
            false => context.max_hang_left(),
        };
        let hang_left = first.scale.apply(first.word.hang_left).min(max_hang_left);
        let hang_right = last.scale.apply(last.word.hang_right).min(max_hang);
        let text_width: Unit = fragments.iter().map(Fragment::width).sum();
        let spaces: Unit = fragments.iter().map(|fragment| fragment.space).sum();
        let start = Point {
            start: hang_left - indent,
            ..Point::default()
        };
        let end = Point {
            end: text_width - hang_right,
            spaces_at_end: spaces,
            ..Point::default()
        };
        let free = shape.width - text_width - spaces;
        let x = match context.style.align {
            Align::Left | Align::Justify => indent - hang_left,
            Align::Right => free + hang_right,
            Align::Center => free / 2,
        };
        FilledLine {
            x: context.style.left + cap_width + x,
            spread: shape.spread(&start, &end, line.is_last),
            is_too_wide: shape.is_too_wide(&start, &end),
            fragments,
            spaces,
        }
    }

    /// Adds the glyphs of a line. `x` is the left edge of the text area.
    /// Returns what the links cover on it, where the parts of its text are,
    /// and the lines under and through it.
    pub fn place_line(
        &self,
        line: usize,
        context: &Context,
        shaper: &mut Shaper,
        (x, baseline): (Unit, Unit),
        out: &mut Vec<GlyphRun>,
    ) -> (Vec<Span>, Vec<Part>, Vec<Area>) {
        let (mut spans, mut parts) = (Vec::new(), Vec::new());
        let mut rules = Rules::new(baseline);
        if let (Some(cap), Some(fit)) = (&self.cap, self.cap_fit)
            && line + 1 == fit.height
        {
            let x = x + context.style.left + fit.x;
            place_word(&cap.word, fit.scale, shaper, (x, baseline), out);
        }
        let line = self.fill_line(line, context, shaper);
        let (spread, spaces) = (line.spread, line.spaces);
        let mut x = x + line.x;
        let glyphs = line.fragments.iter().map(|part| part.word.glyphs.len());
        let letter_gaps = glyphs.sum::<usize>().saturating_sub(1) as Unit;
        let (mut letters_before, mut spaces_before) = (0, 0);
        for fragment in &line.fragments {
            let size = fragment.scale.size;
            let raise = match context.text.runs[fragment.run].style.raise {
                Raise::None => 0,
                Raise::Super => size * SUPERSCRIPT_RAISE / 100,
                Raise::Sub => -size * SUBSCRIPT_DROP / 100,
            };
            // Raised letters can reach above the line.
            let top = match raise > 0 {
                true => baseline - raise - size,
                false => baseline,
            };
            let start = x + share(spread.spaces, spaces_before, spaces);
            let font = Font {
                size,
                raise,
                metrics: shaper.metrics(fragment.word.face),
            };
            let glyphs = glyphs_of(out, shaper, fragment.word.face, size);
            let mut advance = 0;
            for glyph in &fragment.word.glyphs {
                let offset = fragment.scale.apply(advance + glyph.x_offset as i32);
                let letter_space = share(spread.letters, letters_before, letter_gaps);
                let left = start + offset + letter_space;
                glyphs.push(Glyph {
                    id: glyph.id,
                    x: left,
                    y: baseline - raise - fragment.scale.apply(glyph.y_offset as i32),
                });
                // An added hyphen goes with the letter before it.
                let at = fragment.text.start + glyph.offset as usize;
                let at = at.min(fragment.text.end - 1);
                let right = left + fragment.scale.apply(glyph.advance as i32);
                if let Some(link) = context.text.link_at(at) {
                    Span::add(&mut spans, link, left..right, top);
                }
                rules.add(context.text.decoration_at(at), left..right, font);
                advance += glyph.advance as i32;
                letters_before += 1;
            }
            let width = fragment.scale.apply(fragment.word.width);
            let end = start + width + share(spread.letters, letters_before, letter_gaps);
            parts.push(Part {
                x: start..end,
                text: fragment.text.clone(),
            });
            x += fragment.width() + fragment.space;
            spaces_before += fragment.space;
            // The space up to the next word has the lines of its character.
            if fragment.space > 0 {
                let next = x + share(spread.spaces, spaces_before, spaces);
                let decoration = context.text.decoration_at(fragment.text.end);
                rules.add(decoration, end..next, font);
            }
        }
        (spans, parts, rules.finish())
    }

    pub fn add_quality(&self, context: &Context, shaper: &mut Shaper, quality: &mut Quality) {
        let mut after_hyphen = false;
        for (index, line) in self.lines.iter().enumerate() {
            let filled = self.fill_line(index, context, shaper);
            let extra = filled.spread.spaces;
            quality.lines += 1;
            quality.loose += (extra > filled.spaces) as usize;
            quality.very_loose += (extra > 2 * filled.spaces) as usize;
            quality.too_wide += filled.is_too_wide as usize;
            quality.hyphens += line.hyphen as usize;
            quality.consecutive_hyphens += (line.hyphen && after_hyphen) as usize;
            after_hyphen = line.hyphen;
        }
    }

    fn fragments(&self, line: &Line, context: &Context, shaper: &mut Shaper) -> Vec<Fragment> {
        let (first, last) = (line.start.piece as usize, line.last_piece());
        (first..=last)
            .map(|index| {
                let piece = &self.pieces[index];
                let run = piece.run as usize;
                let start = piece.start
                    + match index == first {
                        true => line.start.offset,
                        false => 0,
                    };
                let end = match index == line.end.piece as usize {
                    true => piece.start + line.end.offset,
                    false => piece.end,
                };
                let hyphen = index == last && line.hyphen;
                let word = if (start, end, hyphen) == (piece.start, piece.end, false) {
                    piece.word.clone()
                } else {
                    let part = &context.text.text[start as usize..end as usize];
                    let mut part = shown_text(part, piece.is_small).into_owned();
                    if hyphen {
                        part.push('-');
                    }
                    shaper.shape(piece.word.face, &part, &[]).into()
                };
                let has_space = matches!(piece.gap, Gap::Space | Gap::NoBreakSpace);
                let run_scale = self.run_scale(run, context, shaper);
                let scale = run_scale.of(piece, shaper);
                Fragment {
                    word,
                    run,
                    scale,
                    kern: match index != last {
                        true => scale.apply(piece.kern),
                        false => 0,
                    },
                    space: match has_space && index != last {
                        true => run_scale.space(),
                        false => 0,
                    },
                    text: start as usize..end as usize,
                }
            })
            .collect()
    }
}

impl Context<'_> {
    /// The shape of lines beside a drop cap that takes `cap_width` of them.
    fn shape(&self, cap_width: Unit) -> Shape {
        Shape {
            width: self.style.width - cap_width,
            justify: self.style.align == Align::Justify,
        }
    }

    /// The byte offset of the first character that is shown in the lines.
    fn text_start(&self) -> usize {
        let is_skipped = |c: char| c.is_whitespace() && c != '\n';
        let rest = &self.text.text[self.text.cap..];
        match self.style.skips_white_space || self.text.cap > 0 {
            true => self.text.text.len() - rest.trim_start_matches(is_skipped).len(),
            false => 0,
        }
    }

    /// How far an opening quote may hang into the left margin, unless it
    /// starts an indented line. In left-aligned text, headings too, each line
    /// starts at the margin.
    fn max_hang_left(&self) -> Unit {
        match self.style.align {
            Align::Left => 0,
            _ => self.max_hang(),
        }
    }

    /// How far punctuation may hang into the margins.
    fn max_hang(&self) -> Unit {
        let margins = &self.look.settings.margins;
        let margin = margins.left.min(margins.right);
        // The ink of italics reaches past its glyph, so into a margin narrower
        // than the default one punctuation hangs only half the way.
        let hang = match margin < Margins::SIDE {
            true => margin / 2,
            false => margin,
        };
        match self.style.align {
            Align::Center => 0,
            _ => hang as Unit * PIXEL,
        }
    }
}

impl Cap {
    /// `faces` has the face of each run of the text.
    fn new(text: &Text, faces: &[usize], shaper: &mut Shaper) -> Self {
        // A quote before the letter gets the style of the letter.
        let letter = text.runs.iter().rposition(|run| run.range.start < text.cap);
        let face = faces[letter.expect("the runs cover the text")];
        let word = shaper.word(face, text.text[..text.cap].trim_start());
        Cap {
            ink: shaper.ink(&word),
            word,
        }
    }

    /// Scales the letter to a height in lines. `capitals` is the height of
    /// those beside it.
    fn fit(&self, height: usize, capitals: Unit, context: &Context, shaper: &Shaper) -> CapFit {
        let metrics = shaper.metrics(self.word.face);
        let text_size = context.look.size(context.text.main_size());
        let line = context.look.line_height(text_size) as Unit * PIXEL;
        let above_baseline = (height as Unit - 1) * line + capitals;
        // A letter such as Å is higher than other capitals.
        let highest = match height {
            1 => metrics.capital_height,
            _ => metrics.capital_height.max(self.ink.above),
        };
        let scale = Scale::new(above_baseline * metrics.units_per_em / highest, metrics);
        if height == 1 {
            let is_word = context.text.text[context.text.cap..].starts_with(char::is_whitespace);
            let space = if is_word { metrics.space } else { 0 };
            return CapFit {
                scale,
                height,
                lines: 1,
                x: 0,
                width: scale.apply(self.word.width + space),
            };
        }
        let x = match scale.apply(self.word.hang_left).min(context.max_hang()) {
            0 => -scale.apply(self.ink.left),
            hang => -hang,
        };
        let gap = text_size * CAP_GAP / 100;
        let reaches_next_line = scale.apply(self.ink.below) + gap / 2 > line - capitals;
        CapFit {
            scale,
            height,
            lines: height + usize::from(reaches_next_line),
            x,
            width: x + scale.apply(self.ink.right) + gap,
        }
    }
}

impl Line {
    fn last_piece(&self) -> usize {
        match self.end.offset {
            0 => self.end.piece as usize - 1,
            _ => self.end.piece as usize,
        }
    }
}

impl Scale {
    fn new(size: Unit, metrics: Metrics) -> Self {
        Scale {
            size,
            factor: (i64::from(size) << 16) / i64::from(metrics.units_per_em),
        }
    }

    fn apply(self, length: i32) -> Unit {
        ((i64::from(length) * self.factor + (1 << 15)) >> 16) as Unit
    }
}

impl RunScale {
    /// The scale of a piece's word. Its lengths are in the units of its own
    /// font, which for a word from another family may not be those of the run.
    fn of(&self, piece: &Piece, shaper: &Shaper) -> Scale {
        let size = match piece.is_small {
            true => self.small_size,
            false => self.size,
        };
        Scale::new(size, shaper.metrics(piece.word.face))
    }

    fn space(&self) -> Unit {
        Scale::new(self.size, self.metrics).apply(self.metrics.space)
    }
}

impl Fragment {
    /// With the kerning after it.
    fn width(&self) -> Unit {
        self.scale.apply(self.word.width) + self.kern
    }
}

/// Adds the bullet or number of a list item, which ends a gap before the text.
pub fn place_marker(
    marker: &Marker,
    context: &Context,
    shaper: &mut Shaper,
    (x, baseline): (Unit, Unit),
    out: &mut Vec<GlyphRun>,
) {
    let size = context.look.size(marker.style.size);
    let face = load_face(context.look, &marker.style, size, shaper);
    let word = shaper.word(face, &marker.text);
    let scale = Scale::new(size, shaper.metrics(word.face));
    let x = x + context.style.left - size * MARKER_GAP / 100 - scale.apply(word.width);
    place_word(&word, scale, shaper, (x, baseline), out);
}

/// Adds the glyphs of a word that stands alone.
fn place_word(
    word: &Word,
    scale: Scale,
    shaper: &Shaper,
    (x, baseline): (Unit, Unit),
    out: &mut Vec<GlyphRun>,
) {
    let glyphs = glyphs_of(out, shaper, word.face, scale.size);
    let mut advance = 0;
    for glyph in &word.glyphs {
        glyphs.push(Glyph {
            id: glyph.id,
            x: x + scale.apply(advance + glyph.x_offset as i32),
            y: baseline - scale.apply(glyph.y_offset as i32),
        });
        advance += glyph.advance as i32;
    }
}

/// Collects the possible line breaks in the pieces up to a forced break.
struct Breaks<'a> {
    pieces: &'a [Piece],
    shaper: &'a Shaper,
    scales: &'a [RunScale],
    /// How far punctuation may hang into the margins.
    max_hang: Unit,
    /// The same for the left one, if no drop cap is there.
    max_hang_left: Unit,
    indent: Unit,
    /// How each piece may be split.
    splits: Vec<Split>,
    points: Vec<Point>,
    /// The place of each point.
    places: Vec<Place>,
}

impl Breaks<'_> {
    /// Chooses the points where lines end, for the text after a point.
    fn break_lines(&mut self, shape: &Shape, from: usize) -> Vec<usize> {
        self.collect();
        while self.split_wide_words(shape) {
            self.collect();
        }
        let mut ends = shape.break_lines(&self.points[from..]);
        ends.iter_mut().for_each(|end| *end += from);
        ends
    }

    fn collect(&mut self) {
        self.points.clear();
        self.places.clear();
        // Nothing hangs out of an indent.
        let hang = match self.indent > 0 {
            true => 0,
            false => self.hang_left(0),
        };
        let start = Point {
            start: hang - self.indent,
            ..Point::default()
        };
        self.add(0, 0, start);
        let (mut width, mut spaces) = (0, 0);
        for (index, piece) in self.pieces.iter().enumerate() {
            let run = &self.scales[piece.run as usize];
            let scale = run.of(piece, self.shaper);
            // The hyphen is of the word's family, which may not be the run's.
            let metrics = self.shaper.metrics(piece.word.face);
            let hyphen_hang = self.hang(scale, metrics.hyphen_hang);
            let word_end = width + scale.apply(piece.word.width);
            let point = |end, start, hyphen| Point {
                end,
                start,
                spaces_at_end: spaces,
                spaces_at_start: spaces,
                hyphen,
            };
            match self.splits[index] {
                Split::Nowhere => {}
                Split::AtHyphens => {
                    for hyphen in &piece.word.hyphens {
                        let end = width + scale.apply(hyphen.before) - hyphen_hang;
                        let start = word_end - scale.apply(hyphen.after);
                        self.add(index, hyphen.offset, point(end, start, true));
                    }
                }
                Split::Anywhere => {
                    let mut before = 0;
                    for pair in piece.word.glyphs.windows(2) {
                        before += pair[0].advance as i32;
                        if pair[1].offset > pair[0].offset {
                            let end = width + scale.apply(before);
                            self.add(index, pair[1].offset, point(end, end, false));
                        }
                    }
                }
            }
            width = word_end;

            let end = width - self.hang(scale, piece.word.hang_right);
            // A line that goes on is kerned, one that ends here is not.
            width += scale.apply(piece.kern);
            let start = width + self.hang_left(index + 1);
            match piece.gap {
                Gap::Space | Gap::NoBreakSpace => {
                    let space = run.space();
                    if piece.gap == Gap::Space || self.splits[index] == Split::Anywhere {
                        let after = Point {
                            spaces_at_start: spaces + space,
                            ..point(end, start, false)
                        };
                        self.add(index + 1, 0, after);
                    }
                    spaces += space;
                }
                Gap::Break | Gap::Line => self.add(index + 1, 0, point(end, start, false)),
                Gap::Hyphen if self.splits[index] != Split::Nowhere => {
                    let before = width - scale.apply(piece.word.width);
                    let end = before + scale.apply(piece.hyphenated) - hyphen_hang;
                    self.add(index + 1, 0, point(end, start, true));
                }
                Gap::Hyphen | Gap::Join => {}
            }
        }
    }

    fn add(&mut self, piece: usize, offset: u16, point: Point) {
        self.points.push(point);
        self.places.push(Place {
            piece: piece as u32,
            offset: offset.into(),
        });
    }

    fn hang(&self, scale: Scale, width: i32) -> Unit {
        scale.apply(width).min(self.max_hang)
    }

    fn hang_left(&self, piece: usize) -> Unit {
        self.pieces.get(piece).map_or(0, |piece| {
            let scale = self.scales[piece.run as usize].of(piece, self.shaper);
            scale.apply(piece.word.hang_left).min(self.max_hang_left)
        })
    }

    /// Allows more breaks where text would be wider than a line. Returns
    /// whether anything changed.
    fn split_wide_words(&mut self, shape: &Shape) -> bool {
        let mut changed = false;
        for (points, places) in self.points.windows(2).zip(self.places.windows(2)) {
            if !shape.is_too_wide(&points[0], &points[1]) {
                continue;
            }
            let end = places[1].piece as usize + (places[1].offset > 0) as usize;
            for split in &mut self.splits[places[0].piece as usize..end] {
                let next = match split {
                    Split::Nowhere => Split::AtHyphens,
                    _ => Split::Anywhere,
                };
                changed |= *split != next;
                *split = next;
            }
        }
        changed
    }
}

/// The number of lines beside a drop cap, if there is room.
fn cap_lines(text: &Text) -> usize {
    let runs = text
        .runs
        .iter()
        .take_while(|run| run.range.start < text.cap);
    let size = runs.map(|run| run.style.size).fold(0.0, f32::max);
    let lines = CAP_LINES * size / text.main_size();
    (lines.round() as usize).clamp(2, 4)
}

fn load_faces(Context { text, look, .. }: &Context, shaper: &mut Shaper) -> Vec<usize> {
    text.runs
        .iter()
        .map(|run| load_face(look, &run.style, look.size(run.style.size), shaper))
        .collect()
}

/// The face for text in a style and at a size, in the family of the book that
/// the style asks for, if the shaper has it.
fn load_face(look: &Look, style: &TextStyle, size: Unit, shaper: &mut Shaper) -> usize {
    let mut face = look.face(style, size);
    face.family = shaper.family_of_book(style.font).unwrap_or(face.family);
    shaper.load(face)
}

/// The last of the runs from `first` on that are one stretch of text: they
/// differ only in the family of the book that they ask for, and look the same.
/// So a word is not split where the user's font stands for both.
fn last_alike(text: &Text, faces: &[usize], first: usize) -> usize {
    let but_font = |style| TextStyle { font: 0, ..style };
    let mut last = first;
    while let Some(next) = text.runs.get(last + 1) {
        let style = text.runs[last].style;
        let is_alike = next.style.font != style.font && but_font(next.style) == but_font(style);
        if !is_alike || faces[last + 1] != faces[last] {
            break;
        }
        last += 1;
    }
    last
}

/// The glyphs of the last run if it has the right face and size, or of a new
/// one.
fn glyphs_of<'a>(
    out: &'a mut Vec<GlyphRun>,
    shaper: &Shaper,
    face: usize,
    size: Unit,
) -> &'a mut Vec<Glyph> {
    let face = shaper.face(face);
    if out
        .last()
        .is_none_or(|run| run.face != face || run.size != size)
    {
        out.push(GlyphRun {
            face,
            size,
            glyphs: Vec::new(),
        });
    }
    let last = out.len() - 1;
    &mut out[last].glyphs
}

/// Divides a range of the text into lower case letters and the rest, if
/// `splits`. The flag tells which parts are lower case.
fn split_case(
    text: &str,
    range: Range<usize>,
    splits: bool,
) -> impl Iterator<Item = (Range<usize>, bool)> {
    let mut rest = range;
    std::iter::from_fn(move || {
        let first = text[rest.clone()].chars().next()?;
        let is_small = splits && first.is_lowercase();
        let length = text[rest.clone()]
            .find(|c: char| splits && c.is_lowercase() != is_small)
            .unwrap_or(rest.len());
        let part = rest.start..rest.start + length;
        rest.start = part.end;
        Some((part, is_small))
    })
}

/// The text of a piece, with capitals for small capitals. A letter whose
/// capital takes another number of bytes stays as it is, so that offsets
/// remain right.
fn shown_text(text: &str, is_small: bool) -> Cow<'_, str> {
    if !is_small {
        return Cow::Borrowed(text);
    }
    let capital = |c: char| {
        let mut upper = c.to_uppercase();
        let only = upper.next().filter(|_| upper.next().is_none());
        only.filter(|upper| upper.len_utf8() == c.len_utf8())
            .unwrap_or(c)
    };
    text.chars().map(capital).collect::<String>().into()
}

/// The part of `total` that belongs to `part` of `whole`.
fn share(total: Unit, part: Unit, whole: Unit) -> Unit {
    if whole == 0 {
        return 0;
    }
    (i64::from(total) * i64::from(part) / i64::from(whole)) as Unit
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::{Content, Section};
    use crate::layout::MainStyle;
    use crate::settings::Settings;
    use crate::test_fonts::{
        AMARON, LITERATA, SOURCE_SERIF, with_empty_glyph, with_glyphs, with_units_per_em,
    };
    use crate::text::{Face, Family, literata, source_serif};

    /// A paragraph that is broken into lines, with 40 px text.
    struct Broken {
        section: Section,
        look: Look,
        style: ParagraphStyle,
        shaper: Shaper,
        paragraph: Paragraph,
    }

    impl Broken {
        /// `body` is a single paragraph, and `width` counts pixels.
        fn new(body: &str, width: u16) -> Self {
            Self::with(body, width, |_, _| {})
        }

        fn with(
            body: &str,
            width: u16,
            change: impl Fn(&mut Settings, &mut ParagraphStyle),
        ) -> Self {
            Self::in_fonts(vec![literata(), source_serif()], body, width, change)
        }

        fn in_fonts(
            families: Vec<Family>,
            body: &str,
            width: u16,
            change: impl Fn(&mut Settings, &mut ParagraphStyle),
        ) -> Self {
            Self::of(Section::from_html("", body), families, width, change)
        }

        fn of(
            section: Section,
            families: Vec<Family>,
            width: u16,
            change: impl Fn(&mut Settings, &mut ParagraphStyle),
        ) -> Self {
            let mut settings = Settings::for_tests();
            settings.screen.width = width + settings.margins.left + settings.margins.right;
            let main = MainStyle::default();
            let look = Look::new(settings, main);
            let mut style = look.paragraph(&section.blocks[0], main.gap, None, false);
            change(&mut settings, &mut style);
            let look = Look::new(settings, main);
            let mut shaper = Shaper::new(families, "en");
            let context = Context {
                text: text(&section),
                look: &look,
                style,
            };
            let mut paragraph = Paragraph::new(&context, &mut shaper);
            paragraph.break_lines(&context, &shaper);
            Broken {
                section,
                look,
                style,
                shaper,
                paragraph,
            }
        }

        fn lines(&self) -> Vec<String> {
            let text = &text(&self.section).text;
            let offset = |place: Place| match self.paragraph.pieces.get(place.piece as usize) {
                Some(piece) => (piece.start + place.offset) as usize,
                None => text.len(),
            };
            let line = |line: &Line| {
                let shown = text[offset(line.start)..offset(line.end)].trim_end();
                format!("{shown}{}", if line.hyphen { "-" } else { "" })
            };
            self.paragraph.lines.iter().map(line).collect()
        }

        fn glyphs(&mut self, line: usize) -> Vec<GlyphRun> {
            let mut out = Vec::new();
            let context = Context {
                text: text(&self.section),
                look: &self.look,
                style: self.style,
            };
            let origin = (0, 100 * PIXEL);
            self.paragraph
                .place_line(line, &context, &mut self.shaper, origin, &mut out);
            out
        }

        /// The left and right edge of a line in pixels, rounded.
        fn edges(&mut self, line: usize) -> (i32, i32) {
            let runs = self.glyphs(line);
            let round = |x: Unit| (x + PIXEL / 2).div_euclid(PIXEL);
            let last = &runs[runs.len() - 1];
            let end = last.glyphs[last.glyphs.len() - 1];
            let face = self.shaper.load(last.face);
            let advance = self.shaper.advance(face, end.id);
            let scale = Scale::new(last.size, self.shaper.metrics(face));
            (
                round(runs[0].glyphs[0].x),
                round(end.x + scale.apply(advance)),
            )
        }
    }

    fn text(section: &Section) -> &Text {
        let Content::Text(text) = &section.blocks[0].content else {
            panic!("the first block is not text");
        };
        text
    }

    const LONG: &str = "<p>The river ran slowly past the old mill, and nobody in the
        village could remember a summer that had been so extraordinarily quiet. Even
        the children had stopped shouting, because their grandmother was asleep.</p>";

    #[test]
    fn breaks_a_known_paragraph() {
        let paragraph = Broken::new(LONG, 960);
        assert_eq!(
            paragraph.lines(),
            [
                "The river ran slowly past the old mill, and nobody",
                "in the village could remember a summer that had",
                "been so extraordinarily quiet. Even the children",
                "had stopped shouting, because their grandmother",
                "was asleep."
            ]
        );
    }

    #[test]
    fn justified_lines_end_at_the_same_place() {
        let mut paragraph = Broken::with(LONG, 560, |_, style| style.indent = 48 * PIXEL);
        let last = paragraph.paragraph.lines.len() - 1;
        for line in 0..last {
            let (start, end) = paragraph.edges(line);
            assert_eq!(start, if line == 0 { 48 } else { 0 });
            // A hyphen, full stop or comma hangs out of the line.
            assert!((560..=570).contains(&end), "line {line} ends at {end}");
        }
        assert!(paragraph.edges(last).1 < 560);
    }

    #[test]
    fn words_joined_by_no_break_spaces_wrap_if_they_are_wider_than_a_line() {
        // Words of one letter, which cannot be split inside.
        let body = format!("<p>{}</p>", ["a"; 30].join("&#160;"));
        let mut paragraph = Broken::new(&body, 200);
        let lines = paragraph.paragraph.lines.len();
        assert!(lines > 2, "{:?}", paragraph.lines());
        for line in 0..lines {
            assert!(paragraph.edges(line).1 <= 200, "line {line}");
        }
    }

    #[test]
    fn a_comma_hangs_out_of_a_justified_line() {
        let mut paragraph = Broken::new("<p>one two, 123456789</p>", 200);
        assert_eq!(paragraph.lines()[0], "one two,");
        assert!(paragraph.edges(0).1 > 200);
    }

    fn justified(_: &mut Settings, style: &mut ParagraphStyle) {
        style.align = Align::Justify;
    }

    #[test]
    fn opening_quotes_hang_into_the_left_margin() {
        let body = "<p>\u{201c}No,\u{201d} she said.</p>";
        let mut quoted = Broken::with(body, 560, justified);
        assert!(quoted.edges(0).0 < 0);
        let mut centred = Broken::with("<p>\u{201c}No\u{201d}</p>", 560, |_, style| {
            style.align = Align::Center;
        });
        let (left, right) = centred.edges(0);
        assert!((left + right - 560).abs() <= 1);
    }

    const ALIGNS: [Align; 2] = [Align::Left, Align::Justify];

    #[test]
    fn no_quote_hangs_out_of_an_indented_first_line() {
        for align in ALIGNS {
            let body = "<p>\u{201c}No,\u{201d} she said.</p>";
            let mut quoted = Broken::with(body, 560, |_, style| {
                style.align = align;
                style.indent = 48 * PIXEL;
            });
            assert_eq!(quoted.edges(0).0, 48, "{align:?}");
        }
    }

    #[test]
    fn a_quote_hangs_from_a_later_line_only_if_justified() {
        for align in ALIGNS {
            let body = "<p>One two<br/>\u{201c}three\u{201d} four five six<br/>seven</p>";
            let mut quoted = Broken::with(body, 960, |_, style| {
                style.align = align;
                style.indent = 48 * PIXEL;
            });
            let start = quoted.edges(1).0;
            assert_eq!(start < 0, align == Align::Justify, "{align:?}: {start}");
        }
    }

    #[test]
    fn a_quote_hangs_from_a_first_line_without_indent_only_if_justified() {
        for align in ALIGNS {
            let body = "<p>\u{201c}No,\u{201d} she said.</p>";
            let mut quoted = Broken::with(body, 560, |_, style| style.align = align);
            let start = quoted.edges(0).0;
            assert_eq!(start < 0, align == Align::Justify, "{align:?}: {start}");
        }
    }

    #[test]
    fn a_quote_hangs_from_a_heading_only_if_it_is_justified() {
        let body = "<h4>\u{201c}One\u{201d}<br/>\u{201c}two\u{201d}</h4>";
        for align in ALIGNS {
            let mut heading = Broken::with(body, 960, |_, style| style.align = align);
            for line in 0..2 {
                let start = heading.edges(line).0;
                assert_eq!(
                    start < 0,
                    align == Align::Justify,
                    "{align:?} {line}: {start}"
                );
            }
        }
    }

    #[test]
    fn lines_with_quotes_are_no_wider_than_their_measure() {
        let talk = "\u{201c}No,\u{201d} she said. \u{2018}Never\u{2019} \u{201c}again,\u{201d} ";
        let plain = format!("<p>{}</p>", talk.repeat(6));
        // The lines below a drop cap are broken apart from those beside it.
        let capped = with_cap("T", 3.0, &talk.repeat(6));
        for (body, align, indent) in [
            (&plain, Align::Left, 0),
            (&plain, Align::Left, 48),
            (&plain, Align::Justify, 0),
            (&plain, Align::Justify, 48),
            (&capped, Align::Left, 0),
            (&capped, Align::Justify, 0),
        ] {
            // The words are shaped once, and broken anew at every width.
            let mut broken = Broken::with(body, 300, |_, style| {
                style.align = align;
                style.indent = indent * PIXEL;
            });
            for width in 300..600 {
                broken.style.width = width * PIXEL;
                let context = Context {
                    text: text(&broken.section),
                    look: &broken.look,
                    style: broken.style,
                };
                broken.paragraph.break_lines(&context, &broken.shaper);
                let mut quality = Quality::default();
                broken
                    .paragraph
                    .add_quality(&context, &mut broken.shaper, &mut quality);
                assert_eq!(quality.too_wide, 0, "{align:?} {indent} {width}");
            }
        }
    }

    #[test]
    fn a_large_quote_stays_on_the_screen() {
        let body = "<p style='font-size: 4em'>\u{201c}No,\u{201d} she said.</p>";
        let mut quoted = Broken::with(body, 560, |settings, style| {
            style.align = Align::Justify;
            settings.margins.left = 24;
        });
        assert_eq!(quoted.edges(0).0, -24);
    }

    #[test]
    fn punctuation_hangs_only_half_way_into_narrow_margins() {
        let body = "<p style='font-size: 4em'>\u{201c}No,\u{201d} she said.</p>";
        let edge = |margin| {
            let mut quoted = Broken::with(body, 560, |settings, style| {
                style.align = Align::Justify;
                settings.margins.left = margin;
            });
            quoted.edges(0).0
        };
        assert_eq!((edge(16), edge(24), edge(40)), (-8, -24, -40));
    }

    #[test]
    fn scales_text_of_any_size() {
        let metrics = Metrics {
            units_per_em: 1000,
            ..Metrics::default()
        };
        let scale = Scale::new(600 * PIXEL, metrics);
        assert_eq!(scale.apply(1000), 600 * PIXEL);
    }

    #[test]
    fn aligns_text_to_the_right() {
        let mut paragraph = Broken::with("<p>Yours truly</p>", 560, |_, style| {
            style.align = Align::Right;
        });
        assert_eq!(paragraph.edges(0).1, 560);
    }

    #[test]
    fn a_line_before_a_forced_break_is_not_stretched() {
        let mut paragraph = Broken::new("<p>one two<br/>three</p>", 560);
        assert_eq!(paragraph.lines(), ["one two", "three"]);
        assert!(paragraph.edges(0).1 < 280);
    }

    #[test]
    fn only_the_first_line_leaves_room_for_the_indent() {
        let indented = |_: &mut Settings, style: &mut ParagraphStyle| {
            style.align = Align::Left;
            style.indent = 48 * PIXEL;
        };
        let (_, end) = Broken::new("<p>three four</p>", 560).edges(0);
        let lines = |body| Broken::with(body, end as u16 + 1, indented).lines();
        assert_eq!(lines("<p>three four</p>"), ["three", "four"]);
        assert_eq!(lines("<p>one<br/>three four</p>"), ["one", "three four"]);
    }

    #[test]
    fn a_line_may_be_wider_by_the_punctuation_that_hangs() {
        let left = |_: &mut Settings, style: &mut ParagraphStyle| style.align = Align::Left;
        let (_, end) = Broken::new("<p>one two,</p>", 560).edges(0);
        let mut paragraph = Broken::with("<p>one two, three</p>", end as u16 - 3, left);
        assert_eq!(paragraph.lines(), ["one two,", "three"]);
        assert_eq!(paragraph.edges(0).1, end);

        let centred = |_: &mut Settings, style: &mut ParagraphStyle| style.align = Align::Center;
        let paragraph = Broken::with("<p>one two,</p>", end as u16 - 3, centred);
        assert_eq!(paragraph.lines(), ["one", "two,"]);
    }

    #[test]
    fn never_breaks_at_a_non_breaking_space() {
        let body = "<p>It is about ten&#160;kilometres</p>";
        let lines = Broken::with(body, 330, |_, style| style.hyphenate = false).lines();
        assert_eq!(lines, ["It is about", "ten\u{a0}kilometres"]);
    }

    #[test]
    fn words_are_split_between_fonts_only_if_the_book_fonts_are_there() {
        let lay_out = |span: &str, of_book: bool| {
            let body = format!("<p>AV<{span}>A</span> To<{span}>day</span></p>");
            let names = ["one".to_owned()];
            let css = "i { font-family: one }";
            let section = Section::from_html_of_book(&names, css, &body);
            let mut families = vec![literata()];
            if of_book {
                let file = Some(SOURCE_SERIF[0].to_vec());
                families.push(Family::of_book([file, None, None, None]).unwrap());
            }
            let mut broken = Broken::of(section, families, 900, |_, _| {});
            (broken.paragraph.pieces.len(), broken.glyphs(0))
        };
        let plain = lay_out("span", false);
        assert_eq!(plain.0, 2);
        // The same pieces and places, also with their kerning.
        assert_eq!(lay_out("span style='font-family: one'", false), plain);
        let of_book = lay_out("span style='font-family: one'", true);
        assert_eq!(of_book.0, 4);
        let families = of_book.1.iter().map(|run| run.face.family);
        assert_eq!(families.collect::<Vec<_>>(), [0, 1, 0, 1]);
    }

    /// The places of the glyphs on the first line of a body that fits on one.
    fn places(body: &str) -> Vec<Unit> {
        let mut paragraph = Broken::new(body, 960);
        assert_eq!(paragraph.paragraph.lines.len(), 1);
        let runs = paragraph.glyphs(0);
        let glyphs = runs.iter().flat_map(|run| &run.glyphs);
        glyphs.map(|glyph| glyph.x).collect()
    }

    /// The distance from the glyph at a place to the next one.
    fn distance(body: &str, at: usize) -> Unit {
        let places = places(body);
        places[at + 1] - places[at]
    }

    #[test]
    fn letters_beside_a_dash_are_kerned_as_in_one_word() {
        for text in ["x\u{2026}Today", "x\u{2014}Today"] {
            let mut shaper = Shaper::new(vec![literata()], "en");
            let paragraph = Broken::new(&format!("<p>{text}</p>"), 960);
            let face = shaper.load(paragraph.shaper.face(paragraph.paragraph.faces[0]));
            let word = shaper.shape(face, text, &[]);
            let scale = Scale::new(40 * PIXEL, shaper.metrics(face));
            let mut before = 0;
            let expected = word.glyphs.iter().map(|glyph| {
                before += i32::from(glyph.advance);
                scale.apply(before - i32::from(glyph.advance))
            });
            let places = places(&format!("<p>{text}</p>"));
            assert_eq!(places.len(), word.glyphs.len());
            for (place, expected) in places.into_iter().zip(expected) {
                // The two pieces are rounded apart.
                assert!((place - expected).abs() <= 1, "{text}: {place} {expected}");
            }
        }
    }

    #[test]
    fn the_breaker_measures_the_kerning_beside_a_dash() {
        let width = (alone("x\u{2026}Today") / PIXEL) as u16 + 1;
        let left = |_: &mut Settings, style: &mut ParagraphStyle| {
            style.align = Align::Left;
            style.hyphenate = false;
        };
        let paragraph = Broken::with("<p>x\u{2026}Today</p>", width, left);
        assert_eq!(paragraph.lines(), ["x\u{2026}Today"]);
    }

    #[test]
    fn a_line_that_breaks_after_a_dash_ends_as_the_dash_alone() {
        let whole = |_: &mut Settings, style: &mut ParagraphStyle| {
            style.align = Align::Left;
            style.hyphenate = false;
        };
        let mut broken = Broken::with("<p>one x\u{2014}Today</p>", 200, whole);
        assert_eq!(broken.lines(), ["one x\u{2014}", "Today"]);
        let mut alone = Broken::with("<p>one x\u{2014}</p>", 200, whole);
        assert_eq!(broken.glyphs(0), alone.glyphs(0));
    }

    /// The width of a text shaped alone, at 40 px in upright Literata.
    fn alone(text: &str) -> Unit {
        let mut shaper = Shaper::new(vec![literata()], "en");
        let paragraph = Broken::new("<p>x</p>", 960);
        let face = shaper.load(paragraph.shaper.face(paragraph.paragraph.faces[0]));
        let word = shaper.shape(face, text, &[]);
        Scale::new(40 * PIXEL, shaper.metrics(face)).apply(word.width)
    }

    #[test]
    fn styles_beside_a_dash_are_kerned_only_in_the_same_face_and_size() {
        // The word before the place has two styles, but both sides of it are
        // upright.
        let mixed = distance("<p><i>x</i>\u{2026}Today</p>", 1);
        assert_eq!(mixed, distance("<p>x\u{2026}Today</p>", 1));
        for body in [
            "<p>x\u{2026}<i>Today</i></p>",
            "<p>x\u{2026}<span style='font-size: 1.1em'>Today</span></p>",
        ] {
            let unkerned = distance(body, 1);
            assert!((unkerned - alone("\u{2026}")).abs() <= 1, "{body}");
        }
    }

    #[test]
    fn a_zero_width_space_is_not_kerned_or_joined() {
        // Shaped as one word, the two would even become a ligature.
        assert_eq!(places("<p>f\u{200b}i</p>").len(), 2);
        assert_eq!(distance("<p>f\u{200b}i</p>", 0), alone("f"));
    }

    #[test]
    fn hyphenates_across_a_change_of_style() {
        let body = "<p>under<i>standing</i></p>";
        let mut paragraph = Broken::new(body, 170);
        assert_eq!(paragraph.lines(), ["under-", "standing"]);
        let faces =
            |runs: Vec<GlyphRun>| -> Vec<bool> { runs.iter().map(|run| run.face.italic).collect() };
        assert_eq!(faces(paragraph.glyphs(0)), [false]);
        assert_eq!(faces(paragraph.glyphs(1)), [true]);

        let mut paragraph = Broken::new("<p>un<i>believable</i></p>", 170);
        assert_eq!(paragraph.lines(), ["unbeliev-", "able"]);
        assert_eq!(faces(paragraph.glyphs(0)), [false, true]);
        assert_eq!(faces(paragraph.glyphs(1)), [true]);
    }

    #[test]
    fn a_font_without_a_hyphen_gets_none_added() {
        // The first glyph that this font of a book lacks is its "-". It keeps
        // the letters, the comma, the full stop and the space.
        let cut = with_glyphs(AMARON[0], Some(1230));
        for (body, width) in [
            (LONG, 400),
            (
                "<p>exten&#173;sive exten&#173;sive exten&#173;sive</p>",
                300,
            ),
            ("<p>so so under<i>standing</i></p>", 290),
        ] {
            let [whole, mut cut] = [AMARON[0], &cut].map(|file| {
                let family = Family::of_book([Some(file.to_vec()), None, None, None]).unwrap();
                Broken::in_fonts(vec![family], body, width, |_, _| {})
            });
            let hyphens = |broken: &Broken| {
                let lines = broken.paragraph.lines.iter();
                lines.filter(|line| line.hyphen).count()
            };
            assert!(hyphens(&whole) > 0, "{body}");
            assert_eq!(hyphens(&cut), 0, "{:?}", cut.lines());
            for line in 0..cut.paragraph.lines.len() {
                // No glyph is missing either.
                families(&mut cut, line);
            }
        }
    }

    #[test]
    fn a_hyphen_between_styles_needs_one_only_in_the_font_that_draws_it() {
        // The first part has a letter that the font of the book lacks too, so
        // it is set in Literata, which has a "-".
        let cut = with_glyphs(AMARON[0], Some(1230));
        let of_book = Family::of_book([Some(cut), None, None, None]).unwrap();
        let half = BREATHING.repeat(6);
        let body = format!("<p>{half}&#173;<i>standing</i></p>");
        let mut paragraph =
            Broken::in_fonts(vec![literata(), of_book], &body, 250, |settings, _| {
                settings.family = 1;
            });
        assert_eq!(
            paragraph.lines(),
            [format!("{half}\u{ad}-"), "standing".into()]
        );
        assert_eq!(families(&mut paragraph, 0), [(0, false)]);
        assert_eq!(families(&mut paragraph, 1), [(1, true)]);
    }

    /// A paragraph with a drop cap of a size, in multiples of the text size.
    fn with_cap(cap: &str, size: f32, text: &str) -> String {
        format!("<p><span style='float: left; font-size: {size}em'>{cap}</span>{text}</p>")
    }

    /// Enough text for several lines.
    const WORDS: &str = "he river ran slowly past the old mill, and nobody in the village
        could remember a summer that had been so quiet, and so warm, and so long";

    /// The left edge of the text on a line in pixels, without a drop cap that
    /// is placed with it.
    fn text_start(paragraph: &mut Broken, line: usize) -> i32 {
        let runs = paragraph.glyphs(line);
        let text = runs.iter().find(|run| run.size == 40 * PIXEL).unwrap();
        (text.glyphs[0].x + PIXEL / 2).div_euclid(PIXEL)
    }

    #[test]
    fn the_first_lines_stand_beside_a_drop_cap() {
        // Also in a font on twice as many units, whose letters look half as
        // large.
        for (fonts, width) in [(vec![literata()], 960), (vec![on_2000_units()], 480)] {
            let body = with_cap("T", 3.0, WORDS);
            let mut paragraph = Broken::in_fonts(fonts, &body, width, |_, _| {});
            let starts: Vec<i32> = (0..3)
                .map(|line| text_start(&mut paragraph, line))
                .collect();
            assert!(starts[0] > 40);
            assert_eq!(starts, [starts[0], starts[0], 0]);
            assert_eq!(paragraph.paragraph.lines_beside_cap(), 2);
            for line in 0..2 {
                let (_, end) = paragraph.edges(line);
                let width = i32::from(width);
                assert!(
                    (width..=width + 10).contains(&end),
                    "line {line} ends at {end}"
                );
            }

            // It is placed with the second line, on whose baseline it stands,
            // and it reaches up to the top of the capitals of the first one.
            assert_eq!(paragraph.glyphs(0).len(), 1);
            let runs = paragraph.glyphs(1);
            let (cap, glyph) = (&runs[0], runs[0].glyphs[0]);
            assert_eq!((runs.len(), glyph.y), (2, 100 * PIXEL));
            let face = paragraph.shaper.load(cap.face);
            let word = paragraph.shaper.word(face, "T");
            let ink = paragraph.shaper.ink(&word);
            let scale = Scale::new(cap.size, paragraph.shaper.metrics(face));
            assert_eq!(glyph.x + scale.apply(ink.left), 0);
            let text = paragraph.shaper.metrics(paragraph.paragraph.faces[1]);
            let capitals = Scale::new(40 * PIXEL, text).apply(text.capital_height);
            let above = scale.apply(ink.above) - 56 * PIXEL - capitals;
            assert!(above.abs() < PIXEL / 2);
        }
    }

    /// As if Literata were drawn on twice as many units.
    fn on_2000_units() -> Family {
        let [upright, italic] = LITERATA.map(|font| with_units_per_em(font, 2000));
        Family::variable(upright, italic).unwrap()
    }

    #[test]
    fn nothing_of_a_drop_cap_is_above_the_capitals() {
        for cap in ["Å", "[Y"] {
            let mut paragraph = Broken::new(&with_cap(cap, 4.0, WORDS), 960);
            let run = &paragraph.glyphs(2)[0];
            let face = paragraph.shaper.load(run.face);
            let word = paragraph.shaper.word(face, cap);
            let scale = Scale::new(run.size, paragraph.shaper.metrics(face));
            let above = scale.apply(paragraph.shaper.ink(&word).above);
            let text = paragraph.shaper.metrics(paragraph.paragraph.faces[1]);
            let capitals = Scale::new(40 * PIXEL, text).apply(text.capital_height);
            let difference = above - 2 * 56 * PIXEL - capitals;
            assert!(difference.abs() < PIXEL, "{cap}: {difference}");
        }
    }

    /// The height of a drop cap and the number of lines beside it.
    fn cap_lines(paragraph: &Broken) -> (usize, usize) {
        let fit = paragraph.paragraph.cap_fit.unwrap();
        (fit.height, fit.lines)
    }

    #[test]
    fn a_drop_cap_in_a_font_without_an_h() {
        // A font of a book can be cut down to a few letters, and the height of
        // capitals is measured on the "H".
        let of_book = |file: Vec<u8>| Family::of_book([Some(file), None, None, None]).unwrap();
        let mut shaper = Shaper::new(vec![of_book(AMARON[0].to_vec())], "en");
        let upright = Face {
            family: 0,
            italic: false,
            weight: 400,
            optical_size: 11,
            small_caps: false,
        };
        let face = shaper.load(upright);
        let h = shaper.word(face, "H").glyphs[0].id;
        let cut = with_empty_glyph(AMARON[0], h);
        for text in [" was", WORDS] {
            let [whole, cut] = [AMARON[0], &cut].map(|file| {
                let body = with_cap("I", 4.0, text);
                let family = of_book(file.to_vec());
                let paragraph = Broken::in_fonts(vec![family], &body, 960, |_, _| {});
                paragraph.paragraph.cap_fit.unwrap()
            });
            assert_eq!((cut.height, cut.lines), (whole.height, whole.lines));
            let difference = (cut.scale.size - whole.scale.size).abs();
            assert!(difference < whole.scale.size / 10, "{difference}");
        }
    }

    #[test]
    fn a_drop_cap_is_as_many_lines_high_as_in_the_book() {
        let sizes = [(1.3, 2), (3.0, 2), (4.0, 3), (5.0, 4), (9.0, 4)];
        for (size, lines) in sizes {
            let paragraph = Broken::new(&with_cap("T", size, WORDS), 560);
            assert_eq!(cap_lines(&paragraph), (lines, lines), "{size}");
        }
        // The tail of a Q reaches into the line below.
        let paragraph = Broken::new(&with_cap("Q", 4.0, WORDS), 560);
        assert_eq!(cap_lines(&paragraph), (3, 4));
    }

    #[test]
    fn a_drop_cap_is_lower_if_there_is_little_text_or_room() {
        let paragraph = Broken::new(&with_cap("T", 5.0, "he river ran slowly past"), 400);
        assert_eq!(cap_lines(&paragraph), (2, 2));
        let paragraph = Broken::new(&with_cap("W", 5.0, WORDS), 560);
        assert_eq!(cap_lines(&paragraph), (2, 2));
    }

    #[test]
    fn a_drop_cap_beside_a_single_line_looks_like_the_text() {
        for (text, spaces) in [("he river", 0), (" was", 1)] {
            let mut paragraph = Broken::new(&with_cap("I", 4.0, text), 960);
            assert_eq!(cap_lines(&paragraph), (1, 1));
            let runs = paragraph.glyphs(0);
            assert_eq!(runs[0].glyphs[0].x, 0);
            assert!((runs[0].size - 40 * PIXEL).abs() < PIXEL);
            let [cap, face] = [0, 1].map(|run| paragraph.paragraph.faces[run]);
            let width = paragraph.shaper.word(cap, "I").width;
            let space = spaces * paragraph.shaper.metrics(cap).space;
            let start =
                Scale::new(runs[0].size, paragraph.shaper.metrics(face)).apply(width + space);
            let glyphs: Vec<Glyph> = runs.iter().flat_map(|run| run.glyphs.clone()).collect();
            assert_eq!(glyphs[1].x, start);
        }
    }

    #[test]
    fn quotes_hang_out_of_a_drop_cap_but_not_into_it() {
        let mut plain = Broken::new(&with_cap("T", 3.0, WORDS), 960);
        let mut quoted = Broken::new(&with_cap("T", 3.0, &format!("\u{201c}{WORDS}")), 960);
        assert_eq!(text_start(&mut quoted, 0), text_start(&mut plain, 0));
        // Also in left-aligned text, a quote before the letter hangs, and by
        // more than the bare space beside its ink.
        let body = with_cap("\u{201c}T", 3.0, WORDS);
        let mut quoted = Broken::with(&body, 960, |_, style| style.align = Align::Left);
        let x = quoted.glyphs(1)[0].glyphs[0].x;
        assert!(x < -20 * PIXEL, "{}", x / PIXEL);
    }

    /// Source Serif, the second family of these tests, lacks this Greek letter
    /// with a breathing, so words with it are set in Literata, the first one.
    const BREATHING: &str = "\u{1f00}";

    fn in_source_serif(body: &str, width: u16) -> Broken {
        Broken::with(body, width, |settings, _| settings.family = 1)
    }

    /// The family and slant of each run of glyphs on a line, and that no
    /// glyph is missing.
    fn families(paragraph: &mut Broken, line: usize) -> Vec<(usize, bool)> {
        let runs = paragraph.glyphs(line);
        assert!(runs.iter().flat_map(|run| &run.glyphs).all(|g| g.id != 0));
        runs.iter()
            .map(|run| (run.face.family, run.face.italic))
            .collect()
    }

    #[test]
    fn only_the_word_with_a_missing_letter_changes_family() {
        let mut paragraph = in_source_serif(&format!("<p>one {BREATHING} two</p>"), 560);
        assert_eq!(
            families(&mut paragraph, 0),
            [(1, false), (0, false), (1, false)]
        );
    }

    #[test]
    fn each_style_of_a_word_finds_its_letters() {
        let body = format!("<p>{BREATHING}<i>{BREATHING}</i>-<b>one</b></p>");
        let mut paragraph = in_source_serif(&body, 560);
        assert_eq!(
            families(&mut paragraph, 0),
            [(0, false), (0, true), (1, false), (1, false)]
        );
    }

    #[test]
    fn a_hyphenated_word_keeps_its_family_in_both_parts() {
        let half = BREATHING.repeat(6);
        let mut paragraph = in_source_serif(&format!("<p>{half}&#173;{half}</p>"), 200);
        assert_eq!(paragraph.paragraph.lines.len(), 2);
        assert!(paragraph.paragraph.lines[0].hyphen);
        for line in [0, 1] {
            assert_eq!(families(&mut paragraph, line), [(0, false)]);
        }
    }

    #[test]
    fn a_split_word_keeps_its_family_in_all_parts() {
        let word = BREATHING.repeat(40);
        let mut paragraph = in_source_serif(&format!("<p>{word}</p>"), 200);
        let lines = paragraph.paragraph.lines.len();
        assert!(lines > 3);
        for line in 0..lines {
            assert_eq!(families(&mut paragraph, line), [(0, false)]);
        }
    }

    #[test]
    fn a_word_from_a_family_with_other_units_has_its_own_size() {
        // As if Source Serif were drawn on twice as many units.
        let [upright, italic] = SOURCE_SERIF.map(|font| with_units_per_em(font, 2000));
        let fonts = vec![Family::variable(upright, italic).unwrap(), literata()];
        let body = format!("<p>{BREATHING}{BREATHING} one</p>");
        let word = |mut paragraph: Broken| {
            let glyphs = paragraph.glyphs(0).swap_remove(0).glyphs;
            glyphs.iter().map(|glyph| glyph.x).collect::<Vec<_>>()
        };
        // The word is from Literata in both, so it is as wide in both.
        let halved = Broken::in_fonts(fonts, &body, 560, |_, _| {});
        let usual = in_source_serif(&body, 560);
        assert_eq!(word(halved), word(usual));
    }

    /// The widths at which a line of the body is too wide, with text in a
    /// family. It is aligned to the left, so that no spaces can shrink, and
    /// all its words fit on a line of each width.
    fn too_wide_at(body: &str, family: usize) -> Vec<u16> {
        let too_wide = |&width: &u16| {
            let mut paragraph = Broken::with(body, width, |settings, style| {
                settings.family = family;
                style.align = Align::Left;
            });
            let context = Context {
                text: text(&paragraph.section),
                look: &paragraph.look,
                style: paragraph.style,
            };
            let mut quality = Quality::default();
            paragraph
                .paragraph
                .add_quality(&context, &mut paragraph.shaper, &mut quality);
            quality.too_wide > 0
        };
        (350..600).filter(too_wide).collect()
    }

    #[test]
    fn a_hyphen_between_styles_is_measured_as_it_is_drawn() {
        for (family, body) in [(0, "<p>over<i>all</i></p>"), (1, "<p>over<i>all</i></p>")] {
            let mut paragraph = Broken::with(body, 130, |settings, style| {
                settings.family = family;
                style.align = Align::Left;
            });
            assert_eq!(paragraph.lines()[0], "over-", "{family}");
            let context = Context {
                text: text(&paragraph.section),
                look: &paragraph.look,
                style: paragraph.style,
            };
            let line = paragraph
                .paragraph
                .fill_line(0, &context, &mut paragraph.shaper);
            let drawn: Unit = line.fragments.iter().map(Fragment::width).sum();
            let pieces = &paragraph.paragraph.pieces;
            let mut breaks = Breaks {
                pieces,
                shaper: &paragraph.shaper,
                scales: &paragraph.paragraph.scales(&context, &paragraph.shaper),
                max_hang: 0,
                max_hang_left: 0,
                indent: 0,
                splits: vec![Split::AtHyphens; pieces.len()],
                points: Vec::new(),
                places: Vec::new(),
            };
            breaks.collect();
            let after_over = breaks.places.iter().position(|place| place.piece == 1);
            assert_eq!(breaks.points[after_over.unwrap()].end, drawn, "{family}");
        }
    }

    // The hyphen of Source Serif is narrower than the one of Literata, so a
    // line that is measured with the wrong one is too wide at some widths.
    // The estimate leaves out rounding, so the words are ones for which it does
    // not add up to a line that is too wide.

    #[test]
    fn a_hyphen_hangs_by_the_width_in_the_family_of_its_word() {
        // Only Source Serif has this ligature.
        let body = format!("<p>{}</p>", "incomprehensible\u{fb00} ".repeat(8));
        assert_eq!(too_wide_at(&body, 0), []);
    }

    #[test]
    fn a_hyphen_between_styles_has_the_width_in_the_family_of_its_word() {
        let word = |length| {
            let half = BREATHING.repeat(length);
            format!("{half}n&#173;<i>{half}</i> ")
        };
        let body: String = (0..30).map(|at| word(2 + at % 3)).collect();
        assert_eq!(too_wide_at(&format!("<p>{body}</p>"), 1), []);
    }

    #[test]
    fn long_words_are_split_when_nothing_else_helps() {
        let word = "x".repeat(40);
        let mut paragraph = Broken::new(&format!("<p>see {word} there</p>"), 200);
        let lines = paragraph.lines();
        assert!(lines.len() > 3);
        assert_eq!(lines.concat().replace(' ', ""), format!("see{word}there"));
        for line in 0..lines.len() {
            assert!(paragraph.edges(line).1 <= 200);
        }
    }

    #[test]
    fn headings_are_hyphenated_only_if_a_word_is_too_wide() {
        let heading = "<h4>An extraordinary understanding</h4>";
        assert_eq!(
            Broken::new(heading, 420).lines(),
            ["An extraordinary", "understanding"]
        );
        assert_eq!(
            Broken::new("<h4>understanding</h4>", 200).lines(),
            ["under-", "standing"]
        );
    }

    #[test]
    fn imitates_small_capitals_that_the_font_lacks() {
        let body = "<p><i style='font-variant: small-caps'>Abc</i></p>";
        let mut own = Broken::new(body, 560);
        assert_eq!(own.glyphs(0).len(), 1);

        let capitals = |paragraph: &mut Broken| -> Vec<(u16, Unit)> {
            let runs = paragraph.glyphs(0);
            runs.iter()
                .flat_map(|run| run.glyphs.iter().map(|glyph| (glyph.id, run.size)))
                .collect()
        };
        let serif = |settings: &mut Settings, _: &mut ParagraphStyle| settings.family = 1;
        let imitated = capitals(&mut Broken::with(body, 560, serif));
        let real = capitals(&mut Broken::with("<p><i>ABC</i></p>", 560, serif));
        let ids = |glyphs: &[(u16, Unit)]| -> Vec<u16> { glyphs.iter().map(|g| g.0).collect() };
        assert_eq!(ids(&imitated), ids(&real));
        let sizes: Vec<Unit> = imitated.iter().map(|glyph| glyph.1 / PIXEL).collect();
        assert_eq!(sizes, [40, 32, 32]);
    }

    #[test]
    fn capitals_keep_their_length_in_bytes() {
        assert_eq!(
            shown_text("na\u{ef}ve stra\u{df}e", true),
            "NA\u{cf}VE STRA\u{df}E"
        );
        assert_eq!(shown_text("abc", false), "abc");
    }

    #[test]
    fn raises_superscripts_and_lowers_subscripts() {
        let mut paragraph = Broken::new("<p>a<sup>2</sup><sub>3</sub></p>", 560);
        let runs = paragraph.glyphs(0);
        let glyphs = runs.iter().flat_map(|run| &run.glyphs);
        let y: Vec<Unit> = glyphs.map(|glyph| glyph.y / PIXEL).collect();
        assert_eq!(y[0], 100);
        assert!(y[1] < 95 && y[2] > 103);
        assert!(runs[1].size < runs[0].size);
    }
}
