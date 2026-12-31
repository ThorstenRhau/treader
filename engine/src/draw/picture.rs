//! The pictures of a book: JPEG, PNG and GIF. A picture is read row by row,
//! scaled to its area on the page and dithered to the 16 levels of the panel.

use std::io::Cursor;

use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::{JpegDecoder, ScanlineReadStatus};

use super::GrayImage;
use crate::layout::Area;

/// Larger pictures are not read. A small file can claim any size, the decoders
/// make room for it, and if memory runs out, the process ends. The largest
/// picture in real books has 6,956 pixels on a side and 6.5 million in all.
const LONGEST_SIDE: usize = 1 << 14;
const MOST_PIXELS: usize = 1 << 24;

/// Less for a picture that its decoder keeps whole in memory: a progressive
/// JPEG, one that has its colors one after another, or an interlaced PNG. At
/// the limit, such a picture takes 107 MB.
const MOST_PIXELS_KEPT_WHOLE: usize = 1 << 23;

/// The weights of the pixels that make up a new one add up to this.
const WHOLE: u32 = 1 << 12;

/// The order in which the pixels of an 8 x 8 square turn to the next lighter
/// gray (Bayer).
const PATTERN: [[u32; 8]; 8] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

/// The width and height from the header, or None if the bytes do not start a
/// JPEG, PNG or GIF file.
pub fn size(bytes: &[u8]) -> Option<(u32, u32)> {
    let (width, height) = match bytes {
        [
            0x89,
            b'P',
            b'N',
            b'G',
            b'\r',
            b'\n',
            0x1a,
            b'\n',
            chunk @ ..,
        ] => {
            // The header chunk is always the first one.
            let [_, _, _, _, b'I', b'H', b'D', b'R', sizes @ ..] = chunk else {
                return None;
            };
            let (width, rest) = sizes.split_first_chunk()?;
            let height = rest.first_chunk()?;
            (u32::from_be_bytes(*width), u32::from_be_bytes(*height))
        }
        [
            b'G',
            b'I',
            b'F',
            b'8',
            b'7' | b'9',
            b'a',
            w0,
            w1,
            h0,
            h1,
            ..,
        ] => (
            u16::from_le_bytes([*w0, *w1]).into(),
            u16::from_le_bytes([*h0, *h1]).into(),
        ),
        [0xff, 0xd8, segments @ ..] => jpeg_size(segments)?,
        _ => return None,
    };
    (width > 0 && height > 0).then_some((width, height))
}

/// Passes over the segments of a JPEG file up to the start of its frame, which
/// has the size.
fn jpeg_size(mut rest: &[u8]) -> Option<(u32, u32)> {
    loop {
        rest = match rest {
            // Any number of these bytes may stand before a marker.
            [0xff, 0xff, ..] => &rest[1..],
            // Markers without a length.
            [0xff, 0x01 | 0xd0..=0xd7, ..] => &rest[2..],
            // The start of a frame. The other three numbers in this range are
            // tables.
            [0xff, marker @ 0xc0..=0xcf, _, _, _, h0, h1, w0, w1, ..]
                if !matches!(marker, 0xc4 | 0xc8 | 0xcc) =>
            {
                let number = |a, b| u32::from(u16::from_be_bytes([a, b]));
                return Some((number(*w0, *w1), number(*h0, *h1)));
            }
            // The data or the end of the file, without a frame before it.
            [0xff, 0xd9 | 0xda, ..] => return None,
            [0xff, _, l0, l1, ..] => rest.get(2 + usize::from(u16::from_be_bytes([*l0, *l1]))..)?,
            _ => return None,
        };
    }
}

