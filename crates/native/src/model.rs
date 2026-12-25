//! The tokens in a form that every platform can print: numbers in points, colours as shades, and one
//! value for each combination of modes.

use serde_json::Value as Json;
use std::collections::BTreeMap;
use trueline_tokens::color::Space;
use trueline_tokens::dtcg::{Problem, Token, font_weight, reference};
use trueline_tokens::names::is_private;
use trueline_tokens::resolver::{Input, Resolver};
use trueline_tokens::{Color, EXTENSION};

/// The modes a platform can follow. A mode's place here is its bit in the number of a combination.
pub const AXES: [(&str, &str); 4] = [("theme", "dark"), ("contrast", "more"), ("density", "compact"), ("motion", "reduced")];
pub const DARK: usize = 1;
pub const MORE: usize = 2;
pub const COMPACT: usize = 4;
pub const REDUCED: usize = 8;
const MODES: usize = 1 << AXES.len();

/// A colour as a screen gets it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shade {
    /// The nearest sRGB colour.
    pub rgb: [u8; 3],
    pub alpha: f64,
    /// Display P3, only when the colour is outside sRGB.
    pub p3: Option<[f64; 3]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub x: f64,
    pub y: f64,
    pub blur: f64,
    pub spread: f64,
    pub inset: bool,
    pub color: Shade,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub family: Vec<String>,
    /// Name of the `font.family` token it uses, such as `sans`.
    pub family_token: Option<String>,
    pub size: f64,
    pub weight: u16,
    /// Space between letters, in points.
    pub tracking: f64,
    /// Times the size.
    pub line_height: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Color(Shade),
    Length(f64),
    Number(f64),
    /// Times the font size.
    Em(f64),
    Family(Vec<String>),
    Weight(u16),
    Milliseconds(f64),
    Curve([f64; 4]),
    Text(Text),
    Shadow(Vec<Layer>),
    Transition { duration: f64, delay: f64, curve: [f64; 4] },
    /// Lengths of dashes and gaps. Empty means a solid line.
    Dash(Vec<f64>),
    Border { width: f64, dash: Vec<f64>, color: Shade },
    Gradient(Vec<(f64, Shade)>),
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub path: String,
    /// The token it refers to, if any.
    pub alias: Option<String>,
    pub description: Option<String>,
    /// One value for each combination of modes. The first is the default.
    pub values: Vec<Value>,
}

#[derive(Debug, Clone)]
pub enum Node {
    Group(Group),
    Token(Entry),
}

#[derive(Debug, Clone)]
pub struct Group {
    pub path: String,
    /// Name in the language, and what it holds.
    pub children: Vec<(String, Node)>,
}

/// How a language writes the names in a token path.
pub struct Language {
    /// Words that cannot be a name.
    pub reserved: &'static [&'static str],
    /// Reserved words can be used between backticks, except the ones in `never`.
    pub backticks: bool,
    pub never: &'static [&'static str],
    /// Only ASCII letters are allowed.
    pub ascii: bool,
}

fn shade(v: &Json) -> Result<Shade, String> {
    let color = Color::from_token(v)?;
    let hex = Color { alpha: 1.0, ..color }.hex();
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or_default();
    Ok(Shade { rgb: [byte(1), byte(3), byte(5)], alpha: color.alpha, p3: wide(&color) })
}

/// Display P3 for a colour that sRGB cannot show. Only the spaces that tokens are written in are read.
fn wide(color: &Color) -> Option<[f64; 3]> {
    let [l, b, c] = color.components;
    let (a, b) = match color.space {
        Space::Oklch => (b * c.to_radians().cos(), b * c.to_radians().sin()),
        Space::Oklab => (b, c),
        Space::DisplayP3 => {
            // Going to sRGB clips a wide colour, so it does not come back the same.
            let back = encode(to_p3(color.linear()));
            return back.iter().zip(color.components).any(|(x, y)| (x - y).abs() > 0.002).then_some(color.components);
        }
        _ => return None,
    };
    let cone = [
        l + 0.396_337_777_4 * a + 0.215_803_757_3 * b,
        l - 0.105_561_345_8 * a - 0.063_854_172_8 * b,
        l - 0.089_484_177_5 * a - 1.291_485_548 * b,
    ]
    .map(|v| v.powi(3));
    let row = |r: [f64; 3]| r[0] * cone[0] + r[1] * cone[1] + r[2] * cone[2];
    let linear = [
        row([4.076_741_662_1, -3.307_711_591_3, 0.230_969_929_2]),
        row([-1.268_438_004_6, 2.609_757_401_1, -0.341_319_396_5]),
        row([-0.004_196_086_3, -0.703_418_614_7, 1.707_614_701]),
    ];
    // Less than half a step of 8-bit colour cannot be seen.
    linear.iter().any(|v| !(-0.0002..=1.002).contains(v)).then(|| encode(to_p3(linear)))
}

