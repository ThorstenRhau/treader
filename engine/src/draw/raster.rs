//! Turns the outline of a glyph into a small image of how much of each pixel
//! it covers.
//!
//! Every edge adds the area next to it to the pixels it crosses. A running sum
//! along each row then gives the exact coverage, without sampling. Where an
//! outline overlaps itself or another contour, pixels at the edges would count
//! twice and become too dark, so [`Outline::unite`] first drops the edges
//! inside of the letter.
//!
//! The arithmetic is in `f32`, but only with operations that IEEE 754 rounds
//! exactly: the four basic ones and the square root. All devices therefore get
//! the same images. Functions such as `hypot` and `powf` differ between
//! platforms and must stay out of here.

use std::ops::Range;

use skrifa::font::glyph::outline::PathSink;

/// The largest distance in pixels between a curve and the lines that replace
/// it.
const FLATNESS: f32 = 0.02;

/// The longest side in pixels of the image of a glyph. The longest side of a
/// screen is 1680. Without a limit, a book could ask for an image that takes
/// all memory, which ends the program.
pub const LONGEST_SIDE: usize = 1792;

/// An outline with this many corners gets no more lines for its curves. A curve
/// that fits in an image needs a few hundred, but a font can describe one that
/// would take all memory.
const MOST_POINTS: usize = 1 << 16;

/// Relative to the origin of the glyph, in pixels, with y pointing down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// An outline as polygons. Font readers draw into it as a `PathSink`.
#[derive(Debug, Clone, Default)]
pub struct Outline {
    /// The corners of all contours. Two in a row differ as a font gives them,
    /// but [`map_heights`](Self::map_heights) can move them to one place.
    points: Vec<Point>,
    contours: Vec<Range<usize>>,
    /// The edges to draw in place of the contours, if those overlap.
    united: Option<Vec<(Point, Point)>>,
}

/// An edge that is not level.
struct Edge {
    upper: Point,
    lower: Point,
    slope: f32,
    /// 1 if it runs down and -1 if it runs up.
    direction: i32,
    /// Where the part starts that is between ink and paper, if there is one.
    kept_from: Option<f32>,
}

/// How much of each pixel a glyph covers, from 0 to 255. Without an outline,
/// as for a space, the image has no pixels.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Coverage {
    /// The first column, counted from the origin of the glyph.
    pub left: i32,
    /// The first row, counted down from the baseline. Usually negative.
    pub top: i32,
    /// A multiple of 16, because 16 pixels are put on a page as fast as one.
    pub width: usize,
    /// One row after the other.
    pub pixels: Vec<u8>,
}

/// Keeps a buffer that is reused between glyphs.
#[derive(Default)]
pub struct Rasterizer {
    /// For each pixel, how much more the row covers there than in the pixel
    /// before.
    steps: Vec<f32>,
}

impl Point {
    /// The point that is `t` of the way to another one.
    fn towards(self, to: Self, t: f32) -> Self {
        Point {
            x: self.x + (to.x - self.x) * t,
            y: self.y + (to.y - self.y) * t,
        }
    }
}

impl Outline {
    /// Moves every edge outwards by `distance` pixels. Strokes become twice
    /// that much bolder, and the glyph stays in place. Counters become
    /// smaller, because their contours run the other way.
    pub fn embolden(&mut self, distance: f32) {
        // Fonts differ in which way the outer contours run.
        let area: f32 = self.edges().map(|(a, b)| a.x * b.y - b.x * a.y).sum();
        let distance = if area < 0.0 { -distance } else { distance };
        for contour in &self.contours {
            let points = &mut self.points[contour.clone()];
            let first = points[0];
            let mut before = normal(points[points.len() - 1], first);
            for index in 0..points.len() {
                let point = points[index];
                let after = normal(point, *points.get(index + 1).unwrap_or(&first));
                // The corner moves to where the two moved edges meet. For a
                // very sharp corner that is far away, so it moves less.
                let cosine = before.x * after.x + before.y * after.y;
                let scale = distance / (1.0 + cosine).max(0.5);
                points[index] = Point {
                    x: point.x + (before.x + after.x) * scale,
                    y: point.y + (before.y + after.y) * scale,
                };
                before = after;
            }
        }
    }

