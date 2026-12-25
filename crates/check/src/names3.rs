//! Which classes exist with Tailwind 3. Its theme is a fixed list, so `p-13` makes nothing, and neither does what came with
//! Tailwind 4, such as `shadow-xs` and `aria-invalid:`. Tailwind says nothing about either.

use crate::class::{Class, parse};
use crate::config::{Config, Entry, Node};
use crate::names::{self, Names, Prefix, Tailwind};
use crate::rules::is_palette;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::LazyLock;
use trueline_contracts::words::nearest;
use trueline_export::GENERATED_MARK;

/// Written by data/tailwind3.mjs, from Tailwind itself. The themes are the groups of a config, such as `colors`.
#[derive(Deserialize)]
struct Three {
    #[serde(flatten)]
    own: Tailwind,
    newer: Newer,
}

/// What came with Tailwind 4.
#[derive(Deserialize)]
struct Newer {
    /// Such as `field-sizing-content`.
    names: HashSet<String>,
    /// Such as `text-shadow`, which takes a value.
    starts: HashSet<String>,
}

static THREE: LazyLock<Three> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/tailwind3-classes.json")).expect("bundled class names are valid"));

#[derive(Debug)]
pub struct Names3 {
    /// The names in each group of the theme, such as `colors`. A `*` at the end stands for anything. `None` when a plugin or
    /// code in the config can give names that nobody knows without running it.
    groups: Option<BTreeMap<String, Group>>,
    /// Why not every name is known. Without the groups, only what came with Tailwind 4 is found.
    pub gap: Option<String>,
    /// Classes from stylesheets, from code that looks for them, and from plugins in the config itself.
    classes: BTreeSet<String>,
    /// A part that every class of a plugin has in it.
    parts: Vec<&'static str>,
    /// The words in the configs, which is where plugins have their names, and the variants that the theme gives.
    words: BTreeSet<String>,
}

#[derive(Debug, Default)]
struct Group {
    names: BTreeSet<String>,
    /// Those that the config gives, with the values that are written out.
    own: BTreeMap<String, Option<String>>,
    /// The config has them in the place of Tailwind's own names, and not next to them.
    is_replaced: bool,
    /// Colours without an opacity: `bg-primary/50` makes nothing when `primary` is a plain `var(--primary)`.
    solid: BTreeMap<String, String>,
    /// Code makes some of its names, or a group of them.
    is_open: bool,
}

impl Group {
    fn has(&self, name: &str) -> bool {
        self.names.contains(name) || self.names.iter().any(|n| n.strip_suffix('*').is_some_and(|start| name.starts_with(start)))
    }
}

/// A class that makes nothing: why, and what to write in its place.
#[derive(Debug, PartialEq)]
pub struct Missing {
    pub why: String,
    pub instead: Option<String>,
}

fn newer(what: &str, instead: Option<String>) -> Missing {
    Missing { why: format!("{what} came with Tailwind 4. With Tailwind 3 the class does nothing."), instead }
}

/// Where a class starts behind its variants.
fn behind_variants(c: &Class<'_>) -> usize {
    c.variants.iter().map(|v| v.len() + 1).sum()
}

/// `12` or `1/2`: whether it is a part of the whole, and how much.
fn step(name: &str) -> Option<(bool, f64)> {
    match name.split_once('/') {
        Some((a, b)) => Some((true, a.parse::<f64>().ok()? / b.parse::<f64>().ok()?)),
        None => Some((false, name.parse().ok()?)),
    }
}

fn is_color(group: &str) -> bool {
    group.ends_with("Color") || matches!(group, "colors" | "gradientColorStops" | "fill" | "stroke")
}

/// New names for the same thing in Tailwind 4, and what Tailwind 3 calls it.
const RENAMED: [(&str, &str); 7] = [
    ("shadow-xs", "shadow-sm"), ("rounded-xs", "rounded-sm"), ("blur-xs", "blur-sm"), ("backdrop-blur-xs", "backdrop-blur-sm"),
    ("drop-shadow-xs", "drop-shadow-sm"), ("outline-hidden", "outline-none"), ("ring-3", "ring"),
];

/// The plugin that brings `@container` and `@md:` to Tailwind 3.
const CONTAINERS: &str = "container-queries";

/// States with a variant of their own in Tailwind 3, as in `aria-checked:`.
const ARIA: [&str; 9] = ["busy", "checked", "disabled", "expanded", "hidden", "pressed", "readonly", "required", "selected"];

/// Tailwind 3 can only put an opacity in colours that it can read, and where the text has a place for it.
fn is_solid(color: &str) -> bool {
    let start = color.trim().split('(').next().unwrap_or_default();
    !color.contains("<alpha-value>") && matches!(start, "var" | "oklch" | "oklab" | "lch" | "lab" | "color" | "color-mix" | "currentColor" | "inherit")
}

