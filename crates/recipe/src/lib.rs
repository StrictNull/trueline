//! A few choices in, a complete set of tokens out.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::LazyLock;
use trueline_export::defaults;
use trueline_tokens::{EXTENSION, dtcg};

mod code;
mod paint;
mod palette;
mod presets;
mod scheme;
mod shape;
pub mod vision;

pub use paint::Paint;
pub use presets::{Preset, presets};

/// What a person decides. Everything else follows from it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Recipe {
    pub brand: Paint,
    /// A second colour, for what is chosen or selected and for charts.
    pub accent: Option<Paint>,
    pub neutral: Neutral,
    pub main_action: MainAction,
    pub surfaces: Surfaces,
    /// Corner of a card in pixels, 0 to 24. Controls and dialogs follow in proportion.
    pub radius: f64,
    /// Buttons and fields are fully round, whatever the radius.
    pub pill: bool,
    pub density: Density,
    #[serde(rename = "type")]
    pub typography: Type,
    pub border: Border,
    pub shadow: Shadow,
    pub motion: Motion,
    pub contrast: Contrast,
}

/// How the greys are tinted.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Neutral {
    /// 0 to 360 degrees in OKLCH. Follows the brand when left out.
    pub hue: Option<f64>,
    /// 0 is pure grey, 1 is clearly tinted.
    pub strength: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Type {
    /// Size of normal text in pixels, 14 to 20.
    pub base: f64,
    /// How much larger each step of the scale is, 1.05 to 1.5.
    pub ratio: f64,
    /// Font for text. The reader's system font when left out.
    pub text: Option<String>,
    /// Font for headings. The same as text when left out.
    pub heading: Option<String>,
    /// Font for code. The reader's system font when left out.
    pub code: Option<String>,
    /// Weight of headings, 400 to 900.
    pub weight: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Border {
    /// Width of normal lines in pixels, 1 to 4.
    pub width: f64,
    pub lines: Lines,
}

macro_rules! choices {
    ($($(#[$doc:meta])* $name:ident { $($(#[$inner:meta])* $value:ident),+ $(,)? })+) => {
        $($(#[$doc])* #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $name { $($(#[$inner])* $value),+ })+
    };
}

choices! {
    /// Colour of the main button.
    MainAction {
        #[default] Brand,
        /// Near-black, and near-white in dark mode. The brand is left for links and focus.
        Ink,
    }
    Surfaces {
        /// Cards have the colour of the page.
        #[default] Flat,
        /// The page is slightly darker than cards.
        Layered,
        /// The page carries a hint of the brand.
        Tinted,
    }
    Density { Compact, #[default] Comfortable, Spacious }
    /// Decorative lines. Edges of fields are always visible.
    Lines {
        Faint,
        #[default] Normal,
        Strong,
        /// The colour of text.
        Ink,
    }
    Shadow {
        None,
        #[default] Soft,
        /// Thin and close.
        Crisp,
        /// Moved to the side, without blur.
        Hard,
    }
    Motion { None, Calm, #[default] Quick, Springy }
    /// Lowest contrast of text: 4.5 or 7.
    Contrast { #[default] Standard, High }
}

impl Contrast {
    pub fn text(self) -> f64 {
        match self {
            Self::Standard => 4.5,
            Self::High => 7.0,
        }
    }
}

impl Default for Recipe {
    fn default() -> Self {
        Self {
            brand: Paint::parse("oklch(0.46 0.175 262)").expect("the default brand is a colour"),
            accent: None,
            neutral: Neutral::default(),
            main_action: MainAction::default(),
            surfaces: Surfaces::default(),
            radius: 14.0,
            pill: false,
            density: Density::default(),
            typography: Type::default(),
            border: Border::default(),
            shadow: Shadow::default(),
            motion: Motion::default(),
            contrast: Contrast::default(),
        }
    }
}

impl Default for Type {
    fn default() -> Self {
        Self { base: 16.0, ratio: 1.25, text: Some("Inter".into()), heading: None, code: None, weight: 600 }
    }
}

impl Default for Border {
    fn default() -> Self {
        Self { width: 1.0, lines: Lines::default() }
    }
}

/// Read once, because the editor makes a design for every movement of a slider.
static TEMPLATES: LazyLock<BTreeMap<String, Value>> =
    LazyLock::new(|| defaults::files().map(|(name, _)| (name.to_string(), defaults::file(name))).collect());

/// What a recipe gives.
pub struct Design {
    /// Every file in `design/` that holds tokens: path, contents.
    pub files: BTreeMap<String, Value>,
    /// What the engine decided on its own, in short sentences for a person.
    pub notes: Vec<String>,
}

impl Recipe {
    /// Reads a recipe as JSON. Missing choices get their default, and values outside a range are refused.
    pub fn from_json(value: Value) -> Result<Self, String> {
        let mut me: Self = serde_json::from_value(value).map_err(|e| e.to_string().replace("unknown variant", "unknown choice"))?;
        for (name, v, low, high) in [
            ("neutral.strength", &mut me.neutral.strength, 0.0, 1.0),
            ("radius", &mut me.radius, 0.0, 24.0),
            ("type.base", &mut me.typography.base, 14.0, 20.0),
            ("type.ratio", &mut me.typography.ratio, 1.05, 1.5),
            ("border.width", &mut me.border.width, 1.0, 4.0),
        ] {
            within(name, *v, low, high)?;
            *v = paint::round(*v, 3);
        }
        if let Some(hue) = &mut me.neutral.hue {
            within("neutral.hue", *hue, 0.0, 360.0)?;
            *hue = paint::round(*hue, 1);
        }
        let weight = &mut me.typography.weight;
        within("type.weight", f64::from(*weight), 400.0, 900.0)?;
        *weight = (*weight + 50) / 100 * 100;
        for font in [&mut me.typography.text, &mut me.typography.heading, &mut me.typography.code] {
            *font = font.take().map(|f| f.trim().to_string()).filter(|f| !f.is_empty());
            // Font names end up in CSS and in source code of other platforms.
            let odd = |c: char| !(c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'));
            if let Some(f) = font.as_deref().filter(|f| f.contains(odd) || f.len() > 60) {
                return Err(format!("`{f}` is not a font name. Use letters, digits, spaces and dashes, at most 60"));
            }
        }
        Ok(me)
    }

    /// Every file in `design/` that holds tokens: path, contents.
    pub fn files(&self) -> BTreeMap<String, Value> {
        self.design().files
    }

    pub fn notes(&self) -> Vec<String> {
        self.design().notes
    }

    pub fn design(&self) -> Design {
        let mut files = TEMPLATES.clone();
        let mut take = |name: &str| files.remove(name).unwrap_or_default();
        let (mut primitive, mut semantic) = (take("tokens/primitive.json"), take("tokens/semantic.json"));
        let (mut dark, mut compact) = (take("tokens/modes/dark.json"), take("tokens/modes/compact.json"));
        let mut notes = Vec::new();

        for (name, paint) in [("Your brand colour", Some(self.brand)), ("Your second colour", self.accent)] {
            if let Some((paint, (used, false))) = paint.map(|p| (p, p.used())) {
                notes.push(format!("{name}, {}, is outside what every screen can show, so {} is used.", paint.css(), used.hex()));
            }
        }
        if self.contrast == Contrast::High {
            raise(&mut semantic);
        }
        shape::density(self, &mut semantic, &mut compact);
        shape::radius(self, &mut semantic, &mut notes);
        shape::text(self, &mut semantic, &mut notes);
        shape::lines(self, &mut semantic);
        shape::shadow(self, &mut semantic);
        shape::motion(self, &mut semantic);

        let palette = palette::Palette::new(self);
        palette.write(&mut primitive);
        let mut night = semantic.clone();
        dtcg::merge(&mut night, &dark);
        let light = scheme::Scheme::new(self, &palette, &semantic, false, &mut notes);
        let night = scheme::Scheme::new(self, &palette, &night, true, &mut notes);
        light.write(&mut semantic);
        night.write_over(&light, &mut dark);
        notes.extend(scheme::moved(&palette));
        shape::cards(self, &mut notes);

        for (name, file) in [
            ("tokens/primitive.json", primitive), ("tokens/semantic.json", semantic), ("tokens/modes/dark.json", dark),
            ("tokens/modes/compact.json", compact),
        ] {
            files.insert(name.into(), file);
        }
        Design { files, notes }
    }
}

fn within(name: &str, v: f64, low: f64, high: f64) -> Result<(), String> {
    if (low..=high).contains(&v) { Ok(()) } else { Err(format!("`{name}` is {v}. Use a number from {low} to {high}")) }
}

/// Asks 7:1 of all text that had to reach 4.5:1. Lines and icons stay at 3:1. Modes take over these rules.
fn raise(node: &mut Value) {
    if let Some(rules) = node.get_mut("$extensions").and_then(|e| e.get_mut(EXTENSION)?.get_mut("contrast")?.as_array_mut()) {
        for rule in rules.iter_mut().filter(|r| r["min"].as_f64() == Some(Contrast::Standard.text())) {
            rule["min"] = serde_json::json!(7);
        }
    }
    for (_, child) in node.as_object_mut().into_iter().flatten() {
        raise(child);
    }
}
