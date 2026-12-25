//! The Design Tokens 2025.10 format: groups, types, references and value checks.

use crate::EXTENSION;
use crate::color::Color;
use crate::contrast;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub path: String,
    pub message: String,
}

impl Problem {
    pub fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self { path: path.into(), message: message.into() }
    }
}

const TYPES: [&str; 13] = [
    "color", "dimension", "fontFamily", "fontWeight", "duration", "cubicBezier", "number",
    "strokeStyle", "border", "transition", "shadow", "gradient", "typography",
];

const FONT_WEIGHTS: [(&str, u16); 18] = [
    ("thin", 100), ("hairline", 100), ("extra-light", 200), ("ultra-light", 200),
    ("light", 300), ("normal", 400), ("regular", 400), ("book", 400), ("medium", 500),
    ("semi-bold", 600), ("demi-bold", 600), ("bold", 700), ("extra-bold", 800),
    ("ultra-bold", 800), ("black", 900), ("heavy", 900), ("extra-black", 950), ("ultra-black", 950),
];

/// A weight as a number. The format also allows names, which CSS does not know.
pub fn font_weight(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| FONT_WEIGHTS.iter().find(|(n, _)| v == n).map(|(_, w)| f64::from(*w)))
}

const STROKES: [&str; 8] =
    ["solid", "dashed", "dotted", "double", "groove", "ridge", "outset", "inset"];

/// A token with every reference replaced by its value.
#[derive(Debug, Clone, Serialize)]
pub struct Token {
    #[serde(rename = "type")]
    pub kind: String,
    pub value: Value,
    /// The value as written, with its references.
    #[serde(skip)]
    pub source: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Value::is_null")]
    pub deprecated: Value,
    #[serde(skip_serializing_if = "Value::is_null")]
    pub extensions: Value,
}

#[derive(Debug, Default)]
pub struct Tokens {
    pub tokens: BTreeMap<String, Token>,
    pub problems: Vec<Problem>,
}

/// Merges `top` over `base`. Groups are merged. A token gets the new value and keeps its contrast pairs.
pub fn merge(base: &mut Value, top: &Value) {
    overlay(base, top.clone());
}

/// The same without copying, for a file that nobody else needs.
pub(crate) fn overlay(base: &mut Value, top: Value) {
    match (base, top) {
        (Value::Object(b), Value::Object(t)) if !is_token(b) && !is_token(&t) => {
            for (k, v) in t {
                match b.get_mut(&k) {
                    Some(slot) if !k.starts_with('$') || k == "$root" => overlay(slot, v),
                    _ => {
                        b.insert(k, v);
                    }
                }
            }
        }
        (b, t) => {
            let before = std::mem::replace(b, t);
            if is_token_value(b) {
                carry_over(&before["$extensions"][EXTENSION], b);
            }
        }
    }
}

/// What a token keeps from an earlier file with the same token, unless it says something else. `null` takes it away.
pub const CARRIED: [&str; 5] = ["css", "unit", "form", "tailwind", "var"];

/// A mode gives a token another value, but it is still the same token: same variable, same unit, and it still meets
/// the same colours. Without this, a pair that a mode forgets to repeat would never be measured there.
fn carry_over(before: &Value, token: &mut Value) {
    for field in CARRIED {
        if token["$extensions"][EXTENSION].get(field).is_none() && !before[field].is_null() {
            extension(token).insert(field.into(), before[field].clone());
        }
    }
    let own = &token["$extensions"][EXTENSION]["contrast"];
    if !own.is_null() && !own.is_array() {
        return; // A mistake, and it has to stay to be found.
    }
    let mut pairs = own.as_array().cloned().unwrap_or_default();
    let written = pairs.len();
    for pair in before["contrast"].as_array().into_iter().flatten() {
        if !pairs.iter().any(|p| p["on"] == pair["on"]) {
            pairs.push(pair.clone());
        }
    }
    if pairs.len() > written {
        extension(token).insert("contrast".into(), pairs.into());
    }
}

fn is_token_value(v: &Value) -> bool {
    v.as_object().is_some_and(is_token)
}

fn extension(token: &mut Value) -> &mut Map<String, Value> {
    let mut at = token;
    for key in ["$extensions", EXTENSION] {
        if !at[key].is_object() {
            at[key] = Value::Object(Map::new());
        }
        at = &mut at[key];
    }
    at.as_object_mut().expect("made an object above")
}

fn is_token(m: &Map<String, Value>) -> bool {
    m.contains_key("$value") || (m.contains_key("$ref") && !m.contains_key("$extends"))
}