/// What a value in a group can be.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// One value for each name.
    One,
    /// Colours, which can have groups in them. One that code makes can be a group too.
    Color,
    /// Colours in the preset that Trueline writes, where each name is one colour.
    Ours,
}

/// The names that an entry gives to its group.
fn gives(entry: &Entry, kind: Kind, start: &str, out: &mut Group) {
    let is_color = kind != Kind::One;
    let name = match &entry.name {
        Some(name) => joined(start, name),
        None if matches!(entry.node, Node::Own(_)) => start.to_string(),
        None => {
            out.names.insert(joined(start, "*"));
            out.is_open = true;
            return;
        }
    };
    match &entry.node {
        Node::Group(all) if is_color => all.iter().for_each(|e| gives(e, kind, &name, out)),
        // `brand: palette` can be one colour or a group of them.
        Node::Code(_) if kind == Kind::Color => {
            out.names.extend([format!("{name}-*"), name]);
            out.is_open = true;
        }
        Node::Own(value) if entry.name.is_none() => names_in(value, is_color, &name, out),
        Node::Own(value) | Node::Plain(value) => name_of(value, is_color, &name, out),
        _ => {
            out.own.insert(name.clone(), None);
            out.names.insert(name);
        }
    }
}

/// The names that a known value has inside it, as in `...colors`.
fn names_in(value: &Value, is_color: bool, start: &str, out: &mut Group) {
    value.as_object().into_iter().flatten().for_each(|(end, value)| name_of(value, is_color, &joined(start, end), out));
}

fn name_of(value: &Value, is_color: bool, name: &str, out: &mut Group) {
    if is_color && value.is_object() {
        return names_in(value, true, name, out);
    }
    out.names.insert(name.to_string());
    out.own.insert(name.to_string(), value.as_str().map(str::to_string));
    match value.as_str().filter(|v| is_color && is_solid(v)) {
        Some(v) => _ = out.solid.insert(name.to_string(), v.to_string()),
        None => _ = out.solid.remove(name),
    }
}

fn joined(start: &str, end: &str) -> String {
    match (start, end) {
        ("", end) => end.into(),
        (start, "DEFAULT") => start.into(),
        (start, end) => format!("{start}-{end}"),
    }
}

const FILE: &str = "tailwind.config";

fn made() -> String {
    format!("code in {FILE} makes a part of the theme")
}

/// What in a config can give names that only running it tells, in words that follow "because".
fn gap(configs: &[Config]) -> Option<String> {
    let has = |key: &str, usual: &str| configs.iter().filter_map(|c| c.entry(&[key])).any(|e| e.node != Node::Plain(usual.into()));
    if has("prefix", "") {
        return Some("Tailwind has a prefix here".into());
    }
    if has("separator", ":") {
        return Some("Tailwind has another sign than `:` behind its variants here".into());
    }
    if let Some(other) = configs.iter().flat_map(|c| &c.others).next() {
        return Some(format!("`{other}` in {FILE} can add names"));
    }
    // A preset that could not be read is not in the list.
    let presets: Vec<_> = configs.iter().flat_map(|c| &c.presets).collect();
    if configs.len() != presets.len() + 1 {
        let name = presets.iter().find_map(|p| p.as_ref().filter(|p| !p.starts_with('.')));
        return Some(match (configs.is_empty(), name) {
            (true, _) => format!("{FILE} cannot be read"),
            (_, Some(name)) => format!("the preset `{name}` can add names"),
            _ => format!("{FILE} has a preset that cannot be read"),
        });
    }
    // `extend: { ...more }` can hold any group.
    let is_open = |place: &[&str]| configs.iter().filter_map(|c| c.entry(place)).any(|e| match &e.node {
        Node::Group(all) => all.iter().any(Entry::is_unknown),
        node => matches!(node, Node::Code(_)),
    });
    let any = configs.iter().any(Config::is_open) || is_open(&["theme"]) || is_open(&["theme", "extend"]);
    any.then(made)
}