    /// Moves each point to another height above the baseline.
    pub fn map_heights(&mut self, map: impl Fn(f32) -> f32) {
        for point in &mut self.points {
            point.y = -map(-point.y);
        }
    }

    /// Moves the glyph up by `distance` pixels.
    pub fn raise(&mut self, distance: f32) {
        for point in &mut self.points {
            point.y -= distance;
        }
    }

    /// Lets the outline lean, to the right above the baseline.
    pub fn slant(&mut self, lean: f32) {
        for point in &mut self.points {
            point.x -= point.y * lean;
        }
    }

    /// Finds the edges that remain where the outline overlaps itself, so that
    /// drawing counts nothing twice.
    ///
    /// It goes down through the outline in bands in which no edge starts, ends
    /// or crosses another. In each, it goes over the edges from left to right
    /// and keeps those between ink and paper.
    pub fn unite(&mut self) {
        let edges = self.edges().filter(|(from, to)| from.y != to.y);
        let mut edges: Vec<Edge> = edges.map(Edge::new).collect();
        edges.sort_by(|a, b| a.upper.y.total_cmp(&b.upper.y));

        // The edges in the band, with their places at its top and bottom.
        let mut band: Vec<(f32, f32, usize)> = Vec::new();
        let (mut top, mut next) = (f32::MIN, 0);
        let mut cuts = Vec::new();
        let mut kept = Vec::new();
        let mut overlaps = false;
        while next < edges.len() || !band.is_empty() {
            band.retain(|&(.., edge)| edges[edge].lower.y > top);
            while next < edges.len() && edges[next].upper.y == top {
                band.push((0.0, 0.0, next));
                next += 1;
            }
            let start = edges.get(next).map_or(f32::MAX, |edge| edge.upper.y);
            let ends = band.iter().map(|&(.., edge)| edges[edge].lower.y);
            let bottom = ends.fold(start, f32::min);
            for (from, to, edge) in &mut band {
                (*from, *to) = (edges[*edge].x(top), edges[*edge].x(bottom));
            }
            band.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
            cuts.clear();
            if !band.is_sorted_by(|a, b| a.1 <= b.1) {
                for (index, a) in band.iter().enumerate() {
                    for b in band[index + 1..].iter().filter(|b| b.1 < a.1) {
                        let (before, after) = (b.0 - a.0, a.1 - b.1);
                        let cut = top + (bottom - top) * (before / (before + after));
                        // Rounding can put it below the band, and the walk
                        // would pass the edges that start there.
                        cuts.push(cut.min(bottom));
                    }
                }
                cuts.sort_by(f32::total_cmp);
            }
            cuts.push(bottom);
            for &cut in &cuts {
                if cut <= top {
                    continue;
                }
                if cuts.len() > 1 {
                    let middle = (top + cut) * 0.5;
                    let x = |edge: usize| edges[edge].x(middle);
                    band.sort_by(|a, b| x(a.2).total_cmp(&x(b.2)));
                }
                let mut winding = 0;
                for &(.., edge) in &band {
                    let edge = &mut edges[edge];
                    let was_paper = winding == 0;
                    winding += edge.direction;
                    if was_paper != (winding == 0) {
                        edge.kept_from.get_or_insert(top);
                    } else {
                        overlaps = true;
                        kept.extend(edge.kept_from.take().map(|from| edge.part(from, top)));
                    }
                }
                top = cut;
            }
        }
        if overlaps {
            let ends = edges.iter();
            kept.extend(ends.filter_map(|edge| Some(edge.part(edge.kept_from?, edge.lower.y))));
            self.united = Some(kept);
        }
    }

    /// Whether every point has a place. [`unite`](Self::unite) never returns
    /// otherwise.
    pub fn is_finite(&self) -> bool {
        let mut points = self.points.iter();
        points.all(|point| point.x.is_finite() && point.y.is_finite())
    }

    /// The highest point, counted down from the baseline.
    pub fn top(&self) -> f32 {
        self.bounds()[1]
    }

