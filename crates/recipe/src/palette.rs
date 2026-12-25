//! Ranges of eleven steps, each made from one colour. These become the primitive tokens.

use crate::paint::{gap, limit, oklch, round};
use crate::{Recipe, Surfaces};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use trueline_tokens::Color;

/// Steps look equally far apart, with more room in the middle, where most of the colour is.
const STEPS: [(u16, f64); 11] = [
    (50, 0.975), (100, 0.94), (200, 0.89), (300, 0.82), (400, 0.72), (500, 0.62),
    (600, 0.53), (700, 0.46), (800, 0.40), (900, 0.34), (950, 0.26),
];
/// Tints stay equally quiet in every hue. sRGB alone would allow four times more green than blue.
const TINTS: [f64; 4] = [0.022, 0.05, 0.095, 0.16];

/// Lightness of the greys, and how much of the chosen tint each one takes.
const NEUTRALS: [(u16, f64, f64); 12] = [
    (0, 1.0, 0.0), (50, 0.985, 0.15), (100, 0.967, 0.25), (200, 0.922, 0.4), (300, 0.87, 0.55), (400, 0.708, 0.9),
    (500, 0.556, 1.0), (600, 0.446, 1.0), (700, 0.371, 0.95), (800, 0.269, 0.85), (900, 0.205, 0.75), (950, 0.145, 0.65),
];
const NEUTRAL_CHROMA: f64 = 0.045;

/// Surfaces that carry a hint of the brand: step, lightness, chroma.
const TINTED: [(u16, f64, f64); 8] = [
    (50, 0.975, 0.012), (100, 0.948, 0.022), (200, 0.915, 0.032), (300, 0.865, 0.04), (700, 0.36, 0.045), (800, 0.29, 0.04),
    (900, 0.225, 0.032), (950, 0.17, 0.024),
];

/// Hues with a fixed meaning: name, usual hue, and how far it can move and still mean the same.
const MEANINGS: [(&str, f64, f64, f64); 5] = [
    ("green", 150.0, 138.0, 168.0),
    ("amber", 75.0, 58.0, 90.0),
    ("red", 27.0, 14.0, 32.0),
    ("blue", 245.0, 225.0, 258.0),
    ("violet", 300.0, 285.0, 335.0),
];
/// Closer than this, a hue is pushed away from the brand.
const ROOM: f64 = 30.0;

pub type Ramp = Vec<(u16, Color)>;

pub struct Palette {
    pub ramps: BTreeMap<String, Ramp>,
    /// The step that holds the brand colour itself.
    pub brand_step: u16,
    pub accent_step: Option<u16>,
    /// How colourful the brand is for its lightness, 0 to 1. Charts and status colours follow it.
    pub character: f64,
    /// Names of the ranges that moved to stay clear of the brand.
    pub moved: Vec<&'static str>,
}

/// Dark yellow looks green, so yellows move towards orange as they get darker, as real shadows do.
fn drift(hue: f64, from: f64, to: f64) -> f64 {
    let yellow = (1.0 - (gap(hue, 88.0) - 18.0).max(0.0) / 25.0).max(0.0);
    hue + 50.0 * yellow * (to - from)
}

/// 0 for grey, 1 for as colourful as sRGB allows. Colours that are almost grey count as less.
fn strength([l, c, h]: [f64; 3]) -> f64 {
    (c / limit(l, h).max(1e-6)).min(1.0) * (c / 0.04).min(1.0)
}

/// Eleven steps with `color` itself at the step that is closest to its own lightness.
fn ramp(color: &Color) -> (u16, Ramp) {
    let lch @ [l, c, h] = color.oklch();
    let strength = strength(lch);
    let away = |i: usize| (STEPS[i].1 - l).abs();
    let own = (0..STEPS.len()).min_by(|a, b| away(*a).total_cmp(&away(*b))).unwrap_or(0);
    let shift = l - STEPS[own].1;
    let extra = TINTS.get(own).map_or(1.0, |tint| (c / (tint * strength.sqrt()).max(1e-6)).max(1.0));
    let steps = STEPS.iter().enumerate().map(|(i, (step, lightness))| {
        if i == own {
            return (*step, *color);
        }
        // The neighbours make room, and the ends stay where they are.
        let near = if i < own { i as f64 / own as f64 } else { (10 - i) as f64 / (10 - own) as f64 };
        let l = lightness + shift * near;
        let h = drift(h, lch[0], l);
        let chroma = match TINTS.get(i) {
            Some(tint) => strength.sqrt() * (tint * extra.powf(near)).min(limit(l, h)),
            None => strength * limit(l, h),
        };
        (*step, oklch(l, chroma, h))
    });
    (STEPS[own].0, steps.collect())
}

