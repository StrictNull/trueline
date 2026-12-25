//! Recipes and colours: everything the editor needs while someone moves a slider.

use crate::design::{Files, explain, recipe, resolver};
use crate::{Answer, text};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use trueline_export::tailwind::Tailwind;
use trueline_recipe::{presets, vision};
use trueline_tokens::{Color, contrast, dtcg};

const PAGE: &str = "color.surface.page";

pub fn command(name: &str, input: &Value) -> Option<Answer> {
    Some(match name {
        "build" => build(input),
        "presets" => Ok(presets()
            .into_iter()
            .map(|p| json!({ "name": p.name, "title": p.title, "description": p.description, "code": p.recipe.code(), "recipe": p.recipe }))
            .collect()),
        "contrast" => measure(input),
        "vision" => see(input),
        _ => return None,
    })
}

/// The files without the parts that `drop` picks by name and value. Every mode reads and copies all of
/// them, so what a result does not need is left out first.
fn slim(files: &Files, drop: fn(&str, &Value) -> bool) -> Files {
    fn copy(node: &Value, drop: fn(&str, &Value) -> bool) -> Value {
        match node {
            Value::Object(m) => m.iter().filter(|(k, v)| !drop(k, v)).map(|(k, v)| (k.clone(), copy(v, drop))).collect(),
            other => other.clone(),
        }
    }
    files.iter().map(|(name, f)| (name.clone(), copy(f, drop))).collect()
}

fn build(input: &Value) -> Answer {
    let recipe = recipe(input)?;
    let design = recipe.design();
    let for_css = slim(&design.files, |k, v| k == "$description" || (k == "contrast" && v.is_array()));
    let css = Tailwind::unchecked(&resolver(&for_css)?, false).map_err(explain)?.stylesheet();
    let only_colors = slim(&design.files, |k, _| {
        matches!(k, "$description" | "font" | "type" | "tracking" | "space" | "size" | "radius" | "shadow" | "layer" | "breakpoint")
    });
    let resolver = resolver(&only_colors)?;
    let mut modes = Vec::new();
    // Density and motion do not change colours.
    for (theme, level) in [("light", "standard"), ("dark", "standard"), ("light", "more"), ("dark", "more")] {
        let chosen = BTreeMap::from([("theme".to_string(), theme.to_string()), ("contrast".to_string(), level.to_string())]);
        let tokens = resolver.resolve(&chosen).map_err(|p| explain(vec![p]))?;
        let colors: Map<String, Value> =
            tokens.tokens.keys().filter(|p| p.starts_with("color.")).filter_map(|p| Some((p.clone(), json!(tokens.color(p)?.hex())))).collect();
        let pairs: Vec<Value> = tokens
            .contrast(PAGE)
            .0
            .iter()
            .map(|p| json!({ "foreground": p.foreground, "background": p.background, "ratio": p.ratio, "min": p.min, "passes": p.passes() }))
            .collect();
        modes.push(json!({ "theme": theme, "contrast": level, "colors": colors, "pairs": pairs }));
    }
    let files: Map<String, Value> = design.files.iter().map(|(name, f)| (name.clone(), json!(dtcg::format(f)))).collect();
    Ok(json!({ "code": recipe.code(), "recipe": recipe, "notes": design.notes, "files": files, "css": css, "modes": modes }))
}

fn color(css: &str) -> Result<Color, String> {
    Color::parse_css(css).ok_or_else(|| format!("`{css}` is not a CSS colour"))
}

fn measure(input: &Value) -> Answer {
    let (fg, bg) = (color(text(input, "foreground")?)?, color(text(input, "background")?)?);
    let min = input["min"].as_f64().unwrap_or(4.5);
    let ratio = contrast::ratio_on(&fg, &bg, &Color::WHITE);
    let options = if ratio < min { contrast::options(&fg, &bg, &Color::WHITE, min) } else { Vec::new() };
    Ok(json!({ "ratio": (ratio * 100.0).floor() / 100.0, "passes": ratio >= min, "options": options }))
}

fn see(input: &Value) -> Answer {
    let name = text(input, "deficiency")?;
    let (_, kind) = vision::DEFICIENCIES.into_iter().find(|(n, _)| *n == name).ok_or_else(|| {
        let names = vision::DEFICIENCIES.map(|(n, _)| n);
        format!("`{name}` is not known. Use one of {}", names.join(", "))
    })?;
    let list = input["colors"].as_array().ok_or("`colors` is missing or is not a list")?;
    list.iter().map(|c| Ok(json!(vision::simulate(&color(c.as_str().unwrap_or_default())?, kind).hex()))).collect()
}
