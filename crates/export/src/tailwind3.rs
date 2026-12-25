//! Tailwind 3: the same variables as plain CSS, and a preset that puts classes on them. An app gets its own form of both.

use crate::css::{rules, variables};
use crate::tailwind::{Form, Own, Tailwind, Variable, Variables, parts};
use crate::{File, GENERATED};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use trueline_tokens::dtcg::Problem;
use trueline_tokens::resolver::Resolver;

pub fn files(resolver: &Resolver) -> Result<Vec<File>, Vec<Problem>> {
    let t = Tailwind::new(resolver)?;
    Ok(vec![
        File { path: "trueline.css".into(), text: variables(&t) },
        File { path: "trueline.preset.cjs".into(), text: preset(&t) },
    ])
}

/// Tailwind 4 namespaces and what Tailwind 3 calls them in `theme`.
const THEME: [(&str, &str); 17] = [
    ("--color-", "colors"),
    ("--font-", "fontFamily"),
    ("--font-weight-", "fontWeight"),
    ("--text-", "fontSize"),
    ("--tracking-", "letterSpacing"),
    ("--spacing-", "spacing"),
    ("--container-", "maxWidth"),
    ("--radius-", "borderRadius"),
    ("--border-width-", "borderWidth"),
    ("--outline-width-", "outlineWidth"),
    ("--shadow-", "boxShadow"),
    ("--opacity-", "opacity"),
    ("--blur-", "blur"),
    ("--transition-duration-", "transitionDuration"),
    ("--ease-", "transitionTimingFunction"),
    ("--z-index-", "zIndex"),
    ("--breakpoint-", "screens"),
];

/// The theme of Tailwind 3.4 itself, for every key in `THEME`.
pub static OWN: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/tailwind3.json")).expect("the bundled theme is valid"));

