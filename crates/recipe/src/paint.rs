//! A colour as a person gives it, and how much colour fits in sRGB.

use serde::{Deserialize, Serialize};
use trueline_tokens::Color;
use trueline_tokens::color::Space;

/// Any opaque CSS colour. Read and written as CSS text.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Paint(Color);

impl Paint {
    pub fn parse(text: &str) -> Result<Self, String> {
        let color = Color::parse_css(text).filter(|c| c.components.iter().all(|v| v.is_finite()));
        let color = color.ok_or_else(|| format!("`{text}` is not a CSS colour. Write it like #1d4ed8 or oklch(0.46 0.17 262)"))?;
        if color.alpha < 1.0 {
            return Err(format!("`{text}` is see-through. Use a colour without transparency"));
        }
        // What cannot be written down again would change the next time the recipe is read.
        Color::parse_css(&color.css()).map(Self).ok_or_else(|| format!("`{text}` is not a CSS colour"))
    }

    pub fn css(&self) -> String {
        self.0.css()
    }

    /// For a sentence that people read, whatever way the colour was written in.
    pub fn hex(&self) -> String {
        self.used().0.hex()
    }

    /// The colour that goes into the tokens, and whether it is the one that was given.
    /// Colours that only some screens can show are brought back to the nearest that all can.
    pub(crate) fn used(&self) -> (Color, bool) {
        let exact = match self.0.space {
            Space::Srgb | Space::Hsl | Space::Hwb => true,
            Space::Oklch => {
                let [l, c, h] = self.0.components;
                fits(l, c, h, 1e-3)
            }
            _ => false,
        };
        if exact {
            return (self.0, true);
        }
        let [l, c, h] = self.0.oklch();
        let l = l.clamp(0.0, 1.0);
        (Color::new(Space::Oklch, [round(l, 3), floor(c.min(limit(l, h)), 3), round(h, 1)]), false)
    }
}

impl TryFrom<String> for Paint {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        Self::parse(&text)
    }
}

impl From<Paint> for String {
    fn from(p: Paint) -> Self {
        p.css()
    }
}

pub(crate) fn round(v: f64, digits: i32) -> f64 {
    let k = 10f64.powi(digits);
    (v * k).round() / k
}

fn floor(v: f64, digits: i32) -> f64 {
    let k = 10f64.powi(digits);
    (v * k + 1e-9).floor() / k
}

/// Linear sRGB without clipping, so it shows when a colour does not fit.
fn linear(l: f64, a: f64, b: f64) -> [f64; 3] {
    let x = (l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let y = (l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let z = (l - 0.089_484_177_5 * a - 1.291_485_548 * b).powi(3);
    [
        4.076_741_662_1 * x - 3.307_711_591_3 * y + 0.230_969_929_2 * z,
        -1.268_438_004_6 * x + 2.609_757_401_1 * y - 0.341_319_396_5 * z,
        -0.004_196_086_3 * x - 0.703_418_614_7 * y + 1.707_614_701 * z,
    ]
}

fn fits(l: f64, c: f64, h: f64, slack: f64) -> bool {
    let (sin, cos) = h.to_radians().sin_cos();
    linear(l, c * cos, c * sin).iter().all(|v| (-slack..=1.0 + slack).contains(v))
}

/// The most chroma that sRGB can show at this lightness and hue.
pub(crate) fn limit(l: f64, h: f64) -> f64 {
    let (mut inside, mut outside) = (0.0, 0.4);
    for _ in 0..16 {
        let c = (inside + outside) / 2.0;
        if fits(l, c, h, 1e-6) {
            inside = c;
        } else {
            outside = c;
        }
    }
    inside
}

/// An OKLCH colour with short numbers and no more chroma than sRGB can show.
pub(crate) fn oklch(l: f64, c: f64, h: f64) -> Color {
    let (l, h) = (round(l, 3), round(h.rem_euclid(360.0), 0) % 360.0);
    let c = floor(c.min(limit(l, h)), 3);
    Color::new(Space::Oklch, [l, c, if c == 0.0 { 0.0 } else { h }])
}

/// Degrees between two hues, 0 to 180.
pub(crate) fn gap(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_is_the_edge_of_srgb() {
        for hex in ["#ff0000", "#00ff00", "#ffff00", "#00ffff", "#ff00ff"] {
            let [l, c, h] = Color::parse_css(hex).unwrap().oklch();
            assert!((limit(l, h) - c).abs() < 2e-3, "{hex}: {} and {c}", limit(l, h));
        }
        // The edge bends inwards next to pure blue, so the limit there is on the careful side.
        assert!((0.25..0.314).contains(&limit(0.452, 264.05)));
        assert_eq!(limit(1.0, 200.0), 0.0);
    }

    #[test]
    fn colours_stay_as_given_when_every_screen_can_show_them() {
        for text in ["#ffd400", "hsl(24.6 95% 53.1%)", "oklch(0.46 0.175 262)", "oklch(0.452 0.3132 264.05)", "white"] {
            let p = Paint::parse(text).unwrap();
            assert!(p.used().1, "{text}");
            assert_eq!(Paint::parse(&p.css()).unwrap(), p);
        }
        let (c, exact) = Paint::parse("oklch(0.7 0.4 150)").unwrap().used();
        assert!(!exact && c.oklch()[1] < 0.22 && c.oklch()[0] == 0.7);
        assert!(!Paint::parse("color(display-p3 0 1 0)").unwrap().used().1);
        for wrong in ["", "blurple", "#ff000080", "oklch(nan 0 0)", "oklch(inf 0 0)"] {
            assert!(Paint::parse(wrong).is_err(), "{wrong}");
        }
    }
}