/// Draws a picture over an area of the page, which should have its shape. None
/// if it cannot be read, and the area may then be partly drawn.
pub fn draw(bytes: &[u8], area: Area, page: &mut GrayImage) -> Option<()> {
    let (width, height) = size(bytes)?;
    let size = (width as usize, height as usize);
    if !is_readable(size) || area.width == 0 || area.height == 0 {
        return None;
    }
    let mut scaler = Scaler::new(size, (area.width.into(), area.height.into()));
    let mut put = |y, line: &mut [u8]| {
        dither(y, line);
        put_row(page, area.x.into(), usize::from(area.y) + y, line);
    };
    let mut rows = 0;
    let mut row = |line: &[u8]| {
        if rows < size.1 {
            scaler.add(line, &mut put);
        }
        rows += 1;
    };
    // Each reader makes sure that the decoder found the same size, so that
    // every row has the same width.
    match bytes {
        [0xff, ..] => read_jpeg(bytes, size, &mut row),
        [0x89, ..] => read_png(bytes, size, &mut row),
        _ => read_gif(bytes, size, &mut row),
    }?;
    (rows >= size.1).then_some(())
}

fn is_readable((width, height): (usize, usize)) -> bool {
    width <= LONGEST_SIDE && height <= LONGEST_SIDE && width * height <= MOST_PIXELS
}

/// Room for a large buffer, or None if there is no memory for it.
fn room(length: usize) -> Option<Vec<u8>> {
    let mut buffer = Vec::new();
    buffer.try_reserve_exact(length).ok()?;
    buffer.resize(length, 0);
    Some(buffer)
}

fn read_jpeg(bytes: &[u8], size: (usize, usize), row: &mut impl FnMut(&[u8])) -> Option<()> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::Luma);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().ok()?;
    let stored = decoder.input_colorspace();
    // CMYK cannot be read as gray, and the decoder would say so only after it
    // has read the whole picture.
    let is_cmyk = matches!(stored, Some(ColorSpace::CMYK | ColorSpace::YCCK));
    let is_too_large =
        decoder.buffers_all_coefficients()? && size.0 * size.1 > MOST_PIXELS_KEPT_WHOLE;
    if is_cmyk || is_too_large {
        return None;
    }
    // A file that stores RGB cannot be read as gray.
    let is_rgb = stored == Some(ColorSpace::RGB);
    if is_rgb {
        decoder.set_options(options.jpeg_set_out_colorspace(ColorSpace::RGB));
    }
    if decoder.dimensions()? != size {
        return None;
    }
    let channels = if is_rgb { 3 } else { 1 };
    let stride = size.0 * channels;
    let mut buffer = room(stride * 16)?;
    let mut gray = vec![0; size.0];
    let mut lines = decoder.scanline_output();
    loop {
        match lines.read_scanlines(&mut buffer, stride).ok()? {
            ScanlineReadStatus::RowsProcessed { rows } if rows > 0 => {
                for line in buffer.chunks_exact(stride).take(rows) {
                    to_gray(line, channels, &mut gray);
                    row(&gray);
                }
            }
            ScanlineReadStatus::Complete => return Some(()),
            // The file ends early.
            _ => return None,
        }
    }
}

fn read_png(bytes: &[u8], size: (usize, usize), row: &mut impl FnMut(&[u8])) -> Option<()> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    let mut reader = decoder.read_info().ok()?;
    let (width, height, interlaced) = {
        let info = reader.info();
        // The crate, png 0.18.1, panics at a palette that ends within a color.
        if info.color_type == png::ColorType::Indexed
            && info
                .palette
                .as_ref()
                .is_some_and(|palette| palette.len() % 3 != 0)
        {
            return None;
        }
        (info.width as usize, info.height as usize, info.interlaced)
    };
    if (width, height) != size || (interlaced && width * height > MOST_PIXELS_KEPT_WHOLE) {
        return None;
    }
    let channels = reader.output_color_type().0.samples();
    let stride = width * channels;
    let mut gray = vec![0; width];
    let mut add = |line: &[u8]| {
        (line.len() == stride).then(|| {
            to_gray(line, channels, &mut gray);
            row(&gray);
        })
    };
    if interlaced {
        // Its rows come in seven passes, so the whole of it is read first.
        let mut all = room(reader.output_buffer_size()?)?;
        reader.next_frame(&mut all).ok()?;
        all.chunks_exact(stride).try_for_each(add)
    } else {
        while let Some(line) = reader.next_row().ok()? {
            add(line.data())?;
        }
        Some(())
    }
}