/// The groups of the theme that classes take their names from.
fn groups(configs: &[Config]) -> BTreeMap<String, Group> {
    let mut out = BTreeMap::new();
    let all: BTreeSet<&String> = THREE.own.prefixes.values().flat_map(|p| &p.themes).collect();
    for group in all {
        let kind = |c: &Config| match is_color(group) {
            true if c.text.contains(GENERATED_MARK) => Kind::Ours,
            true => Kind::Color,
            false => Kind::One,
        };
        let mut names = Group::default();
        let own = configs.iter().find_map(|c| Some((kind(c), c.entry(&["theme", group])?)));
        names.is_replaced = own.is_some();
        if own.is_none() {
            names.names.extend(THREE.own.defaults.get(group).into_iter().flatten().cloned());
            if group == "colors" {
                names.solid = [("current", "currentColor"), ("inherit", "inherit")].map(|(n, v)| (n.into(), v.into())).into();
            }
        }
        for (kind, entry) in own.into_iter().chain(configs.iter().filter_map(|c| Some((kind(c), c.entry(&["theme", "extend", group])?)))) {
            match &entry.node {
                Node::Group(all) => all.iter().for_each(|e| gives(e, kind, "", &mut names)),
                // Its value is an object that is made elsewhere, or a function.
                Node::Code(_) => {
                    names.names.insert("*".into());
                    names.is_open = true;
                }
                Node::Own(value) | Node::Plain(value) => names_in(value, kind != Kind::One, "", &mut names),
            }
        }
        out.insert(group.clone(), names);
    }
    out
}