/// `{color.text.default}` gives `color.text.default`.
pub fn reference(v: &Value) -> Option<&str> {
    v.as_str().and_then(curly)
}

/// Token files as text, with one token per line where it fits, so changes are easy to review.
pub fn format(v: &Value) -> String {
    let mut out = String::new();
    write(v, 0, 0, &mut out);
    out.push('\n');
    out
}

/// Valid in YAML too.
pub fn on_one_line(v: &Value) -> String {
    match v {
        Value::Object(m) if !m.is_empty() => {
            let list: Vec<String> = m.iter().map(|(k, v)| format!("{}: {}", json!(k), on_one_line(v))).collect();
            format!("{{ {} }}", list.join(", "))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(on_one_line).collect::<Vec<_>>().join(", ")),
        other => other.to_string(),
    }
}

/// `used` is what else is on the line: the key before the value, and the comma behind it.
fn write(v: &Value, indent: usize, used: usize, out: &mut String) {
    let group = v.as_object().is_some_and(|m| !m.contains_key("$value") && m.values().any(Value::is_object));
    // A group is never on one line. Writing it out only to measure it would double the work at every level.
    let line = if group { String::new() } else { on_one_line(v) };
    // As wide as the formatters of most projects, so they leave these files alone.
    if line.chars().count() + indent * 2 + used <= 80 && !group {
        out.push_str(&line);
        return;
    }
    let pad = "  ".repeat(indent + 1);
    let (open, close, items): (_, _, Vec<(String, &Value)>) = match v {
        Value::Object(m) => ('{', '}', m.iter().map(|(k, v)| (format!("{}: ", json!(k)), v)).collect()),
        Value::Array(a) => ('[', ']', a.iter().map(|v| (String::new(), v)).collect()),
        _ => return out.push_str(&line),
    };
    out.push(open);
    for (i, (key, v)) in items.iter().enumerate() {
        out.push_str(if i == 0 { "\n" } else { ",\n" });
        out.push_str(&pad);
        out.push_str(key);
        write(v, indent + 1, key.chars().count() + usize::from(i + 1 < items.len()), out);
    }
    out.push('\n');
    out.push_str(&"  ".repeat(indent));
    out.push(close);
}

fn curly(v: &str) -> Option<&str> {
    v.strip_prefix('{')?.strip_suffix('}')
}

fn at<'v>(root: &'v Value, path: &str) -> Option<&'v Value> {
    path.split('.').try_fold(root, |v, key| v.get(key))
}

struct Raw {
    own: Map<String, Value>,
    inherited: Option<String>,
}

struct Loader<'v> {
    doc: &'v Value,
    raw: BTreeMap<String, Raw>,
    problems: Vec<Problem>,
}

impl Loader<'_> {
    /// Returns the group with everything it inherits through `$extends`.
    fn expand(&mut self, path: &str, group: Map<String, Value>, seen: &mut Vec<String>) -> Map<String, Value> {
        let target = match group.get("$extends") {
            None => return group,
            Some(Value::String(s)) => curly(s).map(str::to_string),
            Some(Value::Object(o)) => {
                o.get("$ref").and_then(Value::as_str).map(|r| r.trim_start_matches("#/").replace('/', "."))
            }
            _ => None,
        };
        let Some(target) = target else {
            self.problems.push(Problem::new(path, "`$extends` must be a group reference such as {button}"));
            return group;
        };
        if seen.contains(&target) || target == path || path.starts_with(&format!("{target}.")) {
            self.problems.push(Problem::new(path, format!("`$extends` is circular: {target}")));
            return group;
        }
        let doc = self.doc;
        let Some(Value::Object(base)) = at(doc, &target) else {
            self.problems.push(Problem::new(path, format!("`$extends` points to {target}, which does not exist")));
            return group;
        };
        if is_token(base) {
            self.problems.push(Problem::new(path, format!("`$extends` must point to a group, but {target} is a token")));
            return group;
        }
        seen.push(target.clone());
        let mut merged = Value::Object(self.expand(&target, base.clone(), seen));
        seen.pop();
        let mut own = group;
        own.remove("$extends");
        overlay(&mut merged, Value::Object(own));
        match merged {
            Value::Object(m) => m,
            _ => unreachable!("merging two groups gives a group"),
        }
    }

    fn walk(&mut self, path: &str, node: Map<String, Value>, inherited: Option<&str>) {
        if is_token(&node) {
            for key in node.keys().filter(|k| !k.starts_with('$')) {
                self.problems.push(Problem::new(path, format!("a token cannot contain `{key}`; use a group with $root")));
            }
            self.raw.insert(path.to_string(), Raw { own: node, inherited: inherited.map(str::to_string) });
            return;
        }
        let node = self.expand(path, node, &mut vec![path.to_string()]);
        let kind = node.get("$type").and_then(Value::as_str).or(inherited).map(str::to_string);
        for (key, child) in node {
            if key.starts_with('$') && key != "$root" {
                continue;
            }
            let here = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
            if key.contains(['{', '}', '.']) || ends_line(&key) {
                self.problems.push(Problem::new(&here, "names cannot contain `{`, `}`, `.` or a line break"));
                continue;
            }
            match child {
                Value::Object(m) => self.walk(&here, m, kind.as_deref()),
                _ => self.problems.push(Problem::new(&here, "expected a token or a group")),
            }
        }
    }
}