fn to_p3(c: [f64; 3]) -> [f64; 3] {
    [
        0.822_461_969 * c[0] + 0.177_538_031 * c[1],
        0.033_194_199 * c[0] + 0.966_805_801 * c[1],
        0.017_082_631 * c[0] + 0.072_397_440 * c[1] + 0.910_519_929 * c[2],
    ]
}

fn encode(c: [f64; 3]) -> [f64; 3] {
    c.map(|v| v.clamp(0.0, 1.0)).map(|v| if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 })
}

fn float(v: &Json) -> f64 {
    v.as_f64().unwrap_or_default()
}

/// 1 rem is 16 points.
fn length(v: &Json) -> f64 {
    float(&v["value"]) * if v["unit"] == "rem" { 16.0 } else { 1.0 }
}

fn milliseconds(v: &Json) -> f64 {
    float(&v["value"]) * if v["unit"] == "s" { 1000.0 } else { 1.0 }
}

fn family(v: &Json) -> Vec<String> {
    let name = |v: &Json| v.as_str().unwrap_or_default().to_string();
    v.as_array().map_or_else(|| vec![name(v)], |a| a.iter().map(name).collect())
}

fn weight(v: &Json) -> u16 {
    font_weight(v).unwrap_or(400.0).round() as u16
}

fn curve(v: &Json) -> [f64; 4] {
    [0, 1, 2, 3].map(|i| float(&v[i]))
}

fn dash(v: &Json) -> Vec<f64> {
    match v.as_str() {
        Some("dashed") => vec![4.0, 4.0],
        Some("dotted") => vec![1.0, 2.0],
        Some(_) => vec![],
        None => v["dashArray"].as_array().into_iter().flatten().map(length).collect(),
    }
}

fn layer(v: &Json) -> Result<Layer, String> {
    Ok(Layer {
        x: length(&v["offsetX"]),
        y: length(&v["offsetY"]),
        blur: length(&v["blur"]),
        spread: length(&v["spread"]),
        inset: v["inset"] == true,
        color: shade(&v["color"])?,
    })
}

fn value(t: &Token) -> Result<Value, String> {
    let v = &t.value;
    Ok(match t.kind.as_str() {
        "color" => Value::Color(shade(v)?),
        "dimension" => Value::Length(length(v)),
        "number" if t.extensions[EXTENSION]["unit"] == "em" => Value::Em(float(v)),
        "number" => Value::Number(float(v)),
        "fontFamily" => Value::Family(family(v)),
        "fontWeight" => Value::Weight(weight(v)),
        "duration" => Value::Milliseconds(milliseconds(v)),
        "cubicBezier" => Value::Curve(curve(v)),
        "typography" => Value::Text(Text {
            family: family(&v["fontFamily"]),
            family_token: reference(&t.source["fontFamily"]).and_then(|r| r.strip_prefix("font.family.")).map(str::to_string),
            size: length(&v["fontSize"]),
            weight: weight(&v["fontWeight"]),
            tracking: length(&v["letterSpacing"]),
            line_height: float(&v["lineHeight"]),
        }),
        "shadow" => match v.as_array() {
            Some(list) => Value::Shadow(list.iter().map(layer).collect::<Result<_, _>>()?),
            None => Value::Shadow(vec![layer(v)?]),
        },
        "transition" => Value::Transition {
            duration: milliseconds(&v["duration"]),
            delay: milliseconds(&v["delay"]),
            curve: curve(&v["timingFunction"]),
        },
        "strokeStyle" => Value::Dash(dash(v)),
        "border" => Value::Border { width: length(&v["width"]), dash: dash(&v["style"]), color: shade(&v["color"])? },
        "gradient" => {
            let stops = v.as_array().into_iter().flatten().map(|s| Ok((float(&s["position"]), shade(&s["color"])?)));
            Value::Gradient(stops.collect::<Result<_, String>>()?)
        }
        other => return Err(format!("`{other}` has no native form")),
    })
}

