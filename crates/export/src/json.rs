//! Every token with its final value in every mode, for adapters written in other languages.
//!
//! ```json
//! {
//!   "version": 1,
//!   "modes": [
//!     {
//!       "mode": { "contrast": "standard", "theme": "light" },
//!       "tokens": {
//!         "color.action.primary.bg": { "type": "color", "value": { … }, "css": "--primary", "description": "…" }
//!       }
//!     }
//!   ]
//! }
//! ```
//!
//! - `modes` has every combination of modes, the default first. Each lists every token, so nothing has to be merged.
//! - `value` has the form the Design Tokens 2025.10 format gives that `type`, with references filled in.
//!   Two things are always there to save work: a colour has `hex` (sRGB, without `alpha`), and a font weight is a number.
//! - `css` is the variable in the CSS formats. A text style has five: this one is the size, and `--font-family`,
//!   `--font-weight`, `--letter-spacing` and `--line-height` are added to it for the others.
//! - `description` is left out when a token has none.
//! - `unit` is there when a number has one the format does not know, such as `em`.
//! - `fluid` is there when a text size shrinks on small screens: `min` below the width `from`, full size above `to`.
//!   Letter spacing shrinks along with it.
//!
//! `version` goes up when a field changes meaning or disappears. New fields can appear without that.

use crate::File;
use serde_json::{Value, json};
use trueline_tokens::dtcg::{Problem, Token, Tokens, font_weight};
use trueline_tokens::names::{css_variable, is_private};
use trueline_tokens::resolver::{Input, Resolver};
use trueline_tokens::{Color, EXTENSION};

pub fn files(resolver: &Resolver) -> Result<Vec<File>, Vec<Problem>> {
    let mut modes = Vec::new();
    for (input, tokens) in resolved(resolver)? {
        // One token per line, so changes are easy to review.
        let lines: Vec<String> =
            tokens.tokens.iter().map(|(path, t)| format!("        {}: {}", json!(path), entry(path, t))).collect();
        let (mode, lines) = (json!(input), lines.join(",\n"));
        modes.push(format!("    {{\n      \"mode\": {mode},\n      \"tokens\": {{\n{lines}\n      }}\n    }}"));
    }
    let text = format!("{{\n  \"version\": 1,\n  \"modes\": [\n{}\n  ]\n}}\n", modes.join(",\n"));
    Ok(vec![File { path: "tokens.json".into(), text }])
}

/// The tokens that code may use in every combination of modes, the default first.
pub(crate) fn resolved(resolver: &Resolver) -> Result<Vec<(Input, Tokens)>, Vec<Problem>> {
    let mut out = Vec::new();
    for input in resolver.inputs() {
        let mut tokens = resolver.usable(&input)?;
        tokens.tokens.retain(|path, _| !is_private(path));
        for t in tokens.tokens.values_mut() {
            complete(&t.kind, &mut t.value);
        }
        out.push((input, tokens));
    }
    Ok(out)
}

/// Adds `hex` to every colour and turns weight names into numbers.
fn complete(kind: &str, value: &mut Value) {
    if kind == "fontWeight" {
        *value = json!(font_weight(value));
    } else if let Ok(color) = Color::from_token(value) {
        *value = color.to_token();
    } else if let Some(list) = value.as_array_mut() {
        list.iter_mut().for_each(|v| complete("", v));
    } else if let Some(fields) = value.as_object_mut() {
        fields.iter_mut().for_each(|(name, v)| complete(name, v));
    }
}

fn entry(path: &str, t: &Token) -> Value {
    let mut out = json!({ "type": t.kind, "value": t.value, "css": css_variable(path, &t.extensions) });
    if let Some(text) = &t.description {
        out["description"] = json!(text);
    }
    for extra in ["unit", "fluid"] {
        let v = &t.extensions[EXTENSION][extra];
        if !v.is_null() {
            out[extra] = v.clone();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults;

    #[test]
    fn every_token_is_there_in_every_mode() {
        let doc = defaults::file("tokens.resolver.json");
        let r = Resolver::new(&doc, |f| Ok(defaults::file(f))).ok().unwrap();
        let out: Value = serde_json::from_str(&files(&r).ok().unwrap()[0].text).unwrap();
        let modes = out["modes"].as_array().unwrap();
        assert_eq!(modes.len(), r.inputs().len());
        for (input, mode) in r.inputs().iter().zip(modes) {
            assert_eq!(mode["mode"], json!(input));
            let tokens = r.resolve(input).ok().unwrap().tokens;
            let ours = mode["tokens"].as_object().unwrap();
            assert_eq!(ours.len(), tokens.keys().filter(|p| !is_private(p)).count());
            for (path, t) in ours {
                assert_eq!(t["type"], json!(tokens[path].kind));
                assert_eq!(t["css"], json!(css_variable(path, &tokens[path].extensions)));
                assert_eq!(t.get("description").and_then(Value::as_str), tokens[path].description.as_deref());
                if t["type"] == "color" {
                    let color = Color::from_token(&tokens[path].value).unwrap();
                    assert_eq!(t["value"], color.to_token(), "{path}");
                } else if t["type"] == "dimension" {
                    assert_eq!(t["value"], tokens[path].value, "{path}");
                }
            }
        }
    }

    #[test]
    fn values_need_no_further_work() {
        let color = json!({ "colorSpace": "oklch", "components": [0, 0, 0], "alpha": 0.5 });
        let mut shadow = json!([{ "color": color, "blur": { "value": 2, "unit": "px" } }]);
        complete("shadow", &mut shadow);
        assert_eq!(shadow, json!([{ "color": Color::from_token(&color).unwrap().to_token(), "blur": { "value": 2, "unit": "px" } }]));
        let mut style = json!({ "fontWeight": "semi-bold", "lineHeight": 1.5 });
        complete("typography", &mut style);
        assert_eq!(style, json!({ "fontWeight": 600.0, "lineHeight": 1.5 }));
    }

    #[test]
    fn unit_and_fluid_are_kept() {
        let t = |kind: &str, extra: Value| Token {
            kind: kind.into(), value: json!(1), source: json!(1), description: None, deprecated: Value::Null,
            extensions: json!({ EXTENSION: extra }),
        };
        let caps = entry("tracking.caps", &t("number", json!({ "unit": "em" })));
        assert_eq!(caps, json!({ "type": "number", "value": 1, "css": "--tracking-caps", "unit": "em" }));
        let fluid = json!({ "min": 1 });
        assert_eq!(entry("type.display", &t("typography", json!({ "fluid": fluid })))["fluid"], fluid);
    }
}