/// One name in a theme of Tailwind 3.
#[derive(Debug, Clone, PartialEq)]
pub struct Name {
    /// The keys that lead to it: `colors`, `primary`, `DEFAULT`.
    pub path: Vec<String>,
    /// The variable that Tailwind 4 has for it, such as `--color-primary`.
    pub variable: String,
    /// The end of the variable and its text. More than one for a text size, which can bring `--line-height` along.
    pub texts: Vec<(&'static str, String)>,
}

/// Every name in a theme that Trueline can give a value.
pub fn names(theme: &Value) -> Vec<Name> {
    fn add(key: &str, space: &str, path: &[&str], value: &Value, out: &mut Vec<Name>) {
        if let Some(group) = value.as_object().filter(|_| path.len() == 1 || key == "colors") {
            return group.iter().for_each(|(name, value)| add(key, space, &[path, &[name]].concat(), value, out));
        }
        let mut name = path[1..].to_vec();
        if key == "colors" && name.len() > 1 && name.last() == Some(&"DEFAULT") {
            name.pop();
        }
        // `rounded` and `shadow` have no name of their own in Tailwind 4.
        if let Some(texts) = texts(key, value).filter(|_| !name.is_empty() && !name.contains(&"DEFAULT")) {
            let path = path.iter().map(|p| (*p).to_string()).collect();
            out.push(Name { path, variable: format!("{space}{}", name.join("-")), texts });
        }
    }
    let mut out = Vec::new();
    for (space, key) in THEME {
        add(key, space, &[key], &theme[key], &mut out);
    }
    out
}

/// The value behind a name as CSS.
fn texts(key: &str, value: &Value) -> Option<Vec<(&'static str, String)>> {
    let one = |v: &Value| v.as_str().map(str::to_string).or_else(|| v.as_number().map(ToString::to_string));
    if let Some(text) = one(value) {
        return Some(vec![("", text)]);
    }
    let list = value.as_array()?;
    match key {
        "fontFamily" => Some(vec![("", list.iter().map(|v| v.as_str()).collect::<Option<Vec<_>>>()?.join(", "))]),
        "fontSize" => {
            let mut out = vec![("", one(list.first()?)?)];
            match list.get(1) {
                Some(Value::Object(more)) => {
                    for (field, value) in more {
                        let (_, end) = SIZE.iter().find(|(name, _)| name == field)?;
                        out.push((end, one(value)?));
                    }
                }
                Some(line) => out.push(("--line-height", one(line)?)),
                None => {}
            }
            Some(out)
        }
        _ => None,
    }
}

/// What a text size can bring along, and the end of the variable that Tailwind 4 has for it.
const SIZE: [(&str, &str); 3] = [("lineHeight", "--line-height"), ("letterSpacing", "--letter-spacing"), ("fontWeight", "--font-weight")];

const HELPERS: &str = r#"// Add it to `presets` in the Tailwind config, and import trueline.css in the app. Needs Tailwind 3.4.1 or later.

// `bg-primary/50` gives the share as 0.5, and `bg-primary/[50%]` as 50%.
const color = (name) => ({ opacityValue }) => {
  if (opacityValue === undefined) return `var(${name})`;
  const share = String(opacityValue).endsWith("%") ? opacityValue : `calc(${opacityValue} * 100%)`;
  return `color-mix(in oklab, var(${name}) ${share}, transparent)`;
};

const text = (name) => [
  `var(${name})`,
  {
    lineHeight: `var(${name}--line-height)`,
    letterSpacing: `var(${name}--letter-spacing)`,
    fontWeight: `var(${name}--font-weight)`,
  },
];
"#;

const CONFIG: &str = "/** @type {Partial<import(\"tailwindcss\").Config>} */\nmodule.exports = {\n";

const STEPS: &str = "// Tailwind's own steps, such as `p-4`, follow the base unit.
const steps = [
  0.5, 1, 1.5, 2, 2.5, 3, 3.5, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14, 16, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64, 72, 80, 96,
];

";

fn preset(t: &Tailwind) -> String {
    let mut spaces: BTreeMap<&str, Vec<(String, String)>> = BTreeMap::new();
    for (name, v) in &t.base {
        let Some((space, key)) = v.class(name) else { continue };
        let value = match space {
            "--color-" => format!("color(\"{name}\")"),
            "--text-" => format!("text(\"{name}\")"),
            _ => format!("\"var({name})\""),
        };
        spaces.entry(space).or_default().push((key, value));
    }
    let scale = t.base.contains_key("--spacing");
    let mut out = format!("// {GENERATED}\n{HELPERS}\n");
    if scale {
        out += STEPS;
    }
    out += CONFIG;
    out += &dark_mode(t);
    // Media queries cannot read variables, so these are written out, with the smallest first.
    out += "  theme: {\n    screens: {\n";
    for (name, size) in screens(&t.base) {
        out += &format!("      {name:?}: {size:?},\n");
    }
    out += "    },\n    extend: {\n";
    for (space, key) in THEME.iter().filter(|(_, key)| *key != "screens") {
        let Some(items) = spaces.get(space) else { continue };
        out += &format!("      {key}: {{\n");
        if *space == "--spacing-" && scale {
            out += "        ...Object.fromEntries(steps.map((n) => [n, `calc(var(--spacing) * ${n})`])),\n";
        }
        for (name, value) in items {
            out += &format!("        {name:?}: {value},\n");
        }
        out += "      },\n";
    }
    out + "    },\n  },\n" + &plugins(t, &|style| format!("var({style})"))
}

/// What switches `dark:` on. Tailwind 3 takes one selector here, or follows the system.
fn dark_mode(t: &Tailwind) -> String {
    let Some(dark) = t.blocks.iter().find(|b| b.context == "dark").filter(|_| !t.own.keep.contains(DARK_MODE)) else { return String::new() };
    match dark.triggers.iter().map(|t| parts(t)).find(|(media, _)| media.is_none()) {
        None => "  darkMode: \"media\",\n".into(),
        Some((_, more)) if more.contains(',') => format!("  darkMode: [\"selector\", {:?}],\n", format!(":is({more})")),
        Some((_, one)) => format!("  darkMode: [\"selector\", {one:?}],\n"),
    }
}

/// Classes that Tailwind 3 has no place for in its theme. `font` gives the font of a text style.
fn plugins(t: &Tailwind, font: &dyn Fn(&str) -> String) -> String {
    let mut out = "  plugins: [\n    ({ addUtilities }) =>\n      addUtilities({\n".to_string();
    for name in t.base.keys().filter_map(|n| n.strip_prefix("--transition-").filter(|n| !n.starts_with("duration-"))) {
        out += &format!(
            "        \".transition-{name}\": {{\n          transition: \"var(--transition-{name})\",\n          \
transitionProperty: \"{}\",\n        }},\n",
            moves(name)
        );
    }
    // The size cannot bring a font with it in Tailwind 3. `:where` lets font-mono win.
    for name in t.base.keys().filter_map(|n| n.strip_prefix("--")?.strip_suffix("--font-family")) {
        out += &format!("        \":where(.{name})\": {{ fontFamily: {} }},\n", json!(font(&format!("--{name}--font-family"))));
    }
    out + "      }),\n  ],\n};\n"
}

/// The properties a transition is for, the same as in the Tailwind 4 stylesheet.
fn moves(name: &str) -> &'static str {
    match name {
        "control" => "color, background-color, border-color, outline-color, box-shadow, opacity",
        _ => "opacity, transform, translate, scale",
    }
}

