//! Every rule that sets a variable, and which one wins where. When two sets of stylesheets agree in all of it, an app looks
//! the same to every visitor: on a wide screen, in a dark part of a page, and also when a script sets a variable.

use crate::Color;
use crate::css::{Declaration, around, declarations, properties, scan, without_comments};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// Something that a rule asks of an element or of the visitor.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fact {
    /// The element is the whole page.
    Root,
    Body,
    /// A class or an attribute of the element itself, such as `.dark`.
    Own(String),
    /// The same on an element around it.
    Around(String),
    /// A media query. `dark` is the setting of the system.
    Asks(String),
}

/// One way to meet a selector: what has to be true, and what may not be.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Case {
    pub facts: BTreeMap<Fact, bool>,
    /// Ids, classes and names of elements. More of them win.
    weight: [usize; 3],
}

impl Case {
    fn of(fact: Fact, wanted: bool, weight: [usize; 3]) -> Self {
        Self { facts: [(fact, wanted)].into(), weight }
    }

    /// Both at once. `None` when they contradict each other.
    fn and(&self, other: &Self) -> Option<Self> {
        let mut out = self.clone();
        for (fact, wanted) in &other.facts {
            if out.facts.entry(fact.clone()).or_insert(*wanted) != wanted {
                return None;
            }
        }
        (0..3).for_each(|i| out.weight[i] += other.weight[i]);
        Some(out)
    }

    pub fn holds(&self, world: World) -> bool {
        self.facts.iter().all(|(fact, wanted)| world(fact) == *wanted)
    }

    /// As a selector, or a media query with the selector behind it. `None` when it asks for something else, such as a
    /// wide screen.
    pub fn css(&self) -> Option<String> {
        let quoted = |what: &str| match what.split_once('=').filter(|_| what.starts_with('[')) {
            Some((name, value)) => format!("{name}=\"{}\"]", value.trim_end_matches(']')),
            None => what.to_string(),
        };
        let (mut media, mut around, mut element) = ("", String::new(), String::new());
        for (fact, wanted) in &self.facts {
            match (fact, wanted) {
                (Fact::Root, true) => element = format!(":root{element}"),
                (Fact::Body, true) => element = format!("body{element}"),
                (Fact::Root | Fact::Body, false) => {}
                (Fact::Own(what), true) => element += &quoted(what),
                (Fact::Own(what), false) => element += &format!(":not({})", quoted(what)),
                (Fact::Around(what), true) => around += &format!("{} ", quoted(what)),
                (Fact::Asks(what), dark) if what == "dark" => media = if *dark { "dark" } else { "light" },
                (Fact::Around(_) | Fact::Asks(_), _) => return None,
            }
        }
        let selector = if element.is_empty() { format!("{around}*") } else { around + &element };
        Some(match media {
            "" => selector,
            _ if selector == ":root" => format!("@media (prefers-color-scheme: {media})"),
            _ => format!("@media (prefers-color-scheme: {media}) {{ {selector} }}"),
        })
    }
}

/// Whether something is true in one place on one page.
pub type World<'w> = &'w dyn Fn(&Fact) -> bool;

/// Every combination of one from each side.
fn both(a: &[Case], b: &[Case]) -> Vec<Case> {
    a.iter().flat_map(|a| b.iter().filter_map(|b| a.and(b))).collect()
}

/// Parts of a text between signs that are not inside brackets or quotes.
pub fn split(text: &str, at: impl Fn(char) -> bool) -> Vec<&str> {
    let (mut out, mut from, mut depth, mut quote, mut escaped) = (Vec::new(), 0, 0i32, None, false);
    for (i, c) in text.char_indices() {
        match (quote, c) {
            _ if escaped => escaped = false,
            (_, '\\') => escaped = true,
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            (None, c) if depth == 0 && at(c) => {
                out.push(&text[from..i]);
                from = i + c.len_utf8();
            }
            _ => {}
        }
    }
    out.push(&text[from..]);
    out.into_iter().map(str::trim).filter(|p| !p.is_empty()).collect()
}

/// How much a selector weighs: ids, classes, elements.
pub fn weight(text: &str) -> [usize; 3] {
    selector(text).iter().map(|c| c.weight).max().unwrap_or_default()
}

/// `.dark, [data-theme=dark] body`
fn selectors(list: &str) -> Vec<Case> {
    split(list, |c| c == ',').into_iter().flat_map(selector).collect()
}

fn selector(text: &str) -> Vec<Case> {
    // The last part is the element, and the ones before it are around it.
    let parts = split(text, |c| c.is_whitespace() || matches!(c, '>' | '+' | '~'));
    let Some((element, around)) = parts.split_last() else { return Vec::new() };
    let mut cases = element_cases(element);
    for part in around {
        let outer: Vec<Case> = element_cases(part).into_iter().map(|c| {
            let facts = c.facts.into_iter().filter_map(|(fact, wanted)| match fact {
                Fact::Root | Fact::Body => None,
                Fact::Own(what) | Fact::Around(what) => Some((Fact::Around(what), wanted)),
                asks => Some((asks, wanted)),
            });
            Case { facts: facts.collect(), weight: c.weight }
        }).collect();
        cases = both(&cases, &outer);
    }
    if around.is_empty() {
        return cases;
    }
    // The body is always right inside the page. Of anything else this can be true or not, as with the width of a screen.
    let is_near = split(text, |c| matches!(c, '>' | '+' | '~')).len() > 1 && !cases.iter().all(|c| c.facts.get(&Fact::Body) == Some(&true));
    if is_near {
        cases = both(&cases, &[Case::of(Fact::Asks(text.split_whitespace().collect()), true, [0; 3])]);
    }
    both(&cases, &[Case::of(Fact::Root, false, [0; 3])])
}