    fn edges(&self) -> impl Iterator<Item = (Point, Point)> {
        self.contours.iter().flat_map(|contour| {
            let points = &self.points[contour.clone()];
            let next = points.iter().cycle().skip(1);
            points.iter().zip(next).map(|(from, to)| (*from, *to))
        })
    }

    /// The end of the last contour that is closed.
    fn closed(&self) -> usize {
        self.contours.last().map_or(0, |contour| contour.end)
    }

    fn position(&self) -> Point {
        self.points[self.points.len() - 1]
    }

    /// The lines that a curve gets which needs `count`: what is left of
    /// [`MOST_POINTS`], but at least one.
    fn at_most(&self, count: u32) -> u32 {
        let left = MOST_POINTS.saturating_sub(self.points.len()) as u32;
        count.min(left.max(1))
    }

    fn add(&mut self, point: Point) {
        if self.points.len() == self.closed() || self.position() != point {
            self.points.push(point);
        }
    }

    /// The left, top, right and bottom side of the box around the outline.
    fn bounds(&self) -> [f32; 4] {
        let none = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        self.points.iter().fold(none, |bounds, point| {
            [
                bounds[0].min(point.x),
                bounds[1].min(point.y),
                bounds[2].max(point.x),
                bounds[3].max(point.y),
            ]
        })
    }
}

impl Edge {
    fn new((from, to): (Point, Point)) -> Self {
        let (direction, upper, lower) = match from.y < to.y {
            true => (1, from, to),
            false => (-1, to, from),
        };
        Edge {
            upper,
            lower,
            slope: (lower.x - upper.x) / (lower.y - upper.y),
            direction,
            kept_from: None,
        }
    }

    fn x(&self, y: f32) -> f32 {
        match y == self.lower.y {
            true => self.lower.x,
            false => self.upper.x + (y - self.upper.y) * self.slope,
        }
    }

    /// The part between two heights, in the direction of the edge.
    fn part(&self, top: f32, bottom: f32) -> (Point, Point) {
        let [top, bottom] = [top, bottom].map(|y| Point { x: self.x(y), y });
        match self.direction {
            1 => (top, bottom),
            _ => (bottom, top),
        }
    }
}

/// The direction out of a shape whose edges have the shape on their right. Zero
/// for an edge without length, whose direction would not be a number.
fn normal(from: Point, to: Point) -> Point {
    let (x, y) = (to.x - from.x, to.y - from.y);
    let length = (x * x + y * y).sqrt();
    if length == 0.0 {
        return Point { x: 0.0, y: 0.0 };
    }
    Point {
        x: y / length,
        y: -x / length,
    }
}

/// How many lines a curve needs. The distance between a curve and its lines
/// falls with the square of their number. It starts from the second difference
/// of the control points, times `factor`.
fn line_count([a, b, c]: [Point; 3], factor: f32) -> u32 {
    let (x, y) = (a.x - 2.0 * b.x + c.x, a.y - 2.0 * b.y + c.y);
    let distance = (x * x + y * y).sqrt() * factor;
    (distance / FLATNESS).sqrt().ceil().max(1.0) as u32
}

impl PathSink for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.add(Point { x, y: -y });
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.add(Point { x, y: -y });
    }

    fn quad_to(&mut self, ax: f32, ay: f32, x: f32, y: f32) {
        let (from, a, to) = (self.position(), Point { x: ax, y: -ay }, Point { x, y: -y });
        let count = self.at_most(line_count([from, a, to], 0.25));
        for line in 1..count {
            let t = line as f32 / count as f32;
            self.add(from.towards(a, t).towards(a.towards(to, t), t));
        }
        self.add(to);
    }

    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        let (from, a, b, to) = (
            self.position(),
            Point { x: ax, y: -ay },
            Point { x: bx, y: -by },
            Point { x, y: -y },
        );
        let count = line_count([from, a, b], 0.75).max(line_count([a, b, to], 0.75));
        let count = self.at_most(count);
        for line in 1..count {
            let t = line as f32 / count as f32;
            let (p, q, r) = (from.towards(a, t), a.towards(b, t), b.towards(to, t));
            self.add(p.towards(q, t).towards(q.towards(r, t), t));
        }
        self.add(to);
    }

    fn close(&mut self) {
        let start = self.closed();
        while self.points.len() > start + 1 && self.position() == self.points[start] {
            self.points.pop();
        }
        // A contour with fewer than three points has no area.
        if self.points.len() < start + 3 {
            self.points.truncate(start);
        } else {
            self.contours.push(start..self.points.len());
        }
    }
}

