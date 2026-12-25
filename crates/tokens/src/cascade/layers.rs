//! The order of layers, and the variants that a stylesheet makes.

use super::selectors::split;
use crate::css::{Declaration, around, declarations, properties, scan, without_comments};
use std::collections::BTreeMap;

/// The blocks around a rule. A name such as `dark` can stand for several.
pub(super) type Blocks = Vec<Vec<String>>;

pub(super) type Variants = BTreeMap<String, Blocks>;

/// What `@custom-variant dark (&:is(.dark *))` makes of `@variant dark`.
pub(super) fn variants(sheets: &[&str]) -> Variants {
    let mut out = BTreeMap::from([("dark".to_string(), vec![vec!["@media (prefers-color-scheme: dark)".to_string()]])]);
    for css in sheets {
        let css = without_comments(css);
        for (i, at) in css.match_indices("@custom-variant ") {
            let rest = css[i + at.len()..].trim_start();
            let Some(end) = rest.find(|c: char| c.is_whitespace() || matches!(c, '(' | '{')) else { continue };
            let (name, rest) = (&rest[..end], rest[end..].trim_start());
            let blocks: Blocks = if rest.starts_with('(') {
                let list = split(rest, |c| c == ';').first().and_then(|l| l.strip_prefix('(')?.strip_suffix(')')).unwrap_or_default();
                split(list, |c| c == ',').into_iter().map(|one| vec![one.to_string()]).collect()
            } else {
                // `{ &:hover { @slot; } }`
                let mut depth = 0i32;
                let end = rest.char_indices().find(|(_, c)| {
                    depth += i32::from(*c == '{') - i32::from(*c == '}');
                    depth == 0
                });
                let body = &rest[..end.map_or(rest.len(), |(i, c)| i + c.len_utf8())];
                let slots = declarations(&body.replace("@slot", "--slot: 1"));
                slots.into_iter().filter(|d| d.name == "--slot").map(|d| d.context.into_iter().filter(|c| !c.is_empty()).collect()).collect()
            };
            out.insert(name.to_string(), blocks);
        }
    }
    out
}

/// The layer that these blocks put a rule in, by its full name. One inside `@layer base` is a part of it, such as `base.theme`.
pub(super) fn layer_of(context: &[String]) -> Option<String> {
    let names: Vec<&str> = context.iter().filter_map(|c| if c.starts_with("@utility ") { Some("utilities") } else { Some(c.strip_prefix("@layer")?.trim()) }).collect();
    (!names.is_empty()).then(|| names.join("."))
}

/// The full names of all layers, the weakest first. That is the order in which a browser meets them, and a layer wins from
/// those inside it.
pub(super) fn layers(sheets: &[&str]) -> Vec<String> {
    let sheets: Vec<String> = sheets.iter().map(|css| without_comments(css)).collect();
    let mut met: Vec<String> = Vec::new();
    let mut add = |outer: Option<String>, names: &str| {
        for name in names.split(',') {
            let mut full = outer.clone().unwrap_or_default();
            for part in name.trim().split('.') {
                full = if full.is_empty() { part.to_string() } else { format!("{full}.{part}") };
                if !met.contains(&full) {
                    met.push(full.clone());
                }
            }
        }
    };
    const TAILWIND: &str = "theme, base, components, utilities";
    // A stylesheet comes after what it imports, and the lines at its top still count first.
    for css in sheets.iter().rev() {
        let mut is_top = true;
        scan(css, &mut |_, place, opens| {
            let line = css[place].trim();
            is_top &= !opens;
            if let Some(names) = line.strip_prefix("@layer ").filter(|_| is_top) {
                add(None, names);
            } else if let Some(import) = line.strip_prefix("@import ").filter(|_| is_top) {
                let (name, behind) = import.trim().trim_start_matches("url(").split_once(char::is_whitespace).unwrap_or((import, ""));
                let layer = layer_of(&around(behind));
                let is_tailwind = matches!(name.trim_matches(['"', '\'', ')']), "tailwindcss" | "tailwindcss/index.css" | "tailwindcss/index");
                layer.iter().for_each(|name| add(None, name));
                if is_tailwind {
                    add(layer, TAILWIND);
                }
            }
        });
    }
    add(None, TAILWIND);
    for css in &sheets {
        scan(css, &mut |stack, place, _| {
            let line = css[place].trim();
            if let Some(names) = line.strip_prefix("@layer").filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace)) {
                add(layer_of(stack), names);
            }
        });
    }
    let at = |name: &str| met.iter().position(|n| n == name).unwrap_or_default();
    let ends = |name: &str| name.match_indices('.').map(|(i, _)| i).chain([name.len()]).collect::<Vec<_>>();
    let mut out = met.clone();
    out.sort_by_cached_key(|name| ends(name).into_iter().map(|end| at(&name[..end])).chain([usize::MAX]).collect::<Vec<_>>());
    out
}

/// What a layer weighs in a comparison. With `!important` the first layer wins.
pub(super) fn rank(important: bool, layer: usize) -> (bool, usize) {
    (important, if important { usize::MAX - layer } else { layer })
}

/// Every declaration of these stylesheets, the weakest first: what is in a layer loses from what is in none, wherever it stands.
pub fn by_layer(sheets: &[&str]) -> Vec<Declaration> {
    let layers = layers(sheets);
    let layer = |d: &Declaration| {
        let name = layer_of(&d.context)?;
        layers.iter().position(|l| *l == name)
    };
    let mut all: Vec<Declaration> = sheets.iter().flat_map(|css| properties(css)).collect();
    all.sort_by_key(|d| rank(d.important, layer(d).unwrap_or(layers.len())));
    all
}
