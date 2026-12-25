//! Expo and React Native: one TypeScript file with plain values. There is no rem, no oklch and no variable there.

use crate::json::resolved;
use crate::tailwind::fluid;
use crate::{File, GENERATED};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use trueline_tokens::dtcg::{Problem, Token};
use trueline_tokens::resolver::{Input, Resolver};
use trueline_tokens::{Color, EXTENSION};

pub fn files(resolver: &Resolver) -> Result<Vec<File>, Vec<Problem>> {
    let mut themes = Vec::new();
    let mut types = json!({});
    let mut paths = BTreeSet::new();
    let mut fonts = Fonts::default();
    for (input, tokens) in resolved(resolver)? {
        let here: BTreeSet<String> = tokens.tokens.keys().cloned().collect();
        let first = themes.is_empty();
        if first {
            paths = here;
        } else if let Some(path) = paths.symmetric_difference(&here).next() {
            return Err(vec![Problem::new(path, "exists in some modes only. Add it to the tokens that every mode shares")]);
        }
        let mut theme = json!({});
        for (path, t) in &tokens.tokens {
            let (kind, value) = native(t, &mut fonts).map_err(|e| vec![Problem::new(path, e)])?;
            // A token outside a group goes with the project's own tokens.
            let path = if path.contains('.') { path.clone() } else { format!("custom.{path}") };
            if !insert(&mut theme, &path, &|name| format!("{name}: {value}")) {
                return Err(vec![Problem::new(path, "gets the same name as another token in TypeScript. Rename one of them")]);
            }
            if first {
                insert(&mut types, &path, &|name| format!("{}{name}: {kind}", note(t)));
            }
        }
        themes.push((input, theme));
    }
    let themes = Themes { modifiers: resolver.contexts(), default: themes[0].0.clone(), all: themes.into_iter().collect() };
    Ok(vec![File { path: "trueline.ts".into(), text: themes.file(&types, &fonts) }])
}

/// Puts a line of TypeScript at the place of a token in a tree of objects. False when the place is taken.
fn insert(tree: &mut Value, path: &str, line: &dyn Fn(&str) -> String) -> bool {
    let Some(map) = tree.as_object_mut() else { return false };
    match path.split_once('.') {
        Some((group, rest)) => insert(map.entry(camel(group)).or_insert_with(|| json!({})), rest, line),
        None => map.insert(camel(path), Value::String(line(&quoted(&camel(path))))).is_none(),
    }
}

fn object(tree: &Map<String, Value>, indent: usize, end: char) -> String {
    let pad = "  ".repeat(indent);
    let mut out = "{\n".to_string();
    for (name, v) in tree {
        match v {
            Value::Object(m) => out += &format!("{pad}  {}: {}{end}\n", quoted(name), object(m, indent + 1, end)),
            line => {
                let line = line.as_str().unwrap_or_default().replace('\n', &format!("\n{pad}  "));
                out += &format!("{pad}  {line}{end}\n");
            }
        }
    }
    out + &pad + "}"
}

/// `bg-hover` is `bgHover`.
fn camel(name: &str) -> String {
    let mut parts = name.split('-');
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let mut letters = part.chars();
        out.extend(letters.next().into_iter().flat_map(char::to_uppercase));
        out += letters.as_str();
    }
    out
}

/// Names that JavaScript cannot read as they are get quotes, such as `"2xl"`.
fn quoted(name: &str) -> String {
    let word = name.chars().all(|c| c.is_ascii_alphanumeric() || "_$".contains(c)) && !name.starts_with(|c: char| c.is_ascii_digit());
    if word { name.to_string() } else { format!("{name:?}") }
}

fn note(t: &Token) -> String {
    let mut text: Vec<String> = t.description.iter().map(|d| d.replace("*/", "* /").replace('\n', " ")).collect();
    if let Some(unit) = t.extensions[EXTENSION]["unit"].as_str() {
        text.push(format!("In {unit}."));
    }
    if small(t).is_some() {
        let full = number(points(&t.value["fontSize"]));
        text.push(format!("This is the size for phones. On the web it grows to {full} on wide screens."));
    }
    if text.is_empty() { String::new() } else { format!("/** {} */\n", text.join(" ")) }
}

