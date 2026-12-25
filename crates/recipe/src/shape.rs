//! Everything that is not colour: corners, sizes, space, type, lines, shadows and motion.

use crate::paint::round;
use crate::palette::number;
use crate::scheme::at_mut;
use crate::{Density, Lines, Motion, Recipe, Shadow};
use serde_json::{Value, json};

/// Browsers use 16 px for 1 rem unless the reader chose another size.
const REM: f64 = 16.0;
/// Smaller text than this is hard to read for many people.
pub const SMALLEST: f64 = 12.0;

fn measure(value: f64, unit: &str) -> Value {
    json!({ "value": number(value), "unit": unit })
}

fn rem(px: f64) -> Value {
    measure(px / REM, "rem")
}

fn set(file: &mut Value, path: &str, value: Value) {
    at_mut(file, path)["$value"] = value;
}

/// Sizes in pixels. A recipe picks a column, and compact mode uses the one before it.
const SPACE: [(&str, [f64; 4]); 12] = [
    ("size.control.sm", [24.0, 28.0, 32.0, 36.0]),
    ("size.control.md", [32.0, 36.0, 40.0, 44.0]),
    ("size.control.lg", [36.0, 40.0, 44.0, 52.0]),
    ("space.inset.sm", [6.0, 8.0, 10.0, 12.0]),
    ("space.inset.md", [10.0, 12.0, 14.0, 18.0]),
    ("space.inset.lg", [12.0, 16.0, 20.0, 24.0]),
    ("space.inset.card", [12.0, 16.0, 24.0, 32.0]),
    ("space.inset.cell", [6.0, 8.0, 12.0, 16.0]),
    ("space.stack.sm", [4.0, 4.0, 6.0, 8.0]),
    ("space.stack.md", [8.0, 12.0, 16.0, 24.0]),
    ("space.stack.lg", [16.0, 24.0, 32.0, 48.0]),
    // Compact mode leaves these alone, because they shape the page and not the controls.
    ("space.gutter", [16.0, 16.0, 24.0, 32.0]),
];
const SECTION: [f64; 4] = [48.0, 48.0, 64.0, 96.0];

pub fn density(recipe: &Recipe, semantic: &mut Value, compact: &mut Value) {
    let column = match recipe.density {
        Density::Compact => 1,
        Density::Comfortable => 2,
        Density::Spacious => 3,
    };
    for (path, sizes) in SPACE {
        set(semantic, path, rem(sizes[column]));
        if path != "space.gutter" {
            set(compact, path, rem(sizes[column - 1]));
        }
    }
    set(semantic, "space.section", rem(SECTION[column]));
}

/// The largest corner that still looks like a pill on the tallest control. A text area with it gets
/// round corners instead of turning into an oval.
fn pill(recipe: &Recipe) -> f64 {
    match recipe.density {
        Density::Spacious => 26.0,
        _ => 22.0,
    }
}

pub fn radius(recipe: &Recipe, semantic: &mut Value, notes: &mut Vec<String>) {
    let card = recipe.radius;
    let part = |share: f64| (card * share).round();
    // Smaller things inside a card get smaller corners, so the curves look parallel.
    let (control, overlay) = (part(4.0 / 7.0), part(5.0 / 7.0));
    // Checkboxes use this one. Rounder than 6 px and they look like radio buttons.
    set(semantic, "radius.sm", rem(part(3.0 / 7.0).min(6.0)));
    set(semantic, "radius.md", rem(control));
    set(semantic, "radius.lg", rem(overlay));
    set(semantic, "radius.base", rem(overlay));
    set(semantic, "radius.xl", rem(card));
    if recipe.pill {
        set(semantic, "radius.control", rem(pill(recipe)));
        notes.push(format!("Pill corners stop at {} px, so a text area does not turn into an oval.", pill(recipe)));
    }
}

/// Where each text style sits on the scale: how many steps above the base size. With the default ratio
/// of 1.25 they are 72, 48, 30, 24, 18 and 16 px.
const HEADINGS: [(&str, f64); 6] =
    [("display.lg", 6.75), ("display.md", 4.9), ("title.lg", 2.8), ("title.md", 1.8), ("heading.md", 0.5), ("heading.sm", 0.0)];
