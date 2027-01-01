//! A finger that slides up or down along an edge of the page changes the light
//! of the screen: the left edge its brightness, the right one its warmth.

/// The width of an edge in percent of the screen, as in Kobo's reader.
const EDGE: i32 = 13;
/// How far up or down a slide starts: about 17 mm at 300 dpi, twice as far as a
/// swipe, to keep page swipes from changing the light.
const SHORTEST_SLIDE: i32 = 200;
/// The ends of the colour temperature, in Kelvin.
const WARMEST: i32 = 1500;
const COLDEST: i32 = 6400;

/// Whether a move on a page without a panel goes up or down and not sideways:
/// more than twice as far, about 63 degrees from horizontal. `right` and `down`
/// are distances. A swipe and a slide must agree on it.
pub(crate) fn is_upright(right: i32, down: i32) -> bool {
    down > 2 * right
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    /// In percent. 0 is off.
    Brightness,
    /// In Kelvin, so a warmer light has a lower number.
    Warmth,
}

impl Light {
    /// What a finger that is still down changes, if anything.
    pub fn of(width: i32, from: (i32, i32), to: (i32, i32)) -> Option<Self> {
        let (right, down) = ((to.0 - from.0).abs(), (to.1 - from.1).abs());
        if down < SHORTEST_SLIDE || !is_upright(right, down) {
            return None;
        }
        let edge = width * EDGE / 100;
        if from.0 < edge {
            Some(Light::Brightness)
        } else if from.0 >= width - edge {
            Some(Light::Warmth)
        } else {
            None
        }
    }

    /// The new value, after the finger has moved up by `up` pixels. The height
    /// of the screen is the whole range, as in Kobo's reader.
    pub fn level(self, start: i32, up: i32, height: i32) -> i32 {
        match self {
            Light::Brightness => (start + 100 * up / height).clamp(0, 100),
            Light::Warmth => (start - (COLDEST - WARMEST) * up / height).clamp(WARMEST, COLDEST),
        }
    }

    /// A value as the user sees it, in percent. For warmth, 0 is the coldest
    /// and 100 the warmest, so up is more for both lights.
    pub fn percent(self, level: i32) -> i32 {
        match self {
            Light::Brightness => level,
            Light::Warmth => {
                let range = COLDEST - WARMEST;
                (100 * (COLDEST - level) + range / 2) / range
            }
        }
    }

    /// The value that the user sees as `percent`.
    pub fn level_at(self, percent: i32) -> i32 {
        match self {
            Light::Brightness => percent,
            Light::Warmth => COLDEST - (COLDEST - WARMEST) * percent / 100,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(from: (i32, i32), to: (i32, i32)) -> Option<Light> {
        Light::of(1072, from, to)
    }

    #[test]
    fn a_slide_along_an_edge_changes_the_light() {
        assert_eq!(of((138, 700), (150, 500)), Some(Light::Brightness));
        assert_eq!(of((933, 700), (933, 900)), Some(Light::Warmth));
        assert_eq!(of((139, 700), (139, 300)), None, "not at an edge");
        assert_eq!(of((932, 700), (932, 300)), None, "not at an edge");
    }

    #[test]
    fn a_slide_starts_after_200_px_up_or_down() {
        for (x, light) in [(20, Light::Brightness), (1060, Light::Warmth)] {
            for way in [-1, 1] {
                assert_eq!(of((x, 700), (x, 700 + way * 199)), None);
                assert_eq!(of((x, 700), (x, 700 + way * 200)), Some(light));
            }
        }
    }

    #[test]
    fn a_slide_goes_more_than_twice_as_far_up_or_down_as_to_the_side() {
        for (x, light) in [(20, Light::Brightness), (1060, Light::Warmth)] {
            for (side, way) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
                assert_eq!(of((x, 700), (x + side * 99, 700 + way * 200)), Some(light));
                assert_eq!(of((x, 700), (x + side * 100, 700 + way * 200)), None);
            }
        }
    }

    #[test]
    fn a_tap_and_a_swipe_at_an_edge_do_not() {
        assert_eq!(of((20, 700), (25, 601)), None, "still a tap");
        assert_eq!(of((1060, 700), (760, 500)), None);
        assert_eq!(of((20, 700), (320, 900)), None);
    }

    #[test]
    fn up_is_brighter_and_warmer() {
        let brightness = |start, up| Light::Brightness.level(start, up, 1448);
        assert_eq!(brightness(42, 0), 42);
        assert_eq!(brightness(42, 145), 52);
        assert_eq!(brightness(42, -145), 32);
        assert_eq!((brightness(42, 1448), brightness(42, -1448)), (100, 0));
        let warmth = |start, up| Light::Warmth.level(start, up, 1448);
        assert_eq!(warmth(4000, 0), 4000);
        assert_eq!(warmth(6400, 1448), 1500);
        assert_eq!((warmth(4000, 1448), warmth(4000, -1448)), (1500, 6400));
    }

    #[test]
    fn says_a_value_in_percent() {
        assert_eq!(Light::Brightness.percent(45), 45);
        let warmth = [6400, 4930, 4900, 1500].map(|kelvin| Light::Warmth.percent(kelvin));
        assert_eq!(warmth, [0, 30, 31, 100], "warmer is more");
    }

    #[test]
    fn a_percent_has_a_value_that_gives_it_back() {
        for light in [Light::Brightness, Light::Warmth] {
            for percent in 0..=100 {
                assert_eq!(light.percent(light.level_at(percent)), percent);
            }
        }
        let warmth = [0, 100].map(|percent| Light::Warmth.level_at(percent));
        assert_eq!(warmth, [6400, 1500]);
    }
}
