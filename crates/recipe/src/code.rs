//! A recipe as a short text that is safe in a link: `1-bffd400-r24-ftSpace_Grotesk`.
//!
//! A version, and then a letter or two and a value for everything that differs from the default. Letters
//! are never reused, so old links keep working.

use crate::Recipe;
use serde_json::{Value, json};

const VERSION: &str = "1";

/// The longest key that fits is the one that counts, so `lw2` is a width and not a kind of line.
const KEYS: [(&str, &str); 20] = [
    ("b", "brand"),
    ("a", "accent"),
    ("nh", "neutral.hue"),
    ("ns", "neutral.strength"),
    ("m", "main-action"),
    ("s", "surfaces"),
    ("r", "radius"),
    ("p", "pill"),
    ("d", "density"),
    ("tb", "type.base"),
    ("tr", "type.ratio"),
    ("tw", "type.weight"),
    ("ft", "type.text"),
    ("fh", "type.heading"),
    ("fc", "type.code"),
    ("lw", "border.width"),
    ("l", "border.lines"),
    ("e", "shadow"),
    ("v", "motion"),
    ("c", "contrast"),
];

fn pointer(path: &str) -> String {
    format!("/{}", path.replace('.', "/"))
}

/// Letters, digits and dots stay readable, a space becomes `_`, and the rest becomes `~` and two hex digits.
fn escape(text: &str) -> String {
    let byte = |b: u8| match b {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' => char::from(b).to_string(),
        b' ' => "_".into(),
        _ => format!("~{b:02x}"),
    };
    text.bytes().map(byte).collect()
}

fn unescape(text: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut rest = text.bytes();
    while let Some(b) = rest.next() {
        bytes.push(match b {
            b'_' => b' ',
            b'~' => {
                let digit = |b: u8| char::from(b).to_digit(16);
                u8::try_from(digit(rest.next()?)? * 16 + digit(rest.next()?)?).ok()?
            }
            b => b,
        });
    }
    String::from_utf8(bytes).ok()
}

/// `#ffd400` is `ffd400` and `oklch(0.46 0.175 262)` is `0.46_0.175_262`.
fn short_color(css: &str) -> String {
    let inner = css.strip_prefix('#').or_else(|| css.strip_prefix("oklch(")?.strip_suffix(')'));
    escape(inner.unwrap_or(css))
}

fn long_color(text: &str) -> String {
    let digits = text.bytes().all(|b| b.is_ascii_hexdigit());
    if digits {
        format!("#{text}")
    } else if text.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
        format!("oklch({text})")
    } else {
        text.to_string()
    }
}

impl Recipe {
    /// A short text that holds the whole recipe, for links and `trueline init --recipe`.
    pub fn code(&self) -> String {
        let (mine, usual) = (json!(self), json!(Self::default()));
        let mut out = VERSION.to_string();
        for (key, path) in KEYS {
            let Some(v) = mine.pointer(&pointer(path)).filter(|v| Some(*v) != usual.pointer(&pointer(path))) else { continue };
            let text = match v {
                Value::String(s) if matches!(path, "brand" | "accent") => short_color(s),
                Value::String(s) => escape(s),
                Value::Number(n) => n.as_f64().unwrap_or_default().to_string(),
                Value::Bool(b) => u8::from(*b).to_string(),
                _ => String::new(),
            };
            out += &format!("-{key}{text}");
        }
        out
    }

    pub fn from_code(code: &str) -> Result<Self, String> {
        let mut parts = code.trim().split('-');
        match parts.next() {
            Some(VERSION) => {}
            Some(v) if !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) => {
                return Err(format!("this recipe has version {v}, and this Trueline reads version {VERSION}. Update Trueline"));
            }
            _ => return Err(format!("this is not a recipe code. It should start with {VERSION}, like 1-bffd400-r24")),
        }
        let mut recipe = json!(Self::default());
        for part in parts {
            let wrong = || format!("`{part}` in the recipe code cannot be read. Copy the whole code again");
            let (path, text) = KEYS
                .iter()
                .filter_map(|(key, path)| Some((key, path, part.strip_prefix(key)?)))
                .max_by_key(|(key, ..)| key.len())
                .map(|(_, path, text)| (*path, text))
                .ok_or_else(wrong)?;
            let text = unescape(text).ok_or_else(wrong)?;
            let slot = recipe.pointer_mut(&pointer(path)).ok_or_else(wrong)?;
            *slot = match (path, &*slot) {
                ("type.text", _) if text.is_empty() => Value::Null,
                _ if text.is_empty() => return Err(wrong()),
                ("brand" | "accent", _) => json!(long_color(&text)),
                ("pill", _) => json!(match text.as_str() {
                    "0" => false,
                    "1" => true,
                    _ => return Err(wrong()),
                }),
                ("type.weight", _) => json!(text.parse::<u16>().ok().filter(|n| n % 100 == 0).ok_or_else(wrong)?),
                (_, Value::Number(_)) | ("neutral.hue", _) => {
                    json!(text.parse::<f64>().ok().filter(|n| n.is_finite()).ok_or_else(wrong)?)
                }
                _ => json!(text),
            };
        }
        Self::from_json(recipe)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Density, Paint, presets};

    #[test]
    fn only_what_differs_is_written() {
        assert_eq!(Recipe::default().code(), "1");
        let mut r = Recipe { brand: Paint::parse("#ffd400").unwrap(), radius: 24.0, pill: true, ..Default::default() };
        r.density = Density::Compact;
        r.typography.heading = Some("Space Grotesk".into());
        r.typography.text = None;
        r.typography.ratio = 1.333;
        assert_eq!(r.code(), "1-bffd400-r24-p1-dcompact-tr1.333-ft-fhSpace_Grotesk");
        assert_eq!(Recipe::from_code(&r.code()).unwrap(), r);
    }

    #[test]
    fn codes_are_safe_in_a_link_and_read_back_the_same() {
        let mut all: Vec<Recipe> = presets().into_iter().map(|p| p.recipe).collect();
        for brand in ["oklch(0.7 0.15 200)", "hsl(24.6 95% 53.1%)", "color(display-p3 0 1 0)", "white", "#123456"] {
            let mut r = Recipe { brand: Paint::parse(brand).unwrap(), accent: Paint::parse("#abc").ok(), ..Default::default() };
            r.typography.text = Some("Æther-Sans 2.0".into());
            r.neutral.hue = Some(12.5);
            all.push(r);
        }
        for r in all {
            let code = r.code();
            assert!(code.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b)), "{code}");
            assert_eq!(Recipe::from_code(&code).as_ref(), Ok(&r), "{code}");
        }
    }

    #[test]
    fn nonsense_is_refused_with_a_reason() {
        for (code, reason) in [
            ("", "not a recipe code"), ("hello", "not a recipe code"), ("2-r4", "version 2"), ("1-zz", "`zz`"), ("1-", "``"),
            ("1-r999", "from 0 to 24"), ("1-rNaN", "`rNaN`"), ("1-rx", "`rx`"), ("1-b", "`b`"), ("1-bnope", "not a CSS colour"),
            ("1-ft~3cscript~3e", "not a font name"), ("1-ft~e", "cannot be read"), ("1-ft~ff", "cannot be read"), ("1-ddense", "unknown choice"),
            ("1-tw70000", "`tw70000`"), ("1-tw450", "`tw450`"), ("1-ptrue", "`ptrue`"), ("1-p2", "`p2`"), ("1-é", "`é`"), ("1-ft~é", "cannot be read"),
        ] {
            let e = Recipe::from_code(code).expect_err(code);
            assert!(e.contains(reason), "{code}: {e}");
        }
    }
}