/// Reads the first frame and places it on white.
fn read_gif(bytes: &[u8], size: (usize, usize), row: &mut impl FnMut(&[u8])) -> Option<()> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::Indexed);
    let mut decoder = options.read_info(Cursor::new(bytes)).ok()?;
    if (usize::from(decoder.width()), usize::from(decoder.height())) != size {
        return None;
    }
    let global = decoder.global_palette().map(<[u8]>::to_vec);
    let frame = decoder.next_frame_info().ok()??;
    let [left, top, width, height] =
        [frame.left, frame.top, frame.width, frame.height].map(usize::from);
    let palette = frame.palette.as_deref().or(global.as_deref())?;
    let mut grays = [255; 256];
    for (gray, &[r, g, b]) in grays.iter_mut().zip(palette.as_chunks().0) {
        *gray = luma(r, g, b);
    }
    if let Some(transparent) = frame.transparent {
        grays[usize::from(transparent)] = 255;
    }
    if !is_readable((width, height)) {
        return None;
    }
    let mut indices = room(width * height)?;
    decoder.read_into_buffer(&mut indices).ok()?;
    let mut line = vec![255; size.0];
    for y in 0..size.1 {
        line.fill(255);
        if let Some(y) = y.checked_sub(top).filter(|&y| y < height) {
            let part = &indices[y * width..][..width];
            for (pixel, &index) in line.iter_mut().skip(left).zip(part) {
                *pixel = grays[usize::from(index)];
            }
        }
        row(&line);
    }
    Some(())
}

/// Turns a row of gray, gray with alpha, RGB or RGBA pixels into gray ones.
/// Transparent parts show the white page.
fn to_gray(line: &[u8], channels: usize, gray: &mut [u8]) {
    for (pixel, gray) in line.chunks_exact(channels).zip(gray) {
        let (light, alpha) = match *pixel {
            [light] => (light, 255),
            [light, alpha] => (light, alpha),
            [r, g, b] => (luma(r, g, b), 255),
            [r, g, b, alpha, ..] => (luma(r, g, b), alpha),
            [] => (255, 255),
        };
        *gray = 255 - ((255 - u32::from(light)) * u32::from(alpha) / 255) as u8;
    }
}

fn luma(r: u8, g: u8, b: u8) -> u8 {
    ((u32::from(r) * 77 + u32::from(g) * 150 + u32::from(b) * 29) >> 8) as u8
}

/// The pixels of a row or column that make up one new pixel, and their weights.
struct Window {
    from: usize,
    weights: Vec<u16>,
}

/// A triangle filter. It reaches to the next pixels when a picture grows, and
/// over all that fall into the new pixel when it shrinks.
fn windows(old: usize, new: usize) -> Vec<Window> {
    let step = old as f32 / new as f32;
    let reach = step.max(1.0);
    (0..new)
        .map(|at| {
            let middle = (at as f32 + 0.5) * step - 0.5;
            let from = ((middle - reach).floor() + 1.0).max(0.0) as usize;
            let to = (((middle + reach).ceil() - 1.0) as usize).min(old - 1);
            let weight = |x: usize| (1.0 - (x as f32 - middle).abs() / reach).max(0.0);
            let sum: f32 = (from..=to).map(weight).sum();
            // Rounded as running sums, so that they add up to the whole.
            let (mut so_far, mut given) = (0.0, 0);
            let weights = (from..=to)
                .map(|x| {
                    so_far += weight(x);
                    let up_to_here = (so_far / sum * WHOLE as f32).round() as u32;
                    let share = up_to_here - given;
                    given = up_to_here;
                    share as u16
                })
                .collect();
            Window { from, weights }
        })
        .collect()
}