/// `html.dark:not(.print)`, without spaces.
fn element_cases(text: &str) -> Vec<Case> {
    let mut cases = vec![Case::default()];
    let mut rest = text;
    while !rest.is_empty() {
        let start = rest.len() - rest.trim_start_matches(['.', '#', ':', '*']).len();
        let (mut end, mut depth, mut escaped) = (rest.len(), 0i32, false);
        for (i, c) in rest.char_indices() {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '.' | '#' | ':' | '[' if depth == 0 && i >= start.max(1) => {
                    end = i;
                    break;
                }
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                _ => {}
            }
        }
        cases = both(&cases, &one_selector(&rest[..end]));
        rest = &rest[end..];
    }
    cases
}

fn one_selector(text: &str) -> Vec<Case> {
    let (name, inside) = text.split_once('(').map_or((text, None), |(name, rest)| (name, rest.strip_suffix(')')));
    let most = |cases: &[Case]| cases.iter().map(|c| c.weight).max().unwrap_or_default();
    match (name, inside) {
        ("*" | "&", _) => vec![Case::default()],
        (":root" | ":host", None) => vec![Case::of(Fact::Root, true, [0, 1, 0])],
        ("html", _) => vec![Case::of(Fact::Root, true, [0, 0, 1])],
        ("body", _) => vec![Case::of(Fact::Body, true, [0, 0, 1])],
        (":is" | ":where", Some(list)) => {
            let mut cases = selectors(list);
            let weight = if name == ":is" { most(&cases) } else { [0; 3] };
            cases.iter_mut().for_each(|c| c.weight = weight);
            cases
        }
        (":not", Some(list)) => {
            let not = selectors(list);
            let start = Case { weight: most(&not), ..Case::default() };
            // Of each one, something has to be different.
            let other = |c: &Case| c.facts.iter().map(|(fact, wanted)| Case::of(fact.clone(), !wanted, [0; 3])).collect::<Vec<_>>();
            // Where that is so already nothing is added, or ten brands would give thousands of cases that say no more.
            let is_met = |case: &Case, c: &Case| c.facts.iter().any(|(fact, wanted)| case.facts.get(fact) == Some(&!wanted));
            let add = |case: Case, c: &Case| if is_met(&case, c) { vec![case] } else { both(&[case], &other(c)) };
            not.iter().fold(vec![start], |cases, c| cases.into_iter().flat_map(|case| add(case, c)).collect())
        }
        _ => {
            let weight = match text.as_bytes() {
                [b'#', ..] => [1, 0, 0],
                [b':', b':', ..] => [0, 0, 1],
                [b'.' | b'[' | b':', ..] => [0, 1, 0],
                _ => [0, 0, 1],
            };
            vec![Case::of(Fact::Own(text.replace(['"', '\'', ' '], "")), true, weight)]
        }
    }
}

/// `(prefers-color-scheme: dark) and (min-width: 40rem)`
fn media(text: &str) -> Vec<Case> {
    let query = |text: &str| {
        let mut case = Some(Case::default());
        for part in text.to_ascii_lowercase().split(" and ") {
            let part: String = part.split_whitespace().collect();
            let (what, wanted) = match part.as_str() {
                "all" | "onlyall" => continue,
                "(prefers-color-scheme:dark)" => ("dark", true),
                "(prefers-color-scheme:light)" => ("dark", false),
                "screen" | "onlyscreen" => ("print", false),
                other => (other, true),
            };
            case = case.and_then(|c| c.and(&Case::of(Fact::Asks(what.into()), wanted, [0; 3])));
        }
        case
    };
    split(text, |c| c == ',').into_iter().filter_map(query).collect()
}

/// The blocks around a rule. A name such as `dark` can stand for several.
type Blocks = Vec<Vec<String>>;

type Variants = BTreeMap<String, Blocks>;

/// What `@custom-variant dark (&:is(.dark *))` makes of `@variant dark`.
fn variants(sheets: &[&str]) -> Variants {
    let mut out = BTreeMap::from([("dark".to_string(), vec![vec!["@media (prefers-color-scheme: dark)".to_string()]])]);
    for css in sheets {
        let css = without_comments(css);
        for (i, at) in css.match_indices("@custom-variant ") {
            let rest = css[i + at.len()..].trim_start();
            let Some(end) = rest.find(|c: char| c.is_whitespace() || matches!(c, '(' | '{')) else { continue };
            let (name, rest) = (&rest[..end], rest[end..].trim_start());
            let blocks: Blocks = if rest.starts_with('(') {
                let list = split(rest, |c| c == ';').first().and_then(|l| l.strip_prefix('(')?.strip_suffix(')')).unwrap_or_default();
                split(list, |c| c == ',').into_iter().map(|one| vec![one.to_string()]).collect()
            } else {
                // `{ &:hover { @slot; } }`
                let mut depth = 0i32;
                let end = rest.char_indices().find(|(_, c)| {
                    depth += i32::from(*c == '{') - i32::from(*c == '}');
                    depth == 0
                });
                let body = &rest[..end.map_or(rest.len(), |(i, c)| i + c.len_utf8())];
                let slots = declarations(&body.replace("@slot", "--slot: 1"));
                slots.into_iter().filter(|d| d.name == "--slot").map(|d| d.context.into_iter().filter(|c| !c.is_empty()).collect()).collect()
            };
            out.insert(name.to_string(), blocks);
        }
    }
    out
}