/// The smallest size of a text style that grows with the screen.
fn small(t: &Token) -> Option<&Value> {
    let rule = &t.extensions[EXTENSION]["fluid"];
    fluid(&t.value["fontSize"], rule).map(|_| &rule["min"])
}

/// Fonts that the file has to name before it can use them.
#[derive(Default)]
struct Fonts {
    /// Constant, name on iOS and name elsewhere.
    system: BTreeSet<(&'static str, &'static str, &'static str)>,
    own: BTreeSet<String>,
}

impl Fonts {
    /// React Native takes one name instead of a list, and the built-in fonts have other names on iOS.
    fn first(&mut self, value: &Value) -> String {
        let name = value.as_str().or_else(|| value[0].as_str()).unwrap_or_default();
        let system = match name {
            "system-ui" | "ui-sans-serif" | "sans-serif" | "-apple-system" | "BlinkMacSystemFont" | "inherit" => {
                ("systemSans", "system-ui", "sans-serif")
            }
            "ui-serif" | "serif" => ("systemSerif", "ui-serif", "serif"),
            "ui-monospace" | "monospace" => ("systemMono", "ui-monospace", "monospace"),
            "ui-rounded" => ("systemRounded", "ui-rounded", "sans-serif"),
            own => {
                self.own.insert(own.to_string());
                return format!("{own:?}");
            }
        };
        self.system.insert(system);
        system.0.to_string()
    }
}

fn number(v: f64) -> String {
    // Adding zero turns -0 into 0.
    ((v * 1e4).round() / 1e4 + 0.0).to_string()
}

fn points(v: &Value) -> f64 {
    v["value"].as_f64().unwrap_or_default() * if v["unit"] == "rem" { 16.0 } else { 1.0 }
}

fn milliseconds(v: &Value) -> String {
    number(v["value"].as_f64().unwrap_or_default() * if v["unit"] == "s" { 1000.0 } else { 1.0 })
}

fn color(v: &Value) -> Result<String, String> {
    Color::from_token(v).map(|c| c.hex())
}

/// React Native only has whole hundreds.
fn weight(v: &Value) -> String {
    let n = v.as_f64().unwrap_or(400.0);
    format!("\"{}\"", (n / 100.0).round().clamp(1.0, 9.0) * 100.0)
}

fn curve(v: &Value) -> String {
    let n: Vec<String> = v.as_array().into_iter().flatten().map(|n| number(n.as_f64().unwrap_or_default())).collect();
    format!("[{}]", n.join(", "))
}

fn line_style(v: &Value) -> &str {
    match v.as_str() {
        Some(s @ ("dashed" | "dotted")) => s,
        Some(_) => "solid",
        None => "dashed",
    }
}

fn shadow(v: &Value) -> Result<String, String> {
    if let Some(list) = v.as_array() {
        return Ok(list.iter().map(shadow).collect::<Result<Vec<_>, _>>()?.join(", "));
    }
    let sizes = ["offsetX", "offsetY", "blur", "spread"].map(|n| number(points(&v[n])) + "px").join(" ");
    Ok(format!("{}{sizes} {}", if v["inset"] == true { "inset " } else { "" }, color(&v["color"])?))
}

/// The TypeScript type of a token, and its value.
fn native(t: &Token, fonts: &mut Fonts) -> Result<(&'static str, String), String> {
    let v = &t.value;
    Ok(match t.kind.as_str() {
        "color" => ("string", format!("\"{}\"", color(v)?)),
        "dimension" => ("number", number(points(v))),
        "duration" => ("number", milliseconds(v)),
        "number" => ("number", number(v.as_f64().unwrap_or_default())),
        "fontWeight" => ("Weight", weight(v)),
        "fontFamily" => ("string", fonts.first(v)),
        "cubicBezier" => ("Curve", curve(v)),
        "shadow" => ("string", format!("\"{}\"", shadow(v)?)),
        "strokeStyle" => ("LineStyle", format!("\"{}\"", line_style(v))),
        "transition" => (
            "Transition",
            format!(
                "{{ duration: {}, delay: {}, easing: {} }}",
                milliseconds(&v["duration"]), milliseconds(&v["delay"]), curve(&v["timingFunction"])
            ),
        ),
        "border" => (
            "Border",
            format!(
                "{{ borderWidth: {}, borderStyle: \"{}\", borderColor: \"{}\" }}",
                number(points(&v["width"])), line_style(&v["style"]), color(&v["color"])?
            ),
        ),
        "gradient" => {
            let stops = v.as_array().filter(|a| a.len() > 1).ok_or("a gradient needs at least two colours")?;
            let colors: Result<Vec<String>, String> = stops.iter().map(|s| Ok(format!("\"{}\"", color(&s["color"])?))).collect();
            let places: Vec<String> = stops.iter().map(|s| number(s["position"].as_f64().unwrap_or_default())).collect();
            ("Gradient", format!("{{ colors: [{}], locations: [{}] }}", colors?.join(", "), places.join(", ")))
        }
        "typography" => {
            let full = points(&v["fontSize"]);
            let size = small(t).map_or(full, points);
            let spacing = points(&v["letterSpacing"]);
            (
                "TextStyle",
                format!(
                    "{{ fontFamily: {}, fontSize: {}, lineHeight: {}, letterSpacing: {}, fontWeight: {} }}",
                    fonts.first(&v["fontFamily"]),
                    number(size),
                    number(size * v["lineHeight"].as_f64().unwrap_or(1.0)),
                    number(if size == full { spacing } else { spacing * size / full }),
                    weight(&v["fontWeight"])
                ),
            )
        }
        other => return Err(format!("`{other}` has no form in React Native")),
    })
}

/// The types that a theme can use, by name.
const TYPES: [(&str, &str); 7] = [
    ("Weight", "type Weight = \"100\" | \"200\" | \"300\" | \"400\" | \"500\" | \"600\" | \"700\" | \"800\" | \"900\";"),
    ("LineStyle", "type LineStyle = \"solid\" | \"dashed\" | \"dotted\";"),
    ("Curve", "/** For `Easing.bezier(...curve)`. */\ntype Curve = readonly [number, number, number, number];"),
    ("Transition", "interface Transition {\n  duration: number;\n  delay: number;\n  easing: Curve;\n}"),
    ("Border", "interface Border {\n  borderWidth: number;\n  borderStyle: LineStyle;\n  borderColor: string;\n}"),
    (
        "Gradient",
        "interface Gradient {\n  colors: readonly [string, string, ...string[]];\n  \
locations: readonly [number, number, ...number[]];\n}",
    ),
    (
        "TextStyle",
        "interface TextStyle {\n  fontFamily: string;\n  fontSize: number;\n  lineHeight: number;\n  \
letterSpacing: number;\n  fontWeight: Weight;\n}",
    ),
];

struct Themes {
    modifiers: Vec<(String, Vec<String>)>,
    default: Input,
    all: BTreeMap<Input, Value>,
}

impl Themes {
    /// Whether a group of tokens is different in one of the modes of a modifier.
    fn depends(&self, group: &str, modifier: &str, contexts: &[String]) -> bool {
        self.all.iter().any(|(input, theme)| {
            contexts.iter().any(|c| {
                let mut other = input.clone();
                other.insert(modifier.to_string(), c.clone());
                self.all[&other][group] != theme[group]
            })
        })
    }

