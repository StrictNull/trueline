//! WCAG 2.2 contrast, and the smallest change that would make a pair pass.

use crate::color::{Color, Space};
use serde::Serialize;

pub fn luminance(c: &Color) -> f64 {
    let [r, g, b] = c.linear();
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Contrast between two opaque colours, 1 to 21.
pub fn ratio(a: &Color, b: &Color) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Contrast as seen on screen: `below` is what shows through a transparent background.
pub fn ratio_on(fg: &Color, bg: &Color, below: &Color) -> f64 {
    let bg = bg.over(below);
    ratio(&fg.over(&bg), &bg)
}

#[derive(Debug, Clone, Serialize)]
pub struct Option_ {
    /// Which of the two colours changes.
    pub change: &'static str,
    pub description: String,
    pub value: String,
    pub hex: String,
    pub ratio: f64,
}

fn css(c: &Color) -> String {
    let [l, ch, h] = c.oklch();
    format!("oklch({l:.3} {ch:.3} {h:.1})")
}

/// The contrast of a colour the way people copy it, as a hex value and as `oklch()`. Rounding can take it just below the minimum.
fn as_written(c: &Color, other: &Color) -> [f64; 2] {
    [c.hex(), css(c)].map(|text| Color::parse_css(&text).map_or(0.0, |c| ratio(&c, other)))
}

fn passes(c: &Color, other: &Color, min: f64) -> bool {
    ratio(c, other) >= min && as_written(c, other).iter().all(|r| *r >= min)
}

/// Moves lightness as little as possible until the pair passes. Hue and chroma stay.
fn shift(moving: &Color, fixed: &Color, min: f64) -> Option<Color> {
    let [l0, c, h] = moving.oklch();
    (1..=1000).find_map(|step| {
        let d = f64::from(step) / 1000.0;
        [l0 - d, l0 + d]
            .into_iter()
            .filter(|l| (0.0..=1.0).contains(l))
            .map(|l| Color::new(Space::Oklch, [(l * 1000.0).round() / 1000.0, c, h]))
            .find(|candidate| passes(candidate, fixed, min))
    })
}

/// Ways to fix a failing pair, smallest visible change first.
pub fn options(fg: &Color, bg: &Color, below: &Color, min: f64) -> Vec<Option_> {
    let bg = bg.over(below);
    let fg = fg.over(&bg);
    let mut out = Vec::new();
    let word = |from: &Color, to: &Color| {
        if luminance(to) < luminance(from) { "Darken" } else { "Lighten" }
    };
    let of_hex = |c: &Color, other: &Color| (as_written(c, other)[0] * 100.0).floor() / 100.0;
    if let Some(c) = shift(&bg, &fg, min) {
        out.push(Option_ {
            change: "background",
            description: format!("{} the background", word(&bg, &c)),
            value: css(&c),
            hex: c.hex(),
            ratio: of_hex(&c, &fg),
        });
    }
    if let Some(c) = shift(&fg, &bg, min) {
        out.push(Option_ {
            change: "foreground",
            description: format!("{} the foreground", word(&fg, &c)),
            value: css(&c),
            hex: c.hex(),
            ratio: of_hex(&c, &bg),
        });
    }
    let dark = Color::new(Space::Oklch, [0.205, 0.0, 0.0]);
    let light = Color::new(Space::Oklch, [0.985, 0.0, 0.0]);
    let flip = if luminance(&fg) > luminance(&bg) { (dark, "dark") } else { (light, "light") };
    let is_offered = out.iter().any(|o| o.change == "foreground" && o.hex == flip.0.hex());
    if passes(&flip.0, &bg, min) && !is_offered {
        out.push(Option_ {
            change: "foreground",
            description: format!("Use {} text on the current background", flip.1),
            value: css(&flip.0),
            hex: flip.0.hex(),
            ratio: of_hex(&flip.0, &bg),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(s: &str) -> Color {
        Color::parse_css(s).unwrap()
    }

    #[test]
    fn known_ratios() {
        assert!((ratio(&Color::BLACK, &Color::WHITE) - 21.0).abs() < 1e-9);
        // #767676 is the well-known lightest grey that passes on white, #777777 just fails.
        assert!(ratio(&c("#767676"), &Color::WHITE) >= 4.5);
        assert!(ratio(&c("#777777"), &Color::WHITE) < 4.5);
    }

    #[test]
    fn transparency_counts() {
        let r = ratio_on(&Color::BLACK, &c("rgb(0 0 0 / 0.5)"), &Color::WHITE);
        assert!((r - ratio(&Color::BLACK, &c("#808080"))).abs() < 0.05);
    }

    #[test]
    fn no_colour_is_offered_twice() {
        let all = options(&c("#737373"), &c("oklch(0.573 0.187 47.6)"), &Color::WHITE, 4.5);
        let hex: Vec<&str> = all.iter().filter(|o| o.change == "foreground").map(|o| o.hex.as_str()).collect();
        assert_eq!(hex, ["#fafafa"], "{all:?}");
    }

    #[test]
    fn every_option_passes() {
        for (fg, bg) in [("60 9.1% 97.8%", "24.6 95% 53.1%"), ("#777", "#fff"), ("#555", "#000"), ("#fff", "#e623b1")] {
            let o = options(&c(fg), &c(bg), &Color::WHITE, 4.5);
            assert!(!o.is_empty());
            for opt in o {
                let with = |new: &str| if opt.change == "background" { ratio(&c(fg), &c(new)) } else { ratio(&c(new), &c(bg)) };
                assert!(with(&opt.value) >= 4.5 && with(&opt.hex) >= 4.5, "{opt:?}");
                assert!((0.0..0.01).contains(&(with(&opt.hex) - opt.ratio)), "{opt:?}");
            }
        }
    }
}
