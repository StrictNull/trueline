//! The text styles, from the titles and the text that the app has.

use super::document::{at, describe, put};
use super::plan::Plan;
use super::themes::resolve;
use super::{LARGE, READING, SEMANTIC, SHRINKS};
use crate::app::fonts::Loaded;
use crate::design::project::resolver;
use crate::design::values::{length, number};
use crate::look::purpose::{Purposes, Title};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use trueline_tokens::EXTENSION;
use trueline_tokens::dtcg::font_weight;
use trueline_tokens::resolver::Input;

const TITLES: [&str; 6] = ["display.lg", "display.md", "title.lg", "title.md", "heading.md", "heading.sm"];
/// Those that have an order: a page never has a smaller title than something in it.
pub(super) const LEVELS: [&str; 4] = ["title.lg", "title.md", "heading.md", "heading.sm"];
const LABELS: [&str; 3] = ["label.lg", "label.md", "label.sm"];
/// The text that components have under their titles.
pub(super) const UNDER: &str = "body.sm";
const WEIGHTS: [(u16, &str); 4] = [(400, "regular"), (500, "medium"), (600, "semibold"), (700, "bold")];

/// The size of each title on a phone and on a wide screen. What the app shows stays, but a page has no smaller title than a part of
/// it, and none is smaller than the text under it. The others stay on their side of those.
fn in_order(usual: &BTreeMap<&str, f64>, titles: &BTreeMap<&str, Title>) -> Vec<[f64; 2]> {
    let size = |t: &Title| if t.size[1] < usual[UNDER] { [usual[UNDER]; 2] } else { t.size };
    let mut own = LEVELS.map(|style| titles.get(style).map(|t| (size(t), t.uses)));
    if let [Some((page, n)), Some((part, m)), ..] = &mut own && page[1] < part[1] {
        if n < m { *page = *part } else { *part = *page }
    }
    let mut out: Vec<[f64; 2]> = Vec::new();
    for (i, style) in LEVELS.iter().enumerate() {
        let below = own[i + 1..].iter().flatten().map(|(size, _)| *size).next();
        let size = own[i].map(|(size, _)| size).unwrap_or_else(|| {
            let size = below.filter(|b| b[1] > usual[style]).unwrap_or([usual[style]; 2]);
            out.last().copied().filter(|above| above[1] < size[1]).unwrap_or(size)
        });
        out.push(size);
    }
    out
}

pub(super) fn rem(n: f64) -> Value {
    json!({ "value": number(n), "unit": "rem" })
}

/// The app has 700 under the name bold, so another weight than these four says its own number. Regular is what the page has.
fn weigh(found: &Purposes, weight: u16) -> Value {
    let name = WEIGHTS.iter().find(|(n, _)| *n == weight && (*n != 400 || found.text_weight.is_none()));
    name.map_or(json!(weight), |(_, name)| json!(format!("{{font.weight.{name}}}")))
}

/// Weight, space between the letters and font of a text style, as far as the titles of the app agree about them.
fn dress(semantic: &mut Value, plan: &Plan, style: &str, title: &Title, size: f64) {
    let spacing = title.spacing.or(plan.look.purposes[0].spacing).map(|em| rem(em * size));
    let font = title.font.as_ref().and_then(|font| plan.font(font));
    for (field, value) in [("fontWeight", title.weight.map(|weight| weigh(&plan.look.purposes[0], weight))), ("letterSpacing", spacing), ("fontFamily", font)] {
        value.into_iter().for_each(|value| put(semantic, &format!("type.{style}.$value.{field}"), value));
    }
}