/// Makes a picture smaller or larger row by row, and keeps only the rows that
/// the next new one is made of.
struct Scaler {
    columns: Vec<Window>,
    rows: Vec<Window>,
    /// The last rows, already as wide as the result. Row `y` is the one at
    /// `y % kept`.
    ring: Vec<u8>,
    kept: usize,
    read: usize,
    written: usize,
    sums: Vec<u32>,
    line: Vec<u8>,
}

impl Scaler {
    fn new(old: (usize, usize), new: (usize, usize)) -> Self {
        let rows = windows(old.1, new.1);
        let kept = rows.iter().map(|window| window.weights.len()).max();
        let kept = kept.unwrap_or(1);
        Scaler {
            columns: windows(old.0, new.0),
            rows,
            ring: vec![0; kept * new.0],
            kept,
            read: 0,
            written: 0,
            sums: vec![0; new.0],
            line: vec![0; new.0],
        }
    }

    /// Takes the next row of the picture, and hands all new rows that are
    /// complete to `out`, with their numbers.
    fn add(&mut self, row: &[u8], out: &mut impl FnMut(usize, &mut [u8])) {
        let width = self.columns.len();
        let narrow = &mut self.ring[self.read % self.kept * width..][..width];
        for (pixel, window) in narrow.iter_mut().zip(&self.columns) {
            let parts = row[window.from..].iter().zip(&window.weights);
            let sum: u32 = parts
                .map(|(&p, &weight)| u32::from(p) * u32::from(weight))
                .sum();
            *pixel = ((sum + WHOLE / 2) / WHOLE) as u8;
        }
        self.read += 1;

        while let Some(window) = self.rows.get(self.written) {
            if window.from + window.weights.len() > self.read {
                return;
            }
            self.sums.fill(WHOLE / 2);
            for (y, &weight) in (window.from..).zip(&window.weights) {
                let part = &self.ring[y % self.kept * width..][..width];
                for (sum, &p) in self.sums.iter_mut().zip(part) {
                    *sum += u32::from(p) * u32::from(weight);
                }
            }
            for (pixel, sum) in self.line.iter_mut().zip(&self.sums) {
                *pixel = (sum / WHOLE) as u8;
            }
            out(self.written, &mut self.line);
            self.written += 1;
        }
    }
}

/// Turns a row into the 16 grays of the panel, which are multiples of 17. An
/// even gray between two of them becomes a fine pattern of both.
fn dither(y: usize, line: &mut [u8]) {
    for (x, pixel) in line.iter_mut().enumerate() {
        // In 64ths of a step between two grays.
        let value = u32::from(*pixel) * 64 / 17;
        *pixel = ((value + PATTERN[y % 8][x % 8]) / 64) as u8 * 17;
    }
}