struct Resolver<'r> {
    doc: &'r Value,
    raw: &'r BTreeMap<String, Raw>,
    stack: Vec<String>,
    done: BTreeMap<String, Result<(Option<String>, Value), String>>,
}

impl Resolver<'_> {
    fn token(&mut self, path: &str) -> Result<(Option<String>, Value), String> {
        self.find(path)?;
        self.done[path].clone()
    }

    /// Puts the result for `path` in `done`. An error here means that there is nothing to put there.
    fn find(&mut self, path: &str) -> Result<(), String> {
        if self.done.contains_key(path) {
            return Ok(());
        }
        if let Some(i) = self.stack.iter().position(|p| p == path) {
            let mut chain = self.stack[i..].to_vec();
            chain.push(path.to_string());
            return Err(format!("circular reference: {}", chain.join(" to ")));
        }
        let Some(raw) = self.raw.get(path) else {
            let hint = if at(self.doc, path).is_some() { ", which is a group" } else { ", which does not exist" };
            return Err(format!("points to {path}{hint}"));
        };
        self.stack.push(path.to_string());
        let result = self.compute(raw);
        self.stack.pop();
        self.done.insert(path.to_string(), result);
        Ok(())
    }

    fn compute(&mut self, raw: &Raw) -> Result<(Option<String>, Value), String> {
        let own = raw.own.get("$type").and_then(Value::as_str).map(str::to_string);
        let source = match raw.own.get("$value") {
            Some(v) => v.clone(),
            None => json!({ "$ref": raw.own["$ref"] }),
        };
        let mut referenced = None;
        if let Some(target) = source.as_str().and_then(curly) {
            referenced = self.token(target)?.0;
        }
        let mut value = self.value(&source)?;
        if let Some(rule) = raw.own.get("$extensions").and_then(|e| e[EXTENSION]["calc"].as_str()) {
            value = calc(&value, rule)?;
        }
        Ok((own.or(referenced).or_else(|| raw.inherited.clone()), value))
    }

    fn value(&mut self, v: &Value) -> Result<Value, String> {
        match v {
            Value::String(s) => match curly(s) {
                Some(path) => Ok(self.token(path)?.1),
                None => Ok(v.clone()),
            },
            Value::Array(list) => list.iter().map(|v| self.value(v)).collect(),
            Value::Object(m) => match m.get("$ref").and_then(Value::as_str) {
                Some(pointer) => self.pointer(pointer),
                None => m.iter().map(|(k, v)| Ok((k.clone(), self.value(v)?))).collect(),
            },
            _ => Ok(v.clone()),
        }
    }

    /// `#/color/blue/$value/components/0`
    fn pointer(&mut self, pointer: &str) -> Result<Value, String> {
        let Some(path) = pointer.strip_prefix("#/") else {
            return Err(format!("`{pointer}` is not a reference inside this document"));
        };
        let parts: Vec<String> = path.split('/').map(|p| p.replace("~1", "/").replace("~0", "~")).collect();
        let split = parts.iter().position(|p| p == "$value").unwrap_or(parts.len());
        let mut value = self.token(&parts[..split].join("."))?.1;
        for key in parts.iter().skip(split + 1) {
            let next = match &value {
                Value::Array(a) => key.parse::<usize>().ok().and_then(|i| a.get(i)),
                other => other.get(key),
            };
            value = next.cloned().ok_or_else(|| format!("`{pointer}` points to something that does not exist"))?;
        }
        Ok(value)
    }
}

