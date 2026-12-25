//! The theme of one or more configs, as Tailwind puts it together.

use super::{Config, Entry, Node};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::LazyLock;
use trueline_export::tailwind3::{self, OWN, bare};

/// `tailwindcss/defaultTheme`. Two parts of it are functions, which have no names before Tailwind calls them.
pub(super) static DEFAULT: LazyLock<Value> = LazyLock::new(|| {
    let mut all = OWN.clone();
    all.as_object_mut().expect("the theme has groups").retain(|key, _| !matches!(key.as_str(), "colors" | "maxWidth"));
    all
});

pub(super) fn find<'e>(entries: &'e [Entry], path: &[&str]) -> Option<&'e Entry> {
    // The last one wins when a name is there twice.
    let entry = entries.iter().rfind(|e| e.name.as_deref() == Some(path[0]))?;
    match (&entry.node, &path[1..]) {
        (_, []) => Some(entry),
        (Node::Group(inner), rest) => find(inner, rest),
        _ => None,
    }
}

/// The same as a tree, in which `null` stands for what only running the config tells.
pub(super) fn tree(node: &Node) -> Value {
    match node {
        Node::Group(entries) => {
            let names = |e: &Entry| match (&e.name, tree(&e.node)) {
                (Some(name), value) => vec![(name.clone(), value)],
                (None, Value::Object(all)) => all.into_iter().collect(),
                (None, _) => Vec::new(),
            };
            entries.iter().flat_map(names).collect::<Map<_, _>>().into()
        }
        Node::Plain(v) | Node::Own(v) => v.clone(),
        Node::Code(_) => Value::Null,
    }
}

/// Puts one part of a theme over another, as Tailwind does for `extend`.
pub(super) fn extend(base: &mut Value, over: Value) {
    match (base, over) {
        (Value::Object(base), Value::Object(over)) => {
            for (name, value) in over {
                match base.get_mut(&name) {
                    Some(now) if now.is_object() && value.is_object() => extend(now, value),
                    _ => _ = base.insert(name, value),
                }
            }
        }
        // The names are not known, and they come on top of what is there.
        (_, Value::Null) => {}
        (base, over) => *base = over,
    }
}

/// The names that these give to Tailwind, as Tailwind 4 would have them in a stylesheet.
pub fn variables(configs: &[Config]) -> BTreeMap<String, String> {
    let all = configs.iter().rev().flat_map(Config::names).map(|(_, name)| name);
    // `4.5` and `1/7` cannot be part of a variable.
    let clean = |n: &tailwind3::Name| n.variable.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'));
    let texts = |n: tailwind3::Name| n.texts.iter().map(|(end, text)| (format!("{}{end}", n.variable), bare(text))).collect::<Vec<_>>();
    all.filter(clean).flat_map(texts).collect()
}

/// What these give to Tailwind 4 behind `@config`, as a stylesheet: their names win from Tailwind's own, and lose from those
/// in `@theme`. Or the part of a theme that only running them tells.
pub fn stylesheet(configs: &[Config]) -> Result<String, String> {
    if let Some(part) = configs.iter().find_map(|c| c.hidden.clone().or_else(|| c.made())) {
        return Err(part);
    }
    let mut names = variables(configs);
    // The class `rounded` reads a variable there.
    let corner = |c: &Config| [&["theme", "extend", "borderRadius", "DEFAULT"][..], &["theme", "borderRadius", "DEFAULT"]].into_iter().find_map(|path| {
        if let Node::Plain(Value::String(text)) = &c.entry(path)?.node { Some(("--radius".to_string(), bare(text))) } else { None }
    });
    names.extend(configs.iter().find_map(corner));
    let names: String = names.iter().map(|(name, value)| format!("  {name}: {value};\n")).collect();
    let dark = configs.iter().find_map(Config::dark).map(|asks| format!("@custom-variant dark ({asks});\n"));
    Ok(format!("@theme default inline reference {{\n{names}}}\n{}", dark.unwrap_or_default()))
}

/// The theme that Tailwind makes of these, without running them. The first has the last word, as with a config and its
/// presets, and Tailwind's own values come last.
pub fn theme(configs: &[&Config]) -> Value {
    let mut out = OWN.clone();
    for (key, all) in out.as_object_mut().into_iter().flatten() {
        if let Some(entry) = configs.iter().find_map(|c| c.entry(&["theme", key])) {
            *all = tree(&entry.node);
        }
        for config in configs.iter().rev() {
            if let Some(entry) = config.entry(&["theme", "extend", key]) {
                extend(all, tree(&entry.node));
            }
        }
    }
    out
}