impl Names3 {
    /// The config of an app and its presets, and the texts that can hold classes of its own.
        pub fn new<'a>(configs: &'a [Config], sheets: impl IntoIterator<Item = &'a str>) -> Self {
        let mut classes = Names::default();
        sheets.into_iter().chain(configs.iter().map(|c| c.text.as_str())).for_each(|text| classes.add_selectors(text));
        let quoted = configs.iter().flat_map(|c| c.text.split(['"', '\'', '`']));
        let is_word = |w: &&str| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
        // `aria: { invalid: 'invalid="true"' }` gives `aria-invalid:`.
        let states: Vec<String> = ["aria", "data", "supports"].iter().flat_map(|group| {
            let places = configs.iter().flat_map(move |c| [c.entry(&["theme", group]), c.entry(&["theme", "extend", group])]);
            places.flatten().flat_map(|e| match &e.node {
                Node::Group(all) => all.iter().map(|e| e.name.as_deref().unwrap_or("*")).collect(),
                // `data: more` can give any name.
                Node::Code(_) => vec!["*"],
                _ => Vec::new(),
            }).map(move |name| format!("{group}-{name}"))
        }).collect();
        let containers = configs.iter().any(|c| c.text.contains(CONTAINERS)).then(|| CONTAINERS.to_string());
        let gap = gap(configs);
        let groups = gap.is_none().then(|| groups(configs));
        let is_open = groups.iter().flat_map(BTreeMap::values).any(|g| g.is_open) || states.iter().any(|s| s.ends_with("-*"));
        Self {
            gap: gap.or_else(|| is_open.then(made)),
            groups,
            classes: classes.into_classes(),
            parts: configs.iter().flat_map(|c| names::of_plugins(&c.text)).collect(),
            words: quoted.filter(is_word).map(str::to_string).chain(states).chain(containers).collect(),
        }
    }

    pub fn add_selectors(&mut self, text: &str) {
        let mut more = Names::default();
        more.add_selectors(text);
        self.classes.extend(more.into_classes());
    }

    /// The names that the config gives to the values behind a prefix, such as `gutter` for `p`, and whether they are the only
    /// ones. A value is there when it is written out. `None` when only running the config tells.
    pub fn own(&self, prefix: &str) -> Option<(BTreeMap<&str, Option<&str>>, bool)> {
        let all = self.groups.as_ref()?;
        let groups: Vec<&Group> = THREE.own.prefixes.get(prefix)?.themes.iter().filter_map(|t| all.get(t)).collect();
        if groups.iter().any(|g| g.is_open) {
            return None;
        }
        let mut own = BTreeMap::new();
        for (name, value) in groups.iter().flat_map(|g| &g.own) {
            // With one in `spacing` and one in `padding`, nobody has to know here which of them wins.
            own.entry(name.as_str()).and_modify(|now| if *now != value.as_deref() { *now = None }).or_insert(value.as_deref());
        }
        Some((own, groups.iter().any(|g| g.is_replaced)))
    }

    /// The value of a colour that the config has for only one kind of class, as in `textColor`. `None` inside when it is not written out.
    pub fn special(&self, prefix: &str, name: &str) -> Option<Option<&str>> {
        let all = self.groups.as_ref()?;
        // A line between things has the colour of an edge when it has none of its own.
        let mut themes: Vec<&String> = THREE.own.prefixes.get(prefix)?.themes.iter().filter(|t| *t != "colors" && is_color(t)).collect();
        themes.sort_by_key(|t| *t == "borderColor");
        themes.into_iter().find_map(|t| all.get(t)?.own.get(name)).map(Option::as_deref)
    }

    /// A class from a stylesheet or a plugin.
    pub fn is_own(&self, c: &Class<'_>) -> bool {
        // Classes that a plugin in the config makes, as in `matchUtilities({ "bg-grid": … })`.
        let starts = |word: &String| word.contains('-') && c.base.strip_prefix(word.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('-'));
        self.classes.contains(c.base) || self.words.iter().any(starts) || self.parts.iter().any(|part| c.base.contains(part))
    }

    /// `Some` when Tailwind 3 makes nothing of this class.
    pub fn missing(&self, c: &Class<'_>) -> Option<Missing> {
        self.written_for_4(c).or_else(|| self.unknown(c, self.groups.as_ref()?))
    }

    /// A way of writing that came with Tailwind 4.
    fn written_for_4(&self, c: &Class<'_>) -> Option<Missing> {
        if let Some((variant, other)) = c.variants.iter().find_map(|v| Some((*v, self.newer_variant(v)?))) {
            let instead = other.map(|o| c.full.replacen(&format!("{variant}:"), &format!("{o}:"), 1));
            return Some(newer(&format!("`{variant}:`"), instead));
        }
        if let Some((prefix, name)) = c.base.strip_suffix(')').and_then(|b| b.split_once("-(")).filter(|(_, n)| n.contains("--")) {
            let value = match name.split_once(':') {
                Some((kind, name)) => format!("{kind}:var({name})"),
                None => format!("var({name})"),
            };
            return Some(newer("A variable in round brackets", Some(c.full.replacen(c.base, &format!("{prefix}-[{value}]"), 1))));
        }
        if c.base == "@container" && !self.words.contains(CONTAINERS) {
            return Some(newer("`@container`", None));
        }
        let (variants, own) = c.full.strip_suffix('!')?.split_at(behind_variants(c));
        Some(newer("`!` at the end", Some(format!("{variants}!{own}"))))
    }

    /// A name that neither Tailwind 3 nor the config has.
    fn unknown(&self, c: &Class<'_>, groups: &BTreeMap<String, Group>) -> Option<Missing> {
        if THREE.own.names.contains(c.base) || self.is_own(c) {
            return None;
        }
        // `mask-title` is more likely a name of someone's own.
        let is_value = |v: &str| v.starts_with('[') || step(v).is_some() || groups.get("colors").is_some_and(|g| g.names.contains(v)) || Names::default().has(c);
        let later = || c.base.match_indices('-').any(|(i, _)| THREE.newer.starts.contains(&c.base[..i]) && is_value(&c.base[i + 1..]));
        let of = |p: &'static Prefix| p.themes.iter().filter_map(|t| Some((t, groups.get(t)?)));
        let to = |name: &str, new: &str| Some(c.full.replacen(name, new, 1));
        if !THREE.own.splits(c.base).any(|(_, value, p)| of(p).any(|(_, g)| g.names.contains(value))) {
            let gradient = c.base.strip_prefix("bg-linear-to-").map(|end| format!("bg-gradient-to-{end}"));
            let old = RENAMED.iter().find(|(new, _)| *new == c.base).map(|(_, old)| old.to_string()).or(gradient);
            if old.is_some() || THREE.newer.names.contains(c.base) || later() {
                return Some(newer(&format!("`{}`", c.base), old.and_then(|old| to(c.base, &old))));
            }
        }
        let is_plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'%');
        let (prefix, value, meant) = THREE.own.splits(c.base).next().filter(|_| c.base.bytes().all(is_plain))?;

        let color = THREE.own.splits(c.base).find_map(|(_, value, p)| of(p).find(|(t, g)| is_color(t) && g.has(value)).map(|(_, g)| (value, g)));
        let is_size = prefix == "text" && groups.get("fontSize").is_some_and(|g| g.has(value));
        // `w-1/2` is one name. In `bg-white/50` the end is an opacity, and in `text-sm/6` a line height.
        let end = c.modifier.filter(|m| m.bytes().all(|b| b.is_ascii_digit()));
        if let Some((name, group)) = color.filter(|_| c.modifier.is_some() && !is_size) {
            if let Some(value) = group.solid.get(name) {
                let why = format!("`{name}` is `{value}` in the config, and Tailwind 3 cannot give that an opacity, so this class does nothing. Use a colour without an opacity, or put `<alpha-value>` in the config.");
                return Some(Missing { why, instead: None });
            }
            let share = end.filter(|m| !groups.get("opacity").is_some_and(|g| g.has(m)))?;
            let why = format!("`{share}` is no step of the opacity in Tailwind 3, so this class does nothing.");
            let instead = to(&format!("/{share}"), &format!("/[{}]", share.parse::<f64>().ok()? / 100.0));
            return Some(Missing { why, instead });
        }
        let fraction = end.filter(|_| !is_size).map(|end| format!("{value}/{end}"));
        let value = fraction.as_deref().unwrap_or(value);
        let wanted = step(value);
        let only_steps = meant.bare.iter().any(|b| b == "number");
        let exists = |(_, inner, p): (&str, &str, &'static Prefix)| match &fraction {
            Some(all) => of(p).any(|(_, g)| g.has(all)),
            None => of(p).any(|(_, g)| g.has(inner)),
        };
        if THREE.own.splits(c.base).any(exists) || only_steps && wanted.is_none() {
            return None;
        }

        let names = || of(meant).flat_map(|(_, g)| &g.names).filter(|n| !n.ends_with('*') && !is_palette(n)).map(String::as_str);
        let near = match wanted {
            Some((kind, wanted)) => {
                // Next to `-z-1` a zero would take the sign away.
                let is_negative = c.full[behind_variants(c)..].trim_start_matches('!').starts_with('-');
                let steps = names().filter_map(|n| Some((n, step(n)?))).filter(|(_, (k, x))| *k == kind && (!is_negative || *x > 0.0));
                let far = |(_, (_, x)): &(&str, (bool, f64))| (x - wanted).abs();
                steps.min_by(|a, b| far(a).total_cmp(&far(b))).map(|(n, _)| n)
            }
            None => names::without_shade(value, names()).or_else(|| nearest(value, names())),
        };
        let start = format!("{prefix}-");
        // `rounded-t` is a class, and `gap-x` only the start of one. Tailwind 4 knows the difference.
        let is_whole = |n: &&str| n.starts_with(&start) && (!THREE.own.prefixes.contains_key(*n) || Names::default().has(&parse(n, 0)));
        let near = near.map(|n| format!("{start}{n}")).or_else(|| nearest(c.base, THREE.own.names.iter().map(String::as_str).filter(is_whole)).map(str::to_string));
        if near.is_none() && names::WORDS.contains(&prefix) {
            return None;
        }
        let why = match Names::default().has(c) {
            true => "Only Tailwind 4 makes a class of this. With Tailwind 3 it does nothing.",
            false => "This class does not exist, so it does nothing.",
        };
        let hint = near.as_ref().map_or("Use a name that the theme has.".to_string(), |n| format!("The nearest name is `{n}`."));
        // A step that the theme does not have can stand in brackets, as in `aspect-[3/4]`.
        let near = near.or_else(|| only_steps.then(|| format!("{start}[{value}]")));
        Some(Missing { why: format!("{why} {hint}"), instead: near.and_then(|n| to(&format!("{start}{value}"), &n)) })
    }

    /// `Some` for a variant that only Tailwind 4 knows, with the words for it in Tailwind 3 when there are any.
    fn newer_variant(&self, v: &str) -> Option<Option<String>> {
        // `group-aria-invalid/row` asks the same of an element around this one.
        let (whose, state) = ["group-", "peer-"].iter().find_map(|w| Some((*w, v.strip_prefix(w)?))).unwrap_or(("", v));
        let (state, name) = state.split_once('/').map_or((state, String::new()), |(s, n)| (s, format!("/{n}")));
        let is_open = state.split_once('-').is_some_and(|(group, _)| self.words.contains(&format!("{group}-*")));
        if is_open || self.words.contains(v) || self.words.contains(state) {
            return None;
        }
        let to = |other: String| Some(Some(format!("{whose}{other}{name}")));
        let word = |start: &str| state.strip_prefix(start).filter(|s| s.starts_with(|c: char| c.is_ascii_alphabetic()));
        // What a selector says: `:disabled` for `has-disabled:`, and `.x` for `not-[.x]:`.
        let asks = |s: &str| pseudo(s).map(|p| format!(":{p}")).or_else(|| Some(s.strip_prefix('[')?.strip_suffix(']')?.trim_start_matches('&').into()));
        if let Some(s) = word("aria-").filter(|s| !ARIA.contains(s)) {
            return if self.groups.is_none() { None } else { to(format!("aria-[{s}=true]")) };
        }
        if let Some(s) = word("data-") {
            return if self.groups.is_none() { None } else { to(format!("data-[{s}]")) };
        }
        if let Some(s) = word("has-") {
            return Some(asks(s).map(|p| format!("{whose}has-[{p}]{name}")));
        }
        if let Some(s) = state.strip_prefix("not-") {
            return Some(asks(s).filter(|_| whose.is_empty()).map(|p| format!("[&:not({p})]")));
        }
        let nth = [("nth-last-of-type-", "nth-last-of-type"), ("nth-of-type-", "nth-of-type"), ("nth-last-", "nth-last-child"), ("nth-", "nth-child")];
        if let Some((css, n)) = nth.iter().find_map(|(start, css)| Some((css, state.strip_prefix(start)?))) {
            return Some(whose.is_empty().then(|| format!("[&:{css}({})]", n.trim_matches(['[', ']']))));
        }
        if let Some((device, kind)) = state.split_once("pointer-").filter(|(d, k)| matches!(*d, "" | "any-") && matches!(*k, "coarse" | "fine" | "none")) {
            return to(format!("[@media({device}pointer:{kind})]"));
        }
        if let Some(size) = word("min-") {
            return Some(Some(size.into()));
        }
        // `[.is-last]:` stands for `[&:is(.is-last)]:` in Tailwind 4.
        if let Some(asks) = v.strip_prefix('[').and_then(|v| v.strip_suffix(']')).filter(|a| !a.contains('&') && !a.starts_with('@')) {
            let is_tag = asks.starts_with(|c: char| c.is_ascii_alphabetic());
            return Some(Some(if is_tag { format!("[&:is({asks})]") } else { format!("[&{asks}]") }));
        }
        let alone = ["**", "starting", "inert", "user-valid", "user-invalid", "details-content", "noscript", "inverted-colors"];
        let is_around = state.starts_with("in-") && state != "in-range";
        let is_container = v.starts_with('@') && !self.words.contains(CONTAINERS);
        (alone.contains(&state) || is_around || is_container || word("supports-").is_some() && self.groups.is_some()).then_some(None)
    }
}

