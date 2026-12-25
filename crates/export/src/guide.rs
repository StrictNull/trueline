//! The guide that agents and people read: DESIGN.md, the section in AGENTS.md and the skill.

use crate::GENERATED;
use crate::tailwind::number;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fmt::Write;
use trueline_tokens::dtcg::{Problem, Token, Tokens, on_one_line};
use trueline_tokens::names::{NAMESPACES, css_variable, is_private, namespace, theme_variable};
use trueline_tokens::resolver::Resolver;
use trueline_tokens::{Color, EXTENSION};

const SECTION: &str = include_str!("../../../templates/agents/section.md");
const SKILL: &str = include_str!("../../../templates/agents/skill.md");
const RULES: &str = include_str!("../../../templates/agents/rules.md");

/// The words for one version of Tailwind. A line that starts with `{{3}}` or `{{4}}` is only for that one, and the steps
/// that stay are counted again.
fn only(text: &str, tailwind: u32) -> String {
    let mut step = 0;
    let line = |line: &str| {
        let line = match line.strip_prefix("{{").and_then(|l| l.split_once("}}")) {
            Some((version, rest)) if version.parse::<u32>().is_ok() => (version == tailwind.to_string()).then_some(rest)?,
            _ => line,
        };
        let rest = line.trim_start_matches(|c: char| c.is_ascii_digit()).strip_prefix(". ").filter(|r| r.len() + 2 < line.len());
        step = if rest.is_some() { step + 1 } else { 0 };
        Some(rest.map_or_else(|| format!("{line}\n"), |rest| format!("{step}. {rest}\n")))
    };
    text.lines().filter_map(line).collect()
}

/// What every component has to do, whatever it is.
pub fn rules(tokens: &Tokens, tailwind: u32) -> String {
    with_own_names(&only(RULES, tailwind), tokens)
}

/// A text with the classes of this project, where a token can have another name than usual.
fn with_own_names(text: &str, tokens: &Tokens) -> String {
    let own = |(path, t): (&String, &Token)| {
        let usual = class(path, &Token { extensions: Value::Null, ..t.clone() })?;
        Some((usual, class(path, t)?)).filter(|(usual, own)| usual != own)
    };
    let names: BTreeMap<String, String> = tokens.tokens.iter().filter_map(own).collect();
    let in_name = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let part = |part: &str| {
        let word = part.trim_end_matches(|c| !in_name(c));
        names.get(word).map_or_else(|| part.to_string(), |own| format!("{own}{}", &part[word.len()..]))
    };
    text.split_inclusive(|c| !in_name(c)).map(part).collect()
}

fn default_tokens(resolver: &Resolver) -> Result<Tokens, Vec<Problem>> {
    resolver.usable(&resolver.inputs()[0])
}

/// The part of a class after its prefix: `primary-hover`, `label-md`, `control-md`.
pub fn name(path: &str, token: &Token) -> Option<String> {
    if token.extensions[EXTENSION]["tailwind"] == "none" {
        return None;
    }
    let variable = theme_variable(&css_variable(path, &token.extensions), &token.kind);
    if token.kind == "transition" {
        return variable.strip_prefix("--transition-").map(str::to_string);
    }
    Some(namespace(&variable)?.1.to_string())
}

/// The class a token is meant for: `bg-primary`, `text-primary-foreground`, `h-control-md`.
pub fn class(path: &str, token: &Token) -> Option<String> {
    let parts: Vec<&str> = path.split('.').collect();
    let prefix = match (parts[0], *parts.get(1)?, *parts.last()?) {
        ("breakpoint", ..) => return None,
        ("color", "text", _) | ("color", _, "fg" | "fg-hover" | "on-solid" | "primary-fg" | "accent-fg") => "text",
        ("color", "border", _) | ("color", _, "border" | "grid" | "axis") => "border",
        ("color", "focus", _) | ("color", _, "ring") => "outline",
        ("type", ..) => "text",
        ("font", ..) => "font",
        ("space", "inset" | "gutter" | "section", _) => "p",
        ("space", ..) => "gap",
        ("size", "icon", _) => "size",
        ("size", "container", _) => "max-w",
        ("size", "target", _) => "min-h",
        ("size", ..) => "h",
        ("radius", ..) => "rounded",
        ("border", _, "focus") => "outline",
        ("border", ..) => "border",
        ("motion", "duration", _) => "duration",
        ("motion", "easing", _) => "ease",
        ("motion", ..) => "transition",
        ("layer", ..) => "z",
        ("tracking" | "shadow" | "opacity" | "blur", ..) => parts[0],
        _ if token.kind == "color" => "bg",
        // Added by the project, so only the start of its name says what it is for.
        _ => {
            let start = namespace(&css_variable(path, &token.extensions))?.0;
            NAMESPACES.iter().find(|(space, _)| *space == start)?.1.split(", ").next()?.strip_suffix('-')?
        }
    };
    // `--text-hero--line-height` goes with the class `text-hero`, and has none of its own. Of `--z-index--1` it is `-z-1` in
    // Tailwind 3 and `z--1` in 4, and the variable is right for both.
    let name = name(path, token).filter(|n| !n.contains("--") && !n.starts_with('-'))?;
    Some(format!("{prefix}-{name}"))
}