/// Tailwind's own screen sizes, with the ones from the tokens over them.
fn screens(base: &Variables) -> Vec<(String, String)> {
    let own = [("sm", "40rem"), ("md", "48rem"), ("lg", "64rem"), ("xl", "80rem"), ("2xl", "96rem")];
    let mut all: BTreeMap<String, String> = own.map(|(n, v)| (n.into(), v.into())).into();
    let tokens = base.iter().filter_map(|(name, v)| Some((name.strip_prefix("--breakpoint-")?, v)));
    all.extend(tokens.map(|(name, v)| (name.to_string(), v.literal.clone())));
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_by(|a, b| px(&a.1).total_cmp(&px(&b.1)));
    all
}

fn px(size: &str) -> f64 {
    let rem: Option<f64> = size.strip_suffix("rem").and_then(|n| n.parse().ok());
    rem.map_or_else(|| size.trim_end_matches("px").parse().unwrap_or(0.0), |n| n * 16.0)
}

/// What an app on Tailwind 3 gets.
pub struct App {
    /// For inside its own stylesheet. A file of its own would have to come before Tailwind's styles, and lose to them.
    /// It has no `@layer` around it: in one, Tailwind drops `.dark` when no file says `dark`, so the app decides that.
    pub section: String,
    pub preset: String,
    /// `cn()`
    pub helper: String,
}

/// Stands for what `dark:` does, in the list of things that an app goes on deciding itself.
pub const DARK_MODE: &str = "darkMode";

/// Everything that is written for an app on Tailwind 3 and that it can keep.
pub fn kept(t: &Tailwind) -> BTreeSet<String> {
    let dark = (!dark_mode(t).is_empty()).then(|| DARK_MODE.to_string());
    t.base.keys().cloned().chain(dark).collect()
}

/// The classes that the tokens have, as the variables that Tailwind 4 has for them. Screens are left out: a config with a
/// list of its own decides about all of them.
pub fn classes(t: &Tailwind) -> BTreeSet<String> {
    let all = t.base.iter().filter_map(|(name, v)| v.class(name)).filter(|(space, _)| *space != "--breakpoint-");
    all.map(|(space, name)| format!("{space}{name}")).collect()
}

/// `merge` is the version of tailwind-merge that the app has.
pub fn app(resolver: &Resolver, own: &Own, merge: Option<u32>) -> Result<App, Vec<Problem>> {
    let mut t = Tailwind { own: own.clone(), ..Tailwind::three(resolver)? };
    Ok(App { section: section(&mut t), preset: app_preset(&t), helper: t.helper_for(merge.unwrap_or(2)) })
}

/// The part of the app's stylesheet that is generated.
pub fn section(t: &mut Tailwind) -> String {
    // Tailwind 3 has no such variable. Code that was copied from an app on Tailwind 4 can ask for it.
    if t.base.get("--spacing").is_some_and(|v| v.literal == "0.25rem") && changes(t, "--spacing").next().is_none() {
        t.base.remove("--spacing");
    }
    format!("/* {} */\n{}", GENERATED.replace("this file", "this part"), rules(t))
}