/// A size with one sum behind it: `- 2px` or `* 0.6`, as in `calc(var(--radius) - 2px)`. One rem is 16px.
pub fn calc(value: &Value, rule: &str) -> Result<Value, String> {
    let wrong = || format!("`calc` is `{rule}`, and it takes one sum with a size, such as `- 2px` or `* 0.6`");
    let (sign, amount) = rule.trim().split_once(char::is_whitespace).ok_or_else(wrong)?;
    let amount = amount.trim();
    let digits = amount.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let n: f64 = digits.parse().map_err(|_| wrong())?;
    let (size, unit) = (value["value"].as_f64().ok_or_else(wrong)?, value["unit"].as_str().unwrap_or("px"));
    let same_unit = match (&amount[digits.len()..], unit) {
        (a, b) if a == b => Some(n),
        ("px", "rem") => Some(n / 16.0),
        ("rem", "px") => Some(n * 16.0),
        _ => None,
    };
    let result = match (sign, same_unit) {
        ("+", Some(n)) => size + n,
        ("-", Some(n)) => size - n,
        ("*", None) if digits == amount => size * n,
        ("/", None) if digits == amount && n != 0.0 => size / n,
        _ => return Err(wrong()),
    };
    let result = (result * 1e5).round() / 1e5;
    Ok(json!({ "value": if result.fract() == 0.0 { json!(result as i64) } else { json!(result) }, "unit": unit }))
}

fn check_measure(v: &Value, units: &[&str]) -> Result<(), String> {
    let unit = v["unit"].as_str().unwrap_or("");
    if !v["value"].is_number() || !units.contains(&unit) {
        return Err(format!("expected {{ \"value\": number, \"unit\": {} }}, found {v}", units.join(" or ")));
    }
    Ok(())
}

fn need(v: &Value, fields: &[(&str, &str)]) -> Result<(), String> {
    for (field, kind) in fields {
        match v.get(field) {
            None => return Err(format!("`{field}` is missing")),
            Some(inner) => check(kind, inner).map_err(|e| format!("`{field}`: {e}"))?,
        }
    }
    Ok(())
}