/// Which tokens belong together: heading, start of the path, end of the path.
const GROUPS: [(&str, &str, &str); 37] = [
    ("Surface", "color.surface.", ""),
    ("Text colour", "color.text.", ""),
    ("Action", "color.action.", ".bg"),
    ("Text on an action", "color.action.", ".fg"),
    ("Action, on `hover:`", "color.action.", ".bg-hover"),
    ("Action, on `active:`", "color.action.", ".bg-pressed"),
    ("Everything on those two", "color.action.", ".fg-hover"),
    ("Edge of an action", "color.action.", ".border"),
    ("Status, tinted", "color.status.", ".bg"),
    ("Text on tinted status or on the page", "color.status.", ".fg"),
    ("Edge of tinted status, where the app gives it one", "color.status.", ".border"),
    ("Status, strong, also as `border-`", "color.status.", ".solid"),
    ("Text on strong status", "color.status.", ".on-solid"),
    ("Line, where `border-input` is the edge of a control", "color.border.", ""),
    ("Mark of what is chosen, also as `border-`, and of progress", "color.marker", ""),
    ("Focus and selected text", "color.focus.", ""),
    ("Focus and selected text", "color.selection.", ""),
    ("Sidebar", "color.sidebar.", ""),
    ("Chart, in this order", "color.chart.", ""),
    ("Added by this project, colours also as `text-` and `border-`", "custom.", ""),
    ("Added by this project, colours also as `text-` and `border-`", "color.", ""),
    ("Text style, which sets size, weight and line height", "type.", ""),
    ("Font, which a text style already sets", "font.", ""),
    ("Font, which a text style already sets", "tracking.", ""),
    ("Height of a control, smallest target", "size.control.", ""),
    ("Height of a control, smallest target", "size.target.", ""),
    ("Icon", "size.icon.", ""),
    ("Padding, also as `px-` and `py-`", "space.inset.", ""),
    ("Padding, also as `px-` and `py-`", "space.gutter", ""),
    ("Padding, also as `px-` and `py-`", "space.section", ""),
    ("Space between things, `stack` down and `inline` across", "space.", ""),
    ("Width", "size.container.", ""),
    ("Added by this project, colours also as `text-` and `border-`", "size.", ""),
    ("Corner and line width", "radius.", ""),
    ("Corner and line width", "border.width.", ""),
    ("Shadow, blur, opacity and layer", "", ""),
    ("Motion", "motion.", ""),
];

/// `h-control-{lg,md}`, so a long list stays short.
fn braces(classes: &[String]) -> String {
    let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
    for class in classes {
        // `max-w-form` and `min-h-target-touch` have two parts before the name.
        let at = ["max-w-", "min-h-"].iter().find(|p| class.starts_with(**p)).map_or_else(|| class.find('-').unwrap_or(0) + 1, |p| p.len());
        let (prefix, name) = class.split_at(at);
        match groups.iter_mut().find(|(p, _)| *p == prefix) {
            Some((_, names)) => names.push(name),
            None => groups.push((prefix, vec![name])),
        }
    }
    let show = |(prefix, names): &(&str, Vec<&str>)| {
        let first = names[0].split_once('-').map(|(f, _)| format!("{f}-")).filter(|f| names.iter().all(|n| n.starts_with(f.as_str()))).unwrap_or_default();
        let names: Vec<&str> = names.iter().map(|n| &n[first.len()..]).collect();
        if names.len() == 1 { format!("`{prefix}{first}{}`", names[0]) } else { format!("`{prefix}{first}{{{}}}`", names.join(",")) }
    };
    groups.iter().map(show).collect::<Vec<_>>().join(" ")
}

/// Every class for a token, as a table with one row per purpose.
pub fn classes(tokens: &Tokens) -> String {
    let mut left: Vec<(&str, String)> =
        tokens.tokens.iter().filter(|(p, _)| !is_private(p)).filter_map(|(p, t)| Some((p.as_str(), class(p, t)?))).collect();
    // These are padding at the edge of a page, and a gap between columns and sections.
    let gaps = ["space.gutter", "space.section"].into_iter().filter_map(|path| name(path, tokens.tokens.get(path)?));
    left.extend(gaps.map(|name| ("space.stack", format!("gap-{name}"))));
    let mut rows: Vec<(&str, Vec<String>)> = Vec::new();
    // The row without a path takes what no other row wants, so it is filled last.
    let (rest, groups): (Vec<_>, Vec<_>) = GROUPS.iter().partition(|(_, start, _)| start.is_empty());
    for &(title, start, end) in groups.into_iter().chain(rest) {
        // Without a dot at the end it is one token, and `space.gutter-wide` is another one.
        let is_in = |p: &str| p.strip_prefix(start).is_some_and(|rest| start.is_empty() || start.ends_with('.') || rest.is_empty() || rest.starts_with('.'));
        let (found, others): (Vec<_>, Vec<_>) = left.into_iter().partition(|(p, _)| is_in(p) && p.ends_with(end));
        left = others;
        let found = found.into_iter().map(|(_, class)| class);
        match rows.iter_mut().find(|(t, _)| t == &title) {
            Some((_, classes)) => classes.extend(found),
            None => rows.push((title, found.collect())),
        }
    }
    let mut out = "| For | Classes |\n|---|---|\n".to_string();
    for (title, classes) in rows.iter().filter(|(_, c)| !c.is_empty()) {
        _ = writeln!(out, "| {} | {} |", with_own_names(title, tokens), braces(classes));
    }
    out
}

/// The section in AGENTS.md, without its markers. `tailwind` is the version that the app uses.
pub fn agents_section(resolver: &Resolver, tailwind: u32) -> Result<String, Vec<Problem>> {
    let tokens = default_tokens(resolver)?;
    let (color, size) = examples(&tokens);
    let text = only(SECTION, tailwind).replace("{{color}}", color).replace("{{size}}", &size);
    Ok(text.replace("{{css}}", &in_css(&tokens)).replace("{{classes}}", classes(&tokens).trim_end()))
}