impl Palette {
    pub fn new(recipe: &Recipe) -> Self {
        let (brand, _) = recipe.brand.used();
        let lch = brand.oklch();
        let own_strength = strength(lch);
        let hue = (lch[1] > 0.02).then_some(lch[2]);
        // Status colours keep some colour next to a grey brand, because it carries their meaning.
        let character = own_strength.clamp(0.6, 1.0);
        let mut ramps = BTreeMap::new();
        let (brand_step, steps) = ramp(&brand);
        ramps.insert("brand".to_string(), steps);

        let accent_step = recipe.accent.map(|a| {
            let (step, steps) = ramp(&a.used().0);
            ramps.insert("accent".to_string(), steps);
            step
        });

        let mut moved = Vec::new();
        for (name, home, low, high) in MEANINGS {
            let at = match hue {
                Some(b) if gap(home, b) < ROOM => {
                    moved.push(name);
                    let push = |side: f64| (home + (b + side * ROOM - home + 180.0).rem_euclid(360.0) - 180.0).clamp(low, high);
                    let (down, up) = (push(-1.0), push(1.0));
                    if gap(down, b) >= gap(up, b) { down } else { up }
                }
                _ => home,
            };
            ramps.insert(name.to_string(), ramp(&oklch(0.62, character * limit(0.62, at), at)).1);
        }

        let tint = recipe.neutral.hue.or(hue).unwrap_or(0.0);
        let amount = if recipe.neutral.hue.is_none() && hue.is_none() { 0.0 } else { recipe.neutral.strength };
        let neutral = NEUTRALS.map(|(step, l, share)| (step, oklch(l, NEUTRAL_CHROMA * amount * share, tint)));
        ramps.insert("neutral".into(), neutral.to_vec());
        if recipe.surfaces == Surfaces::Tinted {
            let steps = TINTED.map(|(step, l, c)| (step, oklch(l, c * own_strength.sqrt(), lch[2])));
            ramps.insert("tint".into(), steps.to_vec());
        }
        Self { ramps, brand_step, accent_step, character, moved }
    }

    /// Fills in `primitive.json`.
    pub fn write(&self, file: &mut Value) {
        for (name, ramp) in &self.ramps {
            let steps: Map<String, Value> = ramp.iter().map(|(s, c)| (s.to_string(), json!({ "$value": value(c) }))).collect();
            file["primitive"][name.as_str()] = Value::Object(steps);
        }
    }
}

/// A number without a needless `.0`.
pub fn number(v: f64) -> Value {
    let v = round(v, 5);
    if v.fract() == 0.0 { json!(v as i64) } else { json!(v) }
}

pub fn value(c: &Color) -> Value {
    let mut out = json!({ "colorSpace": c.space.name(), "components": c.components.map(number) });
    if c.alpha < 1.0 {
        out["alpha"] = number(c.alpha);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::Paint;

    fn steps(css: &str) -> (u16, Vec<[f64; 3]>) {
        let (own, ramp) = ramp(&Paint::parse(css).unwrap().used().0);
        (own, ramp.iter().map(|(_, c)| c.oklch()).collect())
    }

    #[test]
    fn ranges_get_darker_step_by_step_and_stay_in_srgb() {
        for css in ["#ffd400", "#bfff00", "#00e5ff", "#fdfdfd", "#050505", "#808080", "#ff00aa", "#0a0f3c", "#fff", "#000", "#ffc9de"] {
            let (own, all) = steps(css);
            assert!(all.windows(2).all(|w| w[0][0] - w[1][0] > 0.01), "{css} {own}: {all:?}");
            assert!(all.iter().all(|[l, c, h]| *c <= limit(*l, *h) + 2e-3), "{css}: {all:?}");
        }
    }

    #[test]
    fn dark_yellow_does_not_turn_green() {
        let (own, all) = steps("#ffd400");
        assert_eq!(own, 200);
        assert!(all[10][2] < 75.0 && all[8][2] < 80.0, "{all:?}");
        let (_, blue) = steps("#1d4ed8");
        assert!(blue.iter().all(|c| gap(c[2], blue[7][2]) < 2.0), "{blue:?}");
    }
}