/// The input for one combination of modes. A design without that mode keeps its default.
fn input(resolver: &Resolver, combination: usize) -> Input {
    let mut out = Input::new();
    for (modifier, contexts) in resolver.contexts() {
        let Some(bit) = AXES.iter().position(|(name, _)| *name == modifier) else { continue };
        let on = combination & (1 << bit) != 0;
        let wanted = if on { AXES[bit].1 } else { "light" };
        if contexts.iter().any(|c| c == wanted) {
            out.insert(modifier, wanted.to_string());
        }
    }
    out
}

/// Every token that code may use, with its value in each combination of modes.
pub fn entries(resolver: &Resolver) -> Result<Vec<Entry>, Vec<Problem>> {
    let mut out: BTreeMap<String, Entry> = BTreeMap::new();
    let mut problems = Vec::new();
    for mode in 0..MODES {
        let tokens = resolver.usable(&input(resolver, mode))?;
        for (path, t) in tokens.tokens.iter().filter(|(p, _)| !is_private(p)) {
            let entry = out.entry(path.clone()).or_insert_with(|| {
                let mut lines: Vec<String> = t.description.iter().cloned().collect();
                match &t.deprecated {
                    Json::String(why) => lines.push(format!("Deprecated: {why}")),
                    Json::Bool(true) => lines.push("Deprecated.".into()),
                    _ => {}
                }
                Entry {
                    path: path.clone(),
                    alias: reference(&t.source).map(str::to_string),
                    // Swift, Dart and property files end a line at `\r` too, and with it a comment.
                    description: (!lines.is_empty()).then(|| lines.join("\n").replace("\r\n", "\n").replace('\r', "\n")),
                    values: vec![],
                }
            });
            match value(t) {
                Ok(v) => entry.values.push(v),
                Err(e) => problems.push(Problem::new(path, e)),
            }
        }
    }
    for e in out.values() {
        let same_kind = e.values.iter().all(|v| std::mem::discriminant(v) == std::mem::discriminant(&e.values[0]));
        if e.values.len() != MODES || !same_kind {
            problems.push(Problem::new(&e.path, "must exist with the same type in every mode. Add it to the base tokens as well"));
        }
    }
    problems.dedup();
    if problems.is_empty() { Ok(out.into_values().collect()) } else { Err(problems) }
}

/// The tokens as nested groups, with names that the language accepts.
pub fn tree(resolver: &Resolver, language: &Language) -> Result<Group, Vec<Problem>> {
    let mut root = Group { path: String::new(), children: vec![] };
    let mut problems = Vec::new();
    for e in entries(resolver)? {
        let path = e.path.clone();
        let parts: Vec<&str> = path.split('.').collect();
        if parts.len() == 1 {
            problems.push(Problem::new(&path, format!("needs a group. Move it, for example to custom.{path}")));
            continue;
        }
        if let Err(p) = root.insert(&parts, e, language) {
            problems.push(p);
        }
    }
    if problems.is_empty() { Ok(root) } else { Err(problems) }
}

impl Group {
    fn insert(&mut self, parts: &[&str], entry: Entry, language: &Language) -> Result<(), Problem> {
        let name = language.name(parts[0], &self.path);
        let path = if self.path.is_empty() { parts[0].to_string() } else { format!("{}.{}", self.path, parts[0]) };
        let found = self.children.iter_mut().find(|(n, _)| *n == name).map(|(_, node)| node);
        match (found, parts.len()) {
            (Some(Node::Group(g)), 2..) if g.path == path => g.insert(&parts[1..], entry, language),
            (None, 1) => {
                self.children.push((name, Node::Token(entry)));
                Ok(())
            }
            (None, _) => {
                let mut group = Group { path, children: vec![] };
                let result = group.insert(&parts[1..], entry, language);
                self.children.push((name, Node::Group(group)));
                result
            }
            (Some(Node::Group(Group { path: other, .. }) | Node::Token(Entry { path: other, .. })), _) => {
                Err(Problem::new(&entry.path, format!("gets the same name in code as {other}: `{name}`. Rename one of them")))
            }
        }
    }

