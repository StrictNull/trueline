//! The tool that finds a token for a value, a use or a name.

use super::measure::PAGE;
use super::{Answer, text};
use crate::design::project::{self, Project};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::LazyLock;
use trueline_check::class;
use trueline_check::rules::palette_of;
use trueline_check::snippet;
use trueline_contracts::{Mode, modes};
use trueline_export::{guide, tailwind};
use trueline_tokens::Color;
use trueline_tokens::dtcg::Token;
use trueline_tokens::names::{css_variable, is_private};

/// How many tokens an answer has at most.
const SHOWN: usize = 5;

static PALETTE: LazyLock<BTreeMap<String, Color>> = LazyLock::new(|| {
    let raw: BTreeMap<String, String> =
        serde_json::from_str(include_str!("../../../../check/data/tailwind-palette.json")).expect("bundled palette is valid");
    raw.into_iter().filter_map(|(name, v)| Some((name, Color::parse_css(&v)?))).collect()
});

/// How different two colours look: 0 is the same, 2 is just visible, 100 is black next to white.
fn difference(a: &Color, b: &Color) -> f64 {
    let lab = |c: &Color| {
        let [l, chroma, hue] = c.oklch();
        [l, chroma * hue.to_radians().cos(), chroma * hue.to_radians().sin(), c.alpha]
    };
    lab(a).iter().zip(lab(b)).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt() * 100.0
}

/// The everyday word for a colour.
fn hue(color: &Color) -> &'static str {
    let near = PALETTE.iter().min_by(|a, b| difference(a.1, color).total_cmp(&difference(b.1, color)));
    let family = near.and_then(|(name, _)| name.split('-').next()).unwrap_or_default();
    match family {
        _ if difference(color, &Color::WHITE) < 1.0 => "white",
        _ if difference(color, &Color::BLACK) < 5.0 => "black",
        "red" | "rose" => "red",
        "green" | "emerald" | "lime" | "teal" => "green",
        "blue" | "sky" | "cyan" | "indigo" => "blue",
        "purple" | "violet" | "fuchsia" => "purple",
        "yellow" | "amber" => "yellow",
        "orange" => "orange",
        "pink" => "pink",
        _ => "gray",
    }
}

/// Words people use for what the tokens call something else.
const SYNONYMS: [(&str, &[&str]); 34] = [
    ("background", &["bg"]), ("fill", &["bg"]), ("foreground", &["text"]), ("font", &["text", "type"]), ("grey", &["gray"]),
    ("indigo", &["blue"]), ("violet", &["purple"]), ("error", &["danger"]), ("invalid", &["danger"]), ("destructive", &["danger"]),
    ("alert", &["warning", "danger"]), ("delete", &["danger"]), ("main", &["primary"]), ("brand", &["primary"]), ("cta", &["primary"]),
    ("button", &["action", "control"]), ("outline", &["border"]), ("line", &["border"]), ("divider", &["border"]), ("edge", &["border"]),
    ("corner", &["radius"]), ("rounded", &["radius"]), ("modal", &["dialog", "overlay"]), ("popup", &["overlay"]), ("dropdown", &["menu"]),
    ("spacing", &["space"]), ("margin", &["space"]), ("padding", &["inset"]), ("heading", &["title"]), ("secondary", &["muted"]),
    ("placeholder", &["muted"]), ("subtle", &["muted", "tinted"]), ("animation", &["motion", "transition"]), ("elevation", &["shadow"]),
];

const FILLERS: [&str; 18] =
    ["a", "an", "the", "for", "of", "in", "on", "to", "and", "or", "with", "is", "that", "it", "my", "color", "colour", "token"];

fn words(text: &str) -> impl Iterator<Item = String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase)
}

/// `area` and `areas`, `select` and `selected`.
fn alike(a: &str, b: &str) -> bool {
    a == b || (a.len().min(b.len()) >= 4 && (a.starts_with(b) || b.starts_with(a)))
}

