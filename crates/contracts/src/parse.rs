//! From YAML to a contract. Every mistake is reported with its place and how to fix it.

use crate::words::{self, suggest};
use crate::{Accessibility, Contract, Contrast, Focus, Guidance, Name, Part, Paths, Prop, Target, terms};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use trueline_tokens::dtcg::Problem;

const FIELDS: [&str; 10] =
    ["contract", "name", "summary", "category", "parts", "props", "states", "tokens", "accessibility", "guidance"];

fn read(yaml: &str) -> Result<Value, serde_saphyr::Error> {
    serde_saphyr::from_str_with_options(yaml, serde_saphyr::options! { strict_booleans: true })
}

/// The file as it is, for a program that reads contracts itself.
pub fn document(yaml: &str) -> Result<Value, Problem> {
    read(yaml).map_err(|e| Problem::new("", format!("This is not valid YAML: {}.", e.without_snippet())))
}

impl Contract {
    pub fn parse(yaml: &str) -> Result<Self, Vec<Problem>> {
        let doc = document(yaml).map_err(|p| vec![p])?;
        let Some(fields) = doc.as_object() else {
            return Err(vec![Problem::new("", "A contract starts with fields such as `name:` and `parts:`. `trueline contracts link --json` shows one.")]);
        };
        let mut problems = Vec::new();
        split_text("", &doc, &mut problems);
        if problems.is_empty() {
            problems = shape(&doc, fields);
            terms::check("", &doc, false, &mut problems);
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        let me: Self = serde_json::from_value(doc).map_err(|e| vec![explain("", &e)])?;
        let problems = me.words();
        if problems.is_empty() { Ok(me) } else { Err(problems) }
    }

    /// Words that come from a fixed list.
    fn words(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        let mut known = |path: String, word: &str, list: &[&str]| {
            if !list.contains(&word) {
                out.push(Problem::new(path, format!("`{word}` is not known here. {}", suggest(word, list))));
            }
        };
        known("category".into(), &self.category, &words::CATEGORIES);
        known("accessibility.role".into(), &self.accessibility.role, &words::ROLES);
        for (name, kind) in self.props.iter().filter_map(|(n, p)| Some((n, p.kind.as_ref()?))) {
            known(format!("props.{name}.type"), kind, &words::TYPES);
        }
        for (i, state) in self.states.iter().enumerate() {
            known(format!("states.{i}"), state, &words::STATES);
        }
        for (part, properties) in &self.tokens {
            for property in properties.keys() {
                known(format!("tokens.{part}.{property}"), property, &words::PROPERTIES);
            }
        }
        for (key, action) in &self.accessibility.keys {
            known(format!("accessibility.keys.{key}"), key.strip_prefix("Shift+").unwrap_or(key), &words::KEYS);
            known(format!("accessibility.keys.{key}"), action, &words::ACTIONS);
        }
        // Extra fields are allowed here, so a typing mistake would go unnoticed.
        for field in self.accessibility.more.keys() {
            if let Some(near) = words::nearest(field, ["role", "name", "keys", "focus", "target", "contrast"]) {
                out.push(Problem::new(format!("accessibility.{field}"), format!("`{field}` is not known here. Did you mean `{near}`?")));
            }
        }
        if self.contract != 1 {
            out.push(Problem::new("contract", "This version of Trueline reads format 1. Write `contract: 1`."));
        }
        let simple = |n: &str| n.starts_with(|c: char| c.is_ascii_lowercase()) && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        for (path, name) in [("name", &self.name)].into_iter().chain(self.parts.keys().map(|p| ("parts", p))).chain(self.props.keys().map(|p| ("props", p))) {
            if !simple(name) {
                out.push(Problem::new(path, format!("`{name}` must be lower case with dashes, such as `alert-dialog`.")));
            }
        }
        out
    }
}

/// In `{ note: Small, for icons }` YAML reads the comma as the start of a new field.
fn split_text(path: &str, value: &Value, out: &mut Vec<Problem>) {
    let inside = |key: &str| if path.is_empty() { key.to_string() } else { format!("{path}.{key}") };
    match value {
        Value::Object(map) => {
            let mut before = "";
            for (key, v) in map {
                if v.is_null() && key.contains(' ') {
                    out.push(Problem::new(inside(before), format!("The comma before \"{key}\" ends the text. Put the whole text in quotes.")));
                } else {
                    split_text(&inside(key), v, out);
                    before = key;
                }
            }
        }
        Value::Array(list) => list.iter().enumerate().for_each(|(i, v)| split_text(&inside(&i.to_string()), v, out)),
        _ => {}
    }
}

/// Reads every piece on its own, so one mistake does not hide the others and each has a path.
fn shape(doc: &Value, fields: &Map<String, Value>) -> Vec<Problem> {
    let mut out = Vec::new();
    for key in fields.keys().filter(|k| !FIELDS.contains(&k.as_str())) {
        out.push(Problem::new(key, format!("`{key}` is not a field of a contract. {}", suggest(key, &FIELDS))));
    }
    // The command reads the contract of the app, so it cannot show the one with the mistake.
    let example = if doc["name"].as_str().is_some_and(|name| name != "button") { "button" } else { "link" };
    for field in FIELDS.iter().filter(|f| **f != "props" && !fields.contains_key(**f)) {
        out.push(Problem::new(*field, format!("This field is missing. `trueline contracts {example} --json` shows what it looks like.")));
    }
    each::<Part>("parts", &doc["parts"], &mut out);
    each::<Prop>("props", &doc["props"], &mut out);
    for (part, properties) in doc["tokens"].as_object().into_iter().flatten() {
        each::<Paths>(&format!("tokens.{part}"), properties, &mut out);
    }
    let access = &doc["accessibility"];
    piece::<Name>("accessibility.name", &access["name"], &mut out);
    piece::<Focus>("accessibility.focus", &access["focus"], &mut out);
    piece::<Target>("accessibility.target", &access["target"], &mut out);
    for (i, entry) in access["contrast"].as_array().into_iter().flatten().enumerate() {
        piece::<Contrast>(&format!("accessibility.contrast.{i}"), entry, &mut out);
    }
    if out.iter().all(|p| !p.path.starts_with("accessibility")) {
        piece::<Accessibility>("accessibility", access, &mut out);
    }
    piece::<Guidance>("guidance", &doc["guidance"], &mut out);
    out
}

fn each<T: DeserializeOwned>(path: &str, value: &Value, out: &mut Vec<Problem>) {
    for (name, v) in value.as_object().into_iter().flatten() {
        piece::<T>(&format!("{path}.{name}"), v, out);
    }
}

fn piece<T: DeserializeOwned>(path: &str, value: &Value, out: &mut Vec<Problem>) {
    if !value.is_null()
        && let Err(e) = T::deserialize(value)
    {
        out.push(explain(path, &e));
    }
}

fn explain(path: &str, error: &serde_json::Error) -> Problem {
    let text = error.to_string();
    let named: Vec<&str> = text.split('`').skip(1).step_by(2).collect();
    let inner = |name: &str| if path.is_empty() { name.to_string() } else { format!("{path}.{name}") };
    if let (true, Some(field)) = (text.starts_with("missing field"), named.first()) {
        return Problem::new(inner(field), "This field is missing.");
    }
    if let (true, Some((field, allowed))) = (text.starts_with("unknown field"), named.split_first()) {
        return Problem::new(inner(field), format!("`{field}` is not a field here. {}", suggest(field, allowed)));
    }
    if text.contains("untagged enum Paths") {
        return Problem::new(path, "Expected a token path such as `radius.control`, or one token path per state.");
    }
    Problem::new(path, format!("This has the wrong form: {text}."))
}

/// The line of a path such as `tokens.root.background.hover`, or of the closest part of it that has
/// a line of its own. 1 when nothing matches. Without a path it is where the file stops being YAML.
pub fn line(yaml: &str, path: &str) -> usize {
    if path.is_empty() {
        return read(yaml).err().and_then(|e| e.location()).map_or(1, |place| place.line() as usize);
    }
    let rows: Vec<&str> = yaml.lines().collect();
    let (mut at, mut depth) = (0, 0);
    let indent = |row: &str| row.len() - row.trim_start().len();
    for (level, key) in path.split('.').enumerate() {
        let from = if level == 0 { 0 } else { at + 1 };
        let inside = rows.iter().enumerate().skip(from).take_while(|(_, r)| level == 0 || r.trim().is_empty() || indent(r) >= depth);
        let hit = match key.parse::<usize>() {
            Ok(n) => {
                let items: Vec<(usize, &&str)> = inside.filter(|(_, r)| r.trim_start().starts_with("- ")).collect();
                let outer = items.iter().map(|(_, r)| indent(r)).min();
                items.into_iter().filter(|(_, r)| Some(indent(r)) == outer).nth(n)
            }
            Err(_) => inside.into_iter().find(|(_, r)| {
                let name = r.trim_start().split(':').next().unwrap_or_default().trim_matches(['"', '\'']);
                indent(r) >= depth && name == key && r.contains(':')
            }),
        };
        let Some((i, row)) = hit else { break };
        (at, depth) = (i, indent(row) + 1);
    }
    at + 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const BUTTON: &str = include_str!("../../../fixtures/adopted/design/contracts/button.yaml");

    /// Problems after one change to the button contract, as `path: message`.
    fn broken(from: &str, to: &str) -> Vec<String> {
        assert!(BUTTON.contains(from), "{from} is not in button.yaml");
        let problems = Contract::parse(&BUTTON.replacen(from, to, 1)).err().unwrap_or_default();
        problems.iter().map(|p| format!("{}: {}", p.path, p.message)).collect()
    }

    #[test]
    fn json_has_the_shape_of_the_file() {
        let c = Contract::parse(BUTTON).unwrap();
        let options = serde_saphyr::options! { strict_booleans: true };
        let raw: Value = serde_saphyr::from_str_with_options(BUTTON, options).unwrap();
        let json = serde_json::to_value(&c).unwrap();
        assert_eq!(json, raw);
        assert_eq!(json["accessibility"]["loading"]["announce"], json!("busy"));
        // In the order of the file, which the docs follow.
        assert_eq!(json["props"].as_object().unwrap().keys().collect::<Vec<_>>(), ["variant", "size", "icon-only", "loading", "disabled"]);
        assert_eq!(Contract::parse(&serde_json::to_string(&c).unwrap()).unwrap(), c, "JSON is YAML too");
    }

    #[test]
    fn mistakes_have_a_place_and_a_fix() {
        for (from, to, want) in [
            ("summary:", "sumary:", "sumary: `sumary` is not a field of a contract. Did you mean `summary`?"),
            // The command cannot show a contract with a mistake, and this is the one of the button.
            ("category: actions\n", "", "category: This field is missing. `trueline contracts link --json` shows"),
            ("category: actions", "category: action", "category: `action` is not known here. Did you mean `actions`?"),
            ("shown-when", "show-when", "parts.spinner.show-when: `show-when` is not a field here. Did you mean `shown-when`?"),
            ("root: { required: true }", "root: {}", "parts.root.required: This field is missing."),
            ("root: { required: true }", "root: { required: yes }", "parts.root: This has the wrong form"),
            ("default: md", "default: md, defaults: sm", "props.size.defaults: `defaults` is not a field here."),
            ("[rest, hover, focus, pressed, disabled, loading]", "[rest, hovered]", "states.1: `hovered` is not known here."),
            ("border-width: border", "borderwidth: border", "tokens.root.borderwidth: `borderwidth` is not known here. Did you mean `border-width`?"),
            ("radius: radius.control", "radius: [radius.control]", "tokens.root.radius: Expected a token path"),
            ("role: button", "role: buton", "accessibility.role: `buton` is not known here. Did you mean `button`?"),
            ("Enter: activate", "Return: activate", "accessibility.keys.Return: `Return` is not known here."),
            ("  contrast:", "  contrasts:", "accessibility.contrasts: `contrasts` is not known here. Did you mean `contrast`?"),
            ("min: 4.5,", "", "accessibility.contrast.0.min: This field is missing."),
            ("contract: 1", "contract: 2", "contract: This version of Trueline reads format 1."),
            ("name: button", "name: Button", "name: `Button` must be lower case with dashes"),
            ("  do:", "  dos:", "guidance.dos: `dos` is not a field here."),
        ] {
            let got = broken(from, to);
            assert!(got.iter().any(|p| p.starts_with(want)), "{to} should give `{want}`, gave {got:#?}");
        }
    }

    #[test]
    fn a_comma_in_a_sentence() {
        let got = broken("\"Square, for a single icon. Needs an explicit name.\"", "Square, for a single icon.");
        assert_eq!(got, ["props.icon-only.description: The comma before \"for a single icon.\" ends the text. Put the whole text in quotes."]);
    }

    #[test]
    fn web_terms_are_rejected() {
        for (from, to, want) in [
            ("size.target.min", "24px", "accessibility.target.min: `24px` is a fixed value"),
            ("color.focus.ring", "\"#fff\"", "tokens.root.focus-ring: `#fff` is a fixed value"),
            ("radius.control", "var(--radius)", "tokens.root.radius: `var(--radius)` is a CSS value"),
            ("from: label", "from: aria-label", "accessibility.name.from: `aria-label` is an attribute name"),
            ("announce: busy", "announce: aria-busy", "accessibility.loading.announce: `aria-busy` is an attribute name"),
            ("part: label", "part: span", "accessibility.contrast.0.part: `span` is an element name"),
            ("icon-only:", "onClick:", "props.onClick: `onClick` is a web property"),
            ("Use one primary button per screen or dialog.", "Set className on it.", "guidance.do.0: `className` is a web property"),
        ] {
            let got = broken(from, to);
            assert!(got.iter().any(|p| p.starts_with(want)), "{to} should give `{want}`, gave {got:#?}");
        }
    }

    #[test]
    fn one_mistake_does_not_hide_the_rest() {
        let yaml = BUTTON.replace("category:", "categoy:").replace("shown-when", "when").replace("radius.control", "8px");
        assert_eq!(Contract::parse(&yaml).unwrap_err().len(), 4);
        assert_eq!(Contract::parse("a: [").unwrap_err().len(), 1);
        assert_eq!(Contract::parse("- a").unwrap_err().len(), 1);
    }

    #[test]
    fn lines() {
        let at = |path: &str| BUTTON.lines().nth(line(BUTTON, path) - 1).unwrap().trim();
        assert_eq!(at("tokens.root.background.hover"), "hover: \"color.action.{variant}.bg-hover\"");
        assert_eq!(at("tokens.label.color.hover"), "hover: \"color.action.{variant}.fg-hover\"");
        assert_eq!(at("props.size.default"), "size: { values: [sm, md, lg], default: md }");
        assert_eq!(at("accessibility.contrast.1.on"), "- { part: focus-ring, on: color.surface.page, min: 3 }");
        assert_eq!(at("guidance.avoid.2"), "- Two primary buttons next to each other.");
        assert_eq!(at("missing"), "contract: 1");
        assert_eq!(line(BUTTON, ""), 1);
        assert_eq!(line("contract: 1\nname: chip\nsummary: \"A [chip\nparts: {root: [}\n", ""), 3, "the quote that never ends");
        assert_eq!(line("contract: 1\nname: chip\nparts: [a\nprops: {}\n", ""), 4);
        assert_eq!(line("", ""), 1);
    }
}
