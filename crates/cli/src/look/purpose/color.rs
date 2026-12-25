//! What kind of colour it is, and how far two of them are apart.

use trueline_tokens::Color;

pub(super) fn is_dark(color: &Color) -> bool {
    color.oklch()[0] < 0.5
}

pub(super) fn is_neutral(color: &Color) -> bool {
    color.oklch()[1] < 0.08
}

/// The bluest grey of Tailwind has 0.046.
pub(super) fn is_strong(color: &Color) -> bool {
    color.oklch()[1] > 0.05
}

/// How much two colours differ without their lightness.
pub fn apart(a: &Color, b: &Color) -> f64 {
    let [(ax, ay), (bx, by)] = [a, b].map(|c| c.oklch()).map(|[_, c, h]| (c * h.to_radians().cos(), c * h.to_radians().sin()));
    (ax - bx).hypot(ay - by)
}

/// How far two colours are from each other for the eye.
pub fn distance(a: &Color, b: &Color) -> f64 {
    apart(a, b).hypot(a.oklch()[0] - b.oklch()[0])
}
