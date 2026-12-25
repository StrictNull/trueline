//! How colours look to people with a colour vision deficiency, and whether they can be told apart.

use trueline_tokens::Color;
use trueline_tokens::color::Space;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deficiency {
    /// No red cones. About 1 in 100 men.
    Protanopia,
    /// No green cones. About 1 in 100 men, and the milder form is the most common of all.
    Deuteranopia,
    /// No blue cones. Rare.
    Tritanopia,
}

pub const DEFICIENCIES: [(&str, Deficiency); 3] = [
    ("protanopia", Deficiency::Protanopia),
    ("deuteranopia", Deficiency::Deuteranopia),
    ("tritanopia", Deficiency::Tritanopia),
];

/// The colour as someone without that kind of cone sees it. Matrices for linear sRGB from Machado,
/// Oliveira and Fernandes (2009), the same ones browser developer tools use.
pub fn simulate(color: &Color, deficiency: Deficiency) -> Color {
    let m: [[f64; 3]; 3] = match deficiency {
        Deficiency::Protanopia => {
            [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]]
        }
        Deficiency::Deuteranopia => {
            [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]]
        }
        Deficiency::Tritanopia => {
            [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]]
        }
    };
    let c = color.linear();
    let seen = m.map(|r| (r[0] * c[0] + r[1] * c[1] + r[2] * c[2]).clamp(0.0, 1.0));
    Color { alpha: color.alpha, ..Color::new(Space::SrgbLinear, seen) }
}

/// One colour as four kinds of viewers see it, in OKLab.
#[derive(Debug, Clone, Copy)]
pub struct Views([[f64; 3]; 4]);

impl Views {
    pub fn new(color: &Color) -> Self {
        let lab = |c: Color| {
            let [l, c, h] = c.oklch();
            let (sin, cos) = h.to_radians().sin_cos();
            [l, c * cos, c * sin]
        };
        Self([
            lab(*color),
            lab(simulate(color, Deficiency::Protanopia)),
            lab(simulate(color, Deficiency::Deuteranopia)),
            lab(simulate(color, Deficiency::Tritanopia)),
        ])
    }

    /// 1 or more when everyone can tell the two apart: a distance of 15 in OKLab (times 100) with full
    /// colour vision, and 8 with a deficiency.
    pub fn apart(&self, other: &Self) -> f64 {
        let distance = |i: usize| {
            let (a, b) = (self.0[i], other.0[i]);
            100.0 * ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        };
        (1..4).map(|i| distance(i) / 8.0).fold(distance(0) / 15.0, f64::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(s: &str) -> Color {
        Color::parse_css(s).unwrap()
    }

    #[test]
    fn greys_do_not_change() {
        for (name, d) in DEFICIENCIES {
            assert_eq!(simulate(&c("#808080"), d).hex(), "#808080", "{name}");
        }
    }

    #[test]
    fn red_and_green_of_the_same_lightness_are_confused() {
        let (red, green) = (c("oklch(0.6 0.12 27)"), c("oklch(0.6 0.12 130)"));
        let (a, b) = (Views::new(&red), Views::new(&green));
        assert!(a.apart(&b) < 0.8, "{}", a.apart(&b));
        assert!(Views::new(&c("oklch(0.5 0.12 27)")).apart(&Views::new(&c("oklch(0.7 0.12 130)"))) > 1.0);
    }
}
