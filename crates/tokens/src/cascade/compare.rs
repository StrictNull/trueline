//! Whether a variable has the same value before and after, whatever the page looks like.

use super::Cascade;
use super::selectors::{Case, Fact};
use crate::Color;
use std::collections::{BTreeMap, BTreeSet};

/// Names that Tailwind keeps when a shorter group goes: `--text-*` is not about `--text-shadow-sm`.
const APART: [(&str, &[&str]); 5] = [
    ("--font", &["--font-weight", "--font-size"]),
    ("--inset", &["--inset-shadow", "--inset-ring"]),
    ("--text", &["--text-color", "--text-decoration-color", "--text-decoration-thickness", "--text-indent", "--text-shadow", "--text-underline-offset"]),
    ("--grid-column", &["--grid-column-start", "--grid-column-end"]),
    ("--grid-row", &["--grid-row-start", "--grid-row-end"]),
];

/// Whether `--spacing-*: initial` in a theme takes this name away. It takes `--spacing` too.
pub(super) fn clears(reset: &str, name: &str) -> bool {
    let Some(group) = reset.strip_suffix("-*").filter(|_| reset != "--*") else { return reset == "--*" };
    let apart = APART.iter().find(|(of, _)| *of == group).map_or(&[][..], |(_, all)| all);
    name.starts_with(group) && !apart.iter().any(|a| name.starts_with(a))
}

/// `[data-theme=dark]` and `[data-theme=light]` cannot both be on one element.
fn exclude(a: &Fact, b: &Fact) -> bool {
    let attribute = |f: &Fact| match f {
        Fact::Own(text) => text.strip_prefix('[')?.split_once('=').map(|(name, _)| name.trim_end_matches(['~', '|', '^', '$', '*']).to_string()),
        _ => None,
    };
    a != b && attribute(a).is_some() && attribute(a) == attribute(b)
}

/// In words, for a message.
fn describe(world: &BTreeSet<&Fact>) -> String {
    let words: Vec<String> = world.iter().filter_map(|f| match f {
        Fact::Root => None,
        Fact::Body => Some("on the body".to_string()),
        Fact::Own(what) => Some(format!("with {what}")),
        Fact::Around(what) => Some(format!("inside {what}")),
        Fact::Asks(what) if what == "dark" => Some("when the system is dark".to_string()),
        Fact::Asks(what) => Some(format!("with {what}")),
    }).collect();
    let place = if world.contains(&Fact::Root) || world.contains(&Fact::Body) { "" } else { "in a part of the page" };
    [place.to_string(), words.join(" and ")].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// One way in which a variable gets a value in one kind of place, by what is not certain there. `None` stands for no value.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Way<'w> {
    asks: BTreeMap<&'w Fact, bool>,
    value: Option<&'w str>,
}

impl<'w> Way<'w> {
    fn facts(&self, wanted: bool) -> impl Iterator<Item = &'w Fact> {
        self.asks.iter().filter(move |(_, w)| **w == wanted).map(|(fact, _)| *fact)
    }

    fn holds(&self, world: &[&Fact]) -> bool {
        self.asks.iter().all(|(fact, wanted)| world.contains(fact) == *wanted)
    }
}

/// What counts in one kind of place, where `is_true` knows some of the facts. The last one always holds.
fn here<'w>(ways: &'w [(Case, String)], is_true: impl Fn(&Fact) -> Option<bool>) -> Vec<Way<'w>> {
    let mut out = Vec::new();
    for (case, value) in ways {
        if case.facts.iter().all(|(fact, wanted)| is_true(fact).is_none_or(|is| is == *wanted)) {
            let asks: BTreeMap<&Fact, bool> = case.facts.iter().filter(|(fact, _)| is_true(fact).is_none()).map(|(fact, wanted)| (fact, *wanted)).collect();
            let is_last = asks.is_empty();
            out.push(Way { asks, value: Some(value) });
            if is_last {
                return out;
            }
        }
    }
    out.push(Way { asks: BTreeMap::new(), value: None });
    out
}