/// Text for reading and controls keeps its proportion to the base size, whatever the ratio.
const TEXT: [(&str, f64); 8] = [
    ("body.lg", 1.125), ("body.md", 1.0), ("body.sm", 0.875), ("label.lg", 1.0), ("label.md", 0.875), ("label.sm", 0.8125),
    ("caption.md", 0.75), ("code.md", 0.875),
];

/// Large text looks looser than small text, so it is set tighter. In em, 0 at 16 px and below.
fn tracking(size: f64) -> f64 {
    if size <= 1.0 { 0.0 } else { -0.022 * (1.0 - size.powi(-2)) }
}

/// Large text needs less space between its lines: 1.4 at 16 px, 1.05 at 72 px.
fn leading(size: f64) -> f64 {
    ((1.0 + 0.4 * size.max(0.875).powf(-1.15)) * 20.0).round() / 20.0
}

/// A font and what to show until it has loaded, or when it is not installed.
fn family(name: Option<&str>, mono: bool) -> Value {
    let fallback: &[&str] = match name.map(str::to_lowercase) {
        _ if mono => &["ui-monospace", "SFMono-Regular", "Menlo", "monospace"],
        Some(n) if is_serif(&n) => &["ui-serif", "Georgia", "serif"],
        Some(n) if n.contains("mono") || n.contains("code") => &["ui-monospace", "monospace"],
        _ => &["ui-sans-serif", "system-ui", "sans-serif"],
    };
    let own = name.filter(|n| !fallback.contains(n));
    json!(own.into_iter().chain(fallback.iter().copied()).collect::<Vec<_>>())
}

fn is_serif(name: &str) -> bool {
    const SERIFS: [&str; 26] = [
        "georgia", "garamond", "fraunces", "playfair", "lora", "merriweather", "newsreader", "cormorant", "crimson", "baskerville",
        "literata", "times", "spectral", "bitter", "slab", "gloock", "caslon", "bodoni", "didot", "palatino", "charter", "cambria",
        "gelasio", "vollkorn", "alegreya", "petrona",
    ];
    (name.contains("serif") && !name.contains("sans")) || SERIFS.iter().any(|s| name.contains(s))
}

pub fn text(recipe: &Recipe, semantic: &mut Value, notes: &mut Vec<String>) {
    let t = &recipe.typography;
    let base = t.base / REM;
    set(semantic, "font.family.sans", family(t.text.as_deref(), false));
    set(semantic, "font.family.mono", family(t.code.as_deref(), true));
    if t.heading != t.text && t.heading.is_some() {
        set(semantic, "font.family.heading", family(t.heading.as_deref(), false));
    }
    let mut style = |name: &str, size: f64, line: Option<f64>| {
        let v = &mut at_mut(semantic, &format!("type.{name}"))["$value"];
        v["fontSize"] = measure(size, "rem");
        let Some(line) = line else { return };
        v["letterSpacing"] = measure(round(size * tracking(size), 2), "rem");
        v["lineHeight"] = number(line);
    };
    let grown = |steps: f64| (t.base * t.ratio.powf(steps)).round() / REM;
    for (name, steps) in HEADINGS {
        style(name, grown(steps), Some(leading(grown(steps))));
    }
    for (name, share) in TEXT {
        // Whole pixels, or half ones where the template has them.
        let size = (base * share * REM * 2.0).round() / 2.0;
        style(name, size.max(SMALLEST) / REM, None);
    }
    if t.base * 0.75 < SMALLEST {
        notes.push("The smallest text stays at 12 px, because anything smaller is hard to read.".into());
    }
    let caption = at_mut(semantic, "type.caption.md");
    let px = caption["$value"]["fontSize"]["value"].as_f64().unwrap_or_default() * REM;
    caption["$description"] = json!(format!("Small notes, such as a caption or a date. {} px.", number(px)));

    let weight = t.weight;
    for (name, _) in HEADINGS {
        // Large headings are one weight heavier, as far as the scale goes.
        let heavier = name.starts_with("display");
        at_mut(semantic, &format!("type.{name}"))["$value"]["fontWeight"] = json!(match (weight, heavier) {
            (400, _) => "{font.weight.regular}",
            (500, _) => "{font.weight.medium}",
            (600, false) => "{font.weight.semibold}",
            _ => "{font.weight.bold}",
        });
    }
    if weight > 700 {
        set(semantic, "font.weight.bold", json!(weight));
    }
    for (name, steps) in [("display.lg", 4.5), ("display.md", 3.4)] {
        // On phones the largest text comes down to a size where long words still fit.
        let min = grown(steps).min(2.75);
        at_mut(semantic, &format!("type.{name}"))["$extensions"][trueline_tokens::EXTENSION]["fluid"]["min"] = measure(min, "rem");
    }
}