/// What a colour is in the config. In most apps the same text as before, so the classes and the plugins that read it
/// stay the same too.
fn color(t: &Tailwind, name: &str, v: &Variable) -> String {
    let translucent = || changes(t, name).chain([v]).any(|v| v.literal.contains('/'));
    match v.color {
        Some(Form::Whole) | None => format!("var({name})"),
        // `hsl()` takes one opacity, and the variable has it already.
        _ if translucent() => format!("color-mix(in srgb, hsl(var({name})) calc(<alpha-value> * 100%), transparent)"),
        Some(Form::Numbers) => format!("hsl(var({name}))"),
        Some(Form::Opacity) => format!("hsl(var({name}) / <alpha-value>)"),
    }
}

/// The text of a class value without its place for an opacity: `hsl(var(--primary) / <alpha-value>)` is `hsl(var(--primary))`.
pub fn bare(text: &str) -> String {
    let mixed = text.strip_prefix("color-mix(in srgb, ").and_then(|t| t.strip_suffix(" calc(<alpha-value> * 100%), transparent)"));
    let text = mixed.unwrap_or(text).trim();
    match text.split_once("<alpha-value>") {
        Some((start, end)) => format!("{}{}", start.trim_end().trim_end_matches(['/', ',']).trim_end(), end.trim_start()),
        None => text.to_string(),
    }
}

fn changes<'t>(t: &'t Tailwind, name: &str) -> impl Iterator<Item = &'t Variable> {
    t.blocks.iter().filter_map(move |b| b.changes.get(name))
}

/// Colours in the groups that shadcn has: `primary` with `DEFAULT` and `foreground`, and `chart` with its numbers.
fn grouped(colors: Vec<(String, Value)>) -> Value {
    let names: BTreeSet<String> = colors.iter().map(|(name, _)| name.clone()).collect();
    let is_group = |name: &str| {
        let after = |n: &String| n.strip_prefix(name)?.strip_prefix('-').map(str::to_string);
        let member = |rest: String| rest.chars().all(|c| c.is_ascii_digit()) || rest == "foreground" && names.contains(name);
        // A text in the place of Tailwind's own `red` would remove `red-500`.
        OWN["colors"][name].is_object() || names.iter().filter_map(after).any(member)
    };
    let mut out = json!({});
    for (name, value) in colors {
        match name.match_indices('-').map(|(i, _)| &name[..i]).find(|start| is_group(start)) {
            Some(group) => out[group][&name[group.len() + 1..]] = value,
            None if is_group(&name) => out[&name]["DEFAULT"] = value,
            None => out[&name] = value,
        }
    }
    out
}

/// The theme of the preset, without what Tailwind has itself.
fn app_theme(t: &Tailwind) -> Map<String, Value> {
    let own: BTreeMap<String, Vec<(&str, String)>> = names(&OWN).into_iter().map(|n| (n.variable, n.texts)).collect();
    let mut spaces: BTreeMap<&str, Vec<(String, Value)>> = BTreeMap::new();
    for (name, v) in &t.base {
        let Some((space, key)) = v.class(name) else { continue };
        // Of a text size, everything that it brings along.
        let parts = SIZE.iter().filter(|_| space == "--text-").map(|(field, end)| (*field, *end, format!("{name}{end}")));
        let parts: Vec<_> = parts.filter_map(|(field, end, name)| Some((field, end, t.base.get(&name)?, name))).collect();
        let texts: Vec<(&str, String)> = [("", v.literal.clone())].into_iter().chain(parts.iter().map(|(_, end, v, _)| (*end, v.literal.clone()))).collect();
        let fixed = [name].into_iter().chain(parts.iter().map(|(.., name)| name)).all(|name| changes(t, name).next().is_none());
        let is_own = own.get(&format!("{space}{key}")) == Some(&texts);
        let value = match space {
            "--breakpoint-" => continue,
            "--color-" => json!(color(t, name, v)),
            _ if fixed && is_own => continue,
            "--text-" if !parts.is_empty() => {
                let more: Map<String, Value> = parts.iter().map(|(field, .., name)| ((*field).to_string(), json!(format!("var({name})")))).collect();
                json!([format!("var({name})"), more])
            }
            _ => json!(font(t, name)),
        };
        spaces.entry(space).or_default().push((key, value));
    }
    let mut out = Map::new();
    for (space, key) in THEME {
        match spaces.remove(space) {
            Some(names) if space == "--color-" => _ = out.insert(key.into(), grouped(names)),
            Some(names) => _ = out.insert(key.into(), names.into_iter().collect::<Map<_, _>>().into()),
            None => {}
        }
    }
    out
}

