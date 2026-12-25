//! Tailwind 4: a stylesheet with `@theme`, and a class helper that knows the token names.

mod merge;
#[cfg(test)]
mod tests;
mod triggers;
mod variables;

pub use triggers::triggers;
pub(crate) use triggers::parts;
pub use variables::{clashes, is_in_theme};
pub(crate) use variables::{Form, Place, Variable, Variables, fluid, number};

use self::merge::{MERGE_2, MERGE_3};
use self::triggers::{is_trigger, of_page};
use self::variables::{TAILWIND_SHADOWS, place, references, variables};
use crate::{File, GENERATED};
use std::collections::{BTreeMap, BTreeSet};
use trueline_tokens::EXTENSION;
use trueline_tokens::cascade::{split, weight};
use trueline_tokens::dtcg::{Problem, Tokens, reference};
use trueline_tokens::names::css_variable;
use trueline_tokens::resolver::{Input, Resolver};

/// The line that says what `dark:` in a class means, as one of the names that an app keeps.
pub const DARK_VARIANT: &str = "@custom-variant dark";
/// The variant that follows the tokens in an app that has a `dark:` of its own.
pub const OTHER_DARK: &str = "ui-dark";
const PAGE: &str = "color.surface.page";

pub fn files(resolver: &Resolver) -> Result<Vec<File>, Vec<Problem>> {
    app(resolver, &Own::default(), None)
}

/// What the stylesheet of an app does itself.
#[derive(Debug, Clone, Default)]
pub struct Own {
    /// Variables that it sets, so they are not written here.
    pub keep: BTreeSet<String>,
    /// Selectors of parts of a page where it sets variables again, each with the names that point at one of those. A name keeps
    /// the value that it got on the page, so it has to come again there.
    pub parts: BTreeMap<String, Vec<String>>,
}

/// `merge` is the version of tailwind-merge that the app has.
pub fn app(resolver: &Resolver, own: &Own, merge: Option<u32>) -> Result<Vec<File>, Vec<Problem>> {
    let t = Tailwind { own: own.clone(), ..Tailwind::new(resolver)? };
    Ok(vec![
        File { path: "trueline.css".into(), text: t.stylesheet() },
        File { path: "trueline.ts".into(), text: t.helper_for(merge.unwrap_or(3)) + POPUPS },
    ])
}

/// The part of the class helper that only the components need, and there are none for Tailwind 3.
const POPUPS: &str = concat!("\n", include_str!("../../../../adapters/react-tailwind/popups.ts"));

/// The variables a mode changes.
pub(crate) struct Block {
    pub(crate) modifier: String,
    pub(crate) context: String,
    pub(crate) triggers: Vec<String>,
    pub(crate) changes: Variables,
    /// The way back to what a page has without any switch.
    is_usual: bool,
}

impl Block {
    /// The parts of a page that it can be switched on in, also those that only do it when the system asks.
    fn places(&self) -> impl Iterator<Item = &str> {
        self.triggers.iter().map(|t| parts(t).1).filter(|e| of_page(e).is_none())
    }

    /// Those that always switch it on.
    fn switches(&self) -> impl Iterator<Item = &str> {
        self.triggers.iter().map(|t| parts(t)).filter(|(media, e)| media.is_none() && of_page(e).is_none()).map(|(_, e)| e)
    }
}

/// Selectors of parts of a page, with the variables that come again there.
type Again<'t> = Vec<(&'t str, BTreeSet<&'t str>)>;

pub struct Tailwind {
    pub(crate) base: Variables,
    pub(crate) blocks: Vec<Block>,
    /// What it keeps has a value here too.
    pub(crate) own: Own,
    /// Colours that only stand on some others, such as the text of a button, each with those.
    pub(crate) grounds: BTreeMap<String, Vec<String>>,
}

