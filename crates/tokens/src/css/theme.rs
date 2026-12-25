//! The variables of a theme, and the modes it has.

use crate::cascade::{Cascade, Case, Fact, Rule};
use crate::color::Color;
use std::collections::{BTreeMap, BTreeSet};

/// What a rule asks of a page as a whole.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
struct Scope {
    dark: bool,
    /// `light`, or the name of a theme such as `party`.
    name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mode {
    pub name: String,
    /// Everything that is switched on, on the page or on the body.
    on: BTreeSet<Fact>,
    /// The name of a theme next to light and dark.
    own: Option<String>,
    /// What `:root` gives when nothing is switched on.
    pub(super) is_default: bool,
}

/// The variables of one app, per mode.
#[derive(Debug, Default)]
pub struct Theme {
    pub cascade: Cascade,
    /// Variables from `@theme`, which is where Tailwind 4 gets its class names.
    pub utilities: BTreeMap<String, String>,
    /// What Tailwind itself gives to variables that no stylesheet sets, such as `--color-lime-600`.
    pub defaults: BTreeMap<String, String>,
    /// There is a dark mode, also when no variable changes in it.
    has_dark: bool,
    /// What switches the dark mode on when that has another name than usual, such as `.dark-mode`.
    nights: BTreeSet<String>,
}

const DARK: [&str; 7] = [
    ".dark", "[data-theme=dark]", "[data-mode=dark]", "[data-color-scheme=dark]",
    "[data-color-mode=dark]", "[data-kb-theme=dark]", ".theme-dark",
];

const LIGHT: [&str; 5] = [".light", "[data-theme=light]", "[data-mode=light]", "[data-color-scheme=light]", ".theme-light"];

fn system_is_dark() -> Fact {
    Fact::Asks("dark".into())
}

/// `more` for `[data-contrast=more]`, with what it is about in front.
fn theme_name(what: &str) -> Option<String> {
    let name = what.strip_prefix('.').or_else(|| what.strip_prefix('[')?.strip_suffix(']'))?;
    let simple = name.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '='));
    simple.then(|| name.replace("data-", "").replace('=', "-"))
}

/// `None` for a rule of one component, and for paper or a wide screen, which are no themes.
fn scope_of(case: &Case, nights: &BTreeSet<String>) -> Option<Scope> {
    let mut out = Scope::default();
    let mut is_light = false;
    for (fact, wanted) in &case.facts {
        match (fact, wanted) {
            (Fact::Root | Fact::Body, _) => {}
            (Fact::Asks(what), dark) if what == "dark" => if *dark { out.dark = true } else { is_light = true },
            (Fact::Asks(what), true) if !is_supported(what) => return None,
            (Fact::Own(what) | Fact::Around(what), true) if DARK.contains(&what.as_str()) || nights.contains(what) => out.dark = true,
            (Fact::Own(what) | Fact::Around(what), true) if LIGHT.contains(&what.as_str()) => is_light = true,
            (Fact::Own(what) | Fact::Around(what), true) => {
                let name = theme_name(what)?;
                if out.name.replace(name.clone()).is_some_and(|other| other != name) {
                    return None;
                }
            }
            (_, false) | (Fact::Asks(_), true) => {}
        }
    }
    if is_light && !out.dark {
        out.name.get_or_insert_with(|| "light".into());
    }
    Some(out)
}

/// `@supports (color: oklch(0 0 0))` is true in every browser of today.
fn is_supported(what: &str) -> bool {
    what.starts_with("@supports") && !what.starts_with("@supportsnot")
}

impl Mode {
    pub fn is_dark(&self) -> bool {
        self.on.contains(&system_is_dark())
    }

    /// The theme next to light and dark, such as `theme-party` or `contrast-more`.
    pub fn own(&self) -> Option<&str> {
        self.own.as_deref()
    }

    /// More contrast or a brand: `[data-brand=festival]` goes on top of light and dark, and `[data-theme=party]` takes their place.
    pub fn is_setting(&self) -> bool {
        let is_one = |what: &str| what.strip_prefix("[data-").and_then(|w| w.split_once('=')).is_some_and(|(name, _)| !["theme", "mode", "scheme"].iter().any(|k| name.contains(k)));
        self.own().is_some_and(|own| {
            ["contrast-", "brand-"].iter().any(|start| own.starts_with(start)) || self.on.iter().any(|f| matches!(f, Fact::Own(what) if is_one(what) && theme_name(what).as_deref() == Some(own)))
        })
    }