/// The layer that these blocks put a rule in, by its full name. One inside `@layer base` is a part of it, such as `base.theme`.
fn layer_of(context: &[String]) -> Option<String> {
    let names: Vec<&str> = context.iter().filter_map(|c| if c.starts_with("@utility ") { Some("utilities") } else { Some(c.strip_prefix("@layer")?.trim()) }).collect();
    (!names.is_empty()).then(|| names.join("."))
}

/// The full names of all layers, the weakest first. That is the order in which a browser meets them, and a layer wins from
/// those inside it.
fn layers(sheets: &[&str]) -> Vec<String> {
    let sheets: Vec<String> = sheets.iter().map(|css| without_comments(css)).collect();
    let mut met: Vec<String> = Vec::new();
    let mut add = |outer: Option<String>, names: &str| {
        for name in names.split(',') {
            let mut full = outer.clone().unwrap_or_default();
            for part in name.trim().split('.') {
                full = if full.is_empty() { part.to_string() } else { format!("{full}.{part}") };
                if !met.contains(&full) {
                    met.push(full.clone());
                }
            }
        }
    };
    const TAILWIND: &str = "theme, base, components, utilities";
    // A stylesheet comes after what it imports, and the lines at its top still count first.
    for css in sheets.iter().rev() {
        let mut is_top = true;
        scan(css, &mut |_, place, opens| {
            let line = css[place].trim();
            is_top &= !opens;
            if let Some(names) = line.strip_prefix("@layer ").filter(|_| is_top) {
                add(None, names);
            } else if let Some(import) = line.strip_prefix("@import ").filter(|_| is_top) {
                let (name, behind) = import.trim().trim_start_matches("url(").split_once(char::is_whitespace).unwrap_or((import, ""));
                let layer = layer_of(&around(behind));
                let is_tailwind = matches!(name.trim_matches(['"', '\'', ')']), "tailwindcss" | "tailwindcss/index.css" | "tailwindcss/index");
                layer.iter().for_each(|name| add(None, name));
                if is_tailwind {
                    add(layer, TAILWIND);
                }
            }
        });
    }
    add(None, TAILWIND);
    for css in &sheets {
        scan(css, &mut |stack, place, _| {
            let line = css[place].trim();
            if let Some(names) = line.strip_prefix("@layer").filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace)) {
                add(layer_of(stack), names);
            }
        });
    }
    let at = |name: &str| met.iter().position(|n| n == name).unwrap_or_default();
    let ends = |name: &str| name.match_indices('.').map(|(i, _)| i).chain([name.len()]).collect::<Vec<_>>();
    let mut out = met.clone();
    out.sort_by_cached_key(|name| ends(name).into_iter().map(|end| at(&name[..end])).chain([usize::MAX]).collect::<Vec<_>>());
    out
}

/// What a layer weighs in a comparison. With `!important` the first layer wins.
fn rank(important: bool, layer: usize) -> (bool, usize) {
    (important, if important { usize::MAX - layer } else { layer })
}

/// Every declaration of these stylesheets, the weakest first: what is in a layer loses from what is in none, wherever it stands.
pub fn by_layer(sheets: &[&str]) -> Vec<Declaration> {
    let layers = layers(sheets);
    let layer = |d: &Declaration| {
        let name = layer_of(&d.context)?;
        layers.iter().position(|l| *l == name)
    };
    let mut all: Vec<Declaration> = sheets.iter().flat_map(|css| properties(css)).collect();
    all.sort_by_key(|d| rank(d.important, layer(d).unwrap_or(layers.len())));
    all
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub value: String,
    pub cases: Vec<Case>,
    /// Place of its layer. Rules outside of layers come after all of them.
    layer: usize,
    pub important: bool,
    order: usize,
}

/// What decides which of two rules wins, with the weight of the selector that applies.
type Strength = (bool, usize, [usize; 3], usize);

impl Rule {
    /// How strong it is here, or `None` when it does not apply.
    pub fn strength(&self, world: World) -> Option<Strength> {
        Some(self.with(self.cases.iter().filter(|c| c.holds(world)).map(|c| c.weight).max()?))
    }

    fn with(&self, weight: [usize; 3]) -> Strength {
        let (important, layer, order) = self.place();
        (important, layer, weight, order)
    }

    /// What decides between two rules with the same selector.
    pub fn place(&self) -> (bool, usize, usize) {
        let (important, layer) = rank(self.important, self.layer);
        (important, layer, self.order)
    }

    /// Written by Tailwind, for a name in `@theme`.
    pub fn is_theme(&self) -> bool {
        self.order == 0
    }
}

/// A name in `@theme`, which is where Tailwind takes its classes from.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub value: String,
    /// The class has the value itself instead of the variable: `@theme inline`.
    pub inline: bool,
    /// Only classes know it, and no variable is on the page: `@theme reference`.
    pub is_reference: bool,
    /// The variable is on the page, also when no class has the name: `@theme static`.
    is_static: bool,
    is_default: bool,
}

impl Entry {
    /// What the classes of this name have in them.
    fn in_class(&self, name: &str) -> String {
        if self.inline { self.value.clone() } else { format!("var({name})") }
    }

    /// `@theme inline { --color-ink: var(--color-ink) }`: the class has the variable, as without `inline`.
    pub fn reads_itself(&self, name: &str) -> bool {
        only_reads(&self.value) == Some(name)
    }
}

