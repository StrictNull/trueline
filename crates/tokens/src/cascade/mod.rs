//! Every rule that sets a variable, and which one wins where. When two sets of stylesheets agree in all of it, an app looks
//! the same to every visitor: on a wide screen, in a dark part of a page, and also when a script sets a variable.

mod compare;
mod layers;
mod selectors;
#[cfg(test)]
mod tests;

pub use compare::{differs, plain};
pub use layers::by_layer;
pub use selectors::{Case, Fact, World, split, weight};

use self::compare::{clears, only_reads};
use self::layers::{Blocks, Variants, layer_of, layers, rank, variants};
use self::selectors::{both, media, selectors};
use crate::css::declarations;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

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