/// A value with its variables filled in. A variable that only the app sets stays, such as a font of Next.js.
fn fill<'v>(value: &str, find: &dyn Fn(&str) -> Option<&'v Variable>, inside: &mut Vec<String>) -> String {
    let (mut out, mut rest) = (String::new(), value);
    while let Some(start) = rest.find("var(")
        && let Some(end) = rest[start..].find(')').map(|e| start + e)
    {
        let name = &rest[start + 4..end];
        out += &rest[..start];
        match find(name).filter(|_| !inside.iter().any(|n| n == name)) {
            Some(v) => {
                inside.push(name.to_string());
                out += &fill(&v.value, find, inside);
                inside.pop();
            }
            None => out += &rest[start..=end],
        }
        rest = &rest[end + 1..];
    }
    out + rest
}

/// The colours that only stand on some others, by what the tokens say about contrast. One for the page, or for something that the
/// page shows through, can be anywhere.
fn grounds(tokens: &Tokens) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for (path, t) in &tokens.tokens {
        let rules = t.extensions[EXTENSION]["contrast"].as_array().into_iter().flatten();
        let on: Vec<&str> = rules.filter_map(|rule| reference(&rule["on"])).collect();
        let is_open = |path: &&str| *path == PAGE || tokens.color(path).is_some_and(|c| c.alpha < 1.0);
        if !on.is_empty() && !on.iter().any(is_open) {
            let names = on.iter().filter_map(|path| Some(css_variable(path, &tokens.tokens.get(*path)?.extensions)));
            out.insert(css_variable(path, &t.extensions), names.collect());
        }
    }
    out
}

fn load(resolver: &Resolver, input: &Input, three: bool) -> Result<Variables, Vec<Problem>> {
    variables(&resolver.usable(input)?, three).map_err(|p| vec![p])
}

impl Tailwind {
    /// Tries every combination of modes, and says where the browser would show something else than the tokens.
    pub fn new(resolver: &Resolver) -> Result<Self, Vec<Problem>> {
        Self::checked(resolver, false)
    }

    /// The same with colours in the form that themes for Tailwind 3 have.
    pub(crate) fn three(resolver: &Resolver) -> Result<Self, Vec<Problem>> {
        Self::checked(resolver, true)
    }

    fn checked(resolver: &Resolver, three: bool) -> Result<Self, Vec<Problem>> {
        let me = Self::read(resolver, three)?;
        let mut wrong = Vec::new();
        for input in resolver.inputs() {
            let tokens = resolver.usable(&input)?;
            if let Some((name, a, b)) = clashes(&tokens).into_iter().next() {
                let what = format!("{a} and {b} are both `{name}` in CSS, and have different values");
                return Err(vec![Problem::new(b, format!("{what}. Keep one of them, or give one another name with `css` in its `$extensions`"))]);
            }
            let shown = me.shown(&input);
            for (name, v) in variables(&tokens, three).map_err(|p| vec![p])? {
                let shown = shown(&name);
                if shown.as_deref() != Some(v.literal.as_str()) {
                    let mode: Vec<&str> = input.values().map(String::as_str).collect();
                    wrong.push(Problem::new(
                        &name,
                        format!(
                            "with {} the tokens say {}, but the browser would show {}. Use a reference to another token instead of a fixed value in one of these modes",
                            mode.join(" and "), v.literal, shown.unwrap_or_else(|| "nothing".into())
                        ),
                    ));
                }
            }
        }
        if wrong.is_empty() { Ok(me) } else { Err(wrong) }
    }

    /// The same without trying the combinations, for tokens that were tried already, and for an editor that draws again on every
    /// move of a slider.
    pub fn unchecked(resolver: &Resolver, three: bool) -> Result<Self, Vec<Problem>> {
        Self::read(resolver, three)
    }