/// A length in pixels, a time in milliseconds or a colour.
pub(super) enum Raw {
    Color(Color),
    Size(f64),
    Time(f64),
}

impl Raw {
    /// `tailwind` is the version that the project has, because the colours of Tailwind are not the same in each.
    pub(super) fn parse(text: &str, tailwind: u32) -> Option<Self> {
        Self::written(text).or_else(|| palette_of(tailwind).get(text).copied().map(Self::Color))
    }

    fn written(text: &str) -> Option<Self> {
        for (unit, scale) in [("rem", 16.0), ("em", 16.0), ("px", 1.0), ("pt", 4.0 / 3.0)] {
            if let Some(n) = text.strip_suffix(unit).and_then(|n| n.trim().parse::<f64>().ok()) {
                return Some(Self::Size(n * scale));
            }
        }
        for (unit, scale) in [("ms", 1.0), ("s", 1000.0)] {
            if let Some(n) = text.strip_suffix(unit).and_then(|n| n.trim().parse::<f64>().ok()) {
                return Some(Self::Time(n * scale));
            }
        }
        Color::parse_css(text).map(Self::Color)
    }

    fn of(token: &Token) -> Option<Self> {
        let measure = |v: &Value| Self::written(&format!("{}{}", v["value"].as_f64()?, v["unit"].as_str()?));
        match token.kind.as_str() {
            "color" => Color::from_token(&token.value).ok().map(Self::Color),
            "typography" => measure(&token.value["fontSize"]),
            "transition" => measure(&token.value["duration"]),
            _ => measure(&token.value),
        }
    }

    /// How far a token is from this value: a number to sort by, and words.
    fn distance(&self, token: &Token) -> Option<(f64, String)> {
        let signed = |d: f64, unit: &str| {
            let d = (d * 100.0).round() / 100.0;
            (d.abs(), if d == 0.0 { "the same".to_string() } else { format!("{d:+}{unit}") })
        };
        match (self, Self::of(token)?) {
            (Self::Size(want), Self::Size(has)) => Some(signed(has - want, "px")),
            (Self::Time(want), Self::Time(has)) => Some(signed(has - want, "ms")),
            (Self::Color(want), Self::Color(has)) => {
                let d = difference(want, &has);
                let word = match d {
                    d if d < 0.5 => return Some((d, "the same".into())),
                    d if d < 2.0 => "hardly visible",
                    d if d < 6.0 => "close",
                    d if d < 15.0 => "visibly different",
                    _ => "far off",
                };
                Some((d, format!("{word}, difference {d:.1} of 100")))
            }
            _ => None,
        }
    }
}

/// The value of a token, short enough to read.
fn show(token: &Token) -> String {
    let round = |n: f64| (n * 1000.0).round() / 1000.0;
    let measure = |v: &Value| {
        let (n, unit) = (v["value"].as_f64().unwrap_or_default(), v["unit"].as_str().unwrap_or_default());
        if unit == "rem" { format!("{}rem ({}px)", round(n), round(n * 16.0)) } else { format!("{}{unit}", round(n)) }
    };
    let v = &token.value;
    match token.kind.as_str() {
        "color" => Color::from_token(v).map(|c| c.hex()).unwrap_or_default(),
        "dimension" | "duration" => measure(v),
        "typography" => {
            let height = round(v["lineHeight"].as_f64().unwrap_or_default());
            format!("{}, weight {}, line height {height}", measure(&v["fontSize"]), v["fontWeight"])
        }
        "transition" => measure(&v["duration"]),
        "shadow" => String::new(),
        _ => v.to_string().replace('"', ""),
    }
}

/// A token that has a class, in the default mode.
pub(super) struct Known<'m> {
    pub(super) path: &'m str,
    pub(super) class: String,
    pub(super) token: &'m Token,
}

struct Hit<'k> {
    known: &'k Known<'k>,
    distance: Option<String>,
}