pub fn lines(recipe: &Recipe, semantic: &mut Value) {
    let width = recipe.border.width;
    set(semantic, "border.width.thin", measure(width, "px"));
    set(semantic, "border.width.thick", measure(width + 1.0, "px"));
    set(semantic, "border.width.focus", measure(width.max(1.0) + 1.0, "px"));
}

/// Two layers per level: vertical offset, blur, spread, opacity.
type Layers = [[f64; 4]; 2];

pub fn shadow(recipe: &Recipe, semantic: &mut Value) {
    let black = |alpha: f64| json!({ "colorSpace": "oklch", "components": [0, 0, 0], "alpha": number(alpha) });
    let layer = |x: f64, y: f64, blur: f64, spread: f64, color: Value| {
        let px = |v| measure(v, "px");
        json!({ "color": color, "offsetX": px(x), "offsetY": px(y), "blur": px(blur), "spread": px(spread) })
    };
    let levels: [(&str, Layers, f64); 3] = match recipe.shadow {
        Shadow::Soft => return,
        Shadow::Crisp => [
            ("raised", [[0.0, 0.0, 1.0, 0.06], [1.0, 1.0, 0.0, 0.1]], 0.0),
            ("overlay", [[0.0, 0.0, 1.0, 0.08], [3.0, 5.0, -1.0, 0.18]], 0.0),
            ("modal", [[0.0, 0.0, 1.0, 0.1], [8.0, 14.0, -4.0, 0.26]], 0.0),
        ],
        Shadow::None | Shadow::Hard => [("raised", Layers::default(), 3.0), ("overlay", Layers::default(), 5.0), ("modal", Layers::default(), 8.0)],
    };
    for (name, layers, offset) in levels {
        let value = match recipe.shadow {
            Shadow::None => vec![layer(0.0, 0.0, 0.0, 0.0, black(0.0))],
            // The colour of strong lines, so it turns light in dark mode.
            Shadow::Hard => vec![layer(offset, offset, 0.0, 0.0, json!("{color.border.strong}"))],
            _ => layers.map(|[y, blur, spread, alpha]| layer(0.0, y, blur, spread, black(alpha))).to_vec(),
        };
        set(semantic, &format!("shadow.{name}"), json!(value));
    }
    if recipe.shadow != Shadow::Crisp {
        at_mut(semantic, "shadow.inset")["$value"][0]["color"] = black(0.0);
    }
}

pub fn motion(recipe: &Recipe, semantic: &mut Value) {
    let (durations, enter, emphasized) = match recipe.motion {
        Motion::Quick => return,
        Motion::None => ([0, 0, 0, 0], [0.0, 0.0, 0.0, 1.0], [0.3, 0.0, 0.0, 1.0]),
        Motion::Calm => ([80, 180, 320, 520], [0.16, 0.0, 0.1, 1.0], [0.4, 0.0, 0.1, 1.0]),
        // Goes past its end and comes back.
        Motion::Springy => ([60, 150, 340, 520], [0.3, 1.5, 0.5, 1.0], [0.3, 1.8, 0.5, 1.0]),
    };
    for (name, ms) in ["instant", "fast", "normal", "slow"].iter().zip(durations) {
        set(semantic, &format!("motion.duration.{name}"), json!({ "value": ms, "unit": "ms" }));
    }
    set(semantic, "motion.easing.enter", json!(enter.map(number)));
    set(semantic, "motion.easing.emphasized", json!(emphasized.map(number)));
}

/// Lines and shadows both show where a card ends. Without either, only a different fill does.
pub fn cards(recipe: &Recipe, notes: &mut Vec<String>) {
    if recipe.shadow == Shadow::None && recipe.border.lines == Lines::Faint && recipe.surfaces == crate::Surfaces::Flat {
        notes.push("Cards are hard to see: they have no shadow, a faint line and the same colour as the page. Change one of the three.".into());
    }
}