    pub fn groups(&self) -> impl Iterator<Item = (&str, &Group)> {
        self.children.iter().filter_map(|(n, c)| if let Node::Group(g) = c { Some((n.as_str(), g)) } else { None })
    }

    pub fn tokens(&self) -> impl Iterator<Item = (&str, &Entry)> {
        self.children.iter().filter_map(|(n, c)| if let Node::Token(t) = c { Some((n.as_str(), t)) } else { None })
    }

    /// All tokens below this group.
    pub fn all(&self) -> Vec<&Entry> {
        let inside = self.groups().flat_map(|(_, g)| g.all());
        self.tokens().map(|(_, t)| t).chain(inside).collect()
    }

    /// The names of the tokens in a group of colours without groups of its own.
    fn colors(&self) -> Option<Vec<&str>> {
        let plain = self.children.iter().all(|(_, c)| matches!(c, Node::Token(t) if matches!(t.values[0], Value::Color(_))));
        plain.then(|| self.children.iter().map(|(n, _)| n.as_str()).collect())
    }

    /// The first of two or more child groups that hold the same colours, such as `primary` and `danger`.
    /// They get one type, so a component can take any of them.
    pub fn family(&self) -> Option<&Group> {
        let shapes: Vec<_> = self.groups().filter_map(|(_, g)| Some((g, g.colors()?))).collect();
        let count = |shape: &Vec<&str>| shapes.iter().filter(|(_, s)| s == shape).count();
        let mut best = shapes.iter().filter(|(_, s)| count(s) > 1).collect::<Vec<_>>();
        best.sort_by_key(|(_, s)| std::cmp::Reverse(count(s)));
        best.first().map(|(g, _)| *g)
    }

    /// Whether this group has the shared type of its parent.
    pub fn in_family(&self, parent: &Group) -> bool {
        parent.family().is_some_and(|f| f.colors() == self.colors())
    }

    /// The way to a token in code: `action.primary.bg`.
    pub fn code(&self, path: &str) -> Option<String> {
        self.children.iter().find_map(|(name, c)| match c {
            Node::Token(t) => (t.path == path).then(|| name.clone()),
            Node::Group(g) => {
                let rest = path.starts_with(&format!("{}.", g.path)).then(|| g.code(path)).flatten()?;
                Some(format!("{name}.{rest}"))
            }
        })
    }
}

impl Language {
    /// `bg-hover` is `bgHover`. A name that starts with a digit gets its group in front: `chart.1` is `chart1`.
    pub fn name(&self, segment: &str, parent: &str) -> String {
        let mut words = words(segment, self.ascii);
        if words.first().is_none_or(|w| w.starts_with(|c: char| c.is_ascii_digit())) {
            words.insert(0, parent.rsplit('.').next().filter(|p| !p.is_empty()).unwrap_or("value").to_string());
        }
        let first = words.remove(0);
        let name = lower_first(&first) + &words.iter().map(|w| upper_first(w)).collect::<String>();
        if self.never.contains(&name.as_str()) || (!self.backticks && self.reserved.contains(&name.as_str())) {
            return name + "_";
        }
        if self.reserved.contains(&name.as_str()) { format!("`{name}`") } else { name }
    }
}

/// `blå` is `blu00e5`, for places that only take ASCII letters.
pub fn ascii(text: &str) -> String {
    text.chars().map(|c| if c.is_ascii() { c.to_string() } else { format!("u{:04x}", u32::from(c)) }).collect()
}