pub(super) fn known(mode: &Mode) -> Vec<Known<'_>> {
    let all = mode.tokens.tokens.iter().filter(|(p, _)| !is_private(p));
    let mut all: Vec<Known> = all.filter_map(|(path, token)| Some(Known { path, class: guide::class(path, token)?, token })).collect();
    // Padding and a gap, as in the table of AGENTS.md.
    let gaps = ["space.gutter", "space.section"].into_iter().filter_map(|path| mode.tokens.tokens.get_key_value(path));
    all.extend(gaps.filter_map(|(path, token)| Some(Known { path, class: format!("gap-{}", guide::name(path, token)?), token })));
    all
}

/// Tokens that are called this, by path, class, variable or the name inside a class.
pub(super) fn called<'k>(all: &'k [Known<'k>], text: &str) -> Vec<&'k Known<'k>> {
    let text = text.trim_start_matches("var(").trim_matches(['{', '}', '(', ')']);
    let class = class::parse(text, 0).base;
    let is_exact = |k: &&Known| k.path == text || k.class == class || css_variable(k.path, &k.token.extensions) == text;
    let exact: Vec<_> = all.iter().filter(is_exact).collect();
    if !exact.is_empty() {
        return exact;
    }
    let color = class::parse(text, 0).color_name().map(|(_, name)| name);
    let is_named = |k: &&Known| {
        guide::name(k.path, k.token).is_some_and(|n| n == text || (k.token.kind == "color" && Some(n.as_str()) == color))
    };
    all.iter().filter(is_named).collect()
}

/// The prefix of the class a token has, for a prefix that takes the same kind of value.
fn same_use(prefix: &str) -> &str {
    match prefix {
        "px" | "py" | "pt" | "pb" | "pl" | "pr" | "ps" | "pe" => "p",
        "gap-x" | "gap-y" | "space-x" | "space-y" => "gap",
        "m" | "mx" | "my" | "mt" | "mb" | "ml" | "mr" | "ms" | "me" => "gap",
        "fill" | "stroke" | "caret" | "decoration" | "placeholder" => "text",
        "ring" => "outline",
        "divide" => "border",
        p if p.starts_with("border-") => "border",
        p if p.starts_with("rounded-") => "rounded",
        p => p,
    }
}

fn is_used_as(known: &Known, prefix: &str) -> bool {
    known.class.strip_prefix(same_use(prefix)).is_some_and(|rest| rest.starts_with('-'))
}

/// Tokens closest to a raw value. A class only competes with tokens that are used the same way.
fn close<'k>(all: &[&'k Known<'k>], raw: &Raw, prefix: Option<&str>) -> Vec<Hit<'k>> {
    let mut found: Vec<_> = all.iter().filter_map(|k| Some((raw.distance(k.token)?, *k))).collect();
    let same = |k: &Known| prefix.is_some_and(|p| is_used_as(k, p));
    if found.iter().any(|(_, k)| same(k)) {
        found.retain(|(_, k)| same(k));
    } else if !matches!(raw, Raw::Color(_)) {
        // 14 pixels can be a text size, padding or a corner, so show some of each.
        found.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));
        let mut seen = BTreeMap::new();
        found.retain(|(_, k)| {
            let n = seen.entry(k.path.split('.').next()).or_insert(0);
            *n += 1;
            *n <= 2
        });
    }
    found.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));
    // Something much further away than the best one is no help.
    let limit = found.first().map_or(0.0, |(d, _)| d.0 * 1.25 + 2.0);
    found.into_iter().filter(|(d, _)| d.0 <= limit).take(SHOWN).map(|((_, words), known)| Hit { known, distance: Some(words) }).collect()
}