/// Classes of Tailwind that are wrong in this project: a colour, and a size in the words of the sentence around it. An app can have
/// a `text-sm` or a `bg-blue-600` of its own, and then that one is right.
fn examples(tokens: &Tokens) -> (&'static str, String) {
    let own: Vec<String> = tokens.tokens.iter().filter_map(|(path, t)| class(path, t)).collect();
    let free = |names: &[&'static str]| names.iter().find(|name| !own.iter().any(|class| class == *name)).copied();
    let color = free(&["bg-blue-600", "bg-red-600", "bg-green-600", "bg-amber-600"]).unwrap_or("bg-[#2563eb]");
    let size = free(&["text-sm", "text-lg", "text-xl", "text-2xl", "text-3xl", "text-4xl", "text-5xl"]);
    (color, size.map_or(String::new(), |size| format!(", and `{size} font-medium` is a warning")))
}

/// How someone uses a colour outside a class in an app on Tailwind 3, where most variables hold three numbers.
fn in_css(tokens: &Tokens) -> String {
    let colors = tokens.tokens.iter().filter(|(path, t)| t.kind == "color" && !is_private(path));
    let (whole, numbers): (Vec<_>, Vec<_>) = colors.partition(|(_, t)| t.extensions[EXTENSION]["form"] == "whole");
    let names = |list: &[(&String, &Token)]| list.iter().map(|(path, t)| css_variable(path, &t.extensions)).collect::<Vec<_>>();
    let (whole, numbers) = (names(&whole), names(&numbers));
    let one = |list: &[String]| list.iter().find(|n| *n == "--primary").or(list.first()).cloned().unwrap_or_default();
    let others = |start: &str, list: &[String]| match list {
        [] => String::new(),
        _ => format!(" {start}: {}.", list.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ")),
    };
    if whole.len() > numbers.len() {
        let name = one(&whole);
        let class = theme_variable(&name, "color").replace("--color-", "bg-");
        format!("In CSS and in `style`, a colour is `var({name})`. Its class takes no opacity, so `{class}/50` does not exist.")
            + &others("These hold three numbers, so they need `hsl()` around them", &numbers)
    } else {
        format!("In CSS and in `style`, a colour is `hsl(var({}))`, because its variable holds three numbers.", one(&numbers))
            + &others("These hold a whole colour, so they need no `hsl()`, and their classes take no opacity such as `/50`", &whole)
    }
}

/// `.claude/skills/trueline/SKILL.md`
pub fn skill(resolver: &Resolver, tailwind: u32) -> Result<String, Vec<Problem>> {
    let text = only(SKILL, tailwind);
    let rules = rules(&default_tokens(resolver)?, tailwind);
    // The first lines must stay first, because they hold the name of the skill.
    let (head, body) = text.split_at(text.find("\n# ").unwrap_or(0));
    Ok(format!("{head}\n<!-- {GENERATED} -->\n{}", body.replace("{{rules}}", rules.trim_end())))
}

fn measure(v: &Value) -> String {
    format!("{}{}", number(&v["value"]), v["unit"].as_str().unwrap_or_default())
}

/// The size of a corner. One below zero, as `calc(var(--radius) - 4px)` can be, is square.
fn corner(v: &Value) -> String {
    let is_below = v["value"].as_f64().is_some_and(|n| n < 0.0);
    measure(&if is_below { json!({ "value": 0, "unit": v["unit"] }) } else { v.clone() })
}

fn family(v: &Value) -> String {
    v.as_array().map_or_else(|| v.as_str().unwrap_or_default().to_string(), |a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "))
}

fn easing(v: &Value) -> String {
    format!("cubic-bezier({})", v.as_array().into_iter().flatten().map(number).collect::<Vec<_>>().join(", "))
}

fn hex(token: &Token) -> String {
    Color::from_token(&token.value).map(|c| c.hex()).unwrap_or_default()
}

/// Tokens with a class, by the start of their path: path, name, token.
fn named<'t>(tokens: &'t Tokens, start: &str) -> Vec<(&'t str, String, &'t Token)> {
    let under = tokens.tokens.iter().filter(|(p, _)| p.starts_with(start) && !is_private(p));
    under.filter_map(|(p, t)| Some((p.as_str(), name(p, t)?, t))).collect()
}

/// The tokens in each of the other themes, with its name.
fn other_themes(resolver: &Resolver) -> Result<Vec<(String, Tokens)>, Vec<Problem>> {
    let default = &resolver.inputs()[0];
    let mut out = Vec::new();
    for (modifier, contexts) in resolver.contexts().iter().filter(|(m, _)| m == "theme") {
        for context in contexts.iter().filter(|c| Some(*c) != default.get(modifier)) {
            let mut input = default.clone();
            input.insert(modifier.clone(), context.clone());
            out.push((context.clone(), resolver.resolve(&input).map_err(|p| vec![p])?));
        }
    }
    Ok(out)
}

/// The tokens as the YAML at the top of DESIGN.md. Each group is on one line, because some formatters take the indent
/// out of these lines, and with it the meaning.
fn front_matter(title: &str, tokens: &Tokens, others: &[(String, Tokens)]) -> String {
    let colors = |tokens: &Tokens| -> Map<String, Value> {
        let all = tokens.tokens.iter().filter(|(p, t)| t.kind == "color" && !is_private(p));
        all.filter_map(|(p, t)| Some((name(p, t)?, json!(hex(t))))).collect()
    };
    let mut groups: Vec<(&str, Map<String, Value>)> = vec![("colors", colors(tokens))];
    for (theme, tokens) in others {
        let mut changed = colors(tokens);
        let base = &mut groups[0].1;
        changed.retain(|name, value| base.get(name) != Some(value));
        if !changed.is_empty() {
            base.insert(theme.clone(), changed.into());
        }
    }
    let of = |start: &str, value: &dyn Fn(&Token) -> Value| -> Vec<(String, Value)> {
        named(tokens, start).into_iter().map(|(_, name, t)| (name, value(t))).collect()
    };
    let size = |t: &Token| json!(measure(&t.value));
    groups.push(("typography", of("type.", &|t| json!({
        "fontFamily": family(&t.value["fontFamily"]),
        "fontSize": measure(&t.value["fontSize"]),
        "fontWeight": t.value["fontWeight"],
        "lineHeight": t.value["lineHeight"],
        "letterSpacing": measure(&t.value["letterSpacing"]),
    })).into_iter().collect()));
    groups.push(("rounded", of("radius.", &|t| json!(corner(&t.value))).into_iter().collect()));
    groups.push(("spacing", of("space.", &size).into_iter().chain(of("size.", &size)).collect()));
    groups.push(("motion", of("motion.transition.", &|t| json!({
        "duration": measure(&t.value["duration"]),
        "delay": measure(&t.value["delay"]),
        "timingFunction": easing(&t.value["timingFunction"]),
    })).into_iter().collect()));
    let find = |path: &str| tokens.tokens.get(path).and_then(|t| name(path, t));
    let property = |(property, path): (&str, &str)| {
        let group = match path.split('.').next() {
            Some("color") => "colors",
            Some("type") => "typography",
            Some("radius") => "rounded",
            _ => "spacing",
        };
        Some((property.to_string(), json!(format!("{{{group}.{}}}", find(path)?))))
    };
    // Where the parts of an app look different, `init` takes them out of what the token is for.
    let is_for = |component: &str, path: &str| {
        let word = OWN.iter().find(|(name, of, _)| *name == component && *of == path).map(|(.., word)| *word);
        let about = tokens.tokens.get(path).and_then(|t| t.description.as_ref()).map(|d| d.split('.').next().unwrap_or_default().to_lowercase());
        word.zip(about).is_none_or(|(word, about)| about.contains(word))
    };
    // In an app with small text, the small style is the normal one.
    let is_small = tokens.tokens.get("type.body.sm").and_then(|t| t.description.as_ref()).is_some_and(|about| about.to_lowercase().starts_with("normal text"));
    let components = COMPONENTS.iter().map(|(name, list)| {
        let list = list.iter().filter(|(_, path)| is_for(name, path));
        let list = list.map(|(property, path)| (*property, if is_small && *path == "type.body.md" { "type.body.sm" } else { path }));
        ((*name).to_string(), Value::Object(list.filter_map(property).collect()))
    });
    groups.push(("components", components.collect()));
    let lines = groups.into_iter().map(|(name, group)| format!("{name}: {}\n", on_one_line(&Value::Object(group))));
    format!("---\nversion: alpha\nname: {}\n{}---\n", json!(title), lines.collect::<String>())
}

/// A component, a token of it, and the word for the component in the first sentence of the usual description.
const OWN: [(&str, &str, &str); 5] = [
    ("dialog", "color.surface.overlay", "dialog"), ("dialog", "radius.overlay", "dialog"), ("dialog", "space.inset.card", "dialog"),
    ("field", "radius.control", "field"), ("field", "size.control.md", "input"),
];

type Properties = &'static [(&'static str, &'static str)];

/// The pairs of colours that belong together, which also lets other tools measure their contrast.
const COMPONENTS: &[(&str, Properties)] = &[
    ("page", &[("backgroundColor", "color.surface.page"), ("textColor", "color.text.default"), ("typography", "type.body.md"), ("padding", "space.gutter")]),
    ("card", &[("backgroundColor", "color.surface.raised"), ("textColor", "color.text.on-raised"), ("rounded", "radius.card"), ("padding", "space.inset.card")]),
    ("dialog", &[("backgroundColor", "color.surface.overlay"), ("textColor", "color.text.on-overlay"), ("rounded", "radius.overlay"), ("padding", "space.inset.card"), ("width", "size.container.form")]),
    ("button-primary", &[("backgroundColor", "color.action.primary.bg"), ("textColor", "color.action.primary.fg"), ("typography", "type.label.md"), ("rounded", "radius.control"), ("padding", "space.inset.md"), ("height", "size.control.md")]),
    ("button-primary-hover", &[("backgroundColor", "color.action.primary.bg-hover"), ("textColor", "color.action.primary.fg-hover")]),
    ("button-primary-pressed", &[("backgroundColor", "color.action.primary.bg-pressed"), ("textColor", "color.action.primary.fg-hover")]),
    ("button-secondary", &[("backgroundColor", "color.action.secondary.bg"), ("textColor", "color.action.secondary.fg"), ("typography", "type.label.md"), ("rounded", "radius.control"), ("padding", "space.inset.md"), ("height", "size.control.md")]),
    ("button-danger", &[("backgroundColor", "color.action.danger.bg"), ("textColor", "color.action.danger.fg"), ("typography", "type.label.md"), ("rounded", "radius.control"), ("padding", "space.inset.md"), ("height", "size.control.md")]),
    ("field", &[("backgroundColor", "color.surface.field"), ("textColor", "color.text.default"), ("typography", "type.body.sm"), ("rounded", "radius.control"), ("padding", "space.inset.md"), ("height", "size.control.md")]),
    ("status-success", &[("backgroundColor", "color.status.success.bg"), ("textColor", "color.status.success.fg"), ("typography", "type.label.sm")]),
    ("status-warning", &[("backgroundColor", "color.status.warning.bg"), ("textColor", "color.status.warning.fg"), ("typography", "type.label.sm")]),
    ("status-danger", &[("backgroundColor", "color.status.danger.bg"), ("textColor", "color.status.danger.fg"), ("typography", "type.label.sm")]),
    ("status-info", &[("backgroundColor", "color.status.info.bg"), ("textColor", "color.status.info.fg"), ("typography", "type.label.sm")]),
    ("tooltip", &[("backgroundColor", "color.surface.inverse"), ("textColor", "color.text.on-inverse"), ("typography", "type.label.sm")]),
];

/// One line per token that says what it is for.
fn described(tokens: &Tokens, start: &str, value: &dyn Fn(&str, &Token) -> String) -> String {
    let mut out = String::new();
    for (path, t) in tokens.tokens.iter().filter(|(p, _)| p.starts_with(start) && !is_private(p)) {
        if let (Some(class), Some(about)) = (class(path, t), &t.description) {
            _ = writeln!(out, "- `{class}`{}: {about}", in_brackets(&value(path, t)));
        }
    }
    out
}

fn in_brackets(value: &str) -> String {
    if value.is_empty() { String::new() } else { format!(" ({value})") }
}

/// The section of DESIGN.md in which people look for a name that a project adds.
fn section(path: &str, token: &Token) -> &'static str {
    let variable = css_variable(path, &token.extensions);
    let start = variable.trim_start_matches('-').split('-').next().unwrap_or_default();
    match (token.kind.as_str(), start) {
        ("color" | "gradient", _) => "Colors",
        ("fontFamily" | "fontWeight" | "typography", _) | (_, "font" | "text" | "leading" | "tracking") => "Typography",
        ("duration" | "cubicBezier" | "transition", _) | (_, "animate") => "Motion & Micro-interaction",
        ("shadow", _) | (_, "blur" | "opacity" | "z") => "Elevation & Depth",
        (_, "radius") => "Shapes",
        _ => "Layout",
    }
}

/// What a project adds to a section. Nobody else knows what these names mean, so they are listed without a word too.
fn added(tokens: &Tokens, title: &str, color: &dyn Fn(&str, &Token) -> String) -> String {
    let mut out = String::new();
    for (path, t) in tokens.tokens.iter().filter(|(p, t)| p.starts_with("custom.") && !is_private(p) && section(p, t) == title) {
        let variable = css_variable(path, &t.extensions);
        // The height of the lines is part of the class for the text size.
        if variable.trim_start_matches('-').contains("--") {
            continue;
        }
        let value = match t.kind.as_str() {
            "color" => color(path, t),
            "dimension" | "duration" => measure(&t.value),
            "number" | "fontWeight" => number(&t.value),
            "fontFamily" => family(&t.value).split(", ").next().unwrap_or_default().to_string(),
            _ => String::new(),
        };
        let class = class(path, t).unwrap_or_else(|| format!("var({variable})"));
        let about = t.description.as_ref().map(|d| format!(": {d}")).unwrap_or_default();
        _ = writeln!(out, "- `{class}`{}{about}", in_brackets(&value));
    }
    if out.is_empty() { out } else { format!("\nAdded by this project:\n\n{out}") }
}

/// Whole DESIGN.md in Google's format: tokens at the top, then what they are for.
pub fn design_md(title: &str, resolver: &Resolver, tailwind: u32) -> Result<String, Vec<Problem>> {
    let tokens = default_tokens(resolver)?;
    let merged = resolver.merged(&resolver.inputs()[0]).map_err(|p| vec![p])?;
    let others = other_themes(resolver)?;
    // People see these too, and some apps always show another theme than the first one.
    let color = |path: &str, t: &Token| {
        let own = hex(t);
        let more = others.iter().filter_map(|(theme, all)| Some((theme, all.tokens.get(path).map(hex)?))).filter(|(_, value)| *value != own);
        more.fold(own.clone(), |all, (theme, value)| format!("{all}, {theme} {value}"))
    };
    let size = |_: &str, t: &Token| measure(&t.value);
    let mut out = front_matter(title, &tokens, &others);
    let modes: Vec<String> = resolver.contexts().iter().map(|(m, c)| format!("{m} ({})", c.join(", "))).collect();
    _ = write!(
        out,
        "\n<!-- {GENERATED} -->\n\n# {title}\n\n## Overview\n\nThe look of {title}, as names with a purpose. Use the name that says what something is for, not the one with the nicest value: the values change per mode, and people change them later.\n"
    );
    if !modes.is_empty() {
        _ = writeln!(out, "\nModes: {}. A component needs no code for them, because the names stay the same.", modes.join(", "));
    }
    let text = |_: &str, t: &Token| format!("{}, {}", measure(&t.value["fontSize"]), t.value["fontWeight"]);
    let first = |_: &str, t: &Token| family(&t.value).split(", ").next().unwrap_or_default().to_string();
    let time = |_: &str, t: &Token| if t.kind == "duration" { measure(&t.value) } else { measure(&t.value["duration"]) };
    for (title, about, list) in [
        ("Colors", "", described(&tokens, "color.", &color)),
        ("Typography", "A text style sets size, weight, line height and letter spacing together, so never combine them by hand.\n\n", described(&tokens, "font.family.", &first) + &described(&tokens, "type.", &text)),
        ("Layout", "", described(&tokens, "space.", &size) + &described(&tokens, "size.", &size)),
        ("Elevation & Depth", "", described(&tokens, "shadow.", &|_, _| String::new())),
        ("Shapes", "", described(&tokens, "radius.", &|_, t| corner(&t.value))),
        ("Motion & Micro-interaction", "Motion explains a change and never decorates. With the reduced motion setting every duration is zero.\n\n", described(&tokens, "motion.", &time)),
    ] {
        _ = write!(out, "\n## {title}\n\n{about}{list}{}", added(&tokens, title, &color));
    }
    let extension = |group: &str| merged[group]["$extensions"][EXTENSION].clone();
    if let Some(voice) = extension("voice").as_object() {
        out += "\n## Voice & Content Strategy\n\n";
        for (key, value) in voice.iter().filter_map(|(k, v)| Some((k, v.as_str()?))) {
            _ = writeln!(out, "- **{}{}:** {value}", key[..1].to_uppercase(), key[1..].replace('-', " "));
        }
    }
    out += "\n## Components\n\n";
    out += match tailwind {
        3 => "The components are those of the app. Read one before you use or change it.\n",
        _ => "A component from Trueline has a contract in `design/contracts/` with its parts, options, states and accessibility, and most have an example in `design/examples/`. The contract decides. Read it before you use or change the component. For the other components the code decides.\n",
    };
    // An app on Tailwind 3 has no components of Trueline, and its icons can come from elsewhere.
    let icon = if tailwind == 3 { Value::Null } else { extension("icon") };
    if let (Some(set), Some(names)) = (icon["set"].as_str(), icon["names"].as_object()) {
        let list: Vec<String> = names.iter().filter_map(|(k, v)| Some(format!("{} for {k}", v.as_str()?))).collect();
        _ = writeln!(out, "\nThe components of Trueline have icons from {set}. One purpose always has the same icon: {}.", list.join(", "));
    }
    out += "\n## Do's and Don'ts\n\n- Do use one primary action per screen or dialog.\n- Do pair a background with the text colour of the same name.\n- Do say in words or with an icon what a colour says.\n- Don't write a colour or size that has no name. If one is missing, add a token.\n- Don't show status with an action colour, or an action with a status colour.\n";
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults;

    fn with<T>(run: impl Fn(&Resolver) -> T) -> T {
        let doc = defaults::file("tokens.resolver.json");
        run(&Resolver::new(&doc, |f| Ok(defaults::file(f))).ok().unwrap())
    }

    #[test]
    fn classes_say_what_a_token_is_for() {
        let tokens = with(|r| default_tokens(r).ok().unwrap());
        for (path, want) in [
            ("color.surface.page", "bg-background"),
            ("color.text.muted", "text-muted-foreground"),
            ("color.action.danger.bg-hover", "bg-destructive-hover"),
            ("color.action.primary.fg", "text-primary-foreground"),
            ("color.action.primary.fg-hover", "text-primary-hover-foreground"),
            ("color.action.ghost.fg-hover", "text-accent-foreground"),
            ("color.border.control", "border-input"),
            ("color.focus.ring", "outline-ring"),
            ("type.label.md", "text-label-md"),
            ("size.control.md", "h-control-md"),
            ("size.icon.md", "size-icon-md"),
            ("size.container.form", "max-w-form"),
            ("space.inset.md", "p-inset-md"),
            ("space.stack.md", "gap-stack-md"),
            ("radius.card", "rounded-card"),
            ("motion.transition.control", "transition-control"),
            ("layer.modal", "z-modal"),
        ] {
            assert_eq!(class(path, &tokens.tokens[path]).as_deref(), Some(want), "{path}");
        }
        assert_eq!(class("space.base", &tokens.tokens["space.base"]), None);
        let mut number = tokens.tokens["layer.modal"].clone();
        number.extensions = Value::Null;
        assert_eq!(class("custom.text-hero--line-height", &number), None);
        // What a project adds has the class of its namespace, and a screen has none.
        for (name, want) in [
            ("container-page", Some("max-w-page")),
            ("spacing-gutter", Some("p-gutter")),
            ("z-index-60", Some("z-60")),
            ("shadow-card", Some("shadow-card")),
            ("transition-duration-long", Some("duration-long")),
            ("border-width-hair", Some("border-hair")),
            ("opacity-15", Some("opacity-15")),
            ("text-tiny", Some("text-tiny")),
            ("breakpoint-tablet", None),
            ("z-index--1", None),
            ("gap", None),
        ] {
            assert_eq!(class(&format!("custom.{name}"), &number).as_deref(), want, "{name}");
        }
    }

    /// Names of a project's own stand in the row with their class, and not with the colours of buttons or in none.
    #[test]
    fn names_of_the_project_have_a_row() {
        let mut tokens = with(|r| default_tokens(r).ok().unwrap());
        for (path, like) in [
            ("space.gutter", "space.inset.md"), ("space.section", "space.inset.md"), ("color.seat.taken", "color.text.muted"), ("custom.color-crew", "color.text.muted"),
            ("space.gutter-wide", "space.inset.md"), ("size.avatar.md", "size.control.md"),
        ] {
            let token = tokens.tokens[like].clone();
            tokens.tokens.insert(path.into(), Token { extensions: Value::Null, ..token });
        }
        let table = classes(&tokens);
        let row = |title: &str| table.lines().find(|l| l.starts_with(&format!("| {title}"))).unwrap_or_else(|| panic!("no row {title}\n{table}")).to_string();
        let padding = row("Padding, also as `px-` and `py-` ");
        assert!(padding.contains("gutter") && padding.contains("section") && padding.contains("inset-md") && !padding.contains("gutter-wide"), "{padding}");
        let space = row("Space between things");
        assert!(space.contains("gutter") && space.contains("section") && space.contains("stack-md") && space.contains("gutter-wide"), "{space}");
        let own = row("Added by this project");
        assert!(own.contains("seat-taken") && own.contains("crew") && own.contains("h-avatar-md"), "{own}");
        assert_eq!(table.matches("seat-taken").count(), 1, "{table}");
    }

    #[test]
    fn the_section_is_short_and_complete() {
        let text = with(|r| agents_section(r, 4).ok().unwrap());
        for want in ["bg-{", "background", "text-{", "label-md", "h-control-{lg,md,sm}", "trueline check --changed --json", "does not exist"] {
            assert!(text.contains(want), "missing: {want}\n{text}");
        }
        assert!(!text.contains("{{") && !text.contains("primitive"), "{text}");
        assert!(text.split_whitespace().count() < 480, "{} words is too long to be read", text.split_whitespace().count());
        // An agent is told that a name it cannot find here does not exist, so every name must be here.
        let mut listed = Vec::new();
        for code in text.split('`').skip(1).step_by(2) {
            match code.split_once('{') {
                Some((prefix, names)) => listed.extend(names.trim_end_matches('}').split(',').map(|n| format!("{prefix}{n}"))),
                None => listed.push(code.to_string()),
            }
        }
        let tokens = with(|r| default_tokens(r).ok().unwrap());
        for (path, token) in tokens.tokens.iter().filter(|(p, _)| !is_private(p)) {
            assert!(class(path, token).is_none_or(|c| listed.contains(&c)), "{path} is missing");
        }
    }

    #[test]
    fn what_is_wrong_elsewhere_can_be_right_here() {
        let says = |names: &[(&str, &str)]| {
            let value = |kind: &str| if kind == "color" { json!({ "colorSpace": "srgb", "components": [0, 0, 1] }) } else { json!({ "value": 12, "unit": "px" }) };
            let set: Map<String, Value> = names.iter().map(|(name, kind)| ((*name).to_string(), json!({ "$type": kind, "$value": value(kind) }))).collect();
            let doc = json!({ "version": "2025-10-01", "sets": { "s": { "sources": [{ "custom": set }] } }, "resolutionOrder": [{ "$ref": "#/sets/s" }] });
            let resolver = Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap();
            let text = agents_section(&resolver, 4).ok().unwrap();
            text.lines().find_map(|l| Some(l.split_once("Raw values such as ")?.1.split_once(" Layout classes")?.0.to_string())).unwrap()
        };
        assert_eq!(says(&[("ink", "color")]), "`bg-blue-600` and `p-[18px]` are violations, and `text-sm font-medium` is a warning.");
        assert_eq!(says(&[("blue-600", "color"), ("text-sm", "dimension")]), "`bg-red-600` and `p-[18px]` are violations, and `text-lg font-medium` is a warning.");
        let all: Vec<(String, &str)> = ["sm", "lg", "xl", "2xl", "3xl", "4xl", "5xl"].iter().map(|size| (format!("text-{size}"), "dimension")).collect();
        let all: Vec<(&str, &str)> = all.iter().map(|(name, kind)| (name.as_str(), *kind)).collect();
        assert_eq!(says(&all), "`bg-blue-600` and `p-[18px]` are violations.");
    }

    #[test]
    fn each_version_of_tailwind_has_its_own_words() {
        let all = |tailwind: u32| {
            let texts = with(|r| [agents_section(r, tailwind).ok().unwrap(), design_md("Shop", r, tailwind).ok().unwrap()]);
            texts.concat() + &with(|r| skill(r, tailwind).ok().unwrap())
        };
        let (three, four) = (all(3), all(4));
        for only_four in ["add --list", "trueline new", "check --render", "Base UI", "data-slot", "outline-solid", "pointer-coarse:min-h", "design/contracts", "icons from"] {
            assert!(four.contains(only_four) && !three.contains(only_four), "{only_four}");
        }
        for only_three in ["hsl(var(--primary))", "Read the components that this app has", "[@media(pointer:coarse)]:min-h-target-touch", "trueline:start"] {
            assert!(three.contains(only_three) && !four.contains(only_three), "{only_three}");
        }
        for text in [&three, &four] {
            assert!(!text.contains("{{") && !text.contains("whole colour"), "{text}");
        }
        let section = with(|r| agents_section(r, 3).ok().unwrap());
        assert!(section.contains("\n1. **Look first.**") && section.contains("\n2. **Before you finish,**"), "{section}");
        assert!(section.split_whitespace().count() < 480, "{}", section.split_whitespace().count());
    }

    #[test]
    fn says_what_the_variable_of_a_colour_holds() {
        let says = |forms: &[(&str, &str)]| {
            let color = json!({ "colorSpace": "hsl", "components": [24, 95, 53] });
            let set: serde_json::Map<String, Value> = forms.iter().map(|(name, form)| {
                let extension = if form.is_empty() { json!({}) } else { json!({ "dev.strictnull.trueline": { "form": form } }) };
                ((*name).to_string(), json!({ "$type": "color", "$value": color, "$extensions": extension }))
            }).collect();
            let doc = json!({ "version": "2025-10-01", "sets": { "s": { "sources": [{ "custom": set }] } }, "resolutionOrder": [{ "$ref": "#/sets/s" }] });
            let resolver = Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap();
            in_css(&default_tokens(&resolver).ok().unwrap())
        };
        let numbers = "In CSS and in `style`, a colour is `hsl(var(--primary))`, because its variable holds three numbers.";
        assert_eq!(says(&[("ink", ""), ("primary", "opacity")]), numbers);
        assert_eq!(
            says(&[("ink", ""), ("primary", ""), ("line", "whole")]),
            format!("{numbers} These hold a whole colour, so they need no `hsl()`, and their classes take no opacity such as `/50`: `--line`.")
        );
        assert_eq!(
            says(&[("color-primary", "whole"), ("line", "whole"), ("ink", "")]),
            "In CSS and in `style`, a colour is `var(--color-primary)`. Its class takes no opacity, so `bg-primary/50` does not exist. \
These hold three numbers, so they need `hsl()` around them: `--ink`."
        );
    }

    #[test]
    fn design_md_has_every_section_once_and_in_order() {
        let text = with(|r| design_md("Shop", r, 4).ok().unwrap());
        let titles: Vec<&str> = text.lines().filter_map(|l| l.strip_prefix("## ")).collect();
        assert_eq!(titles, [
            "Overview", "Colors", "Typography", "Layout", "Elevation & Depth", "Shapes", "Motion & Micro-interaction",
            "Voice & Content Strategy", "Components", "Do's and Don'ts",
        ]);
        for want in ["name: \"Shop\"", "\"{colors.primary-foreground}\"", "- `bg-background` (#ffffff, dark "] {
            assert!(text.contains(want), "missing: {want}\n{text}");
        }
        // One line per group is still the same when a formatter takes the indent away.
        let group = |name: &str| text.lines().find_map(|l| serde_json::from_str::<Value>(l.strip_prefix(name)?.strip_prefix(": ")?).ok()).unwrap();
        let colors = group("colors");
        assert_eq!((colors["background"].as_str(), colors["primary"] != colors["dark"]["primary"]), (Some("#ffffff"), true), "{colors}");
        assert!(colors["dark"]["background"].is_string() && group("typography")["body-md"]["fontSize"] == "1rem", "{text}");
        assert!(with(|r| skill(r, 4).ok().unwrap()).starts_with("---\nname: trueline\n"));
    }

    #[test]
    fn no_corner_is_below_zero() {
        assert_eq!([-0.125, 0.0, 0.5].map(|value| corner(&json!({ "value": value, "unit": "rem" }))), ["0rem", "0rem", "0.5rem"]);
    }

    #[test]
    fn names_of_the_project_stand_where_people_look() {
        let of = |kind: &str, value: Value| json!({ "$type": kind, "$value": value });
        let size = |value: u32| of("dimension", json!({ "value": value, "unit": "px" }));
        let own = json!({
            "color-fern": { "$type": "color", "$value": { "colorSpace": "srgb", "components": [0, 0.5, 0.25] }, "$description": "Leaves." },
            "font-display": of("fontFamily", json!(["Young", "serif"])),
            "text-tiny": size(11), "text-tiny--line-height": of("number", json!(1.2)), "leading-tight": of("number", json!(1.25)),
            "space-4": size(16), "radius-leaf": size(20), "z-top": of("number", json!(70)), "ease-sway": of("cubicBezier", json!([0.2, 1, 0.3, 1])),
        });
        let doc = defaults::file("tokens.resolver.json");
        let resolver = Resolver::new(&doc, |f| {
            let mut file = defaults::file(f);
            if f.ends_with("semantic.json") {
                file["custom"] = own.clone();
            }
            Ok(file)
        });
        let text = design_md("Shop", &resolver.ok().unwrap(), 4).ok().unwrap();
        let added = |title: &str| {
            let section = text.split("\n## ").find(|s| s.starts_with(title)).unwrap();
            section.split_once("\nAdded by this project:\n\n").unwrap_or_else(|| panic!("nothing under {title}\n{section}")).1.trim().to_string()
        };
        assert_eq!(["Colors", "Typography", "Layout", "Elevation", "Shapes", "Motion"].map(added), [
            "- `bg-fern` (#008040): Leaves.",
            "- `font-display` (Young)\n- `var(--leading-tight)` (1.25)\n- `text-tiny` (11px)",
            "- `var(--space-4)` (16px)", "- `var(--z-top)` (70)", "- `rounded-leaf` (20px)", "- `ease-sway`",
        ]);
    }

    #[test]
    fn the_words_have_the_names_of_the_project() {
        let mut tokens = with(|r| default_tokens(r).ok().unwrap());
        assert!(rules(&tokens, 4).contains("focus-visible:outline-ring focus"));
        tokens.tokens.get_mut("color.focus.ring").unwrap().extensions = json!({ EXTENSION: { "css": "--ui-ring" } });
        let own = rules(&tokens, 4);
        assert!(own.contains("focus-visible:outline-ui-ring focus") && own.contains("focus-visible:outline-focus "), "{own}");

        assert!(classes(&tokens).contains("where `border-input` is the edge of a control"));
        tokens.tokens.get_mut("color.border.control").unwrap().extensions = json!({ EXTENSION: { "css": "--ui-input" } });
        let own = classes(&tokens);
        assert!(own.contains("where `border-ui-input` is the edge of a control") && !own.contains("border-input"), "{own}");
    }
}