/// The text for a name that is not a colour. A font that the app sets with its own variable is written out, because
/// that variable can be set lower on the page than `:root`, where ours are.
fn font(t: &Tailwind, name: &str) -> String {
    match t.base.get(name) {
        Some(v) if v.literal.contains("var(") && changes(t, name).next().is_none() => v.literal.clone(),
        _ => format!("var({name})"),
    }
}

/// `DEFAULT` first, then numbers, then words.
fn order(name: &str) -> (bool, u32, &str) {
    (name != "DEFAULT", name.parse().unwrap_or(u32::MAX), name)
}

/// A value as JavaScript. Names get quotes only when they need them.
fn js(value: &Value, depth: usize) -> String {
    let key = |name: &str| {
        let word = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !name.starts_with(|c: char| c.is_ascii_digit());
        let number = name.parse::<u32>().is_ok_and(|n| n.to_string() == name);
        if word || number { name.to_string() } else { json!(name).to_string() }
    };
    match value {
        Value::Object(group) => {
            let mut names: Vec<&String> = group.keys().collect();
            names.sort_by_key(|n| order(n));
            let pad = "  ".repeat(depth + 1);
            let lines: String = names.into_iter().map(|n| format!("{pad}{}: {},\n", key(n), js(&group[n], depth + 1))).collect();
            format!("{{\n{lines}{}}}", "  ".repeat(depth))
        }
        Value::Array(list) => {
            let item = |v: &Value| match v {
                Value::Object(group) => format!("{{ {} }}", group.iter().map(|(k, v)| format!("{}: {v}", key(k))).collect::<Vec<_>>().join(", ")),
                other => other.to_string(),
            };
            format!("[{}]", list.iter().map(item).collect::<Vec<_>>().join(", "))
        }
        other => other.to_string(),
    }
}