#[derive(Debug, Default)]
pub struct Cascade {
    pub rules: BTreeMap<String, Vec<Rule>>,
    pub theme: BTreeMap<String, Entry>,
    /// Names that a theme takes away one by one: `--breakpoint-2xl: initial`.
    pub gone: BTreeSet<String>,
    /// Everything that some rule asks. A class that no stylesheet mentions cannot be what an app relies on.
    pub(crate) facts: BTreeSet<Fact>,
    variants: Variants,
}

/// Where a rule sits.
struct Place {
    cases: Vec<Case>,
    layer: Option<String>,
    theme: Option<String>,
}

/// The selector of a block with the ones around it: `:is(.a) .b` for `.a { .b { … } }`. `None` outside of all selectors.
pub fn selector_of(context: &[String]) -> Option<String> {
    let inside = |outer: &str, one: &str| if one.contains('&') { one.replace('&', &format!(":is({outer})")) } else { format!(":is({outer}) {one}") };
    context.iter().fold(None, |outer: Option<String>, block| match outer {
        outer if block.starts_with('@') => block.strip_prefix("@utility ").map(|name| format!(".{}", name.trim())).or(outer),
        Some(outer) => Some(split(block, |c| c == ',').into_iter().map(|one| inside(&outer, one.trim())).collect::<Vec<_>>().join(", ")),
        None => Some(block.clone()),
    })
}

/// `None` for blocks that set nothing on an element, such as the steps of an animation.
fn read_blocks(context: &[String]) -> Option<Place> {
    let mut out = Place { cases: vec![Case::default()], layer: layer_of(context), theme: None };
    let mut asked = vec![Case::default()];
    for block in context {
        let (name, rest) = block.split_once([' ', '(']).map_or((block.as_str(), ""), |(name, _)| (name, block[name.len()..].trim()));
        match name {
            "@layer" => {}
            "@theme" => out.theme = Some(rest.to_string()),
            "@media" => asked = both(&asked, &media(rest)),
            "@keyframes" | "@-webkit-keyframes" | "@property" | "@font-face" | "@custom-variant" | "@page" => return None,
            "@utility" => {}
            _ if name.starts_with('@') => asked = both(&asked, &[Case::of(Fact::Asks(block.split_whitespace().collect()), true, [0; 3])]),
            _ => {}
        }
    }
    if let Some(list) = selector_of(context) {
        out.cases = selectors(&list);
    }
    out.cases = both(&out.cases, &asked);
    Some(out)
}

impl Cascade {
    /// Stylesheets in the order in which later rules win.
    pub fn read(sheets: &[&str]) -> Self {
        let layers = layers(sheets);
        let mut me = Self { variants: variants(sheets), ..Self::default() };
        for (i, d) in sheets.iter().flat_map(|css| declarations(css)).enumerate() {
            let Some(first) = me.place(&d.context) else { continue };
            if let Some(options) = first.theme {
                me.enter(&d.name, d.value, &options);
                continue;
            }
            let layer = first.layer.and_then(|l| layers.iter().position(|n| *n == l)).unwrap_or(layers.len());
            me.rules.entry(d.name).or_default().push(Rule { value: d.value, cases: first.cases, layer, important: d.important, order: i + 1 });
        }
        // Tailwind writes its theme on the page, in a layer of its own.
        let layer = layers.iter().position(|l| l == "theme").unwrap_or_default();
        for (name, entry) in me.theme.iter().filter(|(n, _)| !n.ends_with('*')) {
            let page = vec![Case::of(Fact::Root, true, [0, 1, 0])];
            me.rules.entry(name.clone()).or_default().push(Rule { value: entry.value.clone(), cases: page, layer, important: false, order: 0 });
        }
        let facts: BTreeSet<&Fact> = me.rules.values().flatten().flat_map(|r| &r.cases).flat_map(|c| c.facts.keys()).collect();
        me.facts = facts.into_iter().cloned().collect();
        me
    }

    /// Where the lines in a block are. `@variant dark` stands for one or more other blocks.
    fn place(&self, context: &[String]) -> Option<Place> {
        let mut contexts: Blocks = vec![Vec::new()];
        for block in context {
            let named = block.strip_prefix("@variant ").and_then(|name| self.variants.get(name.trim()));
            let ways = named.cloned().unwrap_or_else(|| vec![vec![block.clone()]]);
            contexts = contexts.iter().flat_map(|c| ways.iter().map(|w| [c.as_slice(), w].concat())).collect();
        }
        let mut places = contexts.iter().filter_map(|c| read_blocks(c));
        let mut first = places.next()?;
        first.cases.extend(places.flat_map(|p| p.cases));
        Some(first)
    }

    /// Every way to meet the selectors and media queries around a line. Empty in `@theme` and in `@keyframes`.
    pub fn cases(&self, context: &[String]) -> Vec<Case> {
        self.place(context).filter(|p| p.theme.is_none()).map(|p| p.cases).unwrap_or_default()
    }

    /// The stylesheets say themselves what `dark:` in a class means.
    pub fn defines_dark(&self) -> bool {
        self.variants.get("dark") != variants(&[]).get("dark")
    }

    /// The classes and attributes that a variant such as `dark` asks of an element or of what is around it.
    pub fn asked_by(&self, variant: &str) -> BTreeSet<String> {
        let asked = self.cases(&["*".to_string(), format!("@variant {variant}")]);
        asked.into_iter().flat_map(|c| c.facts).filter_map(|(fact, wanted)| match fact {
            Fact::Own(what) | Fact::Around(what) if wanted => Some(what),
            _ => None,
        }).collect()
    }

