//! Tailwind's own colours.

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;
use trueline_tokens::Color;

/// Tailwind's own colours, from tailwindcss 4.3.5 (MIT, Tailwind Labs).
static PALETTE_CSS: LazyLock<BTreeMap<String, String>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../data/tailwind-palette.json")).expect("bundled palette is valid"));

static PALETTE: LazyLock<HashMap<String, Color>> =
    LazyLock::new(|| PALETTE_CSS.iter().filter_map(|(k, v)| Some((k.clone(), Color::parse_css(v)?))).collect());

/// Those of Tailwind 3 have the same names and other values. From tailwindcss 3.4.19 (MIT, Tailwind Labs).
#[cfg(feature = "fs")]
static PALETTE3: LazyLock<HashMap<String, Color>> = LazyLock::new(|| {
    let all: BTreeMap<String, String> = serde_json::from_str(include_str!("../../data/tailwind3-palette.json")).expect("bundled palette is valid");
    all.into_iter().filter_map(|(name, value)| Some((name, Color::parse_css(&value)?))).collect()
});

/// Tailwind's colours in the version that an app has. A page in the browser only knows the newest.
pub fn palette_of(tailwind: u32) -> &'static HashMap<String, Color> {
    #[cfg(feature = "fs")]
    if tailwind < 4 {
        return &PALETTE3;
    }
    _ = tailwind;
    &PALETTE
}

/// How far two colours are from each other for the eye.
pub(super) fn distance(a: &Color, b: &Color) -> f64 {
    let lab = |c: &Color| {
        let [l, chroma, hue] = c.oklch();
        [l, chroma * hue.to_radians().cos(), chroma * hue.to_radians().sin(), c.alpha]
    };
    lab(a).iter().zip(lab(b)).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt()
}

/// `slate-800`, `red-500` and so on.
pub fn palette_names() -> impl Iterator<Item = &'static str> {
    PALETTE.keys().map(String::as_str)
}

/// `--color-slate-800` and so on, with their values. Tailwind 4 has a variable for each of its colours.
pub fn palette_variables() -> impl Iterator<Item = (String, String)> {
    PALETTE_CSS.iter().map(|(name, value)| (format!("--color-{name}"), value.clone()))
}

pub fn is_palette(name: &str) -> bool {
    name.contains('-') && PALETTE.contains_key(name)
}