/// The preset of an app. `p-4` and `md:` are Tailwind's own as long as the tokens say the same.
fn app_preset(t: &Tailwind) -> String {
    let mut extend = app_theme(t);
    let mut theme = json!({});
    // Media queries cannot read variables. Tailwind 3 has its own sizes in px, and does not compare px with rem.
    let own: BTreeMap<&str, f64> = OWN["screens"].as_object().into_iter().flatten().filter_map(|(n, v)| Some((n.as_str(), px(v.as_str()?)))).collect();
    let mut sizes = own.clone();
    sizes.extend(t.base.iter().filter_map(|(n, v)| Some((n.strip_prefix("--breakpoint-")?, px(&v.literal)))));
    if sizes.len() > own.len() {
        // The order decides which size wins, so a new one needs all the others around it.
        let mut all: Vec<_> = sizes.into_iter().collect();
        all.sort_by(|a, b| a.1.total_cmp(&b.1));
        theme["screens"] = all.into_iter().map(|(n, size)| json!([n, format!("{size}px")])).collect();
    } else {
        let changed = sizes.into_iter().filter(|(name, size)| own[name] != *size);
        let changed: Map<String, Value> = changed.map(|(name, size)| (name.to_string(), json!(format!("{size}px")))).collect();
        if !changed.is_empty() {
            extend.insert("screens".into(), changed.into());
        }
    }
    let mut out = format!("// {GENERATED}\n// What the config has in `theme.extend` wins from this.\n\n");
    let scale = t.base.contains_key("--spacing");
    if scale {
        out += STEPS;
    }
    out += CONFIG;
    out += &dark_mode(t);
    out += "  theme: {\n";
    if let Some(all) = theme["screens"].as_array() {
        let lines = all.iter().map(|s| format!("      {}: {},\n", s[0], s[1])).collect::<String>();
        out += &format!("    screens: {{\n{lines}    }},\n");
    }
    out += "    extend: {\n";
    if scale {
        extend.entry("spacing").or_insert(json!({}));
    }
    for (key, names) in &extend {
        let mut names = js(names, 3);
        if key == "spacing" && scale {
            names.insert_str(2, "        ...Object.fromEntries(steps.map((n) => [n, `calc(var(--spacing) * ${n})`])),\n");
        }
        out += &format!("      {key}: {names},\n");
    }
    out + "    },\n  },\n" + &plugins(t, &|style| font(t, style))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults;
    use serde_json::json;

    fn resolver() -> (Value, impl Fn(&str) -> Result<Value, String>) {
        (defaults::file("tokens.resolver.json"), |f: &str| Ok(defaults::file(f)))
    }

    fn defaults() -> Tailwind {
        let (doc, read) = resolver();
        Tailwind::new(&Resolver::new(&doc, read).ok().unwrap()).unwrap_or_else(|p| panic!("{p:#?}"))
    }

    /// What an app gets for a design with these tokens, and with these in the dark.
    fn small(tokens: &Value, dark: &Value) -> App {
        let doc = json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [tokens] } },
            "modifiers": { "theme": { "contexts": { "light": [], "dark": [dark] }, "default": "light" } },
            "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }],
        });
        app(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap(), &Own::default(), None).unwrap_or_else(|p| panic!("{p:#?}"))
    }

    fn color(css: &str, form: Option<&str>) -> Value {
        let token = json!({ "$type": "color", "$value": trueline_tokens::Color::parse_css(css).unwrap().to_token() });
        form.map_or(token.clone(), |form| json!({ "$type": "color", "$value": token["$value"], "$extensions": { "dev.strictnull.trueline": { "form": form } } }))
    }

    fn size(value: f64, unit: &str) -> Value {
        json!({ "$type": "dimension", "$value": { "value": value, "unit": unit } })
    }

    #[test]
    fn every_class_of_tailwind_4_is_in_the_preset() {
        let t = defaults();
        let js = preset(&t);
        for (space, names) in t.class_names() {
            assert!(space == "--breakpoint-" || THEME.iter().any(|(s, _)| *s == space), "{space} has no place in the preset");
            for name in names {
                assert!(js.contains(&format!("        {name:?}: ")) || js.contains(&format!("      {name:?}: ")), "{space}{name}");
            }
        }
        for want in [
            "\"primary\": color(\"--primary\")",
            "\"label-md\": text(\"--text-label-md\")",
            "darkMode: [\"selector\", \".dark\"]",
            "\":where(.text-code-md)\": {",
        ] {
            assert!(js.contains(want), "missing: {want}\n{js}");
        }
    }

    #[test]
    fn an_app_has_every_class_of_tailwind_4_too() {
        let (doc, read) = resolver();
        let t = Tailwind::three(&Resolver::new(&doc, read).ok().unwrap()).unwrap_or_else(|p| panic!("{p:#?}"));
        let mut theme = OWN.clone();
        for (key, group) in app_theme(&t) {
            theme[&key].as_object_mut().unwrap().extend(group.as_object().unwrap().clone());
        }
        let known: BTreeSet<String> = names(&theme).into_iter().map(|n| n.variable).collect();
        for (space, names) in t.class_names() {
            for name in names {
                assert!(known.contains(&format!("{space}{name}")), "{space}{name}");
            }
        }
        // What Tailwind has itself stays Tailwind's.
        let ours = app_theme(&t);
        assert!(ours["colors"]["white"].is_null() && ours["fontWeight"]["bold"].is_null() && ours["borderRadius"]["full"].is_null(), "{ours:#?}");
    }

    #[test]
    fn colours_keep_the_form_that_an_app_gave_them() {
        let light = json!({ "custom": {
            "ink": color("20 14.3% 4.1%", None),
            "ink-pale": json!({ "$type": "color", "$value": "{custom.ink}" }),
            "brand": color("#f97316", Some("opacity")),
            "brand-foreground": color("#ffffff", None),
            "line": color("#f97316", Some("whole")),
            "line-pale": json!({ "$type": "color", "$value": "{custom.line}", "$extensions": { "dev.strictnull.trueline": { "form": "whole" } } }),
            "veil": color("0 0% 0% / 0.5", None),
            "haze": color("0 0% 100%", None),
        } });
        let dark = json!({ "custom": { "ink": color("60 9.1% 97.8%", None), "haze": color("0 0% 100% / 0.2", None) } });
        let app = small(&light, &dark);
        for want in [
            "  --ink: 20 14.3% 4.1%;\n", "  --ink-pale: var(--ink);\n", "  --brand: 24.6 95% 53.1%;\n", "  --line: #f97316;\n",
            "  --line-pale: var(--line);\n", "  --veil: 0 0% 0% / 0.5;\n", "\n.dark {\n  --haze: 0 0% 100% / 0.2;\n  --ink: 60 9.1% 97.8%;\n  --ink-pale: var(--ink);\n}",
        ] {
            assert!(app.section.contains(want), "{want}\n{}", app.section);
        }
        for want in [
            "        ink: \"hsl(var(--ink))\",\n        \"ink-pale\": \"hsl(var(--ink-pale))\",\n",
            "        brand: {\n          DEFAULT: \"hsl(var(--brand) / <alpha-value>)\",\n          foreground: \"hsl(var(--brand-foreground))\",\n",
            "        line: \"var(--line)\",\n        \"line-pale\": \"var(--line-pale)\",\n",
            "        veil: \"color-mix(in srgb, hsl(var(--veil)) calc(<alpha-value> * 100%), transparent)\",\n",
            "        haze: \"color-mix(in srgb, hsl(var(--haze)) calc(<alpha-value> * 100%), transparent)\",\n",
        ] {
            assert!(app.preset.contains(want), "{want}\n{}", app.preset);
        }
    }

    #[test]
    fn a_name_of_tailwind_itself_is_there_only_when_it_has_another_value() {
        let fonts = json!({ "$type": "fontFamily", "$value": ["var(--font-inter)", "sans-serif"] });
        let own = json!({ "custom": {
            "radius-md": size(0.375, "rem"), "radius-lg": size(10.0, "px"), "radius-xl": size(0.75, "rem"),
            "breakpoint-md": size(768.0, "px"), "breakpoint-lg": size(60.0, "rem"), "spacing": size(0.25, "rem"),
            "font-sans": fonts, "color-red-500": color("#ff0000", None),
        } });
        let app = small(&own, &json!({ "custom": { "radius-xl": size(0.0, "px") } }));
        // `radius-xl` has another value in the dark, so its class needs the variable.
        assert!(app.preset.contains("      borderRadius: {\n        lg: \"var(--radius-lg)\",\n        xl: \"var(--radius-xl)\",\n      },\n"), "{}", app.preset);
        assert!(app.preset.contains("      screens: {\n        lg: \"960px\",\n      },\n") && !app.preset.contains("spacing"), "{}", app.preset);
        assert!(app.preset.contains("        red: {\n          500: \"hsl(var(--color-red-500))\",\n        },\n"), "red-600 stays: {}", app.preset);
        // The font of the page can be set below `:root`, so its class reads it there.
        assert!(app.preset.contains("        sans: \"var(--font-inter), sans-serif\",\n"), "{}", app.preset);
        assert!(!app.section.contains("--spacing") && app.section.contains("  --radius-md: 0.375rem;\n"), "{}", app.section);

        // A new screen has to come at its own place between the others.
        let more = small(&json!({ "custom": { "breakpoint-xs": size(480.0, "px"), "spacing": size(0.3, "rem") } }), &json!({}));
        assert!(more.preset.contains("  theme: {\n    screens: {\n      \"xs\": \"480px\",\n      \"sm\": \"640px\",\n      \"md\": \"768px\",\n"), "{}", more.preset);
        assert!(more.preset.contains("[n, `calc(var(--spacing) * ${n})`]") && more.section.contains("  --spacing: 0.3rem;\n"), "{}", more.preset);
    }

    #[test]
    fn the_class_helper_is_for_the_tailwind_merge_that_is_there() {
        let (doc, read) = resolver();
        let r = Resolver::new(&doc, read).ok().unwrap();
        let helper = |merge: Option<u32>| app(&r, &Own::default(), merge).ok().unwrap().helper;
        // Marked as pure, because an app that shares this file with other helpers may not use `cn`, and a bundler keeps every other call.
        let (two, three) = ("const merge = /* @__PURE__ */ extendTailwindMerge<string, string>({", "const merge = /* @__PURE__ */ extendTailwindMerge({");
        assert!(helper(None).contains(two) && helper(Some(2)).contains(two) && helper(Some(3)).contains(three));
        for want in ["      borderRadius: [\"card\",", "      \"font-size\": [{ \"text\": [\"body-lg\",", "      \"z\": [{ \"z\": ["] {
            assert!(helper(None).contains(want), "{want}");
        }
        for want in ["      radius: [\"card\",", "      text: [\"body-lg\","] {
            assert!(helper(Some(3)).contains(want), "{want}");
        }
    }

    #[test]
    fn what_the_app_keeps_is_not_written() {
        let light = json!({ "custom": { "ink": color("20 14.3% 4.1%", None), "line": color("0 0% 90%", None) } });
        let dark = json!({ "custom": { "ink": color("60 9.1% 97.8%", None) } });
        let doc = json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [light] } },
            "modifiers": { "theme": { "contexts": { "light": [], "dark": [dark] }, "default": "light" } },
            "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }],
        });
        let r = Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap();
        let all = kept(&Tailwind::three(&r).ok().unwrap());
        assert!(["--ink", "--line", DARK_MODE].iter().all(|n| all.contains(*n)) && !all.contains("--color-ink"), "{all:?}");
        let own = Own { keep: ["--ink".to_string(), DARK_MODE.into()].into(), ..Own::default() };
        let now = app(&r, &own, None).ok().unwrap();
        assert!(!now.section.contains("--ink") && now.section.contains("  --line: 0 0% 90%;\n"), "{}", now.section);
        assert!(now.preset.contains("        ink: \"hsl(var(--ink))\",\n") && !now.preset.contains(DARK_MODE), "{}", now.preset);
        assert!(app(&r, &Own::default(), None).ok().unwrap().preset.contains("  darkMode: [\"selector\", \".dark\"],\n"));
    }

    #[test]
    fn the_text_of_a_class_without_its_opacity() {
        for (text, want) in [
            ("hsl(var(--a))", "hsl(var(--a))"),
            ("hsl(var(--a) / <alpha-value>)", "hsl(var(--a))"),
            ("rgba(var(--a), <alpha-value>)", "rgba(var(--a))"),
            ("color-mix(in srgb, hsl(var(--a)) calc(<alpha-value> * 100%), transparent)", "hsl(var(--a))"),
            ("0 1px 2px hsl(var(--a) / 0.4)", "0 1px 2px hsl(var(--a) / 0.4)"),
        ] {
            assert_eq!(bare(text), want);
        }
    }

    #[test]
    fn transitions_match_the_tailwind_4_stylesheet() {
        let t = defaults();
        let (css, js) = (t.stylesheet(), preset(&t));
        for name in ["control", "overlay"] {
            assert!(css.contains(&format!("transition: var(--transition-{name});\n  transition-property: {};", moves(name))));
            assert!(js.contains(&format!("\".transition-{name}\"")));
        }
    }

    #[test]
    fn screens_are_sorted_and_written_out() {
        let size = |n: f64, unit: &str| json!({ "$value": { "value": n, "unit": unit } });
        let doc = json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [{ "breakpoint": { "$type": "dimension", "xs": size(480.0, "px"), "md": size(50.0, "rem") } }] } },
            "resolutionOrder": [{ "$ref": "#/sets/s" }],
        });
        let r = Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap();
        let all = screens(&Tailwind::new(&r).ok().unwrap().base);
        let names: Vec<&str> = all.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["xs", "sm", "md", "lg", "xl", "2xl"]);
        assert_eq!(all[2].1, "50rem");
    }
}