    /// The same setting on top of this theme.
    pub fn over(&self, theme: &Self) -> Self {
        let mine = self.on.iter().filter(|f| matches!(f, Fact::Own(what) if theme_name(what) == self.own));
        Self { on: theme.on.iter().chain(mine).cloned().collect(), ..self.clone() }
    }

    /// Whether a fact holds on the body or on the page itself.
    fn holds(&self, fact: &Fact, body: bool) -> bool {
        match fact {
            Fact::Root => !body,
            Fact::Body => body,
            Fact::Around(what) => body && self.on.contains(&Fact::Own(what.clone())),
            Fact::Asks(what) if is_supported(what) => true,
            other => self.on.contains(other),
        }
    }
}

impl Theme {
    pub fn parse(css: &str) -> Self {
        Self::read(&[css])
    }

    /// Stylesheets in the order in which later rules win.
    pub fn read(sheets: &[&str]) -> Self {
        let cascade = Cascade::read(sheets);
        let utilities = cascade.theme.iter().map(|(name, entry)| (name.clone(), entry.value.clone())).collect();
        // `@custom-variant dark (&:where(.dark-mode, .dark-mode *))` says what the dark mode is called here.
        let nights = cascade.asked_by("dark");
        let is_one = nights.len() == 1 && nights.iter().all(|what| theme_name(what).is_some() && !LIGHT.contains(&what.as_str()));
        Self { cascade, utilities, defaults: BTreeMap::new(), has_dark: false, nights: if is_one { nights } else { BTreeSet::new() } }
    }

    /// The names in the theme with their values. One that a stylesheet takes away has the value `initial`.
    pub fn names(&self) -> impl Iterator<Item = (&str, &str)> {
        let gone = self.cascade.gone.iter().map(|name| (name.as_str(), "initial"));
        self.utilities.iter().map(|(name, value)| (name.as_str(), value.as_str())).chain(gone)
    }

    /// Every variable outside `@theme`, with what each of its rules asks.
    fn scopes(&self) -> impl Iterator<Item = (&String, &Rule, Scope)> {
        let rules = self.cascade.rules.iter().flat_map(|(name, rules)| rules.iter().filter(|r| !r.is_theme()).map(move |r| (name, r)));
        rules.flat_map(|(name, r)| r.cases.iter().filter_map(|c| scope_of(c, &self.nights)).map(move |s| (name, r, s)))
    }

    /// The variables that every part of a page has in some mode. Those of `.card` or `.party` are not in here.
    pub fn everywhere(&self) -> BTreeSet<&str> {
        let everywhere = self.scopes().filter(|(.., s)| s.name.as_deref().is_none_or(|n| n == "light")).map(|(name, ..)| name);
        self.utilities.keys().filter(|n| !n.ends_with('*')).chain(everywhere).map(String::as_str).collect()
    }

    /// Classes know this name, and `var()` does not: Tailwind keeps it to itself, and no rule sets it.
    pub fn is_unseen(&self, name: &str) -> bool {
        let is_set = || self.cascade.rules.get(name).is_some_and(|rules| rules.iter().any(|r| !r.is_theme()));
        self.cascade.theme.get(name).is_some_and(|e| e.is_reference) && !is_set()
    }

    /// A dark mode in which no variable changes. The code of an app can have one with classes such as `dark:bg-black`.
    pub fn add_dark(&mut self) {
        self.has_dark = true;
    }

    /// This mode is the dark one, whatever its name.
    pub fn make_dark(&mut self, mode: &Mode) {
        self.nights.extend(mode.on.iter().filter_map(|f| if let Fact::Own(what) = f { Some(what.clone()) } else { None }));
    }