    fn read(resolver: &Resolver, three: bool) -> Result<Self, Vec<Problem>> {
        let default = resolver.inputs().remove(0);
        let usual = resolver.usable(&default)?;
        let (base, grounds) = (variables(&usual, three).map_err(|p| vec![p])?, grounds(&usual));
        let mut blocks: Vec<Block> = Vec::new();
        for (modifier, contexts) in resolver.contexts() {
            for context in contexts.into_iter().filter(|c| Some(c) != default.get(&modifier)) {
                let mut input = default.clone();
                input.insert(modifier.clone(), context.clone());
                let tokens = resolver.usable(&input)?;
                let mut changes = variables(&tokens, three).map_err(|p| vec![p])?;
                // A theme repeats what its files say. On a page where something else changed the variable, a dark part
                // would keep that value otherwise.
                let own = resolver.sets(&modifier, &context).map_err(|p| vec![p])?;
                let (always, sometimes): (Vec<&String>, Vec<&String>) =
                    own.iter().partition(|p| modifier == "theme" || tokens.tokens.get(*p).is_some_and(|t| place(t).is_some()));
                let variable = |p: &String| Some(css_variable(p, &tokens.tokens.get(p)?.extensions));
                let [always, sometimes] = [always, sometimes].map(|paths| paths.into_iter().filter_map(variable).collect::<Vec<_>>());
                let is_of = |own: &[String], name: &str| {
                    own.iter().any(|o| name.strip_prefix(o.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with("--")))
                };
                let is_new = |name: &String, v: &Variable| base.get(name).is_none_or(|b| if v.place.is_some() { b.value != v.value } else { b != v });
                // A brand can ask for the usual value where an earlier mode has another one, as long as it has that value next to
                // all of them.
                let others: Vec<&Block> = blocks.iter().filter(|b| b.modifier != modifier).collect();
                let differs = |name: &String, v: &Variable| others.iter().any(|b| b.changes.get(name).is_some_and(|other| other.value != v.value));
                let mut asked: BTreeSet<String> =
                    changes.iter().filter(|(name, v)| !is_new(name, v) && is_of(&sometimes, name) && differs(name, v)).map(|(name, _)| name.clone()).collect();
                for b in &others {
                    if !asked.is_empty() {
                        let both = input.clone().into_iter().chain([(b.modifier.clone(), b.context.clone())]).collect();
                        let there = load(resolver, &both, three)?;
                        asked.retain(|name| there.get(name).is_some_and(|t| t.value == changes[name].value));
                    }
                }
                changes.retain(|name, v| is_new(name, v) || is_of(&always, name) || asked.contains(name));
                blocks.push(Block { triggers: triggers(resolver, &modifier, &context), modifier: modifier.clone(), context, changes, is_usual: false });
            }
        }
        // The way back, for a light section on a dark page. First, so that every other mode still wins.
        for (modifier, context) in default {
            let (mine, others): (Vec<&Block>, Vec<&Block>) = blocks.iter().partition(|b| b.modifier == modifier);
            // A mode that asks for the usual value says the same as the way back.
            let elsewhere = |name: &String| others.iter().any(|b| b.changes.get(name).is_some_and(|v| base.get(name).is_none_or(|usual| usual.value != v.value)));
            // Only the theme is repeated in sections, so other modes can go back only where nothing else has a say.
            if modifier != "theme" && mine.iter().any(|b| b.changes.keys().any(elsewhere)) {
                continue;
            }
            let names = mine.iter().flat_map(|b| b.changes.keys());
            let changes = names.filter_map(|n| Some((n.clone(), base.get(n)?.clone()))).collect();
            blocks.insert(0, Block { triggers: triggers(resolver, &modifier, &context), modifier, context, changes, is_usual: true });
        }
        for b in &blocks {
            if let Some(odd) = b.triggers.iter().find(|t| !is_trigger(t)) {
                let hint = "Use a selector such as `.dark`, or a query such as `@media (prefers-color-scheme: dark)`";
                return Err(vec![Problem::new(&b.modifier, format!("`{odd}` cannot switch on {}. {hint}", b.context))]);
            }
        }
        Ok(Self { base, blocks, own: Own::default(), grounds })
    }