impl Rasterizer {
    /// Draws an outline, moved `shift` pixels to the right. One that is larger
    /// than [`LONGEST_SIDE`] gets no pixels, like one without contours.
    pub fn draw(&mut self, outline: &Outline, shift: f32) -> Coverage {
        if outline.contours.is_empty() {
            return Coverage::default();
        }
        let [left, top, right, bottom] = outline.bounds();
        let (left, top) = ((left + shift).floor(), top.floor());
        let (width, height) = ((right + shift).ceil() - left, bottom.ceil() - top);
        if width.max(height) > LONGEST_SIDE as f32 {
            return Coverage::default();
        }
        let width = (width as usize).next_multiple_of(16);
        let height = height as usize;
        // An edge also writes one step to the right of its last pixel.
        let row = width + 1;
        self.steps.clear();
        self.steps.resize(row * height, 0.0);
        let to_image = |point: Point| Point {
            x: point.x + shift - left,
            y: point.y - top,
        };
        let mut add = |(from, to)| self.add_edge(row, to_image(from), to_image(to));
        match &outline.united {
            Some(edges) => edges.iter().copied().for_each(add),
            None => outline.edges().for_each(&mut add),
        }

        let mut pixels = Vec::with_capacity(width * height);
        for steps in self.steps.chunks_exact(row) {
            let mut sum = 0.0;
            pixels.extend(steps[..width].iter().map(|step| {
                sum += step;
                // The sign depends on which way the contours run. Rounding can
                // take the sum a little over 1.
                (f32::min(f32::abs(sum), 1.0) * 255.0 + 0.5) as u8
            }));
        }
        Coverage {
            left: left as i32,
            top: top as i32,
            width,
            pixels,
        }
    }

    /// Adds the area between an edge and the right side of the image.
    fn add_edge(&mut self, row: usize, from: Point, to: Point) {
        if from.y == to.y {
            return;
        }
        let (direction, upper, lower) = match from.y < to.y {
            true => (1.0, from, to),
            false => (-1.0, to, from),
        };
        let slope = (lower.x - upper.x) / (lower.y - upper.y);
        // Rounding must not push the edge out of the image.
        let x_at = |y: f32| (upper.x + (y - upper.y) * slope).clamp(0.0, (row - 1) as f32);

        let first = upper.y as usize;
        let steps = self.steps.chunks_exact_mut(row).enumerate().skip(first);
        let (mut top, mut x) = (upper.y, x_at(upper.y));
        for (y, steps) in steps.take(lower.y.ceil() as usize - first) {
            let bottom = lower.y.min((y + 1) as f32);
            let next = x_at(bottom);
            add_in_row(steps, x.min(next), x.max(next), (bottom - top) * direction);
            (top, x) = (bottom, next);
        }
    }
}