    /// Modes in this theme, default first. A named scope only counts when it changes a variable
    /// for which `is_theme_variable` is true, so component-level variables are ignored.
    pub fn modes(&self, is_theme_variable: impl Fn(&str) -> bool) -> Vec<Mode> {
        let scopes: Vec<(&String, &Rule, Scope)> = self.scopes().collect();
        let has_dark = self.has_dark || scopes.iter().any(|(.., s)| s.dark && s.name.is_none());
        // What switches a theme on: dark in all the ways that this app has for it.
        let own = |is: &dyn Fn(&str) -> bool| -> BTreeSet<Fact> {
            self.cascade.facts.iter().filter_map(|f| match f {
                Fact::Own(what) | Fact::Around(what) if is(what) => Some(Fact::Own(what.clone())),
                _ => None,
            }).collect()
        };
        let mut night = own(&|what| DARK.contains(&what) || self.nights.contains(what));
        night.insert(system_is_dark());
        let day = own(&|what| LIGHT.contains(&what));
        let mode = |name: &str, on: &BTreeSet<Fact>, is_default: bool| Mode { name: name.into(), on: on.clone(), own: None, is_default };
        let plain = |name: &str| {
            let rules = self.cascade.rules.get(name)?.iter().filter(|r| r.cases.iter().any(|c| scope_of(c, &self.nights) == Some(Scope::default())));
            rules.max_by_key(|r| r.place()).map(|r| r.value.as_str())
        };
        let (is_day, is_night) = (|s: &Scope| !s.dark && s.name.as_deref() == Some("light"), |s: &Scope| s.dark && s.name.is_none());
        let changed = |is: &dyn Fn(&Scope) -> bool| -> BTreeSet<&String> {
            scopes.iter().filter(|(name, r, s)| is(s) && plain(name).is_some_and(|v| v != r.value)).map(|(name, ..)| *name).collect()
        };
        // Both themes have another value for one of these than the page itself, so the page always has the class of one of them.
        let is_other = |name: &str, r: &Rule| plain(name) != Some(r.value.as_str());
        let in_dark = |name: &String| scopes.iter().any(|(n, r, s)| *n == name && is_night(s) && is_other(name, r));
        let is_switched = scopes.iter().any(|(name, r, s)| is_day(s) && is_other(name, r) && in_dark(name));
        // The page starts with the theme in which the fewest values change. `.light` can just repeat `:root`, for a light part of a
        // dark page, and an app can set one of the variables again later.
        let dark_first = if scopes.iter().any(|(.., s)| is_night(s)) {
            let (day, night) = (changed(&is_day).len(), changed(&is_night).len());
            day > night || day == night && is_switched
        } else {
            scopes.iter().any(|(name, r, s)| is_day(s) && is_other(name, r))
        };
        let mut out = if dark_first {
            // `:root` is the dark theme and light is the override.
            vec![mode("dark", &night, true), mode("light", &day, false)]
        } else {
            let on = if is_switched { day } else { BTreeSet::new() };
            let first = mode(if has_dark { "light" } else { "default" }, &on, true);
            std::iter::once(first).chain(has_dark.then(|| mode("dark", &night, false))).collect()
        };
        let names: BTreeSet<&String> = scopes.iter().filter(|(n, ..)| is_theme_variable(n)).filter_map(|(.., s)| s.name.as_ref()).filter(|n| *n != "light").collect();
        for name in names {
            let is_set = |dark: bool| scopes.iter().any(|(.., s)| s.dark == dark && s.name.as_ref() == Some(name));
            let mine = own(&|what| theme_name(what).as_ref() == Some(name));
            let with = |on: &BTreeSet<Fact>, name: String, own: &String| Mode { name, on: on.union(&mine).cloned().collect(), own: Some(own.clone()), is_default: false };
            if is_set(false) {
                out.push(with(&out[0].on, name.clone(), name));
            }
            if is_set(true) || ((has_dark || dark_first) && is_set(false)) {
                out.push(with(&night, format!("{name}-dark"), name));
            }
        }
        // `[data-contrast="standard"]` only goes back to the default for one part of a page, so it is no mode of its own.
        let changes = |m: &Mode, own: &String| {
            let is_mine = |f: &Fact| matches!(f, Fact::Own(what) if theme_name(what).as_ref() == Some(own));
            let without = Mode { on: m.on.iter().filter(|f| !is_mine(f)).cloned().collect(), ..m.clone() };
            scopes.iter().any(|(name, _, s)| s.name.as_ref() == Some(own) && self.raw(m, name) != self.raw(&without, name))
        };
        let kept: Vec<bool> = out.iter().map(|m| m.own.as_ref().is_none_or(|own| changes(m, own))).collect();
        // `.receipt` that stays light on a dark page only changes something there. On a light page it is still that part, and light.
        let has_dark_side = |i: usize| kept.get(i + 1) == Some(&true) && out[i].own == out[i + 1].own;
        (0..out.len()).filter(|i| kept[*i] || has_dark_side(*i)).map(|i| out[i].clone()).collect()
    }