fn words(text: &str, only_ascii: bool) -> Vec<String> {
    let text = if only_ascii { ascii(text) } else { text.to_string() };
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

fn lower_first(word: &str) -> String {
    word.chars().take(1).flat_map(char::to_lowercase).chain(word.chars().skip(1)).collect()
}

fn upper_first(word: &str) -> String {
    word.chars().take(1).flat_map(char::to_uppercase).chain(word.chars().skip(1)).collect()
}

/// `space.inset` is `SpaceInset`.
pub fn pascal(path: &str) -> String {
    words(path, true).iter().map(|w| upper_first(w)).collect()
}

/// One expression that gives the right value in every mode. `test` writes "if this mode is on, then, else".
pub fn choose(by_mode: &[String], test: &dyn Fn(usize, &str, &str) -> String) -> String {
    if by_mode.len() == 1 {
        return by_mode[0].clone();
    }
    let (off, on) = by_mode.split_at(by_mode.len() / 2);
    let (off, on) = (choose(off, test), choose(on, test));
    if off == on { off } else { test(by_mode.len().ilog2() as usize - 1, &on, &off) }
}

/// Which modes change something, as bits.
pub fn axes(entries: &[&Entry]) -> usize {
    (0..AXES.len())
        .map(|bit| 1 << bit)
        .filter(|bit| entries.iter().any(|e| (0..MODES).any(|m| e.values[m] != e.values[m ^ bit])))
        .sum()
}

pub fn number(v: f64) -> String {
    let v = (v * 1e4).round() / 1e4;
    if v == 0.0 { "0".into() } else { v.to_string() }
}

/// A comment above a token, one line of text per line.
pub fn doc(description: Option<&String>, pad: &str) -> String {
    description.into_iter().flat_map(|d| d.lines()).map(|l| format!("{pad}/// {l}\n")).collect()
}

/// The same for languages with `/** … */`. Java also reads `\u002a` as a star there.
pub fn block_doc(description: Option<&String>, pad: &str) -> String {
    let text = description.map(|d| d.replace("*/", "* /").replace("/*", "/ *").replace("\\u", "\\ u"));
    match text {
        Some(t) if t.contains('\n') => format!("{pad}/**\n{}{pad} */\n", t.lines().map(|l| format!("{pad} * {l}\n")).collect::<String>()),
        Some(t) => format!("{pad}/** {t} */\n"),
        None => String::new(),
    }
}

pub fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The last names in a font list are often general ones that only a browser knows. `inherit` is the font of the web page.
pub fn general_family(names: &[String]) -> Option<&'static str> {
    names.iter().find_map(|n| match n.as_str() {
        "monospace" | "ui-monospace" => Some("mono"),
        "serif" | "ui-serif" => Some("serif"),
        "sans-serif" | "ui-sans-serif" | "system-ui" | "ui-rounded" | "-apple-system" | "BlinkMacSystemFont" | "inherit" => Some("sans"),
        _ => None,
    })
}

/// Fonts by name, without the general ones.
pub fn named_families(names: &[String]) -> Vec<&String> {
    names.iter().filter(|n| general_family(std::slice::from_ref(n)).is_none()).collect()
}

/// Fills `{color.text.muted}` in a template. A line that needs a token this design does not have is left out.
pub fn fill(template: &str, find: &dyn Fn(&str) -> Option<String>) -> String {
    let line = |line: &str| {
        let mut out = String::new();
        let mut rest = line;
        while let Some((before, after)) = rest.split_once('{') {
            let (path, after) = after.split_once('}').filter(|(p, _)| p.contains('.') && !p.contains(' ')).unwrap_or(("", after));
            out += before;
            out += &if path.is_empty() { "{".to_string() } else { find(path)? };
            rest = after;
        }
        Some(out + rest + "\n")
    };
    template.lines().filter_map(line).collect()
}

/// The token to use instead of one that a design left out. Themes from other tools often have few tokens.
pub fn stand_in(path: &str) -> Option<String> {
    let (group, name) = path.rsplit_once('.')?;
    match name {
        "border" | "bg-hover" | "bg-pressed" if group.starts_with("color.action.") => Some(format!("{group}.bg")),
        "fg-hover" if group.starts_with("color.action.") => Some(format!("{group}.fg")),
        "ring-offset" => Some("color.surface.page".into()),
        _ => None,
    }
}

