//! The value of a light, in a small box in the middle of the screen, where a
//! thumb at an edge does not cover it.

use crate::layout::Area;
use crate::light::Light;
use crate::ui::{self, Align, Canvas, TITLE};

/// The look, in pixels. The box keeps its size for all values.
const WIDTH: u16 = 360;
const HEIGHT: u16 = 104;
const EDGE: u16 = 2;
/// From the top of the box to the baseline of its words.
const BASELINE: u16 = 66;

pub fn draw(light: Light, level: i32, canvas: &mut Canvas) {
    let screen = canvas.settings.screen;
    let area = Area {
        x: (screen.width - WIDTH) / 2,
        y: (screen.height - HEIGHT) / 2,
        width: WIDTH,
        height: HEIGHT,
    };
    let name = match light {
        Light::Brightness => "Brightness",
        Light::Warmth => "Warmth",
    };
    let words = format!("{name} {}%", light.percent(level));
    ui::frame(canvas.image, area, EDGE);
    let (middle, baseline) = (screen.width / 2, area.y + BASELINE);
    canvas.text_inside(area, &words, TITLE, middle, baseline, Align::Middle);
}