/// The CSS for a state, for those that have one word.
fn pseudo(state: &str) -> Option<&str> {
    Some(match state {
        "first" => "first-child",
        "last" => "last-child",
        "only" => "only-child",
        "odd" => "nth-child(odd)",
        "even" => "nth-child(even)",
        "active" | "checked" | "disabled" | "empty" | "enabled" | "focus" | "focus-visible" | "focus-within" | "hover" | "indeterminate" | "invalid"
        | "placeholder-shown" | "read-only" | "required" | "valid" => state,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = r##"module.exports = {
  darkMode: ["class"],
  theme: {
    extend: {
      colors: {
        border: "hsl(var(--border))",
        ink: "var(--ink)",
        night: "rgb(var(--night) / <alpha-value>)",
        primary: { DEFAULT: "hsl(var(--primary))", foreground: "hsl(var(--primary-foreground))" },
        chart: { 1: "#111", 2: "#222" },
      },
      borderRadius: { lg: "var(--radius)", card: "12px" },
      spacing: { 18: "4.5rem", gutter: "20px" },
      aria: { invalid: 'invalid="true"' },
    },
  },
  plugins: [require("tailwindcss-animate"), ({ matchUtilities }) => matchUtilities({ "bg-grid": (v) => ({ backgroundImage: v }) })],
};"##;

    fn names(config: &str) -> Names3 {
        Names3::new(&[Config::read(config).unwrap()], [".text-fancy:hover { color: red }"])
    }

    #[test]
    fn classes_that_make_nothing() {
        let n = names(&CONFIG.replace("aria:", "more:"));
        for (class, why, instead) in [
            ("p-13", "Only Tailwind 4 makes a class of this. With Tailwind 3 it does nothing. The nearest name is `p-12`.", Some("p-12")),
            ("hover:-mt-13", "The nearest name is `mt-12`.", Some("hover:-mt-12")),
            ("-z-1", "The nearest name is `z-10`.", Some("-z-10")),
            ("space-x-.5", "This class does not exist, so it does nothing. The nearest name is `space-x-0.5`.", Some("space-x-0.5")),
            ("bg-primry", "This class does not exist, so it does nothing. The nearest name is `bg-primary`.", Some("bg-primary")),
            ("border-t-primary-foregroud", "The nearest name is `border-t-primary-foreground`.", Some("border-t-primary-foreground")),
            ("bg-chart-3", "The nearest name is `bg-chart-1`.", Some("bg-chart-1")),
            ("rounded-4xl", "The nearest name is `rounded-2xl`.", Some("rounded-2xl")),
            ("rounded-top", "The nearest name is `rounded-t`.", Some("rounded-t")),
            // `gap-x` is only the start of a class.
            ("gap-md", "Use a name that the theme has.", None),
            ("text-centre", "The nearest name is `text-center`.", Some("text-center")),
            ("bg-surface", "Use a name that the theme has.", None),
            ("grid-cols-13", "The nearest name is `grid-cols-12`.", Some("grid-cols-12")),
            ("rotate-7", "The nearest name is `rotate-6`.", Some("rotate-6")),
            ("w-1/7", "The nearest name is `w-1/6`.", Some("w-1/6")),
            ("aspect-3/4", "Use a name that the theme has.", Some("aspect-[3/4]")),
            // A new name in Tailwind 4 for something that Tailwind 3 has too.
            ("focus:outline-hidden", "`outline-hidden` came with Tailwind 4. With Tailwind 3 the class does nothing.", Some("focus:outline-none")),
            ("shadow-xs", "`shadow-xs` came with Tailwind 4.", Some("shadow-sm")),
            ("bg-linear-to-r", "`bg-linear-to-r` came with Tailwind 4.", Some("bg-gradient-to-r")),
            ("bg-(--sold)", "A variable in round brackets came with Tailwind 4.", Some("bg-[var(--sold)]")),
            ("md:text-(length:--size)", "A variable in round brackets came with Tailwind 4.", Some("md:text-[length:var(--size)]")),
            ("hover:-mt-2!", "`!` at the end came with Tailwind 4.", Some("hover:!-mt-2")),
            ("aria-invalid:border-primary", "`aria-invalid:` came with Tailwind 4.", Some("aria-[invalid=true]:border-primary")),
            ("dark:group-aria-invalid/row:p-2", "`group-aria-invalid/row:` came with Tailwind 4.", Some("dark:group-aria-[invalid=true]/row:p-2")),
            ("data-open:p-2", "`data-open:` came with Tailwind 4.", Some("data-[open]:p-2")),
            ("has-disabled:opacity-50", "`has-disabled:` came with Tailwind 4.", Some("has-[:disabled]:opacity-50")),
            ("has-data-[slot=icon]:p-2", "`has-data-[slot=icon]:` came with Tailwind 4.", None),
            ("pointer-coarse:p-2", "`pointer-coarse:` came with Tailwind 4.", Some("[@media(pointer:coarse)]:p-2")),
            ("**:data-[slot=x]:p-2", "`**:` came with Tailwind 4.", None),
            ("not-last:p-2", "`not-last:` came with Tailwind 4.", Some("[&:not(:last-child)]:p-2")),
            ("not-[.x]:p-2", "`not-[.x]:` came with Tailwind 4.", Some("[&:not(.x)]:p-2")),
            ("not-dark:p-2", "`not-dark:` came with Tailwind 4.", None),
            ("nth-3:p-2", "`nth-3:` came with Tailwind 4.", Some("[&:nth-child(3)]:p-2")),
            ("nth-last-of-type-[2n+1]:p-2", "came with Tailwind 4.", Some("[&:nth-last-of-type(2n+1)]:p-2")),
            ("in-focus:p-2", "`in-focus:` came with Tailwind 4.", None),
            ("min-md:p-2", "`min-md:` came with Tailwind 4.", Some("md:p-2")),
            ("@md:p-2", "`@md:` came with Tailwind 4.", None),
            ("@container/card", "`@container` came with Tailwind 4.", None),
            // Whole families of classes.
            ("field-sizing-content", "`field-sizing-content` came with Tailwind 4.", None),
            ("text-shadow-sm", "`text-shadow-sm` came with Tailwind 4.", None),
            ("inset-ring-primary/20", "`inset-ring-primary` came with Tailwind 4.", None),
            ("mask-t-from-[40%]", "came with Tailwind 4.", None),
            ("rotate-x-45", "`rotate-x-45` came with Tailwind 4.", None),
            ("items-center-safe", "`items-center-safe` came with Tailwind 4.", None),
            ("[.border-b]:pb-6", "`[.border-b]:` came with Tailwind 4.", Some("[&.border-b]:pb-6")),
            ("*:[span]:flex", "`[span]:` came with Tailwind 4.", Some("*:[&:is(span)]:flex")),
            // The opacity.
            ("bg-white/8", "`8` is no step of the opacity in Tailwind 3, so this class does nothing.", Some("bg-white/[0.08]")),
            ("bg-ink/50", "`ink` is `var(--ink)` in the config, and Tailwind 3 cannot give that an opacity", None),
            ("text-current/50", "`current` is `currentColor` in the config", None),
        ] {
            let got = n.missing(&parse(class, 0)).unwrap_or_else(|| panic!("{class} is there"));
            assert!(got.why.contains(why), "{class}: {}", got.why);
            assert_eq!(got.instead.as_deref(), instead, "{class}");
        }
    }

    #[test]
    fn classes_that_work() {
        let n = names(CONFIG);
        for class in [
            "p-4", "p-0.5", "p-18", "px-gutter", "-mt-2", "hover:!-mt-2", "w-1/2", "-translate-x-1/2", "max-w-screen-lg", "max-w-prose", "min-w-4", "h-dvh",
            "bg-primary", "bg-primary/50", "bg-primary/[0.08]", "bg-night/80", "bg-ink", "text-primary-foreground", "bg-chart-2", "bg-red-500/20",
            "border", "border-2", "border-border", "rounded", "rounded-t-card", "rounded-card", "shadow", "shadow-inner", "ring-2", "ring-offset-2",
            "text-sm", "text-sm/6", "text-center", "bg-gradient-to-r", "from-10%", "from-primary", "bg-opacity-50", "flex-shrink-0", "outline-none",
            "aria-invalid:p-2", "aria-checked:p-2", "group-aria-expanded:p-2", "data-[open]:p-2", "has-[:checked]:p-2", "[&.x]:p-2", "[@media(pointer:coarse)]:p-2",
            "group-hover/row:p-2", "peer-disabled:opacity-50", "*:p-2", "supports-[display:grid]:p-2",
            "in-range:p-2", "min-[30rem]:p-2", "max-md:p-2", "max-[30rem]:p-2", "open:p-2", "forced-colors:p-2", "print:p-2", "placeholder:p-2",
            "fill-mode-forwards", "animate-in", "fade-in-0", "duration-300", "bg-grid-small", "text-fancy",
            "max-w-screen-md", "scrollbar-thin-ish", "mask-title", "w-[37px]", "bg-[var(--sold)]", "grid-cols-[1fr_auto]", "aspect-[3/4]", "top-bar", "order-list", "content-wrapper", "flex", "nonsense", "scale-105",
        ] {
            assert_eq!(n.missing(&parse(class, 0)), None, "{class}");
        }
    }

    #[test]
    fn code_can_add_names() {
        let gap = |from: &str, to: &str| names(&CONFIG.replace(from, to)).gap;
        assert_eq!(gap("", ""), None);
        assert_eq!(gap("require(\"tailwindcss-animate\")", "require(\"daisyui\")").as_deref(), Some("`daisyui` in tailwind.config can add names"));
        assert_eq!(gap("darkMode:", "presets: [require(\"@acme/theme\")], darkMode:").as_deref(), Some("the preset `@acme/theme` can add names"));
        assert_eq!(gap("aria:", "...more, aria:").as_deref(), Some("code in tailwind.config makes a part of the theme"));
        // One group is enough, also when the names of the others are known.
        for (from, to) in [("chart: {", "...brand, chart: {"), ("borderRadius: {", "borderRadius: radii, more: {"), ("ink: \"var(--ink)\"", "ink: palette")] {
            assert_eq!(gap(from, to).as_deref(), Some("code in tailwind.config makes a part of the theme"), "{to}");
        }
        assert_eq!(gap("darkMode:", "prefix: \"tw-\", darkMode:").as_deref(), Some("Tailwind has a prefix here"));
        assert!(gap("darkMode:", "separator: \"_\", darkMode:").is_some() && gap("darkMode:", "prefix: \"\", separator: \":\", darkMode:").is_none());
        assert_eq!(Names3::new(&[], []).gap.as_deref(), Some("tailwind.config cannot be read"));

        // Names with one of these in front are the only ones that nobody knows.
        let open = names(&CONFIG.replace("chart: {", "...brand, chart: { ...charts,").replace("borderRadius: {", "borderRadius: radii, more: {"));
        let missing = |class: &str| open.missing(&parse(class, 0)).is_some();
        assert_eq!(["bg-anything", "rounded-anything", "p-13", "shadow-xs", "data-open:p-2"].map(missing), [false, false, true, true, true]);

        // The same for `data-open:` and the like.
        for to in ["data: states, aria:", "data: { ...states }, aria:"] {
            assert_eq!(gap("aria:", to).as_deref(), Some("code in tailwind.config makes a part of the theme"), "{to}");
            let open = names(&CONFIG.replace("aria:", to));
            let missing = |class: &str| open.missing(&parse(class, 0)).is_some();
            assert_eq!(["data-open:p-2", "group-data-open:p-2", "aria-invalid:p-2", "supports-grid:p-2"].map(missing), [false, false, false, true], "{to}");
        }

        // The plugin for these is one that is known.
        let sizes = names(&CONFIG.replace("[require(\"tailwindcss-animate\")", "[require(\"@tailwindcss/container-queries\")"));
        assert_eq!(["@container", "@md:p-2"].map(|c| sizes.missing(&parse(c, 0))), [None, None]);

        // What came with Tailwind 4 is known without the theme.
        let closed = names(&CONFIG.replace("tailwindcss-animate", "daisyui"));
        let missing = |class: &str| closed.missing(&parse(class, 0)).is_some();
        assert_eq!(["bg-base-100", "p-13", "bg-(--sold)", "has-disabled:p-2"].map(missing), [false, false, true, true]);
    }
}