/// What the text styles have from the app's own titles, buttons and labels.
pub(super) fn write_styles(semantic: &mut Value, plan: &Plan) {
    let found = &plan.look.purposes[0];
    if let Some((style, size)) = plan.text() {
        put(semantic, &format!("type.{style}.$value.fontSize"), rem(size));
    }
    if let Some(weight) = found.text_weight {
        put(semantic, "font.weight.regular.$value", json!(weight));
    }
    let mut sizes: BTreeMap<&str, f64> = TITLES.iter().chain(&LABELS).chain(&[UNDER]).filter_map(|style| {
        Some((*style, at(semantic, &format!("type.{style}.$value.fontSize.value"))?.as_f64()?))
    }).collect();
    // Larger text needs less space between its lines, and the text styles of the recipe say how much.
    let line = |style: &&str| (sizes[style], at(semantic, &format!("type.{style}.$value.lineHeight")).cloned().unwrap_or_default());
    let lines: Vec<(f64, Value)> = TITLES.iter().map(line).collect();
    // Titles, and large text, stay larger than the text on the page.
    if let Some((_, text)) = plan.text().filter(|(style, _)| *style == READING) {
        for (style, more) in [(LARGE, 1.125), ("heading.sm", 1.0), ("heading.md", 1.125), ("title.md", 1.25), ("title.lg", 1.5)] {
            let usual = at(semantic, &format!("type.{style}.$value.fontSize.value")).and_then(Value::as_f64).unwrap_or_default();
            let size = usual.max((text * more * 16.0).round() / 16.0);
            put(semantic, &format!("type.{style}.$value.fontSize"), rem(size));
            sizes.entry(style).and_modify(|known| *known = size);
        }
    }
    // The largest text of the recipe shrinks on a phone, and titles that do so in the app go the same way.
    let shrinks = at(semantic, "type.display.lg.$extensions").cloned().unwrap_or_default();
    for style in TITLES {
        let mut set = |field: &str, value: Value| put(semantic, &format!("type.{style}.$value.{field}"), value);
        // Regular is what the page has, and that can be another weight than the 400 of the titles.
        found.weight.filter(|w| *w > 700 || *w == 400 && found.text_weight.is_some()).iter().for_each(|weight| set("fontWeight", weigh(found, *weight)));
        found.spacing.iter().for_each(|em| set("letterSpacing", rem(em * sizes[style])));
    }
    let titles: Vec<(&str, [f64; 2])> = LEVELS.into_iter().zip(in_order(&sizes, &found.titles)).collect();
    // The title of a landing page is no smaller than that of other pages.
    let largest = titles.first().filter(|(_, [_, wide])| *wide > sizes["display.lg"]).map(|(_, size)| ("display.lg", *size));
    for (style, [small, wide]) in titles.into_iter().chain(largest) {
        if wide != sizes[style] {
            let near = |size: &f64| (size - wide).abs();
            let line = lines.iter().min_by(|(a, _), (b, _)| near(a).total_cmp(&near(b))).map(|(_, line)| line.clone());
            let mut set = |field: &str, value: Value| put(semantic, &format!("type.{style}.$value.{field}"), value);
            set("fontSize", rem(wide));
            set("lineHeight", line.unwrap_or_default());
            found.spacing.iter().for_each(|em| set("letterSpacing", rem(em * wide)));
        }
        // Things smaller than a card look like cards when the app says nothing else about them.
        let title = found.titles.get(style).or_else(|| found.titles.get("heading.md").filter(|_| style == "heading.sm"));
        title.into_iter().for_each(|title| dress(semantic, plan, style, title, wide));
        if small < wide {
            let token = format!("type.{style}").split('.').fold(&mut *semantic, |v, key| &mut v[key]);
            token["$extensions"] = shrinks.clone();
            token["$extensions"][EXTENSION]["fluid"]["min"] = rem(small);
            if !token["$description"].as_str().is_some_and(|about| about.contains(SHRINKS)) {
                describe(token, SHRINKS);
            }
        }
    }
    for (style, large) in ["display.lg", "display.md"].into_iter().zip(found.large.iter().cycle()) {
        let size = at(semantic, &format!("type.{style}.$value.fontSize.value")).and_then(Value::as_f64).unwrap_or(sizes[style]);
        dress(semantic, plan, style, large, size);
    }
    let (weight, size) = &found.label;
    let size = size.as_deref().and_then(length).map(|l| l.rem());
    for style in LABELS {
        let mut set = |field: &str, value: Value| put(semantic, &format!("type.{style}.$value.{field}"), value);
        weight.iter().for_each(|weight| set("fontWeight", weigh(found, *weight)));
        // The small one is never larger than the usual one, and the large one never smaller.
        if let Some(size) = size {
            let own = sizes[style];
            set("fontSize", rem(match style { "label.sm" => own.min(size), "label.lg" => own.max(size), _ => size }));
        }
    }
    if let Some(Title { size: [small, wide], weight, of, capitals, .. }) = &found.others {
        let decides = if *of == "sections" { "Dialog" } else { "Section" };
        let size = if small < wide { format!("{small}rem to {wide}rem") } else { format!("{wide}rem") };
        let size = match (capitals, *wide > 0.0) {
            (true, true) => format!("small capitals of {size}"),
            (true, false) => "small capitals".into(),
            _ => size,
        };
        let weight = weight.map_or(String::new(), |n| format!(" with weight {n}"));
        let token = &mut semantic["type"]["title"]["md"];
        let shrinks = if token["$extensions"][EXTENSION]["fluid"].is_object() { format!(" {SHRINKS}") } else { String::new() };
        token["$description"] = json!(format!("{decides} title.{shrinks} Titles of {of} in this app are {size}{weight}."));
    }
    for (style, _) in found.titles.iter().filter(|(_, title)| title.is_upper) {
        describe(style.split('.').fold(&mut semantic["type"], |v, key| &mut v[key]), "Those in this app are in capitals.");
    }
    // Where the app has no usual size, new titles have one of Trueline, and this is where people look it up.
    let range = |sizes: &[f64], word: &str| match sizes {
        [one] => format!("{}rem", number(*one)),
        [one, other] => format!("{}rem {word} {}rem", number(*one), number(*other)),
        _ => format!("{}rem to {}rem", number(sizes[0]), number(sizes[sizes.len() - 1])),
    };
    let mut say = |style: &str, sizes: &[f64], words: String| {
        let token = style.split('.').fold(&mut semantic["type"], |v, key| &mut v[key]);
        let is_known = token["$value"]["fontSize"]["value"].as_f64().is_some_and(|size| sizes.iter().all(|own| (own - size).abs() < 1e-6));
        if !is_known {
            describe(token, &words);
        }
    };
    for (style, of, sizes) in &found.unclear {
        let one = of.strip_suffix('s').unwrap_or(of);
        say(style, sizes, match sizes.as_slice() {
            [_] => format!("The only title of a {one} in this app is {}.", range(sizes, "")),
            _ => format!("Titles of {of} in this app are {}, with no usual size.", range(sizes, "or")),
        });
    }
    for (style, sizes) in ["display.lg", "display.md"].into_iter().zip(&found.large_sizes).filter(|(_, sizes)| !sizes.is_empty()) {
        say(style, sizes, format!("Those in this app are {}.", range(sizes, "and")));
    }
    for (style, class) in ["lg", "md"].into_iter().zip(&found.letters).filter_map(|(style, class)| Some((style, class.as_ref()?))) {
        describe(&mut semantic["type"]["title"][style], &format!("Titles in this app also have `{class}`, for the shape of their letters."));
    }
}

/// A font that is loaded in 400 and 700 has nothing else, and the browser takes one of these for a style that asks for 600.
pub(super) fn write_loaded(files: &mut BTreeMap<String, Value>, default: &Input, loaded: &Loaded) -> Result<(), String> {
    let now = resolve(&resolver(files)?, default)?;
    let styles = now.tokens.iter().filter(|(_, t)| t.kind == "typography").filter_map(|(path, t)| {
        let family = &t.value["fontFamily"];
        let family = family.as_str().or_else(|| family[0].as_str())?;
        let weight = font_weight(&t.value["fontWeight"])? as u16;
        Some((path.clone(), loaded.nearest(family, weight).filter(|n| *n != weight)?))
    });
    let semantic = files.get_mut(SEMANTIC).ok_or("the recipe has no tokens")?;
    for (path, weight) in styles.collect::<Vec<_>>() {
        put(semantic, &format!("{path}.$value.fontWeight"), json!(weight));
    }
    Ok(())
}
