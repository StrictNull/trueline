//! Turns a shadcn-style CSS theme into token files. Values are kept exactly as they are.

use crate::EXTENSION;
use crate::color::Color;
use crate::css::{Mode, Theme};
use crate::dtcg::{Problem, families};
use crate::resolver::Resolver;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const PAGE: &str = "color.surface.page";

/// shadcn variable, token path.
const KNOWN: [(&str, &str); 46] = [
    ("--background", PAGE),
    ("--foreground", "color.text.default"),
    ("--card", "color.surface.raised"),
    ("--card-foreground", "color.text.on-raised"),
    ("--popover", "color.surface.overlay"),
    ("--popover-foreground", "color.text.on-overlay"),
    ("--muted", "color.surface.sunken"),
    ("--muted-foreground", "color.text.muted"),
    ("--primary", "color.action.primary.bg"),
    ("--primary-foreground", "color.action.primary.fg"),
    ("--secondary", "color.action.secondary.bg"),
    ("--secondary-foreground", "color.action.secondary.fg"),
    ("--accent", "color.action.ghost.bg-hover"),
    ("--accent-foreground", "color.action.ghost.fg-hover"),
    ("--destructive", "color.action.danger.bg"),
    ("--destructive-foreground", "color.action.danger.fg"),
    ("--success", "color.status.success.solid"),
    ("--success-foreground", "color.status.success.on-solid"),
    ("--warning", "color.status.warning.solid"),
    ("--warning-foreground", "color.status.warning.on-solid"),
    ("--info", "color.status.info.solid"),
    ("--info-foreground", "color.status.info.on-solid"),
    ("--border", "color.border.default"),
    ("--input", "color.border.control"),
    ("--ring", "color.focus.ring"),
    ("--chart-1", "color.chart.1"),
    ("--chart-2", "color.chart.2"),
    ("--chart-3", "color.chart.3"),
    ("--chart-4", "color.chart.4"),
    ("--chart-5", "color.chart.5"),
    ("--sidebar", "color.sidebar.bg"),
    ("--sidebar-background", "color.sidebar.bg"),
    ("--sidebar-foreground", "color.sidebar.fg"),
    ("--sidebar-primary", "color.sidebar.primary"),
    ("--sidebar-primary-foreground", "color.sidebar.primary-fg"),
    ("--sidebar-accent", "color.sidebar.accent"),
    ("--sidebar-accent-foreground", "color.sidebar.accent-fg"),
    ("--sidebar-border", "color.sidebar.border"),
    ("--sidebar-ring", "color.sidebar.ring"),
    ("--radius", "radius.base"),
    ("--font-sans", "font.family.sans"),
    ("--font-serif", "font.family.serif"),
    ("--font-mono", "font.family.mono"),
    ("--font-body", "font.family.body"),
    ("--font-heading", "font.family.heading"),
    ("--spacing", "space.base"),
];

/// Foreground, background and minimum ratio.
const CONTRAST: [(&str, &str, f64); 21] = [
    ("color.text.default", PAGE, 4.5),
    ("color.text.on-raised", "color.surface.raised", 4.5),
    ("color.text.on-overlay", "color.surface.overlay", 4.5),
    ("color.text.muted", PAGE, 4.5),
    ("color.text.muted", "color.surface.sunken", 4.5),
    ("color.text.muted", "color.surface.raised", 4.5),
    ("color.action.primary.fg", "color.action.primary.bg", 4.5),
    ("color.action.secondary.fg", "color.action.secondary.bg", 4.5),
    ("color.action.ghost.fg-hover", "color.action.ghost.bg-hover", 4.5),
    ("color.action.danger.fg", "color.action.danger.bg", 4.5),
    ("color.status.success.on-solid", "color.status.success.solid", 4.5),
    ("color.status.warning.on-solid", "color.status.warning.solid", 4.5),
    ("color.status.info.on-solid", "color.status.info.solid", 4.5),
    ("color.sidebar.fg", "color.sidebar.bg", 4.5),
    ("color.sidebar.primary-fg", "color.sidebar.primary", 4.5),
    ("color.sidebar.accent-fg", "color.sidebar.accent", 4.5),
    ("color.focus.ring", PAGE, 3.0),
    ("color.focus.ring", "color.surface.raised", 3.0),
    ("color.sidebar.ring", "color.sidebar.bg", 3.0),
    ("color.border.control", PAGE, 3.0),
    ("color.border.control", "color.surface.raised", 3.0),
];

/// The shadcn name for a token, when there is one.
pub fn variable_for(path: &str) -> Option<&'static str> {
    KNOWN.iter().find(|(_, p)| *p == path).map(|(v, _)| *v)
}

pub fn is_theme_color(var: &str) -> bool {
    KNOWN.iter().any(|(v, p)| *v == var && p.starts_with("color."))
}