/// Tokens whose name, purpose or colour has the words of the question. A rare word counts more than a common one.
fn matching<'k>(all: &'k [Known<'k>], query: &str) -> Vec<&'k Known<'k>> {
    let described: Vec<(Vec<String>, Vec<String>)> = all
        .iter()
        .map(|k| {
            let mut name: Vec<String> = words(k.path).chain(words(&k.class)).collect();
            name.extend(Color::from_token(&k.token.value).ok().map(|c| hue(&c).to_string()));
            (name, words(k.token.description.as_deref().unwrap_or_default()).collect())
        })
        .collect();
    let mut scores = vec![0.0; all.len()];
    // An error or a success is a status, and not the button that deletes something.
    let status = words(query).any(|w| ["error", "invalid", "failed", "success", "warning"].contains(&w.as_str()));
    for word in words(query).chain(status.then(|| "status".into())).filter(|w| !FILLERS.contains(&w.as_str())) {
        let others = SYNONYMS.iter().find(|(w, _)| alike(w, &word)).map_or(&[][..], |(_, others)| others);
        let has = |list: &[String]| list.iter().any(|w| alike(w, &word) || others.contains(&w.as_str()));
        let hits: Vec<f64> = described.iter().map(|(name, about)| if has(name) { 1.0 } else if has(about) { 0.8 } else { 0.0 }).collect();
        let n = hits.iter().filter(|h| **h > 0.0).count().max(1);
        let weight = (1.0 + all.len() as f64 / n as f64).ln();
        scores.iter_mut().zip(hits).for_each(|(s, h)| *s += h * weight);
    }
    let best = scores.iter().copied().fold(0.0, f64::max);
    let mut found: Vec<(f64, &Known)> = scores.into_iter().zip(all).filter(|(s, _)| *s > 0.0 && *s >= best * 0.6).collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.into_iter().map(|(_, k)| k).collect()
}

/// What the checker would put in the place of a class.
fn replacement(project: &Project, class: &str) -> Option<String> {
    let css = tailwind::files(&project.resolver().ok()?).ok()?.into_iter().find(|f| f.path.ends_with(".css"))?.text;
    let code = format!("export const A = () => <p className={}>x</p>;", json!(class));
    snippet::check("a.tsx", &code, &css).ok()?.into_iter().find_map(|f| f.fix?.replace)
}