    /// The selectors of a theme that comes on together with a variant such as `dark`. What the variant asks of an element
    /// around a class, the page has itself then. Empty when no theme can follow it, or when nobody knows what it asks.
    pub fn theme_for(&self, variant: &str) -> Vec<String> {
        let asked = self.cases(&["*".to_string(), format!("@variant {variant}")]);
        // `&:not(.light *)` is always true for the page itself, because there is nothing around it.
        let inside = asked.into_iter().filter(|c| c.facts.get(&Fact::Root) != Some(&true));
        let on_page = |case: Case| {
            let mut facts: BTreeMap<Fact, bool> = case.facts.into_iter().filter(|(f, _)| *f != Fact::Root).map(|(fact, wanted)| match fact {
                Fact::Around(what) => (Fact::Own(what), wanted),
                other => (other, wanted),
            }).collect();
            if !facts.iter().any(|(f, wanted)| *wanted && matches!(f, Fact::Own(_))) {
                facts.insert(Fact::Root, true);
            }
            Case { facts, ..case }.css()
        };
        let all: BTreeSet<String> = inside.map(on_page).collect::<Option<_>>().unwrap_or_default();
        all.into_iter().collect()
    }

    fn enter(&mut self, name: &str, value: String, options: &str) {
        let has = |word: &str| options.split_whitespace().any(|o| o == word);
        let is_group = name.ends_with('*');
        if value == "initial" && is_group {
            self.theme.retain(|n, _| !clears(name, n) || n.ends_with('*'));
        }
        // Tailwind's own values only fill what the app leaves open.
        if has("default") && self.theme.get(name).is_some_and(|e| !e.is_default) {
            return;
        }
        if value == "initial" && !is_group {
            self.theme.remove(name);
            self.gone.insert(name.to_string());
            return;
        }
        self.gone.remove(name);
        self.theme.insert(name.to_string(), Entry { value, inline: has("inline"), is_reference: has("reference"), is_static: has("static"), is_default: has("default") });
    }

    pub fn winner(&self, name: &str, world: World) -> Option<&Rule> {
        self.rules.get(name)?.iter().filter_map(|r| Some((r.strength(world)?, r))).max_by_key(|(strength, _)| *strength).map(|(_, r)| r)
    }

    /// Every way in which a variable gets a value, the strongest first, so the first one that holds counts. A variable that
    /// `before` does not have stands for its value, as long as it has one in the same place.
    fn ways(&self, before: &Self, name: &str, depth: u8) -> Vec<(Case, &str)> {
        let rules = self.rules.get(name).into_iter().flatten();
        let mut all: Vec<_> = rules.flat_map(|r| r.cases.iter().map(move |c| (r.with(c.weight), c, r.value.as_str()))).collect();
        all.sort_by_key(|(strength, ..)| Reverse(*strength));
        all.into_iter().flat_map(|(_, case, value)| {
            let new = only_reads(value).filter(|n| depth < 8 && !before.rules.contains_key(*n));
            let own = new.into_iter().flat_map(|n| self.ways(before, n, depth + 1)).filter_map(|(c, v)| Some((case.and(&c)?, v)));
            own.chain([(case.clone(), value)]).collect::<Vec<_>>()
        }).collect()
    }
}

/// Names that Tailwind keeps when a shorter group goes: `--text-*` is not about `--text-shadow-sm`.
const APART: [(&str, &[&str]); 5] = [
    ("--font", &["--font-weight", "--font-size"]),
    ("--inset", &["--inset-shadow", "--inset-ring"]),
    ("--text", &["--text-color", "--text-decoration-color", "--text-decoration-thickness", "--text-indent", "--text-shadow", "--text-underline-offset"]),
    ("--grid-column", &["--grid-column-start", "--grid-column-end"]),
    ("--grid-row", &["--grid-row-start", "--grid-row-end"]),
];