/// Puts a row on the page, without what is beyond its edges.
fn put_row(page: &mut GrayImage, x: usize, y: usize, line: &[u8]) {
    if let Some(row) = page.pixels.chunks_exact_mut(page.width).nth(y) {
        for (pixel, &new) in row.iter_mut().skip(x).zip(line) {
            *pixel = new;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRAY: &[u8] = include_bytes!("../../test-pictures/gray.jpg");
    const COLOUR: &[u8] = include_bytes!("../../test-pictures/colour.jpg");
    const PROGRESSIVE: &[u8] = include_bytes!("../../test-pictures/progressive.jpg");
    const RGB: &[u8] = include_bytes!("../../test-pictures/rgb.jpg");
    const INTERLACED: &[u8] = include_bytes!("../../test-pictures/interlaced.png");

    /// The test pictures have four squares of 16 px with these grays, clockwise
    /// from the top left.
    const SQUARES: [u8; 4] = [0, 85, 255, 170];

    fn png(width: u32, height: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
        png_with(width, height, color, png::BitDepth::Eight, data, |_| {})
    }

    fn png_with(
        width: u32,
        height: u32,
        color: png::ColorType,
        depth: png::BitDepth,
        data: &[u8],
        setup: impl FnOnce(&mut png::Encoder<&mut Vec<u8>>),
    ) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        encoder.set_depth(depth);
        setup(&mut encoder);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(data).unwrap();
        writer.finish().unwrap();
        out
    }

    /// A GIF whose first frame covers a part of it, `[left, top, width,
    /// height]`, with the colors black, gray 170 and a transparent one.
    fn gif(width: u16, height: u16, part: [u16; 4], indices: &[u8]) -> Vec<u8> {
        let [left, top, frame_width, frame_height] = part;
        let mut out = Vec::new();
        let palette = [0, 0, 0, 170, 170, 170, 9, 9, 9];
        let mut encoder = gif::Encoder::new(&mut out, width, height, &palette).unwrap();
        let frame = gif::Frame {
            left,
            top,
            width: frame_width,
            height: frame_height,
            transparent: Some(2),
            buffer: indices.into(),
            ..gif::Frame::default()
        };
        encoder.write_frame(&frame).unwrap();
        drop(encoder);
        out
    }

    /// The picture drawn over a whole page of a size.
    fn drawn(bytes: &[u8], width: u16, height: u16) -> Option<GrayImage> {
        let mut page = GrayImage {
            width: width.into(),
            height: height.into(),
            pixels: vec![255; usize::from(width) * usize::from(height)],
        };
        let area = Area {
            x: 0,
            y: 0,
            width,
            height,
        };
        draw(bytes, area, &mut page)?;
        Some(page)
    }

    fn pixel(image: &GrayImage, x: usize, y: usize) -> u8 {
        image.pixels[y * image.width + x]
    }

    /// The mean gray of a part of an image.
    fn mean(image: &GrayImage, left: usize, top: usize, width: usize, height: usize) -> f32 {
        let rows = (top..top + height).flat_map(|y| (left..left + width).map(move |x| (x, y)));
        let sum: u32 = rows.map(|(x, y)| u32::from(pixel(image, x, y))).sum();
        sum as f32 / (width * height) as f32
    }

    /// The means of the four squares of a test picture, clockwise.
    fn squares(image: &GrayImage) -> [f32; 4] {
        [(0, 0), (16, 0), (16, 16), (0, 16)].map(|(x, y)| mean(image, x + 2, y + 2, 12, 12))
    }

    fn assert_squares(bytes: &[u8], name: &str) {
        let image = drawn(bytes, 32, 32).expect(name);
        for (mean, expected) in squares(&image).into_iter().zip(SQUARES) {
            assert!((mean - f32::from(expected)).abs() < 4.0, "{name}: {mean}");
        }
    }

    /// The CRC that ends a chunk of a PNG file.
    fn crc(bytes: &[u8]) -> u32 {
        !bytes.iter().fold(!0, |crc, &byte| {
            (0..8).fold(crc ^ u32::from(byte), |crc, _| {
                (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1))
            })
        })
    }

    /// A PNG of 2 x 1 pixels whose palette lacks its last byte.
    fn png_with_a_short_palette(color: png::ColorType, data: &[u8]) -> Vec<u8> {
        let mut bytes = png_with(2, 1, color, png::BitDepth::Eight, data, |encoder| {
            encoder.set_palette(&[0, 0, 0, 170, 170, 170][..]);
        });
        let name = bytes.windows(4).position(|w| w == b"PLTE").unwrap();
        bytes[name - 4..name].copy_from_slice(&5u32.to_be_bytes());
        bytes.remove(name + 9);
        let sum = crc(&bytes[name..name + 9]);
        bytes[name + 9..name + 13].copy_from_slice(&sum.to_be_bytes());
        bytes
    }

    #[test]
    fn a_png_with_a_part_of_a_color_in_its_palette_is_not_drawn() {
        let bytes = png_with_a_short_palette(png::ColorType::Indexed, &[0, 1]);
        assert!(drawn(&bytes, 2, 1).is_none());
        // Without indices the palette is only a hint, and does not matter.
        let bytes = png_with_a_short_palette(png::ColorType::Rgb, &[0, 0, 0, 255, 255, 255]);
        assert!(drawn(&bytes, 2, 1).is_some());
    }

    fn png_claiming(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = png(1, 1, png::ColorType::Grayscale, &[0]);
        bytes[16..20].copy_from_slice(&width.to_be_bytes());
        bytes[20..24].copy_from_slice(&height.to_be_bytes());
        let sum = crc(&bytes[12..29]);
        bytes[29..33].copy_from_slice(&sum.to_be_bytes());
        bytes
    }

    fn jpeg_claiming(jpeg: &[u8], width: u16, height: u16) -> Vec<u8> {
        let mut bytes = jpeg.to_vec();
        let frame = bytes
            .windows(2)
            .position(|pair| pair[0] == 0xff && (0xc0..=0xc2).contains(&pair[1]))
            .unwrap();
        bytes[frame + 5..frame + 7].copy_from_slice(&height.to_be_bytes());
        bytes[frame + 7..frame + 9].copy_from_slice(&width.to_be_bytes());
        bytes
    }

    #[test]
    fn reads_the_size_from_the_header() {
        for bytes in [GRAY, COLOUR, PROGRESSIVE, RGB, INTERLACED] {
            assert_eq!(size(bytes), Some((32, 32)));
        }
        assert_eq!(size(&png_claiming(300, 70_000)), Some((300, 70_000)));
        let gif = gif(300, 2, [0, 0, 1, 1], &[0]);
        assert_eq!(size(&gif), Some((300, 2)));
        assert_eq!(size(&jpeg_claiming(GRAY, 9, 700)), Some((9, 700)));
        // A marker may have more of its first byte before it.
        let filled = [&GRAY[..2], &[0xff, 0xff], &GRAY[2..]].concat();
        assert_eq!(size(&filled), Some((32, 32)));
    }

    #[test]
    fn other_files_and_cut_headers_have_no_size() {
        let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'/>";
        for bytes in [&b""[..], b"text", svg, b"RIFF\0\0\0\0WEBPVP8 "] {
            assert_eq!(size(bytes), None);
        }
        let png = png(1, 1, png::ColorType::Grayscale, &[0]);
        let gif = gif(1, 1, [0, 0, 1, 1], &[0]);
        let frame = GRAY
            .windows(2)
            .position(|pair| pair == [0xff, 0xc0])
            .unwrap();
        for bytes in [&png[..23], &gif[..9], &GRAY[..frame + 8], &GRAY[..3]] {
            assert_eq!(size(bytes), None);
        }
        assert_eq!(size(&png_claiming(0, 4)), None);
    }

    #[test]
    fn a_gray_a_colour_a_progressive_and_an_rgb_jpeg_draw_the_same_pattern() {
        for (bytes, name) in [
            (GRAY, "gray"),
            (COLOUR, "colour"),
            (PROGRESSIVE, "progressive"),
            (RGB, "rgb"),
        ] {
            assert_squares(bytes, name);
        }
    }

    #[test]
    fn draws_png_with_a_palette_16_bits_and_interlacing() {
        assert_squares(INTERLACED, "interlaced");

        let indices: Vec<u8> = (0..32 * 32)
            .map(|at| match (at / 32 / 16, at % 32 / 16) {
                (0, 0) => 0,
                (0, 1) => 1,
                (1, 1) => 2,
                _ => 3,
            })
            .collect();
        let palette = SQUARES
            .iter()
            .flat_map(|&gray| [gray; 3])
            .collect::<Vec<_>>();
        let color = png::ColorType::Indexed;
        let with_palette = png_with(32, 32, color, png::BitDepth::Eight, &indices, |encoder| {
            encoder.set_palette(palette);
        });
        assert_squares(&with_palette, "palette");

        let deep: Vec<u8> = indices
            .iter()
            .flat_map(|&at| [SQUARES[usize::from(at)], 0])
            .collect();
        let color = png::ColorType::Grayscale;
        let deep = png_with(32, 32, color, png::BitDepth::Sixteen, &deep, |_| {});
        assert_squares(&deep, "16 bits");
    }

    #[test]
    fn transparent_parts_show_the_white_page() {
        // Black that is opaque, clear and half clear.
        let color = png::ColorType::GrayscaleAlpha;
        let data = [0, 255, 0, 0, 0, 128, 0, 255];
        let image = drawn(&png(4, 1, color, &data), 4, 1).unwrap();
        assert_eq!(image.pixels[..2], [0, 255]);
        assert!((119..=136).contains(&image.pixels[2]));

        let color = png::ColorType::Rgba;
        let data = [255, 0, 0, 0, 0, 0, 0, 255];
        assert_eq!(
            drawn(&png(2, 1, color, &data), 2, 1).unwrap().pixels,
            [255, 0]
        );
    }

    #[test]
    fn draws_the_first_frame_of_a_gif_at_its_place() {
        // Black at the left, gray in the middle and clear at the right.
        let indices: Vec<u8> = (0..24 * 8).map(|at| (at % 24 / 8) as u8).collect();
        let image = drawn(&gif(32, 16, [4, 2, 24, 8], &indices), 32, 16).unwrap();
        for (x, y, gray) in [
            (3, 5, 255),
            (4, 1, 255),
            (4, 2, 0),
            (11, 9, 0),
            (12, 9, 170),
            (19, 9, 170),
            (20, 9, 255),
            (4, 10, 255),
        ] {
            assert_eq!(pixel(&image, x, y), gray, "{x}, {y}");
        }
    }

    #[test]
    fn a_frame_may_reach_beyond_its_gif() {
        let image = drawn(&gif(4, 4, [2, 2, 4, 4], &[0; 16]), 4, 4).unwrap();
        assert_eq!(image.pixels.iter().filter(|&&gray| gray == 0).count(), 4);
        let outside = drawn(&gif(4, 4, [9, 9, 1, 1], &[0]), 4, 4).unwrap();
        assert_eq!(outside.pixels, [255; 16]);
    }

    #[test]
    fn scaling_keeps_flat_areas_flat() {
        for gray in [0, 85, 170, 255] {
            let picture = png(30, 20, png::ColorType::Grayscale, &[gray; 600]);
            for (width, height) in [(30, 20), (7, 5), (1, 1), (101, 67), (300, 2)] {
                let image = drawn(&picture, width, height).unwrap();
                assert!(
                    image.pixels.iter().all(|&p| p == gray),
                    "{width} x {height}"
                );
            }
        }
    }

    #[test]
    fn scaling_keeps_edges_where_they_are() {
        // Black on the left and on the top, else white.
        let data: Vec<u8> = (0..64 * 64)
            .map(|at| if at % 64 < 32 || at / 64 < 32 { 0 } else { 255 })
            .collect();
        let picture = png(64, 64, png::ColorType::Grayscale, &data);
        for side in [16, 160] {
            let image = drawn(&picture, side, side).unwrap();
            let side = usize::from(side);
            assert_eq!(pixel(&image, side / 4, side - 1), 0);
            assert_eq!(pixel(&image, side - 1, side / 4), 0);
            assert_eq!(pixel(&image, side - 1, side - 1), 255);
            // A quarter of the middle is white.
            let middle = mean(&image, side / 4, side / 4, side / 2, side / 2);
            assert!((middle - 64.0).abs() < 4.0, "{middle}");
        }
    }

    #[test]
    fn dithers_to_the_16_grays_of_the_panel() {
        for gray in [1, 8, 128, 200, 250] {
            let picture = png(16, 16, png::ColorType::Grayscale, &[gray; 256]);
            let image = drawn(&picture, 64, 64).unwrap();
            assert!(image.pixels.iter().all(|&p| p % 17 == 0));
            let mean = mean(&image, 0, 0, 64, 64);
            assert!((mean - f32::from(gray)).abs() < 0.6, "{gray}: {mean}");
        }
    }

    #[test]
    fn draws_only_in_its_area() {
        let picture = png(3, 3, png::ColorType::Grayscale, &[0; 9]);
        let mut page = drawn(&png(1, 1, png::ColorType::Grayscale, &[255]), 20, 10).unwrap();
        let area = Area {
            x: 4,
            y: 2,
            width: 5,
            height: 3,
        };
        draw(&picture, area, &mut page).unwrap();
        for y in 0..10 {
            for x in 0..20 {
                let inside = (4..9).contains(&x) && (2..5).contains(&y);
                assert_eq!(pixel(&page, x, y) == 0, inside, "{x}, {y}");
            }
        }
    }

    #[test]
    fn a_cut_or_damaged_picture_is_not_drawn() {
        let flat = png(64, 64, png::ColorType::Grayscale, &[9; 4096]);
        let gif = gif(64, 64, [0, 0, 64, 64], &[1; 4096]);
        for bytes in [GRAY, COLOUR, PROGRESSIVE, RGB, INTERLACED, &flat, &gif] {
            assert!(drawn(&bytes[..bytes.len() * 2 / 3], 32, 32).is_none());
        }
        let mut damaged = flat.clone();
        let middle = damaged.len() / 2;
        damaged[middle] ^= 0xff;
        assert!(drawn(&damaged, 32, 32).is_none());
    }

    /// The decoders make room for what a header claims, and a failed allocation
    /// ends the whole process.
    #[test]
    fn a_huge_picture_is_not_read() {
        let gif_screen = gif(60_000, 60_000, [0, 0, 1, 1], &[0]);
        let mut gif_frame = gif(1, 1, [0, 0, 1, 1], &[0]);
        let descriptor = gif_frame.iter().rposition(|&byte| byte == b',').unwrap();
        for (at, byte) in 60_000u16.to_le_bytes().repeat(2).into_iter().enumerate() {
            gif_frame[descriptor + 5 + at] = byte;
        }
        let huge = [
            png_claiming(60_000, 60_000),
            png_claiming(16_384, 16_384),
            png_claiming(100_000, 2),
            jpeg_claiming(GRAY, 60_000, 60_000),
            jpeg_claiming(PROGRESSIVE, 16_384, 16_384),
            gif_screen,
            gif_frame,
        ];
        for (number, bytes) in huge.iter().enumerate() {
            assert!(drawn(bytes, 32, 32).is_none(), "{number}");
        }
    }

    #[test]
    fn a_large_picture_that_would_be_kept_whole_is_not_read() {
        // 2,900 pixels square each, one in a progressive JPEG and one in an
        // interlaced PNG.
        let progressive = include_bytes!("../../test-pictures/large-progressive.jpg");
        let interlaced = include_bytes!("../../test-pictures/large-interlaced.png");
        for bytes in [&progressive[..], &interlaced[..]] {
            assert_eq!(size(bytes), Some((2900, 2900)));
            assert!(drawn(bytes, 32, 32).is_none());
        }
        // Read row by row, a picture of that size takes little memory.
        let rows = png(2900, 2900, png::ColorType::Grayscale, &vec![0; 2900 * 2900]);
        assert!(drawn(&rows, 32, 32).is_some());
    }

    /// Every cut and every changed byte of the test pictures, so that a panic in
    /// a decoder shows here.
    #[test]
    fn no_damage_makes_reading_fail_with_a_panic() {
        let gif = gif(16, 16, [1, 1, 8, 8], &[1; 64]);
        let flat = png(8, 8, png::ColorType::Rgb, &[9; 192]);
        for bytes in [GRAY, COLOUR, PROGRESSIVE, RGB, INTERLACED, &flat, &gif] {
            for at in 0..bytes.len() {
                let _ = drawn(&bytes[..at], 8, 8);
                for change in [0x01, 0x80, 0xff] {
                    let mut damaged = bytes.to_vec();
                    damaged[at] ^= change;
                    let _ = drawn(&damaged, 8, 8);
                }
            }
        }
    }
}