    /// What the browser makes of each variable when several modes apply at once.
    fn shown<'t>(&'t self, input: &Input) -> impl Fn(&str) -> Option<String> + 't {
        // The last one wins.
        let here: Vec<&Block> = self.blocks.iter().rev().filter(|b| input.get(&b.modifier) == Some(&b.context)).collect();
        move |name| {
            let find = |name: &str| here.iter().find_map(|b| b.changes.get(name)).or_else(|| self.base.get(name));
            Some(fill(&find(name)?.value, &find, &mut vec![name.to_string()]))
        }
    }

    /// Every class name part, by Tailwind namespace: `("--radius-", ["card", "control"])`.
    pub fn class_names(&self) -> BTreeMap<&'static str, Vec<String>> {
        let mut out: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for (space, rest) in self.base.iter().filter_map(|(name, v)| v.class(name)) {
            out.entry(space).or_default().push(rest);
        }
        out
    }

    /// Everything that the stylesheet sets and an app can keep: variables, with those that only stand between a colour and
    /// its class, and the variant for dark.
    pub fn names(&self) -> BTreeSet<String> {
        let variant = self.has_dark().then(|| DARK_VARIANT.to_string());
        self.base.iter().flat_map(|(name, v)| [name.clone(), v.theme_name(name)]).chain(variant).collect()
    }

    /// The names that point at one of these variables in some mode, also through another name. `is_new` leaves out the names that
    /// an app had before, because they look as they did. The text of a button only goes along with a colour of that button.
    pub fn followers(&self, of: &BTreeSet<String>, is_new: &dyn Fn(&str) -> bool) -> Vec<String> {
        let mut out = BTreeSet::new();
        loop {
            let changes = |name: &str| of.contains(name) || out.contains(name);
            let points = |v: &Variable| references(&v.value).any(changes);
            let fits = |name: &str| self.grounds.get(name).is_none_or(|on| on.iter().any(|ground| changes(ground)));
            let all = self.base.iter().chain(self.blocks.iter().flat_map(|b| &b.changes));
            let mine = all.filter(|(name, v)| v.place.is_none() && !changes(name) && is_new(name) && points(v) && fits(name));
            let more: Vec<String> = mine.map(|(name, _)| name.clone()).collect();
            if more.is_empty() {
                return out.into_iter().collect();
            }
            out.extend(more);
        }
    }

    /// What a block sets in our stylesheet.
    fn written<'t>(&'t self, b: &'t Block) -> impl Iterator<Item = (&'t String, &'t Variable)> {
        b.changes.iter().filter(|(name, _)| !self.own.keep.contains(*name))
    }

    /// The other choices of the same kind, such as light for dark.
    fn others<'t>(&'t self, b: &'t Block) -> impl Iterator<Item = &'t Block> {
        self.blocks.iter().filter(|other| other.modifier == b.modifier && other.context != b.context)
    }

    /// For every block the parts of a page where it comes again, because they switch on another mode, with what it sets there.
    /// A part of a page keeps what the modes around it made of a variable. That is wrong when the part sets a variable that a
    /// later mode sets too, and when a value refers to something that changes in that part.
    /// The first list has the usual values that come again, because what they refer to can change there.
    fn again<'t>(&'t self) -> (Again<'t>, Vec<Again<'t>>) {
        let (mut usual, mut out) = (Vec::new(), vec![Vec::new(); self.blocks.len()]);
        for (o, other) in self.blocks.iter().enumerate() {
            for element in other.places() {
                // Everything that is set on this element, and by which blocks.
                let mut there = BTreeMap::from([(o, other.changes.keys().map(String::as_str).collect::<BTreeSet<_>>())]);
                let mut follow: BTreeSet<&str> = BTreeSet::new();
                let count = |there: &BTreeMap<usize, BTreeSet<&str>>| there.values().map(BTreeSet::len).sum::<usize>();
                loop {
                    let before = count(&there) + follow.len();
                    // A mode that points a name somewhere else, in the same colour, does not have what follows that name.
                    for (name, v) in self.base.iter().filter(|(name, v)| v.place.is_none() && !other.changes.contains_key(*name)) {
                        let is_left = |to: &str| {
                            follow.contains(to) || there.iter().any(|(i, names)| names.contains(to) && !self.blocks[*i].changes.contains_key(name))
                        };
                        if !self.own.keep.contains(name) && references(&v.value).any(is_left) {
                            follow.insert(name);
                        }
                    }
                    for (i, b) in self.blocks.iter().enumerate().filter(|(_, b)| b.modifier != other.modifier) {
                        let loses = |name: &String| i < o && other.changes.contains_key(name);
                        let wins = |name: &String| follow.contains(name.as_str()) || there.range(..i).any(|(_, names)| names.contains(name.as_str()));
                        let is_set = |name: &str| follow.contains(name) || there.values().any(|names| names.contains(name));
                        let mut names: BTreeSet<&str> = self
                            .written(b)
                            .filter(|(name, v)| !loses(name) && (wins(name) || references(&v.value).any(is_set)))
                            .map(|(name, _)| name.as_str())
                            .collect();
                        // Nothing takes this mode away again inside the part, so all of it can come along, in one rule.
                        if !names.is_empty() && self.others(b).next().is_none() {
                            names = self.written(b).map(|(name, _)| name.as_str()).collect();
                        }
                        if !names.is_empty() {
                            there.entry(i).or_default().extend(names);
                        }
                    }
                    if count(&there) + follow.len() == before {
                        break;
                    }
                }
                for (i, names) in there.into_iter().filter(|(i, _)| *i != o) {
                    out[i].push((element, names));
                }
                if !follow.is_empty() {
                    usual.push((element, follow));
                }
            }
        }
        for (element, names) in &self.own.parts {
            // What does not point anywhere is the same there as around it, unless an earlier rule for this part says something else.
            let mut said: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
            let mut lines = |all: &'t Variables| -> BTreeSet<&'t str> {
                let mine = all.iter().filter(|(name, _)| names.contains(*name) && !self.own.keep.contains(*name));
                let is_needed = |(name, v): &(&'t String, &'t Variable)| {
                    let is_needed = said.get(name.as_str()).map_or_else(|| references(&v.value).next().is_some(), |s| s.iter().any(|other| *other != v.value));
                    if is_needed {
                        said.entry(name).or_default().insert(&v.value);
                    }
                    is_needed
                };
                mine.filter(is_needed).map(|(name, _)| name.as_str()).collect()
            };
            usual.push((element, lines(&self.base)));
            for (b, list) in self.blocks.iter().zip(&mut out) {
                list.push((element, lines(&b.changes)));
            }
        }
        usual.retain(|(_, names)| !names.is_empty());
        out.iter_mut().for_each(|list| list.retain(|(_, names)| !names.is_empty()));
        (usual, out)
    }

    /// The rules of the modes. Every one weighs as much as one class, so the order decides which mode wins, on one element and
    /// on several inside each other. It is the order in `resolutionOrder`.
    pub(crate) fn modes(&self) -> String {
        let mut out = String::new();
        let (usual, again) = self.again();
        let mut places: Vec<(String, Vec<&str>)> = Vec::new();
        for (element, names) in usual {
            let lines: String = names.iter().map(|name| format!("  {name}: {};\n", self.base[*name].value)).collect();
            match places.iter_mut().find(|(other, _)| *other == lines) {
                Some((_, elements)) => elements.push(element),
                None => places.push((lines, vec![element])),
            }
        }
        for (lines, elements) in places {
            out += &format!("\n:where({}) {{\n{lines}}}\n", elements.join(", "));
        }
        // The selectors of earlier modes of another kind that set the same names. One such as `:root.dark` weighs more than
        // `[data-contrast="more"]`, so on that element the later mode comes as `:root.dark:where([data-contrast="more"])` too.
        let mut heavy: Vec<BTreeSet<&str>> = Vec::new();
        for (k, b) in self.blocks.iter().enumerate() {
            let shares = |o: &Block| o.modifier != b.modifier && self.written(o).any(|(name, _)| b.changes.contains_key(name));
            let before = self.blocks[..k].iter().zip(&heavy).filter(|(o, _)| shares(o));
            let all = before.flat_map(|(o, h)| o.triggers.iter().map(|t| parts(t).1).chain(h.iter().copied())).filter(|h| weight(h) > [0, 1, 0]);
            heavy.push(all.collect());
        }
        for (k, (b, again)) in self.blocks.iter().zip(again).enumerate() {
            let changes: Vec<(&String, &Variable)> = self.written(b).collect();
            if changes.is_empty() {
                continue;
            }
            let nearer: Vec<&str> = self.others(b).flat_map(Block::switches).collect();
            // The system only has a say when nobody chose. A third theme stays, also when the selector for the system weighs more.
            let chosen = self.others(b).filter(|other| !other.is_usual).flat_map(|other| &other.triggers).map(|t| parts(t));
            let chosen: Vec<&str> = chosen.filter(|(media, _)| media.is_none()).map(|(_, element)| element).collect();
            let mut groups: Vec<(Option<&str>, Vec<&str>)> = Vec::new();
            for (media, element) in b.triggers.iter().map(|t| parts(t)) {
                match groups.iter_mut().find(|(m, _)| *m == media) {
                    Some((_, elements)) => elements.push(element),
                    None => groups.push((media, vec![element])),
                }
            }
            for (media, elements) in groups {
                let mut rule = |places: &[String], is_there: &dyn Fn(&str) -> bool| {
                    let (open, pad, close) = match media {
                        Some(media) => (format!("{media} {{\n  "), "    ", "  }\n}\n"),
                        None => (String::new(), "  ", "}\n"),
                    };
                    out += &format!("\n{open}{} {{\n", places.join(", "));
                    for (name, v) in changes.iter().filter(|(name, _)| is_there(name)) {
                        out += &format!("{pad}{name}: {};\n", v.value);
                    }
                    out += close;
                };
                let within = |part: &str| -> Vec<String> {
                    let one = |part: &str, outer: &str| {
                        let place = if outer == ":root" { part.to_string() } else { format!("{part}:where({outer} *)") };
                        // Not in a light part of a dark page, which is nearer than the page.
                        let around = if media.is_some() { String::new() } else { format!("{outer} ") };
                        let not: Vec<String> = nearer.iter().map(|other| format!("{other}, {around}{other} *")).collect();
                        if not.is_empty() { place } else { format!("{place}:where(:not({}))", not.join(", ")) }
                    };
                    // `.a, .b` is two parts, and what is asked of the page counts for both.
                    split(part, |c| c == ',').into_iter().flat_map(|part| elements.iter().map(move |outer| one(part, outer))).collect()
                };
                let (all, some): (Vec<_>, Vec<_>) = again.iter().partition(|(_, names)| names.len() == changes.len());
                let with = |e: &str| -> Vec<String> {
                    let on = |h: &&str| if e != ":root" { Some(format!("{h}:where({e})")) } else { of_page(h).map(|_| (*h).to_string()) };
                    std::iter::once(e.to_string()).chain(heavy[k].iter().filter(|h| weight(h) > weight(e)).filter_map(on)).collect()
                };
                let unless = |e: String| {
                    let not: Vec<&str> = chosen.iter().filter(|c| media.is_some() && !e.contains(**c)).copied().collect();
                    if not.is_empty() { e } else { format!("{e}:where(:not({}))", not.join(", ")) }
                };
                let own = elements.iter().flat_map(|e| with(e)).map(unless);
                rule(&own.chain(all.iter().flat_map(|(part, _)| within(part))).collect::<Vec<_>>(), &|_| true);
                for (part, names) in some {
                    rule(&within(part), &|name| names.contains(name));
                }
            }
        }
        out
    }

    /// Something switches a dark theme on.
    fn has_dark(&self) -> bool {
        let is_theme = |b: &&Block| b.modifier == "theme";
        self.blocks.iter().filter(is_theme).any(|b| b.context == "dark" && !b.triggers.is_empty())
            || self.blocks.iter().find(is_theme).is_some_and(|b| b.context == "dark")
    }

    /// What `dark:` in a class means. Without a line Tailwind follows the setting of the system.
    fn dark_variant(&self) -> Option<String> {
        let of = |context: &str| self.blocks.iter().find(|b| b.modifier == "theme" && b.context == context).map(|b| b.triggers.as_slice());
        let (dark, light) = (of("dark")?, of("light"));
        // The block of the default theme is the first one. On a page that is dark by default, `dark:` works without a switch.
        let is_default = self.blocks.iter().find(|b| b.modifier == "theme").is_some_and(|b| b.context == "dark");
        let system = "@media (prefers-color-scheme: dark)";
        if !is_default && dark == [system] || is_default && light == Some(&["@media (prefers-color-scheme: light)".to_string()]) || dark.is_empty() && !is_default {
            return None;
        }
        // On the element with the switch, and on everything in it. Without weight, so a class behind it still wins.
        let within = |elements: &[&str]| elements.iter().map(|e| format!("{e}, {e} *")).collect::<Vec<_>>().join(", ");
        let plain = |triggers: &[String]| within(&triggers.iter().map(|t| parts(t)).filter(|(media, _)| media.is_none()).map(|(_, e)| e).collect::<Vec<_>>());
        let mut ways = Vec::new();
        if is_default {
            ways.push(format!("  &:where(:not({})) {{\n    @slot;\n  }}\n", plain(light.unwrap_or_default())));
        }
        let here = plain(dark);
        if !here.is_empty() {
            ways.push(format!("  &:where({here}) {{\n    @slot;\n  }}\n"));
        }
        ways.extend(dark.iter().map(|t| parts(t)).filter_map(|(media, e)| {
            Some(format!("  {} {{\n    &:where({}) {{\n      @slot;\n    }}\n  }}\n", media?, within(&[e])))
        }));
        Some(match ways.as_slice() {
            [_] if !is_default && !here.is_empty() => format!("{DARK_VARIANT} (&:where({here}));\n"),
            _ => format!("{DARK_VARIANT} {{\n{}}}\n", ways.concat()),
        })
    }

    pub fn stylesheet(&self) -> String {
        // Three things Tailwind must not find in its theme. A shadow: it is copied into its class, where no mode can
        // reach it, so shadows get a class of our own. A colour such as `--text-quiet`: it would become a font size.
        // And `--radius`: it changes the plain `rounded` class, also in code that was there before Trueline.
        // An app that already had the variable somewhere else keeps it there.
        let place = |name: &str, v: &Variable| v.place.unwrap_or(if is_in_theme(name, v.color.is_some()) { Place::Theme } else { Place::Plain });
        let shadows = || self.base.keys().filter_map(|n| n.strip_prefix("--shadow-"));
        let mut out = format!("/* {GENERATED} */\n\n");
        // Components from Trueline ask for the other one when the app has a `dark:` of its own.
        let variant = if self.own.keep.contains(DARK_VARIANT) {
            let system = || self.has_dark().then(|| format!("{DARK_VARIANT} (@media (prefers-color-scheme: dark));\n"));
            self.dark_variant().or_else(system).map(|v| v.replacen("dark", OTHER_DARK, 1))
        } else {
            self.dark_variant()
        };
        out += &variant.map(|v| v + "\n").unwrap_or_default();
        let line = |name: &str, value: &str, pad: &str| if self.own.keep.contains(name) { String::new() } else { format!("{pad}{name}: {value};\n") };
        let all = |wanted: &[Place]| -> String {
            self.base.iter().filter(|(name, v)| wanted.contains(&place(name, v))).map(|(name, v)| line(name, &v.value, "  ")).collect()
        };
        out += "@theme inline {\n";
        for (name, v) in self.base.iter().filter(|(name, v)| v.theme_name(name) != **name) {
            let read = if v.color == Some(Form::Whole) { format!("var({name})") } else { format!("hsl(var({name}))") };
            out += &line(&v.theme_name(name), &read, "  ");
        }
        out += &all(&[Place::Inline]);
        // `static` keeps variables that no class uses yet, so plain CSS can use them too.
        out += "}\n\n@theme static {\n";
        for name in shadows().filter(|n| TAILWIND_SHADOWS.contains(n)) {
            out += &line(&format!("--shadow-{name}"), "initial", "  ");
        }
        out += &all(&[Place::Theme, Place::Both]);
        out += "}\n\n:root {\n";
        out += &all(&[Place::Plain, Place::Both]);
        out += "}\n";
        out += &self.modes();
        // Added to Tailwind's own class of the same name, which leaves the font out. `:where` lets font-mono win.
        for name in self.base.keys().filter_map(|n| n.strip_prefix("--")?.strip_suffix("--font-family")) {
            let [is_size_kept, is_font_kept] = ["", "--font-family"].map(|end| self.own.keep.contains(&format!("--{name}{end}")));
            // The whole style is the app's own.
            if is_size_kept && is_font_kept {
                continue;
            }
            // An app that sets the font itself still needs the class for it. When it does not, the font stays what it was.
            // One for code can be named without being there, and then code would have the font of the text.
            let is_lost = |v: &&Variable| references(&v.value).any(|n| n == "--font-mono" && self.own.keep.contains(n));
            let other = match self.base.get(&format!("--{name}--font-family")).filter(is_lost) {
                _ if is_font_kept => ", revert-layer".to_string(),
                Some(font) => format!(", {}", font.literal),
                None => String::new(),
            };
            out += &format!("\n@utility {name} {{\n  :where(&) {{\n    font-family: var(--{name}--font-family{other});\n  }}\n}}\n");
        }
        for name in shadows() {
            out += &format!(
                "\n@utility shadow-{name} {{\n  --tw-shadow: var(--shadow-{name});\n  box-shadow: var(--tw-inset-shadow, 0 0 #0000), \
var(--tw-inset-ring-shadow, 0 0 #0000), var(--tw-ring-offset-shadow, 0 0 #0000), var(--tw-ring-shadow, 0 0 #0000), var(--tw-shadow);\n}}\n"
            );
        }
        for name in self.transitions() {
            let what = if name.trim_start_matches("ui-") == "control" {
                "color, background-color, border-color, outline-color, box-shadow, opacity"
            } else {
                "opacity, transform, translate, scale"
            };
            out += &format!("\n@utility transition-{name} {{\n  transition: var(--transition-{name});\n  transition-property: {what};\n}}\n");
        }
        out
    }

    /// Names of whole transitions: `control` gives the class `transition-control`.
    fn transitions(&self) -> impl Iterator<Item = &str> {
        self.base.keys().filter_map(|n| n.strip_prefix("--transition-").filter(|n| !n.starts_with("duration-")))
    }

    /// What the components import: `cn()`, which joins class names and lets later ones win, and where popups open.
    pub fn helper(&self) -> String {
        self.helper_for(3) + POPUPS
    }

    /// Every version of tailwind-merge has its own words for the same lists, and an app can have any of them.
    pub(crate) fn helper_for(&self, version: u32) -> String {
        let merge = if version < 3 { &MERGE_2 } else { &MERGE_3 };
        let names = self.class_names();
        let list = |space: &str| -> Vec<&String> { names.get(space).into_iter().flatten().collect() };
        let show = |v: Vec<&String>| format!("[{}]", v.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", "));
        let mut out = format!(
            "// {GENERATED}\nimport {{ clsx }} from \"clsx\";\nimport {{ extendTailwindMerge }} from \"tailwind-merge\";\n\n\
// tailwind-merge only knows Tailwind's own names. Without these lists it takes text-label-md for a\n\
// colour, and drops it next to text-primary-foreground.\nconst merge = /* @__PURE__ */ extendTailwindMerge{}({{\n  extend: {{\n    theme: {{\n",
            merge.types
        );
        for (key, space) in merge.theme {
            let items = list(space);
            if !items.is_empty() {
                out += &format!("      {key}: {},\n", show(items));
            }
        }
        out += "    },\n    classGroups: {\n";
        for (group, class, space) in merge.groups {
            let items = list(space);
            if !items.is_empty() {
                out += &format!("      \"{group}\": [{{ \"{class}\": {} }}],\n", show(items));
            }
        }
        let transitions: Vec<String> = self.transitions().map(str::to_string).collect();
        if !transitions.is_empty() {
            out += &format!("      \"transition\": [{{ \"transition\": {} }}],\n", show(transitions.iter().collect()));
        }
        out += "    },\n  },\n});\n\nexport function cn(...inputs: Parameters<typeof clsx>) {\n  return merge(clsx(inputs));\n}\n";
        out
    }
}