/// Whether `--spacing-*: initial` in a theme takes this name away. It takes `--spacing` too.
fn clears(reset: &str, name: &str) -> bool {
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
fn only_reads(value: &str) -> Option<&str> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_new_variable_does_in_a_theme_counts_for_those_that_read_it() {
        let before = ":root { --line: #ddd; --page: #fff; } .dark { --page: #111; }";
        let after = ":root { --page: #fff; --edge: #ddd; --line: var(--edge); } .dark { --page: #111;";
        agree(before, &format!("{after} }}"));
        disagree(before, &format!("{after} --edge: #444; }}"), "--line is #ddd and would become var(--edge) with .dark");
    }

    fn differences(before: &str, after: &str) -> Vec<String> {
        let (before, after) = (Cascade::read(&[before]), Cascade::read(&[after]));
        before.rules.keys().filter_map(|n| differs(&before, &after, n)).collect()
    }

    fn agree(before: &str, after: &str) {
        assert_eq!(differences(before, after), Vec::<String>::new(), "{before}\n{after}");
    }

    fn disagree(before: &str, after: &str, want: &str) {
        assert_eq!(differences(before, after), [want], "{before}\n{after}");
    }

    #[test]
    fn a_theme_can_come_on_with_a_variant() {
        let system = "@media (prefers-color-scheme: dark)";
        for (rule, want) in [
            ("", vec![system]), ("@custom-variant dark (@media (prefers-color-scheme: dark));", vec![system]),
            ("@custom-variant dark (&:is(.dark *));", vec![".dark"]), ("@custom-variant dark (&:where(.dark, .dark *));", vec![".dark"]),
            ("@custom-variant dark (&:where([data-theme=dark], [data-theme=dark] *));", vec!["[data-theme=\"dark\"]"]),
            ("@custom-variant dark {\n  &:where(.night, .night *) {\n    @slot;\n  }\n}", vec![".night"]),
            ("@custom-variant dark (&:is(.dark *), &:is(.dim *));", vec![".dark", ".dim"]),
            ("@custom-variant dark (&:not(.light, .light *));", vec![":root:not(.light)"]),
            ("@custom-variant dark { @media (prefers-color-scheme: dark) { &:not(.light *) { @slot; } } &:is(.dark *) { @slot; } }",
                vec![".dark", "@media (prefers-color-scheme: dark) { :root:not(.light) }"]),
            // It depends on the screen, or nobody knows what it asks.
            ("@custom-variant dark (@media (width >= 40rem));", vec![]), ("@custom-variant dark ();", vec![]),
            ("@custom-variant dark ø;", vec![]), ("@custom-variant dark ", vec![]),
        ] {
            assert_eq!(Cascade::read(&[rule]).theme_for("dark"), want, "{rule}");
        }
    }

    #[test]
    fn selectors_say_what_they_ask() {
        let facts = |text: &str| -> Vec<Vec<(Fact, bool)>> { selectors(text).into_iter().map(|c| c.facts.into_iter().collect()).collect() };
        let own = |t: &str| Fact::Own(t.into());
        let around = |t: &str| Fact::Around(t.into());
        assert_eq!(facts(":root, .dark"), [vec![(Fact::Root, true)], vec![(own(".dark"), true)]]);
        assert_eq!(facts("html.dark[data-x='1 2']"), [vec![(Fact::Root, true), (own(".dark"), true), (own("[data-x=12]"), true)]]);
        assert_eq!(facts(".dark .guest"), [vec![(Fact::Root, false), (own(".guest"), true), (around(".dark"), true)]]);
        assert_eq!(facts(":is(.dark *)"), [vec![(Fact::Root, false), (around(".dark"), true)]]);
        for near in [".dark > .guest", ".dark + .guest", ".dark>.guest"] {
            let asks = Fact::Asks(near.replace(' ', ""));
            assert_eq!(facts(near), [vec![(Fact::Root, false), (own(".guest"), true), (around(".dark"), true), (asks, true)]], "{near}");
        }
        assert_eq!(facts("html > body.dark"), facts("html body.dark"));
        assert_eq!(facts("&:where(.dark, .dark *)"), [vec![(own(".dark"), true)], vec![(Fact::Root, false), (around(".dark"), true)]]);
        assert_eq!(facts(":root:not([data-theme=\"light\"])"), [vec![(Fact::Root, true), (own("[data-theme=light]"), false)]]);
        assert_eq!(facts(":not(.a, .b)"), [vec![(own(".a"), false), (own(".b"), false)]]);
        assert_eq!(facts(":not(.a.b)"), [vec![(own(".a"), false)], vec![(own(".b"), false)]]);
        assert_eq!(facts("html:not(:root)"), Vec::<Vec<(Fact, bool)>>::new(), "this is never true");
        assert_eq!(facts(":not(.a, .a.b, .a.c)"), [vec![(own(".a"), false)]], "where `.a` is not, the others are not either");
        assert_eq!(facts(".md\\:a:hover"), [vec![(own(".md\\:a"), true), (own(":hover"), true)]]);
        let weight = |text: &str| selectors(text)[0].weight;
        assert_eq!([":root.dark", ":where(.a) b", ":is(#x, .a)", "html::before", ":not(.a)"].map(weight), [[0, 2, 0], [0, 0, 1], [1, 0, 0], [0, 0, 2], [0, 1, 0]]);
    }

    #[test]
    fn a_block_in_another_one() {
        let of = |context: &[&str]| selector_of(&context.iter().map(|c| c.to_string()).collect::<Vec<_>>());
        assert_eq!(of(&["@layer base", ".a, .b"]).unwrap(), ".a, .b");
        assert_eq!(of(&[".a, .b", "@media print", "&:hover, .c"]).unwrap(), ":is(.a, .b):hover, :is(.a, .b) .c");
        assert_eq!(of(&["@utility card", "& > p"]).unwrap(), ":is(.card) > p");
        assert_eq!(of(&["@theme inline"]), None);
        disagree(".a { &.x, .b { --ink: red } }", ".a { &.x, .c { --ink: red } }", "--ink is red and would become nothing on the body and with .b and inside .a");
    }

    /// Tailwind writes an `inline` name on the page only when a class or a text has it, and a `static` one always.
    #[test]
    fn a_name_that_only_code_puts_together_stays_on_the_page() {
        let theme = |how: &str| Cascade::read(&[&format!(":root {{ --chart-1: red }} @theme {how} {{ --color-chart-1: var(--chart-1) }}")]);
        let of = |before: &str, after: &str| differs(&theme(before), &theme(after), "--color-chart-1");
        assert_eq!(of("inline static", "inline").as_deref(), Some("--color-chart-1 would only be there for classes"));
        assert_eq!(of("inline static", "static inline"), None);
        assert_eq!(of("inline", "inline"), None);
        assert_eq!(of("inline", "inline static"), None);
    }

    #[test]
    fn the_same_in_another_form() {
        agree(":root { --a: #FFF; --b: .5rem; --font-x: 'Open Sans', serif }", ":root { --font-x: Open Sans,serif; --b: 0.50rem; --a: oklch(1 0 0) }");
        agree(":root { --a: 1 } .dark { --a: 2 }", ".dark { --a: 2 } :root { --a: 1 } .dark { --a: 2 }");
        agree(":root { &.dark { --a: 2 } --a: 1 }", ":root { --a: 1 } html.dark { --a: 2 } @media print { .x { --b: 1 } }");
        agree(":root { --a: calc( var(--r)  - 2px ); --b: calc(var(--r)*2) }", ":root { --a: calc(var(--r) - 2px); --b: calc(var(--r) * 2) }");
        agree("@theme inline { --color-a: #123456 }", "@theme static { --color-a: #123456 }");
        // `.light` is new, so nothing in the app has it.
        agree(":root { --a: 1 } .dark { --a: 2 }", ":root, .light { --a: 1 } .dark { --a: 2 }");
    }

    #[test]
    fn declarations_with_the_weakest_first() {
        let css = ["a { top: 1px } @layer base { a { top: 2px } a { left: 2px !important } } @utility a { top: 3px } b { top: 4px !important }",
            "@layer own.part { a { top: 5px } } @layer components { a { top: 6px } } a { top: 7px }"];
        let all: Vec<String> = by_layer(&css).into_iter().map(|d| d.value).collect();
        assert_eq!(all, ["2px", "6px", "3px", "5px", "1px", "7px", "4px", "2px"]);
    }

    #[test]
    fn layers_from_weak_to_strong() {
        let of = |sheets: &[&str]| layers(sheets).join(" ");
        let usual = "theme base components utilities";
        for (sheets, want) in [
            (vec!["a {}"], usual), (vec!["@import \"tailwindcss\"; @layer own { a { top: 1px } }"], "theme base components utilities own"),
            (vec!["@layer old, theme, base; @import 'tailwindcss';"], "old theme base components utilities"),
            (vec!["@import url(\"./old.css\") layer(old); @import \"tailwindcss\" source(none);"], "old theme base components utilities"),
            // What stands behind the first rule comes too late for that.
            (vec!["@import \"tailwindcss\"; a {} @layer old, theme;"], "theme base components utilities old"),
            // The one that imports is the last of the list, and what it says at its top still comes first.
            (vec!["@layer own { a {} }", "@layer old, own; @import \"tailwindcss\"; @import \"./own.css\";"], "old own theme base components utilities"),
            // A layer wins from those inside it.
            (vec!["@layer base { a {} @layer theme { a {} } @layer x.y; }"], "theme base.theme base.x.y base.x base components utilities"),
            (vec!["@import \"tailwindcss\" layer(tw);"], "tw.theme tw.base tw.components tw.utilities tw theme base components utilities"),
        ] {
            assert_eq!(of(&sheets), want, "{sheets:?}");
        }
        let old = "@layer old, theme, base; @import \"tailwindcss\";";
        agree(&format!("{old} @layer old {{ :root {{ --h: 1 }} }} @layer base {{ :root {{ --h: 2 }} }}"), "@layer base { :root { --h: 2 } }");
        agree("@layer base { html { --h: 1 } @layer theme { :root { --h: 2 } } }", "@layer base { html { --h: 1 } }");
        agree(&format!("{old} @layer old {{ :root {{ --h: 1 }} }} @theme {{ --h: 2 }}"), "@theme { --h: 2 }");
    }

    #[test]
    fn another_layer_or_order() {
        let base = "@layer base { :root { --h: 1 } @media (min-width: 768px) { :root { --h: 2 } } }";
        disagree(base, &format!("{base} :root {{ --h: 1 }}"), "--h is 2 and would become 1 with (min-width:768px)");
        agree(base, "@layer base { :root { --h: 1 } } @layer base { @media (min-width:768px) { :root { --h: 2 } } }");
        disagree(":root { --h: 1 } html { --h: 2 }", "html { --h: 2 }", "--h is 1 and would become 2");
        disagree(".blue { --h: 2 } .dark { --h: 3 }", ".dark { --h: 3 } .blue { --h: 2 }", "--h is 3 and would become 2 with .blue and with .dark");
        disagree(":root { --h: 1 !important } .dark { --h: 2 }", ":root { --h: 1 } .dark { --h: 2 }", "--h is 1 and would become 2 with .dark");
    }

    #[test]
    fn parts_of_a_page() {
        // Set on the page, this has the main colour of the page everywhere.
        let ring = ":root { --p: red; --ring: var(--p) } .guest { --p: blue }";
        disagree(ring, &format!("{ring} .guest {{ --ring: var(--p) }}"), "--ring is nothing and would become var(--p) on the body and with .guest");
        disagree("body { --a: 1 }", ":root { --a: 1 }", "--a is nothing and would become 1");
        // A new name for the same value, in every place where it is set.
        agree(":root { --a: 1 } .dark { --a: 2 }", ":root { --new: 1; --a: var(--new) } .dark { --new: 2; --a: var(--new) }");
        disagree(":root { --a: 1 } .dark { --a: 2 }", ":root { --new: 1; --a: var(--new) } .dark { --new: 2 }", "--a is 2 and would become nothing on the body and with .dark");
        // The class can be on the body, or on a part of the page.
        disagree(":root.dark { --a: 2 }", ".dark { --a: 2 }", "--a is nothing and would become 2 on the body and with .dark");
    }

    /// Every class for a colour of a gradient sets the same variable in Tailwind 3.
    #[test]
    fn hundreds_of_classes_can_set_one_variable() {
        let many: String = (0..300).map(|i| format!(".c{i} {{ --a: {i}px }}\n")).collect();
        let css = |page: &str, last: &str| format!(":root {{ {page} }} .dark {{ --a: 2px }}\n{many}.c1.c2.c3.c4 {{ --a: {last} }}");
        agree(&css("--a: 1px", "5px"), &css("--new: 1px; --a: var(--new)", "5px"));
        disagree(&css("--a: 1px", "5px"), &css("--a: 1px", "6px"), "--a is 5px and would become 6px with .c1 and with .c2 and with .c3 and with .c4");
        disagree(&css("--a: 1px", "5px"), &css("--a: 3px", "5px"), "--a is 1px and would become 3px");
    }

    #[test]
    fn dark_in_every_way_it_is_written() {
        let light = ":root { --a: 1 }";
        let media = "@media (prefers-color-scheme: dark) { :root { --a: 2 } }";
        agree(&format!("{light} @media (prefers-color-scheme:dark) {{ :root {{ --a: 2 }} }}"), &format!("{light} {media}"));
        agree(&format!("{light} {media}"), ":root { --a: 1; @variant dark { --a: 2 } }");
        agree(&format!("{light} {media}"), ":root { --a: 2 } @media (prefers-color-scheme: light) { :root { --a: 1 } }");
        for variant in ["(&:where(.dark, .dark *));", "{ &:where(.dark, .dark *) { @slot; } }", "{ .dark & { @slot; } &.dark { @slot; } }"] {
            agree(&format!("@custom-variant dark {variant} :root {{ --a: 1; @variant dark {{ --a: 2 }} }}"), &format!("{light} :root.dark {{ --a: 2 }}"));
        }
        let chosen = "@media (prefers-color-scheme: dark) { :root:not([data-theme=light]) { --a: 2 } }";
        let want = "--a is 1 and would become 2 with [data-theme=light] and when the system is dark";
        disagree(&format!("{light} {chosen}"), &format!("{light} {media}"), want);
    }

    #[test]
    fn classes_read_the_same_place() {
        disagree(":root { --spacing-md: 16px }", "@theme static { --spacing-md: 16px }", "--spacing-md would become a class");
        disagree("@theme { --radius: 1px }", ":root { --radius: 1px }", "--radius would no longer be a class");
        disagree("@theme { --color-a: var(--a) }", "@theme inline { --color-a: var(--a) }", "--color-a would be read in another place");
        disagree("@theme inline { --radius-md: calc(var(--radius) - 2px) }", "@theme inline { --radius-md: 0.5rem }",
            "--radius-md is calc(var(--radius) - 2px) and would become 0.5rem");
        // A name that points to itself is the variable in both.
        agree(":root { --color-a: red } @theme inline { --color-a: var(--color-a) }", "@theme { --color-a: red }");
        disagree(":root { --color-a: red } @theme inline { --color-a: var(--color-a) }", "@theme inline { --color-a: red }", "--color-a would be read in another place");
        // The class has the one value, and the variable the other.
        let two = ":root { --color-a: red } @theme inline { --color-a: blue }";
        agree(two, &format!("{two} .new {{ --color-a: blue }}"));
        disagree(two, ":root { --color-a: red } @theme inline { --color-a: red }", "--color-a would be read in another place");
        disagree(two, "@theme static { --color-a: red }", "--color-a would be read in another place");
        agree("@theme inline { --color-*: initial; --color-a: var(--a) }", "@theme { --color-*: initial } @theme inline { --color-a: var(--a) }");
        let names = |css: &str| Cascade::read(&["@theme default { --spacing: 1px; --spacing-4: 4px; --text-sm: 1px; --text-shadow-sm: none; --font-sans: a; --font-weight-bold: 700 }", css])
            .theme.into_keys().filter(|n| !n.ends_with('*')).collect::<Vec<_>>().join(" ");
        assert_eq!(names("@theme { --spacing-*: initial; --text-*: initial }"), "--font-sans --font-weight-bold --text-shadow-sm");
        assert_eq!(names("@theme { --font-*: initial; --spacing: initial; --text-sm: initial }"), "--font-weight-bold --spacing-4 --text-shadow-sm");
        let cleared = "@theme default { --color-red: red } @theme { --color-*: initial; --color-ink: #111 }";
        agree(cleared, "@theme { --color-*: initial } @theme static { --color-ink: #111 }");
        disagree(cleared, "@theme static { --color-ink: #111 } @theme { --color-*: initial }", "--color-ink is #111 and would become nothing");
        agree("@theme default { --font-sans: a } @theme { --font-sans: b }", "@theme { --font-sans: b } @theme default { --font-sans: a }");
    }

    #[test]
    fn quotes_that_matter() {
        assert_eq!(plain("--font-sans", "'Inter Tight' , serif"), "Inter Tight,serif");
        assert_eq!(plain("--font-serif", "\"Source Serif 4\", serif"), "\"Source Serif 4\",serif");
        assert_ne!(plain("--font-serif", "Source Serif 4, serif"), plain("--font-serif", "\"Source Serif 4\", serif"));
        assert_eq!(plain("--default-font-feature-settings", "'cv11' , \"ss01\""), "\"cv11\",\"ss01\"");
        assert_eq!(plain("--shadow-x", "0 1px 2px  rgb(0 0 0 / 0.5), 0 .5px #ABC"), "0 1px 2px #00000080,0 0.5px #aabbcc");
        assert_eq!(plain("--x", "calc(1rem - 2px)"), "calc(1rem - 2px)");
        assert_eq!(plain("--x", "24.60 95%  53%"), "24.6 95% 53%");
    }

    #[test]
    fn a_variant_with_a_mistake_is_read_as_far_as_it_goes() {
        for css in ["@custom-variant dark é;", "@custom-variant dark", "@custom-variant dark { é", "@custom-variant é (&:is(.a *));"] {
            Cascade::read(&[css]);
        }
    }
}