    /// The values of a group, inside one object for each modifier that changes them.
    fn table(&self, group: &str, modifiers: &[&(String, Vec<String>)], input: &Input) -> Value {
        let Some(((name, contexts), rest)) = modifiers.split_first() else { return self.all[input][group].clone() };
        let inner = contexts.iter().map(|c| {
            let mut input = input.clone();
            input.insert(name.clone(), c.clone());
            (c.clone(), self.table(group, rest, &input))
        });
        Value::Object(inner.collect())
    }

    fn file(&self, types: &Value, fonts: &Fonts) -> String {
        let types = types.as_object().expect("made as an object");
        let mut values = Map::new();
        let mut picks = String::new();
        let mut used = BTreeSet::new();
        for group in types.keys() {
            let modifiers: Vec<_> = self.modifiers.iter().filter(|(m, c)| self.depends(group, m, c)).collect();
            values.insert(group.clone(), self.table(group, &modifiers, &self.default));
            let path: String = modifiers.iter().map(|(m, _)| format!("[{}]", camel(m))).collect();
            let name = quoted(group);
            let from = if name == *group { format!(".{name}") } else { format!("[{name}]") };
            picks += &format!("    {name}: values{from}{path},\n");
            used.extend(modifiers.iter().map(|(m, _)| m));
        }
        let theme = object(types, 0, ';');
        let values = object(&values, 0, ',');

        let mut out = format!("// {GENERATED}\n// Sizes are in points, durations in milliseconds.\n");
        if !fonts.own.is_empty() {
            let names: Vec<&str> = fonts.own.iter().map(String::as_str).collect();
            out += &format!("// The app has to load these fonts itself, under these names: {}.\n", names.join(", "));
        }
        if !fonts.system.is_empty() {
            out += "import { Platform } from \"react-native\";\n\n";
        }
        for (name, ios, other) in &fonts.system {
            out += &format!("const {name} = Platform.select({{ ios: \"{ios}\", default: \"{other}\" }});\n");
        }
        let mut names = theme.clone();
        let mut needed = Vec::new();
        for (name, code) in TYPES.iter().rev() {
            if names.contains(&format!(": {name};")) {
                names += code;
                needed.push(*code);
            }
        }
        for code in needed.iter().rev() {
            out += &format!("\n{code}\n");
        }
        out += &format!("\nexport interface Theme {theme}\n");
        if !self.modifiers.is_empty() {
            out += "\nexport interface Mode {\n";
            for (name, contexts) in &self.modifiers {
                let list: Vec<String> = contexts.iter().map(|c| format!("{c:?}")).collect();
                out += &format!("  {}: {};\n", quoted(&camel(name)), list.join(" | "));
            }
            out += "}\n";
        }
        out += &format!("\nconst values = {values} as const;\n\n");
        out += "/** The tokens for a combination of modes. Modes that are left out have their normal value. */\n";
        let defaults: Vec<String> =
            self.default.iter().filter(|(m, _)| used.contains(m)).map(|(m, c)| format!("{} = {c:?}", camel(m))).collect();
        let parameter =
            if used.is_empty() { String::new() } else { format!("{{ {} }}: Partial<Mode> = {{}}", defaults.join(", ")) };
        out + &format!("export function getTheme({parameter}): Theme {{\n  return {{\n{picks}  }};\n}}\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults;

    fn defaults<T>(run: impl Fn(&Resolver) -> T) -> T {
        let doc = defaults::file("tokens.resolver.json");
        run(&Resolver::new(&doc, |f| Ok(defaults::file(f))).ok().unwrap())
    }

    fn one(tokens: Value) -> Result<String, Vec<Problem>> {
        let doc = json!({
            "version": "2025-10-01", "sets": { "s": { "sources": [tokens] } }, "resolutionOrder": [{ "$ref": "#/sets/s" }]
        });
        let r = Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap();
        files(&r).map(|mut f| f.remove(0).text)
    }

    #[test]
    fn every_token_has_a_type_and_a_value_in_every_mode() {
        defaults(|r| {
            let text = files(r).unwrap_or_else(|p| panic!("{p:#?}")).remove(0).text;
            for (_, tokens) in resolved(r).ok().unwrap() {
                for (path, t) in &tokens.tokens {
                    let name = quoted(&camel(path.rsplit('.').next().unwrap()));
                    let (kind, value) = native(t, &mut Fonts::default()).unwrap();
                    assert!(text.contains(&format!("{name}: {kind};")), "{path}");
                    assert!(text.contains(&format!("{name}: {value},")), "{path}: {value}");
                }
            }
            for web in ["rem", "oklch", "var(", "primitive"] {
                assert!(!text.contains(web), "{web} means nothing in React Native");
            }
        });
    }

    #[test]
    fn a_group_is_split_only_by_the_modes_that_change_it() {
        let text = defaults(files).ok().unwrap().remove(0).text;
        for want in [
            "getTheme({ contrast = \"standard\", density = \"comfortable\", motion = \"full\", theme = \"light\" }: Partial<Mode> = {}): Theme",
            "    color: values.color[theme][contrast],\n",
            "    motion: values.motion[motion],\n",
            "    radius: values.radius,\n",
            "    size: values.size[density],\n",
        ] {
            assert!(text.contains(want), "missing: {want}");
        }
        let plain = one(json!({ "gap": { "$type": "dimension", "$value": { "value": 1, "unit": "rem" } } })).unwrap();
        assert!(plain.contains("export function getTheme(): Theme {\n  return {\n    custom: values.custom,"), "{plain}");
        assert!(!plain.contains("interface Mode") && !plain.contains("import") && !plain.contains("type Weight"));
    }

    #[test]
    fn text_that_grows_with_the_screen_has_its_phone_size() {
        defaults(|r| {
            let (_, tokens) = resolved(r).ok().unwrap().remove(0);
            let t = &tokens.tokens["type.display.lg"];
            let (full, phone) = (points(&t.value["fontSize"]), points(&t.extensions[EXTENSION]["fluid"]["min"]));
            let spacing = points(&t.value["letterSpacing"]) / full * phone;
            let (_, style) = native(t, &mut Fonts::default()).unwrap();
            assert!(style.contains(&format!("fontSize: {}, ", number(phone))) && phone < full, "{style}");
            assert!(style.contains(&format!("letterSpacing: {}, ", number(spacing))), "{style}");
        });
    }

    #[test]
    fn values_that_react_native_reads() {
        let mut fonts = Fonts::default();
        let mut show = |kind: &str, value: Value| {
            let t = Token {
                kind: kind.into(), source: value.clone(), value, description: None, deprecated: Value::Null, extensions: Value::Null,
            };
            native(&t, &mut fonts).map(|(_, v)| v)
        };
        assert_eq!(show("duration", json!({ "value": 0.2, "unit": "s" })).unwrap(), "200");
        assert_eq!(show("fontWeight", json!(450.0)).unwrap(), "\"500\"");
        assert_eq!(show("strokeStyle", json!("groove")).unwrap(), "\"solid\"");
        assert_eq!(show("fontFamily", json!(["ui-monospace", "Menlo"])).unwrap(), "systemMono");
        assert_eq!(show("fontFamily", json!(["Inter", "sans-serif"])).unwrap(), "\"Inter\"");
        let red = json!({ "colorSpace": "srgb", "components": [1, 0, 0], "alpha": 0.5 });
        let px = |n: i64| json!({ "value": n, "unit": "px" });
        let shadow = json!({ "color": red, "offsetX": px(0), "offsetY": px(1), "blur": px(2), "spread": px(-1), "inset": true });
        assert_eq!(show("shadow", json!([shadow, shadow])).unwrap().matches("inset 0px 1px 2px -1px #ff000080").count(), 2);
        assert!(show("gradient", json!([{ "color": red, "position": 0 }])).unwrap_err().contains("two colours"));
        assert_eq!(fonts.own, BTreeSet::from(["Inter".to_string()]));
    }

    #[test]
    fn names_that_clash_are_reported() {
        let n = json!({ "$type": "number", "$value": 1 });
        let problems = one(json!({ "custom": { "bg-hover": n, "bgHover": n } })).unwrap_err();
        assert!(problems[0].message.contains("same name"), "{problems:?}");
        assert!(one(json!({ "ink": n, "custom": { "ink": { "deep": n } } })).is_err());
        assert_eq!((camel("bg-hover").as_str(), quoted("2xl").as_str()), ("bgHover", "\"2xl\""));
    }
}