/// What is true in the smallest world where two lists of ways give another value. `None` when there is no such world.
///
/// All worlds would be too many when hundreds of classes set one variable. The smallest one has what a way from each list asks,
/// and beyond that only facts that keep a stronger way from counting, as `.light` does with `:not(.light)`.
fn apart<'w>(old: &[Way<'w>], new: &[Way<'w>]) -> Option<Vec<&'w Fact>> {
    if old == new {
        return None;
    }
    // Where a way that is in both lists counts in one of them, only an earlier one can count in the other.
    let until = |list: &[Way], other: &[Way]| -> Vec<usize> {
        let places: BTreeMap<&Way, usize> = other.iter().enumerate().map(|(i, way)| (way, i)).collect();
        list.iter().map(|way| places.get(way).copied().unwrap_or(other.len())).collect()
    };
    let (in_new, in_old) = (until(old, new), until(new, old));
    // The largest fact first, so that a world comes before all that have more in them.
    let world = |facts: &mut dyn Iterator<Item = &'w Fact>| -> Vec<&'w Fact> { facts.collect::<BTreeSet<_>>().into_iter().rev().collect() };
    let fits = |world: &[&Fact], fact: &Fact| !world.iter().any(|other| exclude(other, fact));
    let mut worlds: BTreeSet<Vec<&Fact>> = BTreeSet::new();
    for (i, was) in old.iter().enumerate() {
        for (j, is) in new[..in_new[i]].iter().enumerate() {
            if i < in_old[j] && was.value != is.value {
                let both = world(&mut was.facts(true).chain(is.facts(true)));
                if both.iter().all(|fact| fits(&both, fact)) {
                    worlds.insert(both);
                }
            }
        }
    }
    while let Some(now) = worlds.pop_first() {
        let [was, is] = [old, new].map(|list| list.iter().find(|way| way.holds(&now)).expect("the last one always holds"));
        if was.value != is.value {
            return Some(now);
        }
        for fact in was.facts(false).chain(is.facts(false)).filter(|fact| fits(&now, fact)) {
            worlds.insert(world(&mut now.iter().copied().chain([fact])));
        }
    }
    None
}

/// Where a variable gets another value than it had, in words. `None` when every element keeps what it has.
pub fn differs(before: &Cascade, after: &Cascade, name: &str) -> Option<String> {
    let none = Vec::new();
    let (old, new) = (before.rules.get(name).unwrap_or(&none), after.rules.get(name).unwrap_or(&none));
    let ways = |c: &Cascade| -> Vec<(Case, String)> { c.ways(before, name, 0).into_iter().map(|(case, value)| (case, plain(name, value))).collect() };
    let (was, is) = (ways(before), ways(after));
    let asked: BTreeSet<&Fact> = was.iter().chain(&is).flat_map(|(case, _)| case.facts.keys())
        // No part of the app has a class that is new. The settings of a visitor count, also when nothing asked for them before.
        .filter(|f| before.facts.contains(f) || matches!(f, Fact::Asks(_))).collect();
    for place in [Some(&Fact::Root), Some(&Fact::Body), None] {
        let is_true = |fact: &Fact| match fact {
            Fact::Root | Fact::Body => Some(place == Some(fact)),
            Fact::Around(_) if place == Some(&Fact::Root) => Some(false),
            _ => if asked.contains(fact) { None } else { Some(false) },
        };
        if let Some(open) = apart(&here(&was, is_true), &here(&is, is_true)) {
            let world: BTreeSet<&Fact> = open.into_iter().chain(place).collect();
            let show = |c: &Cascade| c.winner(name, &|f| world.contains(f)).map_or("nothing".to_string(), |r| r.value.clone());
            let place = describe(&world);
            let place = if place.is_empty() { String::new() } else { format!(" {place}") };
            return Some(format!("{name} is {} and would become {}{place}", show(before), show(after)));
        }
    }
    let entry = |c: &Cascade| c.theme.get(name).cloned();
    match (entry(before), entry(after)) {
        (Some(_), None) => Some(format!("{name} would no longer be a class")),
        (None, Some(_)) if !old.is_empty() => Some(format!("{name} would become a class")),
        // `--color-*: initial` only takes names away.
        (Some(was), Some(is)) if !name.ends_with('*') => {
            // A fixed value that nothing else sets is the same either way.
            let same = |a: &str, b: &str| plain(name, a) == plain(name, b);
            let fixed = was.inline && !was.value.contains("var(") && new.len() == 1 && same(&was.value, &is.value);
            let is_same = fixed || same(&was.in_class(name), &is.in_class(name));
            // Code can put such a name together, as in `var(--color-chart-${i})`, and then no text has it.
            let is_lost = was.is_static && is.inline && !is.is_static && new.len() == 1;
            let what = if is_lost { "would only be there for classes" } else { "would be read in another place" };
            (is_lost || !is_same).then(|| format!("{name} {what}"))
        }
        _ => None,
    }
}

/// The variable in `var(--other)`.
pub(super) fn only_reads(value: &str) -> Option<&str> {
    let name = value.trim().strip_prefix("var(")?.strip_suffix(')')?.trim();
    (name.starts_with("--") && !name.contains([',', '('])).then_some(name)
}

/// Features of a font are texts, and everything else that starts like this is a list of fonts.
fn is_font(name: &str) -> bool {
    name.contains("font") && !["feature", "variation", "weight", "size"].iter().any(|w| name.contains(w))
}

/// One way of writing for values that a browser treats the same. A sum stays a sum, because its parts can change.
pub fn plain(name: &str, value: &str) -> String {
    let text = value.trim();
    // `24 95% 53%` only is a colour inside `hsl()`.
    let bare = |text: &str| text.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '.' | '-'));
    if let Some(c) = Color::parse_css(text).filter(|_| !bare(text)) {
        return c.hex();
    }
    let (mut out, mut rest) = (String::new(), text);
    while let Some(c) = rest.chars().next() {
        let word = rest.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '#' | '-' | '.' | '%' | '_') || !c.is_ascii())).unwrap_or(rest.len());
        let call = if word > 0 && rest[word..].starts_with('(') { rest.find(')').map(|e| e + 1) } else { None };
        let color = [call, Some(word).filter(|w| *w > 0)].into_iter().flatten().find_map(|e| Some((Color::parse_css(rest[..e].trim())?, e)));
        if let Some((color, end)) = color.filter(|(_, e)| !bare(&rest[..*e])) {
            out += &color.hex();
            rest = &rest[end..];
        } else if word > 0 {
            out += &number(&rest[..word]);
            rest = &rest[word..];
        } else if matches!(c, '"' | '\'') {
            let end = rest[1..].find(c).map_or(rest.len(), |e| e + 2);
            let inner = &rest[1..end.max(2) - 1];
            // Quotes around the name of a font only matter when it could not do without.
            let free = is_font(name) && inner.split(' ').all(|w| w.starts_with(|c: char| c.is_alphabetic() || matches!(c, '-' | '_')));
            out += &if free { inner.to_string() } else { format!("\"{inner}\"") };
            rest = &rest[end..];
        } else {
            let gap = rest.find(|c: char| !c.is_whitespace()).unwrap_or(rest.len());
            let sign = rest[gap..].chars().next();
            let tight = |c: char| matches!(c, ',' | '(' | ')' | '/' | '*');
            if gap > 0 {
                if !out.ends_with(tight) && !sign.is_none_or(tight) {
                    out.push(' ');
                }
                rest = &rest[gap..];
            } else {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    out
}

/// `.50rem` is `0.5rem`.
fn number(word: &str) -> String {
    let digits = word.trim_start_matches(['-', '+']);
    if !digits.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
        return word.to_string();
    }
    let end = word.rfind(|c: char| c.is_ascii_digit()).map_or(0, |i| i + 1);
    word[..end].parse::<f64>().map_or_else(|_| word.to_string(), |n| format!("{n}{}", &word[end..]))
}