/// Whether too little contrast is certain to be a problem, or something that a person has to judge.
/// WCAG 1.4.11 only covers the edge of a field when nothing else shows where the field is.
pub fn is_certain(foreground: &str) -> bool {
    foreground != "color.border.control"
}

/// `--primary` and `--primary-foreground` are already measured as a pair in the theme.
pub fn is_known_pair(fg_utility: &str, bg_utility: &str) -> bool {
    let path = |u: &str| KNOWN.iter().find(|(v, _)| v[2..] == *u).map(|(_, p)| *p);
    match (path(fg_utility), path(bg_utility)) {
        (Some(f), Some(b)) => CONTRAST.iter().any(|(cf, cb, ..)| *cf == f && *cb == b),
        _ => false,
    }
}

#[derive(Debug, Default)]
pub struct Import {
    /// File path inside `design/`, contents.
    pub files: BTreeMap<String, Value>,
    /// Token path, CSS variable.
    pub names: BTreeMap<String, String>,
    /// Variables that have no equivalent in the token format.
    pub skipped: Vec<Problem>,
}

pub const RESOLVER: &str = "tokens.resolver.json";

fn path_for(var: &str) -> String {
    KNOWN
        .iter()
        .find(|(v, _)| *v == var)
        .map_or_else(|| format!("custom.{}", var.trim_start_matches('-')), |(_, p)| (*p).to_string())
}

fn measure(text: &str, unit: &str) -> Option<Value> {
    let n: f64 = text.strip_suffix(unit)?.trim().parse().ok()?;
    Some(json!({ "value": n, "unit": unit }))
}

fn literal(var: &str, value: &str) -> Option<(&'static str, Value)> {
    if let Some(c) = Color::parse_css(value) {
        return Some(("color", c.to_token()));
    }
    for (unit, kind) in [("rem", "dimension"), ("px", "dimension"), ("ms", "duration"), ("s", "duration")] {
        if let Some(v) = measure(value, unit) {
            return Some((kind, v));
        }
    }
    if let Ok(n) = value.parse::<f64>() {
        return Some(("number", json!(n)));
    }
    if let Some(body) = value.strip_prefix("cubic-bezier(").and_then(|v| v.strip_suffix(')')) {
        let n: Vec<f64> = body.split(',').filter_map(|p| p.trim().parse().ok()).collect();
        return (n.len() == 4).then(|| ("cubicBezier", json!(n)));
    }
    if var.starts_with("--font-") && !value.contains('(') {
        return families(value).map(|list| ("fontFamily", json!(list)));
    }
    None
}

fn insert(doc: &mut Value, path: &str, token: Value) {
    let mut slot = doc;
    for key in path.split('.') {
        if slot.is_null() {
            *slot = json!({});
        }
        slot = &mut slot[key];
    }
    *slot = token;
}

/// A variable that only forwards another, such as `--color-primary: var(--primary)`.
fn forwards(value: &str) -> Option<&str> {
    let inner = value.strip_prefix("hsl(").and_then(|v| v.strip_suffix(')')).unwrap_or(value).trim();
    let name = inner.strip_prefix("var(")?.strip_suffix(')')?.trim();
    (name.starts_with("--") && !name.contains([',', '('])).then_some(name)
}

pub fn import(theme: &Theme) -> Import {
    import_in(theme, &theme.modes(is_theme_color))
}

/// The same, in modes that are known already.
pub fn import_in(theme: &Theme, modes: &[Mode]) -> Import {
    let mut out = Import::default();
    let base = &modes[0];

    let mut root: BTreeMap<&str, &str> = theme.overrides(base);
    for (k, v) in &theme.utilities {
        if forwards(v).is_none() && !v.contains("calc(") && !k.contains('*') {
            root.entry(k).or_insert(v);
        }
    }
    let known: Vec<String> = root.keys().map(|k| (*k).to_string()).collect();

    let mut build = |vars: &BTreeMap<&str, &str>, mode: &Mode, is_base: bool| {
        let mut doc = json!({});
        for (var, value) in vars {
            let path = path_for(var);
            let mut token = match forwards(value) {
                Some(target) if known.iter().any(|k| k == target) && target != *var => {
                    json!({ "$value": format!("{{{}}}", path_for(target)) })
                }
                _ => {
                    let found = theme.expand(mode, value).and_then(|v| literal(var, v.trim()));
                    let Some((kind, value)) = found else {
                        out.skipped.push(Problem::new(*var, format!("`{value}` has no equivalent in the token format")));
                        continue;
                    };
                    json!({ "$type": kind, "$value": value })
                }
            };
            if is_base {
                let mut ext = json!({ "css": var });
                let rules: Vec<Value> = CONTRAST
                    .iter()
                    .filter(|(f, b, ..)| *f == path && known.iter().any(|k| path_for(k) == *b))
                    .map(|(_, b, min)| json!({ "on": format!("{{{b}}}"), "min": min }))
                    .collect();
                if !rules.is_empty() {
                    ext["contrast"] = json!(rules);
                }
                token["$extensions"] = json!({ EXTENSION: ext });
                out.names.insert(path.clone(), (*var).to_string());
            }
            insert(&mut doc, &path, token);
        }
        doc
    };

    let semantic = build(&root, base, true);
    let mut contexts = json!({ base.name.clone(): [] });
    let mut files = BTreeMap::from([("tokens/semantic.json".to_string(), semantic.clone())]);
    for mode in &modes[1..] {
        let mut doc = build(&theme.overrides(mode), mode, false);
        // A mode file replaces whole tokens, so the contrast rules have to be repeated.
        keep_extensions(&mut doc, &semantic);
        let file = format!("tokens/modes/{}.json", mode.name);
        contexts[&mode.name] = json!([{ "$ref": file }]);
        files.insert(file, doc);
    }
    let mut resolver = json!({
        "version": "2025-10-01",
        "sets": { "semantic": { "sources": [{ "$ref": "tokens/semantic.json" }] } },
        "resolutionOrder": [{ "$ref": "#/sets/semantic" }],
    });
    if modes.len() > 1 {
        resolver["modifiers"] = json!({ "theme": { "contexts": contexts, "default": base.name } });
        resolver["resolutionOrder"] = json!([{ "$ref": "#/sets/semantic" }, { "$ref": "#/modifiers/theme" }]);
    }
    files.insert(RESOLVER.to_string(), resolver);
    out.files = files;
    out
}