fn search<'k>(project: &Project, all: &'k [Known<'k>], query: &str) -> Vec<Hit<'k>> {
    let plain = |list: Vec<&'k Known<'k>>| list.into_iter().take(SHOWN).map(|known| Hit { known, distance: None }).collect::<Vec<_>>();
    let exact = called(all, query);
    if !exact.is_empty() {
        return plain(exact);
    }
    let every: Vec<&Known> = all.iter().collect();
    let parse = |text: &str| Raw::parse(text, project.settings.tailwind());
    if let Some(raw) = parse(&query.to_lowercase()) {
        return close(&every, &raw, None);
    }
    if !query.contains(char::is_whitespace) {
        let class = class::parse(query, 0);
        let arbitrary = class.arbitrary().map(|(p, v)| (p, v.to_string()));
        let mut hits = match arbitrary.or_else(|| class.color_name().map(|(p, v)| (p, v.to_string()))) {
            Some((prefix, value)) => parse(&value).map(|raw| close(&every, &raw, Some(prefix))).unwrap_or_default(),
            None => Vec::new(),
        };
        // The checker and this answer have to agree.
        if let Some(best) = replacement(project, query).and_then(|r| all.iter().find(|k| k.class == r)) {
            let at = hits.iter().position(|h| h.known.path == best.path);
            let hit = at.map_or(Hit { known: best, distance: None }, |i| hits.remove(i));
            hits.insert(0, hit);
        }
        if !hits.is_empty() {
            return hits;
        }
    }
    // `14px padding`: a value with a purpose.
    let mut values = query.split_whitespace().filter(|w| w.contains(|c: char| c.is_ascii_digit()));
    if let Some((word, raw)) = values.find_map(|w| Some((w, parse(w)?))) {
        let meant = matching(all, &query.replace(word, " "));
        return close(if meant.is_empty() { &every } else { &meant }, &raw, None);
    }
    let mut found = matching(all, query);
    if let Some((prefix, _)) = query.split_once('-').filter(|(p, _)| found.iter().any(|k| is_used_as(k, p))) {
        found.retain(|k| is_used_as(k, prefix));
    }
    plain(found)
}

pub(super) fn find_token(project: &Project, args: &Map<String, Value>) -> Answer {
    let query = text(args, "query").trim().trim_matches(['`', '"', '\'', '.']);
    let modes = modes(&project.resolver()?).map_err(project::explain)?;
    let all = known(&modes[0]);
    let hits = search(project, &all, query);
    if hits.is_empty() {
        return Err(format!(
            "No token fits `{query}`. Describe what it is for, such as \"supporting text\" or \"space between fields\". \
             If the design has no name for it, add a token to design/tokens/semantic.json and run `trueline sync`."
        ));
    }
    // The lowest contrast over all modes, for each pair the tokens declare.
    let mut pairs: BTreeMap<(String, String), (f64, f64)> = BTreeMap::new();
    for pair in modes.iter().flat_map(|m| m.tokens.contrast(PAGE).0) {
        let lowest = pairs.entry((pair.foreground, pair.background)).or_insert((pair.ratio, pair.min));
        *lowest = (lowest.0.min(pair.ratio), lowest.1.max(pair.min));
    }
    let theme = |m: &Mode| m.input.get("theme").cloned();
    let other = modes.iter().find(|m| theme(m) != theme(&modes[0]));
    let class_of = |path: &str| all.iter().find(|k| k.path == path).map_or(path.to_string(), |k| k.class.clone());
    let (mut out, mut list) = (String::new(), Vec::new());
    for Hit { known: k, distance } in hits {
        let value = show(k.token);
        let changed = other.and_then(|m| Some((m.name.as_str(), show(m.tokens.tokens.get(k.path)?)))).filter(|(_, v)| *v != value);
        let mut item = json!({ "class": k.class, "path": k.path });
        out += &format!("{}  {}", k.class, k.path);
        if !value.is_empty() {
            out += &format!("  {value}");
            item["value"] = json!(value);
        }
        if let Some((mode, v)) = changed {
            out += &format!(", {mode} {v}");
            item[mode] = json!(v);
        }
        if let Some(d) = distance {
            out += &format!("  ({d})");
            item["distance"] = json!(d);
        }
        out.push('\n');
        if let Some(about) = &k.token.description {
            out += &format!("  {about}\n");
            item["description"] = json!(about);
        }
        let meets = pairs.iter().filter(|((f, b), _)| f == k.path || b == k.path);
        let mut others: Vec<_> = meets.map(|((f, b), found)| (if f == k.path { b } else { f }, found)).collect();
        // What is asked for most comes first, because only a few are shown.
        const FIRST: [&str; 7] =
            ["color.text.default", "color.text.muted", "color.surface.page", "color.surface.raised", "color.surface.sunken", "color.text.", "color.surface."];
        others.sort_by_key(|(path, _)| FIRST.iter().position(|start| path.starts_with(start)).unwrap_or(FIRST.len()));
        let mut met: Vec<(String, f64, f64)> = others.into_iter().map(|(path, (ratio, min))| (class_of(path), *ratio, *min)).collect();
        if !met.is_empty() {
            let rest = met.len().saturating_sub(3);
            met.truncate(3);
            let shown: Vec<String> = met.iter().map(|(c, r, min)| format!("{c} {r}:1 (needs {min})")).collect();
            let more = if rest > 0 { format!(", {rest} more") } else { String::new() };
            out += &format!("  contrast, lowest of all modes: {}{more}\n", shown.join(", "));
            item["contrast"] = met.iter().map(|(c, r, min)| json!({ "with": c, "lowest": r, "needs": min })).collect();
        }
        list.push(item);
    }
    Ok((out, json!({ "tokens": list })))
}