/// A design can come from somebody else, and its names end up in CSS, in code and in comments.
fn ends_line(text: &str) -> bool {
    text.contains(|c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

/// The fonts in a value such as `"Inter Tight", sans-serif`. `None` when a part of it is something else, as in `"rlig" 1`.
pub fn families(text: &str) -> Option<Vec<String>> {
    let name = |part: &str| {
        let quoted = ['"', '\''].iter().find_map(|q| part.strip_prefix(*q)?.strip_suffix(*q));
        let name = quoted.or(Some(part).filter(|p| !p.contains('\'')))?;
        check("fontFamily", &name.into()).ok().map(|()| name.to_string())
    };
    let all: Vec<String> = text.split(',').map(str::trim).filter(|p| !p.is_empty()).map(name).collect::<Option<_>>()?;
    (!all.is_empty()).then_some(all)
}

/// Checks a resolved value against its type.
pub fn check(kind: &str, v: &Value) -> Result<(), String> {
    match kind {
        "color" => Color::from_token(v).map(|_| ()),
        "dimension" => check_measure(v, &["px", "rem"]),
        "duration" => check_measure(v, &["ms", "s"]),
        "number" => v.is_number().then_some(()).ok_or_else(|| format!("expected a number, found {v}")),
        "fontFamily" => match v {
            Value::String(name) if ends_line(name) || name.contains(['"', '\\', '{', '}', ';', '<', '*']) => Err(format!("{v} cannot be the name of a font")),
            Value::String(_) => Ok(()),
            Value::Array(a) if !a.is_empty() && a.iter().all(Value::is_string) => a.iter().try_for_each(|name| check(kind, name)),
            _ => Err("expected a font name or a list of font names".into()),
        },
        "fontWeight" => match v {
            Value::Number(n) if n.as_f64().is_some_and(|n| (1.0..=1000.0).contains(&n)) => Ok(()),
            Value::String(_) if font_weight(v).is_some() => Ok(()),
            _ => Err(format!("{v} is not a font weight from 1 to 1000 or a standard weight name")),
        },
        "cubicBezier" => {
            let p: Option<Vec<f64>> = v.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect());
            match p.as_deref() {
                Some([x1, _, x2, _]) if (0.0..=1.0).contains(x1) && (0.0..=1.0).contains(x2) => Ok(()),
                _ => Err("expected four numbers, where the first and third are 0 to 1".into()),
            }
        }
        "strokeStyle" => match v {
            Value::String(s) if STROKES.contains(&s.as_str()) => Ok(()),
            Value::Object(_) => {
                let dashes = v["dashArray"].as_array().ok_or("`dashArray` is missing")?;
                dashes.iter().try_for_each(|d| check("dimension", d))?;
                match v["lineCap"].as_str() {
                    Some("round" | "butt" | "square") => Ok(()),
                    _ => Err("`lineCap` must be round, butt or square".into()),
                }
            }
            _ => Err(format!("{v} is not a stroke style")),
        },
        "border" => need(v, &[("color", "color"), ("width", "dimension"), ("style", "strokeStyle")]),
        "transition" => {
            need(v, &[("duration", "duration"), ("delay", "duration"), ("timingFunction", "cubicBezier")])
        }
        "shadow" => match v {
            Value::Array(a) => a.iter().try_for_each(|s| check("shadow", s)),
            _ => {
                need(v, &[
                    ("color", "color"), ("offsetX", "dimension"), ("offsetY", "dimension"),
                    ("blur", "dimension"), ("spread", "dimension"),
                ])?;
                match v.get("inset") {
                    None | Some(Value::Bool(_)) => Ok(()),
                    _ => Err("`inset` must be true or false".into()),
                }
            }
        },
        "gradient" => {
            let stops = v.as_array().ok_or("expected a list of gradient stops")?;
            stops.iter().try_for_each(|s| need(s, &[("color", "color"), ("position", "number")]))
        }
        "typography" => need(v, &[
            ("fontFamily", "fontFamily"), ("fontSize", "dimension"), ("fontWeight", "fontWeight"),
            ("letterSpacing", "dimension"), ("lineHeight", "number"),
        ]),
        other => Err(format!("unknown type `{other}`; expected one of {}", TYPES.join(", "))),
    }
}

/// Reads one merged token document. Problems are collected, so one mistake does not hide others.
pub fn load(doc: &Value) -> Tokens {
    let mut loader = Loader { doc, raw: BTreeMap::new(), problems: Vec::new() };
    match doc {
        Value::Object(m) => loader.walk("", m.clone(), None),
        _ => loader.problems.push(Problem::new("", "a token file must be a JSON object")),
    }
    let Loader { raw, mut problems, .. } = loader;
    let mut resolver = Resolver { doc, raw: &raw, stack: Vec::new(), done: BTreeMap::new() };
    // Every path exists and none is being resolved yet, so each gets a result.
    for path in raw.keys() {
        let _ = resolver.find(path);
    }
    let done = resolver.done;
    let mut tokens = BTreeMap::new();
    // What is wrong with a token, and the other token when it only stands for that one.
    let mut broken: BTreeMap<String, (String, Option<String>)> = BTreeMap::new();
    // Both are sorted by path and have the same ones.
    for ((path, mut source), (_, resolved)) in raw.into_iter().zip(done) {
        let resolved = resolved.and_then(|(kind, value)| {
            let kind = kind.ok_or("the type is unknown; add `$type` to the token or its group")?;
            check(&kind, &value)?;
            let unit = source.own.get("$extensions").and_then(|e| e[EXTENSION]["unit"].as_str()).unwrap_or_default();
            if !unit.chars().all(|c| c.is_ascii_alphabetic() || c == '%') {
                return Err(format!("`{unit}` is not a unit, such as `em`"));
            }
            Ok((kind, value))
        });
        match resolved {
            Ok((kind, value)) => {
                let mut get = |k: &str| source.own.remove(k).unwrap_or_default();
                tokens.insert(path, Token {
                    kind,
                    value,
                    source: get("$value"),
                    description: get("$description").as_str().map(str::to_string),
                    deprecated: get("$deprecated"),
                    extensions: get("$extensions"),
                });
            }
            Err(message) => {
                let target = source.own.get("$value").and_then(reference).map(str::to_string);
                broken.insert(path, (message, target));
            }
        }
    }
    // One mistake is one problem, also when many names stand for that value.
    let is_repeat = |path: &String| {
        let (message, mut target) = (&broken[path].0, &broken[path].1);
        let mut seen = vec![path];
        while let Some((at, (_, next))) = target.as_ref().and_then(|t| broken.get_key_value(t)).filter(|(_, (said, _))| said == message) {
            if seen.contains(&at) {
                return false;
            }
            seen.push(at);
            target = next;
        }
        seen.len() > 1
    };
    problems.extend(broken.iter().filter(|(path, _)| !is_repeat(path)).map(|(path, (message, _))| Problem::new(path, message)));
    Tokens { tokens, problems }
}

/// One declared pair, measured.
#[derive(Debug, Clone, Serialize)]
pub struct Pair {
    pub foreground: String,
    pub background: String,
    pub ratio: f64,
    pub min: f64,
    pub options: Vec<contrast::Option_>,
}

impl Pair {
    pub fn passes(&self) -> bool {
        self.ratio >= self.min
    }
}

impl Tokens {
    pub fn color(&self, path: &str) -> Option<Color> {
        let t = self.tokens.get(path)?;
        (t.kind == "color").then(|| Color::from_token(&t.value).ok()).flatten()
    }

    /// Measures every pair declared under `$extensions` as
    /// `"contrast": [{ "on": "{some.background}", "min": 4.5 }]`.
    /// `page` is the token that shows through transparent backgrounds.
    pub fn contrast(&self, page: &str) -> (Vec<Pair>, Vec<Problem>) {
        let below = self.color(page).map_or(Color::WHITE, |c| c.over(&Color::WHITE));
        let (mut pairs, mut problems, mut seen) = (Vec::new(), Vec::new(), BTreeSet::new());
        for (path, token) in &self.tokens {
            let list = match &token.extensions[EXTENSION]["contrast"] {
                Value::Null => continue,
                Value::Array(list) => list,
                _ => {
                    problems.push(Problem::new(path, "`contrast` must be a list, such as `[{ \"on\": \"{color.surface.page}\", \"min\": 4.5 }]`"));
                    continue;
                }
            };
            for rule in list {
                let on = rule["on"].as_str().and_then(curly);
                let (Some(on), Some(min)) = (on, rule["min"].as_f64()) else {
                    problems.push(Problem::new(path, format!("the rule `{}` needs \"on\" with a token between curly brackets and \"min\" with a number", on_one_line(rule))));
                    continue;
                };
                let Some(fg) = self.color(path) else {
                    problems.push(Problem::new(path, format!("a rule for contrast belongs to a colour, and this token is of the type {}", token.kind)));
                    break;
                };
                let Some(bg) = self.color(on) else {
                    let what = if self.tokens.contains_key(on) { "is no colour" } else { "does not exist" };
                    problems.push(Problem::new(path, format!("it has to be readable on {on}, which {what}")));
                    continue;
                };
                if !seen.insert((path.clone(), on.to_string())) {
                    continue;
                }
                let ratio = contrast::ratio_on(&fg, &bg, &below);
                let options = if ratio < min { contrast::options(&fg, &bg, &below, min) } else { Vec::new() };
                pairs.push(Pair {
                    foreground: path.clone(),
                    background: on.to_string(),
                    ratio: (ratio * 100.0).floor() / 100.0,
                    min,
                    options,
                });
            }
        }
        (pairs, problems)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(doc: Value) -> Tokens {
        let t = load(&doc);
        assert_eq!(t.problems, vec![], "unexpected problems");
        t
    }

    fn fails(doc: Value, needle: &str) {
        let t = load(&doc);
        assert!(t.problems.iter().any(|p| p.message.contains(needle)), "wanted `{needle}`, got {:?}", t.problems);
    }

    fn px(n: i64) -> Value {
        json!({ "value": n, "unit": "px" })
    }

    #[test]
    fn type_comes_from_token_then_reference_then_group() {
        let t = ok(json!({
            "a": { "$type": "dimension", "x": { "$value": px(4) } },
            "b": { "$type": "color", "y": { "$value": "{a.x}" }, "z": { "$type": "number", "$value": 2 } }
        }));
        assert_eq!(t.tokens["a.x"].kind, "dimension");
        assert_eq!(t.tokens["b.y"].kind, "dimension");
        assert_eq!(t.tokens["b.z"].kind, "number");
    }

    #[test]
    fn references_resolve_through_chains_and_inside_values() {
        let red = json!({ "colorSpace": "srgb", "components": [1, 0, 0] });
        let t = ok(json!({
            "red": { "$type": "color", "$value": red },
            "brand": { "$value": "{red}" },
            "line": { "$type": "border", "$value": { "color": "{brand}", "width": px(1), "style": "solid" } },
            "gap": { "$type": "dimension", "$value": { "value": { "$ref": "#/base/$value/value" }, "unit": "rem" } },
            "base": { "$type": "dimension", "$value": px(16) }
        }));
        assert_eq!(t.tokens["line"].value["color"], red);
        assert_eq!(t.tokens["gap"].value, json!({ "value": 16, "unit": "rem" }));
    }

    #[test]
    fn root_tokens_and_extended_groups() {
        let t = ok(json!({
            "field": { "$type": "dimension", "width": { "$value": px(12) }, "height": { "$value": px(8) } },
            "amount": { "$extends": "{field}", "width": { "$value": px(100) } },
            "space": { "$type": "dimension", "$root": { "$value": px(16) }, "small": { "$value": "{space.$root}" } }
        }));
        assert_eq!(t.tokens["amount.width"].value, px(100));
        assert_eq!(t.tokens["amount.height"].value, px(8));
        assert_eq!(t.tokens["space.small"].value, px(16));
    }

    #[test]
    fn one_sum_on_a_size() {
        let size = |n: f64, unit: &str| json!({ "value": n, "unit": unit });
        let doc = json!({ "radius": {
            "$type": "dimension",
            "base": { "$value": size(0.625, "rem") },
            "md": { "$value": "{radius.base}", "$extensions": { "dev.strictnull.trueline": { "calc": "- 2px" } } },
            "sm": { "$value": size(12.0, "px"), "$extensions": { "dev.strictnull.trueline": { "calc": "* 0.5" } } },
            "same": { "$value": "{radius.md}" },
        } });
        let t = load(&doc);
        assert_eq!(t.problems, []);
        assert_eq!(["md", "sm", "same"].map(|n| t.tokens[&format!("radius.{n}")].value.clone()), [json!({ "value": 0.5, "unit": "rem" }), json!({ "value": 6, "unit": "px" }), json!({ "value": 0.5, "unit": "rem" })]);
        for (rule, want) in [("+ 1rem", Some(26.0)), ("/ 4", Some(2.5)), ("- 50%", None), ("* 2px", None), ("/ 0", None), ("2px", None), ("+ 3", None)] {
            assert_eq!(calc(&size(10.0, "px"), rule).ok().map(|v| v["value"].as_f64().unwrap()), want, "{rule}");
        }
    }

    #[test]
    fn circles_are_reported_and_do_not_hang() {
        fails(json!({ "a": { "$value": "{b}" }, "b": { "$value": "{c}" }, "c": { "$value": "{a}" } }), "circular");
        fails(json!({ "a": { "$extends": "{b}" }, "b": { "$extends": "{a}" } }), "circular");
        fails(json!({ "a": { "$value": "{a}" } }), "circular");
    }

    #[test]
    fn mistakes_are_explained() {
        fails(json!({ "a": { "$value": "{nope}" } }), "does not exist");
        fails(json!({ "a": { "$type": "color", "b": { "$value": "{a}" } } }), "which is a group");
        fails(json!({ "a": { "$value": 3 } }), "type is unknown");
        fails(json!({ "a": { "$type": "dimension", "$value": { "value": 1, "unit": "em" } } }), "px or rem");
        fails(json!({ "a": { "$type": "fontWeight", "$value": "Bold" } }), "not a font weight");
        fails(json!({ "a": { "$type": "cubicBezier", "$value": [2, 0, 1, 1] } }), "first and third");
        fails(json!({ "a": { "$type": "colour", "$value": 1 } }), "unknown type");
        fails(json!({ "a.b": { "$type": "number", "$value": 1 } }), "names cannot contain");
        fails(json!({ "a": { "$type": "shadow", "$value": { "color": "x" } } }), "`color`");
    }

    #[test]
    fn text_cannot_end_a_rule_a_string_or_a_comment() {
        for font in ["A\"; } body { color: red }", "A\\", "A\nB", "A; B", "A\u{2028}B", "A /* B", "A</style><script>B"] {
            fails(json!({ "a": { "$type": "fontFamily", "$value": ["Inter", font] } }), "cannot be the name of a font");
        }
        fails(json!({ "a": { "$type": "number", "$value": 1, "$extensions": { EXTENSION: { "unit": "*/ evil() /*" } } } }), "`*/ evil() /*` is not a unit");
        fails(json!({ "a\nButton.icon = evil": { "$type": "number", "$value": 1 } }), "names cannot contain");
        fails(json!({ "a\nb": { "$type": "number", "$value": 1 } }), "names cannot contain");
        let t = ok(json!({
            "a": { "$type": "fontFamily", "$value": ["Bob's Font", "var(--font-inter)", "Blå_1"] },
            "b": { "$type": "number", "$value": 1, "$extensions": { EXTENSION: { "unit": "%" } } }
        }));
        assert_eq!(t.tokens.len(), 2);
    }

    #[test]
    fn one_mistake_does_not_hide_the_rest() {
        let t = load(&json!({ "$type": "number", "good": { "$value": 1 }, "bad": { "$value": "x" } }));
        assert_eq!(t.tokens.len(), 1);
        assert_eq!(t.problems.len(), 1);
    }

    #[test]
    fn one_mistake_is_told_once() {
        let t = load(&json!({ "$type": "number",
            "raw": { "$value": "x" }, "b": { "$value": "{raw}" }, "a": { "$value": "{b}" }, "size": { "$type": "dimension", "$value": "{raw}" },
            "one": { "$value": "{two}" }, "two": { "$value": "{one}" }, "last": { "$value": "{gone}" }, "first": { "$value": "{last}" }
        }));
        assert!(t.tokens.is_empty());
        let paths: Vec<&str> = t.problems.iter().map(|p| p.path.as_str()).collect();
        // The size is wrong in another way: it is no number at all. And of a circle nobody knows where it starts.
        assert_eq!(paths, ["last", "one", "raw", "size", "two"], "{:?}", t.problems);
    }

    #[test]
    fn a_rule_that_cannot_be_measured_is_a_problem() {
        let c = |v: f64| json!({ "colorSpace": "oklch", "components": [v, 0, 0] });
        let ruled = |rules: Value| json!({ "$value": c(0.2), "$extensions": { "dev.strictnull.trueline": { "contrast": rules } } });
        for (rules, want) in [
            (json!({ "on": "{bg}", "min": 4.5 }), "`contrast` must be a list, such as `[{ \"on\": \"{color.surface.page}\", \"min\": 4.5 }]`"),
            (json!([{ "on": "bg", "min": 4.5 }]), "the rule `{ \"on\": \"bg\", \"min\": 4.5 }` needs \"on\" with a token between curly brackets and \"min\" with a number"),
            (json!([{ "on": "{bg}", "min": "4.5" }]), "the rule `{ \"on\": \"{bg}\", \"min\": \"4.5\" }` needs \"on\" with"),
            (json!([{ "onn": "{bg}", "min": 4.5 }]), "needs \"on\" with"),
            (json!([{ "on": "{bgg}", "min": 4.5 }]), "it has to be readable on bgg, which does not exist"),
            (json!([{ "on": "{size}", "min": 4.5 }]), "it has to be readable on size, which is no colour"),
        ] {
            let mut doc = json!({ "$type": "color", "bg": { "$value": c(1.0) }, "size": { "$type": "number", "$value": 1 }, "text": ruled(rules.clone()) });
            let (pairs, problems) = ok(doc.clone()).contrast("bg");
            assert!(pairs.is_empty() && problems.len() == 1 && problems[0].path == "text" && problems[0].message.contains(want), "{rules}: {problems:?}");
            // Also when it stands in the file of a mode, over a token whose rule is right.
            let mut light = doc.clone();
            light["text"] = ruled(json!([{ "on": "{bg}", "min": 4.5 }]));
            merge(&mut light, &json!({ "text": doc["text"].take() }));
            assert_eq!(ok(light).contrast("bg").1, problems, "{rules}");
        }
        let doc = json!({ "bg": { "$type": "color", "$value": c(1.0) }, "size": { "$type": "number", "$value": 1,
            "$extensions": { "dev.strictnull.trueline": { "contrast": [{ "on": "{bg}", "min": 3 }, { "on": "{bg}", "min": 4.5 }] } } } });
        let problems = ok(doc).contrast("bg").1;
        assert_eq!(problems, [Problem::new("size", "a rule for contrast belongs to a colour, and this token is of the type number")]);
    }

    #[test]
    fn declared_contrast_is_measured() {
        let c = |v: f64| json!({ "colorSpace": "oklch", "components": [v, 0, 0] });
        let t = ok(json!({ "$type": "color",
            "bg": { "$value": c(1.0) },
            "good": { "$value": c(0.2), "$extensions": { "dev.strictnull.trueline": { "contrast": [{ "on": "{bg}", "min": 4.5 }] } } },
            "bad": { "$value": c(0.8), "$extensions": { "dev.strictnull.trueline": { "contrast": [{ "on": "{bg}", "min": 4.5 }] } } }
        }));
        let (pairs, problems) = t.contrast("bg");
        assert!(problems.is_empty());
        let by = |n: &str| pairs.iter().find(|p| p.foreground == n).unwrap();
        assert!(by("good").passes() && by("good").options.is_empty());
        assert!(!by("bad").passes() && !by("bad").options.is_empty());
    }
}