/// Adds the part of an edge that is in one row of pixels, runs from `x0` to
/// `x1` and has the given height. The row covers that height to the right of
/// it.
fn add_in_row(steps: &mut [f32], x0: f32, x1: f32, height: f32) {
    let first = x0 as usize;
    if x1 <= (first + 1) as f32 {
        // The edge stays in one pixel, which it covers from its middle.
        let covered = height * (1.0 - ((x0 + x1) * 0.5 - first as f32));
        steps[first] += covered;
        if let Some(next) = steps.get_mut(first + 1) {
            *next += height - covered;
        }
        return;
    }
    let slope = height / (x1 - x0);
    let mut covered = 0.0;
    let mut column = first;
    while (column as f32) < x1 {
        let left = x0.max(column as f32);
        let right = x1.min((column + 1) as f32);
        // The parts of the edge to the left of this pixel and inside it.
        let before = (left - x0) * slope;
        let inside = (right - left) * slope;
        let now = before + inside * (1.0 - ((left + right) * 0.5 - column as f32));
        steps[column] += now - covered;
        covered = now;
        column += 1;
    }
    if let Some(next) = steps.get_mut(column) {
        *next += height - covered;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::glyphs::tests::outlines;

    /// A polygon with y pointing up.
    fn polygon(points: &[(f32, f32)]) -> Outline {
        let mut outline = Outline::default();
        add_contour(&mut outline, points);
        outline
    }

    fn add_contour(outline: &mut Outline, points: &[(f32, f32)]) {
        outline.move_to(points[0].0, points[0].1);
        for &(x, y) in &points[1..] {
            outline.line_to(x, y);
        }
        outline.close();
    }

    fn square(size: f32) -> Outline {
        polygon(&[(0.0, 0.0), (0.0, size), (size, size), (size, 0.0)])
    }

    fn draw(outline: &Outline, shift: f32) -> Coverage {
        Rasterizer::default().draw(outline, shift)
    }

    /// The rows of an image, without the empty pixels at their end.
    fn rows(image: &Coverage) -> Vec<&[u8]> {
        let rows = image.pixels.chunks_exact(image.width);
        let end = |row: &[u8]| row.iter().rposition(|pixel| *pixel > 0);
        rows.map(|row| &row[..end(row).map_or(0, |end| end + 1)])
            .collect()
    }

    /// The width and height of what an outline covers.
    fn extent(outline: &Outline) -> (f32, f32) {
        let xs = outline.points.iter().map(|point| point.x);
        let ys = outline.points.iter().map(|point| point.y);
        (
            xs.clone().fold(f32::MIN, f32::max) - xs.fold(f32::MAX, f32::min),
            ys.clone().fold(f32::MIN, f32::max) - ys.fold(f32::MAX, f32::min),
        )
    }

    /// The exact share of a pixel that an outline covers: each edge is cut at
    /// the sides of the pixel, and every piece adds the area to its right. Like
    /// the rasteriser, it counts places twice where an outline overlaps.
    fn exact_coverage(outline: &Outline, shift: f64, column: i32, row: i32) -> f64 {
        let mut area = 0.0;
        for (from, to) in outline.edges() {
            let place = |point: Point| {
                let x = f64::from(point.x) + shift - f64::from(column);
                (x, f64::from(point.y) - f64::from(row))
            };
            let ((x0, y0), (x1, y1)) = (place(from), place(to));
            if y0.max(y1) <= 0.0 || y0.min(y1) >= 1.0 {
                continue;
            }
            let mut cuts = vec![0.0, 1.0];
            for (a, b) in [(x0, x1), (y0, y1)] {
                cuts.extend([0.0, 1.0].map(|side| (side - a) / (b - a)));
            }
            cuts.retain(|cut| (0.0..=1.0).contains(cut));
            cuts.sort_by(f64::total_cmp);
            for pair in cuts.windows(2) {
                let middle = (pair[0] + pair[1]) / 2.0;
                if (0.0..1.0).contains(&(y0 + (y1 - y0) * middle)) {
                    let x = (x0 + (x1 - x0) * middle).clamp(0.0, 1.0);
                    area += (1.0 - x) * (y1 - y0) * (pair[1] - pair[0]);
                }
            }
        }
        area.abs().min(1.0)
    }

    #[test]
    fn a_square_on_whole_pixels_is_solid() {
        let image = draw(&square(2.0), 0.0);
        assert_eq!((image.left, image.top, image.width), (0, -2, 16));
        assert_eq!(rows(&image), [[255, 255], [255, 255]]);
    }

    #[test]
    fn a_shifted_square_covers_parts_of_two_columns() {
        assert_eq!(rows(&draw(&square(1.0), 0.25)), [[191, 64]]);
    }

    #[test]
    fn a_triangle_covers_half_of_its_pixel() {
        let image = draw(&polygon(&[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]), 0.0);
        assert_eq!(rows(&image), [[128]]);
    }

    #[test]
    fn outlines_without_area_give_no_image() {
        assert_eq!(draw(&Outline::default(), 0.25), Coverage::default());
        let line = polygon(&[(0.0, 0.0), (3.0, 1.0), (3.0, 1.0), (0.0, 0.0)]);
        assert_eq!(draw(&line, 0.0), Coverage::default());
    }

    #[test]
    fn glyphs_match_the_exact_area() {
        let mut compared = 0;
        for outline in outlines("agisQ&", &[1300, 2432], &[0, 2]) {
            for shift in [0.0, 0.25, 0.5, 0.75] {
                let image = draw(&outline, shift);
                for (index, value) in image.pixels.iter().enumerate() {
                    let column = image.left + (index % image.width) as i32;
                    let row = image.top + (index / image.width) as i32;
                    let exact = 255.0 * exact_coverage(&outline, shift.into(), column, row);
                    let difference = (f64::from(*value) - exact).abs();
                    assert!(difference < 0.51, "{value} instead of {exact}");
                    compared += 1;
                }
            }
        }
        assert!(compared > 50_000);
    }

    /// The share of each pixel of an image that an outline covers, without
    /// counting a place twice, from 64 lines through each row.
    fn covered_once(outline: &Outline, shift: f32, image: &Coverage) -> Vec<f32> {
        const LINES: usize = 64;
        let mut covered = vec![0.0; image.pixels.len()];
        for line in 0..image.pixels.len() / image.width * LINES {
            let y = image.top as f32 + (line as f32 + 0.5) / LINES as f32;
            let crossings = outline.edges().filter_map(|(from, to)| {
                let x = from.x + (to.x - from.x) * ((y - from.y) / (to.y - from.y));
                let direction = i32::from(from.y <= y) - i32::from(to.y <= y);
                (direction != 0).then_some((x + shift - image.left as f32, direction))
            });
            let mut crossings: Vec<_> = crossings.collect();
            crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
            let row = line / LINES * image.width;
            let mut winding = 0;
            for pair in crossings.windows(2) {
                winding += pair[0].1;
                if winding != 0 {
                    for column in pair[0].0 as usize..=pair[1].0 as usize {
                        let (left, right) = (column as f32, (column + 1) as f32);
                        let length = pair[1].0.min(right) - pair[0].0.max(left);
                        covered[row + column] += length / LINES as f32;
                    }
                }
            }
        }
        covered
    }

    #[test]
    fn overlapping_squares_are_counted_once() {
        // The second one is moved by half a pixel, so that they share pixels
        // at their edges. In one of the cases it is a part of the first.
        for (corner, size) in [(0.5, 2.0), (0.0, 1.5)] {
            let mut outline = square(2.0);
            let end = corner + size;
            add_contour(
                &mut outline,
                &[(corner, 0.0), (corner, 1.5), (end, 1.5), (end, 0.0)],
            );
            let once = covered_once(&outline, 0.25, &draw(&outline, 0.25));
            outline.unite();
            let image = draw(&outline, 0.25);
            let expected: Vec<u8> = once.iter().map(|c| (c * 255.0 + 0.5) as u8).collect();
            assert_eq!(image.pixels, expected);
        }
    }

    #[test]
    fn a_contour_that_crosses_itself_is_counted_once() {
        // Two bars that cross, drawn in one go as in the "H" of Amaron.
        let mut cross = polygon(&[
            (0.0, 2.5),
            (0.0, 4.5),
            (7.0, 4.5),
            (7.0, 2.5),
            (2.5, 2.5),
            (2.5, 7.0),
            (4.5, 7.0),
            (4.5, 0.0),
            (2.5, 0.0),
            (2.5, 2.5),
        ]);
        cross.unite();
        let image = draw(&cross, 0.0);
        let bar = [0, 0, 128, 255, 128];
        let edge = [128, 128, 191, 255, 191, 128, 128];
        let expected: [&[u8]; 7] = [&bar, &bar, &edge, &[255; 7], &edge, &bar, &bar];
        assert_eq!(rows(&image), expected);
    }

    #[test]
    fn overlapping_strokes_of_glyphs_are_counted_once() {
        let mut united = 0;
        for mut outline in outlines("HAakx8&", &[1300, 2432], &[0, 2]) {
            outline.unite();
            united += outline.united.is_some() as usize;
            for shift in [0.0, 0.25, 0.5, 0.75] {
                let image = draw(&outline, shift);
                let once = covered_once(&outline, shift, &image);
                for (value, once) in image.pixels.iter().zip(once) {
                    let difference = (f32::from(*value) / 255.0 - once).abs();
                    assert!(difference < 0.02, "{value} instead of {once}");
                }
            }
        }
        // Those of Amaron.
        assert!(united >= 4 * 6, "{united}");
    }

    #[test]
    fn a_crossing_that_rounds_to_below_its_band_ends_it() {
        // Two triangles whose edges cross at the very end of a band, where the
        // place of the crossing rounds to just below it.
        let mut outline = polygon(&[
            (10.72504, -1.9944553),
            (-15.96376, 5.576626),
            (10.138559, -17.985426),
        ]);
        add_contour(
            &mut outline,
            &[
                (1.1274538, 0.72818875),
                (-11.04932, -4.449484),
                (12.993641, 5.4301376),
            ],
        );
        outline.unite();
        let image = draw(&outline, 0.0);
        let once = covered_once(&outline, 0.0, &image);
        for (value, once) in image.pixels.iter().zip(once) {
            assert!((f32::from(*value) / 255.0 - once).abs() < 0.02);
        }
    }

    #[test]
    fn an_outline_without_overlaps_stays_as_it_is() {
        let mut ring = square(9.0);
        add_contour(&mut ring, &[(3.0, 3.0), (6.0, 3.0), (6.0, 6.0), (3.0, 6.0)]);
        for mut outline in [ring, Outline::default()] {
            outline.unite();
            assert!(outline.united.is_none());
        }
    }

    #[test]
    fn nothing_is_drawn_outside_the_image() {
        for outline in outlines("fjQ", &[2432], &[1]) {
            for shift in [0.0, 0.25, 0.5, 0.75] {
                let image = draw(&outline, shift);
                let height = (image.pixels.len() / image.width) as i32;
                let (right, bottom) = (image.left + image.width as i32, image.top + height);
                for row in image.top - 1..=bottom {
                    for column in image.left - 1..=right {
                        let inside = (image.left..right).contains(&column)
                            && (image.top..bottom).contains(&row);
                        let covered = exact_coverage(&outline, shift.into(), column, row);
                        assert!(inside || covered < 1e-3);
                    }
                }
            }
        }
    }

    #[test]
    fn lines_stay_close_to_the_curves_they_replace() {
        let mut quadratic = Outline::default();
        quadratic.move_to(0.0, 0.0);
        quadratic.quad_to(30.0, 0.0, 30.0, 40.0);
        quadratic.close();
        // The same curve with four control points.
        let mut cubic = Outline::default();
        cubic.move_to(0.0, 0.0);
        cubic.curve_to(20.0, 0.0, 30.0, 40.0 / 3.0, 30.0, 40.0);
        cubic.close();
        let exact: Vec<(f32, f32)> = (0..=1000)
            .map(|step| step as f32 / 1000.0)
            .map(|t| (60.0 * t * (1.0 - t) + 30.0 * t * t, 40.0 * t * t))
            .collect();
        let exact = draw(&polygon(&exact), 0.0);
        for outline in [quadratic, cubic] {
            assert!(outline.points.len() < 40);
            let image = draw(&outline, 0.0);
            let place = |image: &Coverage| (image.left, image.top, image.width);
            assert_eq!(place(&image), place(&exact));
            assert_eq!(image.pixels.len(), exact.pixels.len());
            for (pixel, exact) in image.pixels.iter().zip(&exact.pixels) {
                // A distance of 0.02 pixels covers 5 of 255, more on a diagonal.
                assert!(pixel.abs_diff(*exact) <= 8, "{pixel} instead of {exact}");
            }
        }
    }

    #[test]
    fn bolder_squares_grow_on_all_sides() {
        let mut outline = square(4.0);
        outline.embolden(0.5);
        let mut other_way = polygon(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)]);
        other_way.embolden(0.5);
        for outline in [outline, other_way] {
            let image = draw(&outline, 0.0);
            let (edge, inside) = ([64, 128, 128, 128, 128, 64], [128, 255, 255, 255, 255, 128]);
            assert_eq!((image.left, image.top), (-1, -5));
            assert_eq!(rows(&image), [edge, inside, inside, inside, inside, edge]);
        }
    }

    #[test]
    fn a_counter_becomes_smaller() {
        let mut ring = square(9.0);
        add_contour(&mut ring, &[(3.0, 3.0), (6.0, 3.0), (6.0, 6.0), (3.0, 6.0)]);
        ring.embolden(0.5);
        let image = draw(&ring, 0.0);
        let middle = [128, 255, 255, 255, 128, 0, 128, 255, 255, 255, 128];
        assert_eq!(rows(&image)[5], middle);
    }

    #[test]
    fn a_bolder_outline_with_two_equal_points_in_a_row_can_be_drawn() {
        // Rounding the heights gives a square whose last point is on its first.
        let mut outline = polygon(&[(0.0, 0.0), (0.0, 4.0), (4.0, 4.0), (4.0, 0.0), (0.0, 0.2)]);
        outline.map_heights(f32::round);
        outline.embolden(0.5);
        // `unite` never returns for a point that is not a number.
        assert!(outline.is_finite(), "{:?}", outline.points);
        outline.unite();
        // As a bolder square, but with that corner cut off.
        let (edge, inside) = ([64, 128, 128, 128, 128, 64], [128, 255, 255, 255, 255, 128]);
        let cut = [32, 128, 128, 128, 128, 64];
        assert_eq!(
            rows(&draw(&outline, 0.0)),
            [edge, inside, inside, inside, inside, cut]
        );
    }

    #[test]
    fn an_outline_larger_than_a_screen_gives_no_image() {
        let limit = LONGEST_SIDE as f32;
        let rectangle =
            |width, height| polygon(&[(0.0, 0.0), (0.0, height), (width, height), (width, 0.0)]);
        for (width, height) in [(limit, 1.0), (1.0, limit)] {
            let image = draw(&rectangle(width, height), 0.0);
            let inked = image.pixels.iter().filter(|&&pixel| pixel == 255).count();
            assert_eq!(inked, LONGEST_SIDE, "{width}, {height}");
        }
        let long = limit + 1.0;
        // Of the last one, the number of pixels has no place in a `usize`.
        for (width, height) in [(long, 1.0), (1.0, long), (1e30, 1e30)] {
            let mut rasterizer = Rasterizer::default();
            let image = rasterizer.draw(&rectangle(width, height), 0.0);
            assert_eq!(image, Coverage::default(), "{width}, {height}");
            assert_eq!(rasterizer.steps.capacity(), 0);
        }
    }

    #[test]
    fn huge_curves_do_not_fill_the_memory() {
        let mut outline = Outline::default();
        outline.move_to(0.0, 0.0);
        for _ in 0..3 {
            outline.quad_to(1e10, 1e10, 2e10, 0.0);
            outline.curve_to(2e10, -1e10, 0.0, -1e10, 0.0, 0.0);
        }
        outline.close();
        assert!(outline.points.len() <= MOST_POINTS + 6);
        // They still show how large the glyph is.
        assert!(extent(&outline).0 > 1e10);
    }

    #[test]
    fn a_sharp_tip_does_not_shoot_out() {
        let mut needle = polygon(&[(0.0, 0.0), (0.5, 30.0), (1.0, 0.0)]);
        needle.embolden(0.1);
        assert!(extent(&needle).1 < 30.0 + 2.0 * 0.2);
    }

    #[test]
    fn every_glyph_grows_evenly() {
        for thin in outlines("aegoxWM&", &[2432], &[0]) {
            let mut bold = thin.clone();
            bold.embolden(0.15);
            let (thin, bold) = (extent(&thin), extent(&bold));
            for growth in [bold.0 - thin.0, bold.1 - thin.1] {
                assert!((0.2..0.5).contains(&growth), "{growth}");
            }
        }
    }
}