/// Whether a mode has to say its own value, because the simpler modes that also apply give another one.
/// Of those, the one with the most modes wins, and then the last.
pub fn cascade<T: PartialEq>(mode: usize, value: &dyn Fn(usize) -> T) -> bool {
    let mut below: Vec<usize> = (0..mode).filter(|m| m & mode == *m).collect();
    below.sort_by_key(|m| std::cmp::Reverse((m.count_ones(), *m)));
    below.into_iter().find(|m| cascade(*m, value)).is_none_or(|m| value(m) != value(mode))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn shade_of(css: &str) -> Shade {
        shade(&Color::parse_css(css).unwrap().to_token()).unwrap()
    }

    #[test]
    fn colours_outside_srgb_keep_their_display_p3_value() {
        assert_eq!(shade_of("#1a4fb7"), Shade { rgb: [0x1a, 0x4f, 0xb7], alpha: 1.0, p3: None });
        // Reference values from CSS Color 4: P3 green is this in OKLCH.
        let green = shade_of("oklch(0.84883 0.36853 145.645)");
        assert_eq!(green.rgb, [0, 0xff, 0]);
        for (is, want) in green.p3.unwrap().iter().zip([0.0, 1.0, 0.0]) {
            assert!((is - want).abs() < 0.002, "{green:?}");
        }
        assert_eq!(shade_of("color(display-p3 1 0 0 / 0.5)"), Shade { rgb: [255, 0, 0], alpha: 0.5, p3: Some([1.0, 0.0, 0.0]) });
        assert_eq!(shade_of("color(display-p3 0.5 0.5 0.5)").p3, None);
        // White and the edges of sRGB are not wide.
        for css in ["oklch(1 0 0)", "oklch(0 0 0)", "oklab(0.62796 0.22486 0.12585)"] {
            assert_eq!(shade_of(css).p3, None, "{css}");
        }
    }

    #[test]
    fn names_fit_the_language() {
        let l = Language { reserved: &["in", "default"], backticks: true, never: &["self"], ascii: true };
        for (segment, parent, want) in [
            ("bg-hover", "color.action", "bgHover"), ("1", "color.chart", "chart1"), ("2xl", "breakpoint", "breakpoint2xl"),
            ("in", "x", "`in`"), ("self", "x", "self_"), ("$root", "x", "root"), ("Brand", "x", "brand"), ("blå", "x", "blu00e5"),
            ("50%", "scale", "scale50"),
        ] {
            assert_eq!(l.name(segment, parent), want, "{segment}");
        }
        assert_eq!(Language { backticks: false, ..l }.name("default", "x"), "default_");
        assert_eq!(pascal("space.inset"), "SpaceInset");
    }

    fn resolver(tokens: Json) -> Json {
        json!({ "version": "2025-10-01", "sets": { "a": { "sources": [tokens] } }, "resolutionOrder": [{ "$ref": "#/sets/a" }] })
    }

    fn problems(tokens: Json) -> String {
        let doc = resolver(tokens);
        let r = Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap();
        let l = Language { reserved: &[], backticks: false, never: &[], ascii: false };
        tree(&r, &l).unwrap_err().iter().map(|p| format!("{}: {}\n", p.path, p.message)).collect()
    }

    #[test]
    fn names_that_meet_are_reported() {
        let n = json!({ "$type": "number", "$value": 1 });
        assert!(problems(json!({ "a": { "b-c": n, "bC": n } })).contains("a.bC: gets the same name in code as a.b-c: `bC`"));
        assert!(problems(json!({ "a-b": { "c": n }, "aB": { "d": n } })).contains("aB.d: gets the same name in code as a-b: `aB`"));
        assert!(problems(json!({ "gap": n })).contains("needs a group"));
    }

    #[test]
    fn one_expression_covers_all_modes() {
        let test = |axis: usize, on: &str, off: &str| format!("({axis} ? {on} : {off})");
        let modes = |f: &dyn Fn(usize) -> &'static str| (0..4).map(|m| f(m).to_string()).collect::<Vec<_>>();
        assert_eq!(choose(&modes(&|_| "a"), &test), "a");
        assert_eq!(choose(&modes(&|m| if m & 1 == 0 { "a" } else { "b" }), &test), "(0 ? b : a)");
        assert_eq!(choose(&modes(&|m| if m == 3 { "b" } else { "a" }), &test), "(1 ? (0 ? b : a) : a)");
    }

    #[test]
    fn a_mode_only_says_what_simpler_modes_do_not() {
        // Both modes set the same value, so together they need nothing more.
        assert_eq!((0..4).map(|m| cascade(m, &|m| m != 0)).collect::<Vec<_>>(), [true, true, true, false]);
        // The second mode would win, but both together go back to the first value.
        assert_eq!((0..4).map(|m| cascade(m, &|m| [0, 1, 2, 1][m])).collect::<Vec<_>>(), [true, true, true, true]);
    }

    #[test]
    fn a_line_without_its_token_is_left_out() {
        let find = |path: &str| (path == "a.b").then(|| "7".to_string());
        assert_eq!(fill("x {\n  one: {a.b}px;\n  two: {a.b} {c.d};\n}", &find), "x {\n  one: 7px;\n}\n");
    }
}
