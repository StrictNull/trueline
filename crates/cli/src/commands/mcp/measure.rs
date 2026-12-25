//! The tool that measures two colours.

use super::tokens::{Known, Raw, called, known};
use super::{Answer, text};
use crate::design::project::{self, Project};
use serde_json::{Map, Value, json};
use trueline_check::class;
use trueline_contracts::words::nearest;
use trueline_contracts::{Mode, modes};
use trueline_tokens::{Color, contrast};

pub(super) const PAGE: &str = "color.surface.page";

/// A colour someone names: always the same, or a token with a value per mode.
struct Named {
    label: String,
    path: Option<String>,
    fixed: Color,
    opacity: f64,
}

impl Named {
    fn find(all: &[Known], text: &str, tailwind: u32) -> Result<Self, String> {
        let text = text.trim();
        let colors = called(all, text).into_iter().find(|k| k.token.kind == "color");
        let class = class::parse(text, 0);
        let opacity = class.opacity().filter(|_| class.modifier.is_some()).unwrap_or(1.0);
        if let Some(k) = colors {
            return Ok(Self { label: text.to_string(), path: Some(k.path.to_string()), fixed: Color::BLACK, opacity });
        }
        let lower = text.to_lowercase();
        let arbitrary = class.arbitrary().map(|(_, v)| v.to_string());
        let ways = [Some(lower.as_str()), arbitrary.as_deref(), class.color_name().map(|(_, n)| n)];
        let raw = ways.into_iter().flatten().find_map(|text| Raw::parse(text, tailwind));
        if let Some(Raw::Color(fixed)) = raw {
            // In `rgb(0 0 0 / 0.5)` the slash is part of the colour.
            let opacity = if lower.contains('(') { 1.0 } else { opacity };
            return Ok(Self { label: text.to_string(), path: None, fixed, opacity });
        }
        let names = all.iter().filter(|k| k.token.kind == "color").flat_map(|k| [k.class.as_str(), k.path]);
        let hint = match nearest(text, names) {
            Some(n) => format!("Did you mean `{n}`?"),
            None => "Use a class such as bg-primary, a token path or a CSS colour such as #4f46e5.".into(),
        };
        Err(format!("`{text}` is not a colour in this project. {hint}"))
    }

    fn at(&self, mode: &Mode) -> Option<Color> {
        let color = match &self.path {
            Some(path) => mode.tokens.color(path)?,
            None => self.fixed,
        };
        Some(Color { alpha: color.alpha * self.opacity, ..color })
    }
}

pub(super) fn check_contrast(project: &Project, args: &Map<String, Value>) -> Answer {
    let modes = modes(&project.resolver()?).map_err(project::explain)?;
    let all = known(&modes[0]);
    let find = |name: &str| Named::find(&all, text(args, name), project.settings.tailwind());
    let (front, back) = (find("foreground")?, find("background")?);
    let mut found = Vec::new();
    for mode in &modes {
        let (Some(fg), Some(bg)) = (front.at(mode), back.at(mode)) else { continue };
        let page = mode.tokens.color(PAGE).map_or(Color::WHITE, |c| c.over(&Color::WHITE));
        // What shines through a transparent background can be the page or a card.
        let card = mode.tokens.color("color.surface.raised").map_or(page, |c| c.over(&page));
        let on = |below: &Color| contrast::ratio_on(&fg, &bg, below);
        let below = if on(&card) < on(&page) { card } else { page };
        // Rounded down, so 4.499 never looks like it passes.
        let ratio = (on(&below) * 100.0).floor() / 100.0;
        found.push((mode.name.as_str(), ratio, fg, bg, below));
    }
    let worst = found.iter().min_by(|a, b| a.1.total_cmp(&b.1)).ok_or("These colours do not exist in the same mode.")?;
    let (mode, lowest) = (worst.0, worst.1);
    let mut out = format!("{} on {}\n", front.label, back.label);
    if found.iter().all(|f| f.1 == lowest) {
        out += &format!("{lowest}:1 in every mode\n");
    } else {
        found.iter().for_each(|(mode, ratio, ..)| out += &format!("{mode}: {ratio}:1\n"));
    }
    let (mut uses, mut good, mut bad) = (Vec::new(), Vec::new(), Vec::new());
    for (what, wcag, min) in [
        ("text", "1.4.3 AA", 4.5), ("large text", "1.4.3 AA", 3.0), ("icons and edges", "1.4.11 AA", 3.0),
        ("text at the strictest level", "1.4.6 AAA", 7.0),
    ] {
        let passes = lowest >= min;
        if passes { &mut good } else { &mut bad }.push(format!("{what} ({wcag}, {min}:1)"));
        uses.push(json!({ "for": what, "wcag": wcag, "needs": min, "passes": passes }));
    }
    for (title, list) in [("Passes for", good), ("Too low for", bad)] {
        if !list.is_empty() {
            out += &format!("{title}: {}\n", list.join(", "));
        }
    }
    let ratios: Map<String, Value> = found.iter().map(|(mode, ratio, ..)| (mode.to_string(), json!(ratio))).collect();
    let mut data = json!({ "foreground": front.label, "background": back.label, "ratios": ratios, "lowest": lowest, "uses": uses });
    if lowest < 4.5 {
        let options = contrast::options(&worst.2, &worst.3, &worst.4, 4.5);
        out += &format!("To reach 4.5:1 in {mode}:\n");
        options.iter().for_each(|o| out += &format!("- {}: {} gives {}:1\n", o.description, o.hex, o.ratio));
        data["options"] = json!({ "mode": mode, "to": 4.5, "choices": options });
    }
    Ok((out, data))
}