    /// Raw value of a variable in a mode.
    pub fn raw(&self, mode: &Mode, name: &str) -> Option<&str> {
        let rules = self.cascade.rules.get(name)?;
        let on = |r: &Rule, body: bool| r.strength(&|f| mode.holds(f, body));
        // What is set on the body wins from what it gets from the page around it, however strong that is.
        let body = rules.iter().filter(|r| on(r, false).is_none()).filter_map(|r| Some((on(r, true)?, r))).max_by_key(|(strength, _)| *strength);
        let page = || rules.iter().filter_map(|r| Some((on(r, false)?, r))).max_by_key(|(strength, _)| *strength);
        body.or_else(page).map(|(_, r)| r.value.as_str())
    }

    /// Whether a rule reaches the page or the body in a mode.
    pub fn holds(&self, mode: &Mode, case: &Case) -> bool {
        [true, false].iter().any(|body| case.holds(&|f| mode.holds(f, *body)))
    }

    /// The modes in which a block sets variables. Empty for the block of one component.
    pub fn applies(&self, modes: &[Mode], context: &[String]) -> Vec<usize> {
        if context.iter().any(|c| c.starts_with("@theme")) {
            return (0..modes.len()).collect();
        }
        let cases = self.cascade.cases(context);
        (0..modes.len()).filter(|i| cases.iter().any(|c| self.holds(&modes[*i], c))).collect()
    }

    /// Variables set by the blocks that make this mode differ from the default.
    pub fn overrides(&self, mode: &Mode) -> BTreeMap<&str, &str> {
        let counts = |s: &Scope| match s.name.as_deref() {
            None => s.dark || mode.is_default,
            Some("light") => !mode.is_default || !mode.is_dark() && !mode.on.is_empty(),
            name => name == mode.own.as_deref(),
        };
        let names: BTreeSet<&String> = self.scopes().filter(|(.., s)| counts(s)).map(|(name, ..)| name).collect();
        names.into_iter().filter_map(|n| Some((n.as_str(), self.raw(mode, n)?))).collect()
    }

    /// Replaces every `var()` with its value.
    pub fn expand(&self, mode: &Mode, value: &str) -> Option<String> {
        self.expand_inner(mode, value, 0)
    }

    fn expand_inner(&self, mode: &Mode, value: &str, depth: u8) -> Option<String> {
        let Some(start) = value.find("var(") else { return Some(value.to_string()) };
        if depth > 12 {
            return None;
        }
        let mut level = 0i32;
        let end = value[start..].char_indices().find_map(|(i, c)| {
            level += i32::from(c == '(') - i32::from(c == ')');
            (c == ')' && level == 0).then_some(start + i)
        })?;
        let inside = &value[start + 4..end];
        let (name, fallback) = match inside.split_once(',') {
            Some((n, f)) => (n.trim(), Some(f.trim())),
            None => (inside.trim(), None),
        };
        let found = self.raw(mode, name).or_else(|| self.defaults.get(name).map(String::as_str)).or(fallback)?;
        let found = self.expand_inner(mode, found, depth + 1)?;
        self.expand_inner(mode, &format!("{}{found}{}", &value[..start], &value[end + 1..]), depth + 1)
    }

    pub fn color(&self, mode: &Mode, value: &str) -> Option<Color> {
        Color::parse_css(&self.expand(mode, value)?)
    }

    /// The colour behind a class such as `bg-<name>`.
    pub fn utility_color(&self, mode: &Mode, name: &str) -> Option<Color> {
        self.raw(mode, &format!("--color-{name}"))
            .or_else(|| self.raw(mode, &format!("--{name}")))
            .and_then(|v| self.color(mode, v))
    }

    pub fn defines(&self, name: &str) -> bool {
        self.utilities.contains_key(name) || self.cascade.rules.get(name).is_some_and(|rules| rules.iter().flat_map(|r| &r.cases).any(|c| scope_of(c, &self.nights).is_some()))
    }
}