fn keep_extensions(doc: &mut Value, base: &Value) {
    let Value::Object(m) = doc else { return };
    if m.contains_key("$value") {
        if let Some(ext) = base.get("$extensions") {
            m.insert("$extensions".into(), ext.clone());
        }
        return;
    }
    for (k, v) in m {
        if let Some(b) = base.get(k) {
            keep_extensions(v, b);
        }
    }
}

impl Import {
    pub fn resolver(&self) -> Result<Resolver<'_>, Vec<Problem>> {
        Resolver::new(&self.files[RESOLVER], |f| self.files.get(f).cloned().ok_or_else(|| "not found".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSS: &str = "
@theme inline { --color-primary: var(--primary); --radius-sm: calc(var(--radius) - 4px); --font-sans: 'Inter', sans-serif; }
:root { --background: #fff; --foreground: #111; --primary: 24.6 95% 53.1%; --primary-foreground: 60 9.1% 97.8%;
  --input: #e5e5e5; --radius: 0.5rem; --shop-ink: #222; --shop-link: var(--shop-ink); --ease: cubic-bezier(0.2, 0, 0, 1);
  --shadow: 0 1px 2px rgb(0 0 0 / 0.1); --sidebar-ring: var(--primary); }
.dark { --background: #000; --foreground: #eee; --primary-foreground: #000; }";

    #[test]
    fn import_is_valid_and_keeps_every_value() {
        let i = import(&Theme::parse(CSS));
        let r = i.resolver().ok().unwrap();
        let modes = r.inputs();
        assert_eq!(modes.len(), 2);
        let light = r.resolve(&modes[0]).unwrap();
        assert_eq!(light.problems, vec![]);
        assert_eq!(light.color("color.action.primary.bg").unwrap().hex(), "#f97316");
        assert_eq!(light.color("custom.shop-link").unwrap().hex(), "#222222");
        assert_eq!(light.color("color.sidebar.ring").unwrap().hex(), "#f97316");
        assert_eq!(light.tokens["radius.base"].value, json!({ "value": 0.5, "unit": "rem" }));
        assert_eq!(light.tokens["font.family.sans"].value, json!(["Inter", "sans-serif"]));
        assert_eq!(light.tokens["custom.ease"].kind, "cubicBezier");
        let dark = r.resolve(&modes[1]).unwrap();
        assert_eq!(dark.problems, vec![]);
        assert_eq!(dark.color(PAGE).unwrap().hex(), "#000000");
        assert_eq!(dark.color("color.action.primary.bg").unwrap().hex(), "#f97316");
        assert_eq!(i.names["custom.shop-ink"], "--shop-ink");
        assert_eq!(i.skipped.iter().map(|p| p.path.as_str()).collect::<Vec<_>>(), ["--shadow"]);
    }

    #[test]
    fn contrast_is_measured_in_every_mode() {
        let i = import(&Theme::parse(CSS));
        let r = i.resolver().ok().unwrap();
        let ratio = |n: usize| {
            let (pairs, problems) = r.resolve(&r.inputs()[n]).unwrap().contrast(PAGE);
            assert!(problems.is_empty(), "{problems:?}");
            pairs.into_iter().find(|p| p.foreground == "color.action.primary.fg").unwrap()
        };
        assert_eq!((ratio(0).ratio, ratio(0).passes()), (2.68, false));
        assert!(ratio(1).passes());
        assert!(!is_certain("color.border.control") && is_certain("color.text.default"));
        assert!(is_known_pair("primary-foreground", "primary") && !is_known_pair("primary", "background"));
    }
}
