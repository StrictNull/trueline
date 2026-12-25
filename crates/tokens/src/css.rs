//! Reads theme variables from CSS. This is a small scanner, not a full CSS parser: it only needs
//! custom properties and the blocks they sit in.

use crate::cascade::{Cascade, Case, Fact, Rule, split};
use crate::color::Color;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

#[derive(Debug, Clone, PartialEq)]
pub struct Declaration {
    /// Enclosing selectors and at-rules, outermost first.
    pub context: Vec<String>,
    /// Name with the leading dashes, for example `--primary`.
    pub name: String,
    pub value: String,
    pub important: bool,
    pub offset: usize,
}

/// Where the comments of a stylesheet are. What looks like one inside quotes is text, as in `@source "../packages/*/src"`.
pub fn comments(css: &str) -> Vec<Range<usize>> {
    let (mut out, mut quote, mut at) = (Vec::new(), None, 0);
    let bytes = css.as_bytes();
    while let Some(byte) = bytes.get(at) {
        let mut next = at + 1;
        match (quote, byte) {
            (_, b'\\') => next += 1,
            // A quote without its other half ends with the line.
            (Some(q), b) if b == q || *b == b'\n' => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => quote = Some(byte),
            (None, b'/') if bytes[at..].starts_with(b"/*") => {
                next = css[at + 2..].find("*/").map_or(css.len(), |end| at + 2 + end + 2);
                out.push(at..next);
            }
            _ => {}
        }
        at = next;
    }
    out
}

/// Replaces comments with spaces so offsets stay correct. The same for the mark that some editors on Windows put in front.
pub fn without_comments(css: &str) -> String {
    let start = css.len() - css.trim_start_matches('\u{feff}').len();
    let (mut out, mut from) = (" ".repeat(start), start);
    for comment in comments(css) {
        out.push_str(&css[from..comment.start]);
        from = comment.end;
        out.extend(css[comment].bytes().map(|b| if b == b'\n' { '\n' } else { ' ' }));
    }
    out.push_str(&css[from..]);
    out
}

/// Replaces what stands between quotes with spaces, because `"var(--x)"` and `"#fff"` are only words there.
pub fn without_strings(value: &str) -> Cow<'_, str> {
    let (mut out, mut from) = (String::new(), 0);
    while let Some(open) = value[from..].find(['"', '\'']).map(|i| from + i) {
        let quote = value.as_bytes()[open];
        let mut is_escaped = false;
        let close = value.bytes().enumerate().skip(open + 1).find(|(_, b)| {
            let is_end = *b == quote && !is_escaped;
            is_escaped = *b == b'\\' && !is_escaped;
            is_end
        });
        let Some((close, _)) = close else { break };
        out.push_str(&value[from..=open]);
        out.push_str(&" ".repeat(close - open - 1));
        out.push(quote.into());
        from = close + 1;
    }
    if from == 0 { value.into() } else { (out + &value[from..]).into() }
}

/// All custom property declarations in a stylesheet.
pub fn declarations(css: &str) -> Vec<Declaration> {
    let mut all = properties(css);
    all.retain(|d| d.name.starts_with("--"));
    all
}

/// The first of `stops` from a place on that is not inside quotes, brackets or a comment.
pub fn find(css: &str, from: usize, stops: &[char]) -> Option<usize> {
    let (mut quote, mut depth, mut at) = (None, 0, from);
    while let Some(c) = css[at..].chars().next() {
        let mut step = c.len_utf8();
        match (quote, c) {
            (_, '\\') => step += css[at + 1..].chars().next().map_or(0, char::len_utf8),
            // A quote without its other half ends with the line.
            (Some(q), c) if c == q || c == '\n' => quote = None,
            (Some(_), _) => {}
            (None, '/') if css[at..].starts_with("/*") => step = css[at..].find("*/").map_or(css.len() - at, |e| e + 2),
            (None, '"' | '\'') => quote = Some(c),
            (None, c) if depth <= 0 && stops.contains(&c) => return Some(at),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            _ => {}
        }
        at += step;
    }
    None
}

/// The place of the next word, behind spaces and comments.
fn next(css: &str, mut at: usize) -> usize {
    loop {
        at += css[at..].len() - css[at..].trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}').len();
        if !css[at..].starts_with("/*") {
            return at;
        }
        at = css[at..].find("*/").map_or(css.len(), |end| at + end + 2);
    }
}

/// The place behind a block that opens here.
fn block_end(css: &str, open: usize) -> usize {
    let (mut depth, mut at) = (0, open);
    while let Some(i) = find(css, at, &['{', '}']) {
        depth += if css[i..].starts_with('{') { 1 } else { -1 };
        at = i + 1;
        if depth == 0 {
            return at;
        }
    }
    css.len()
}

/// An `@import` that brings in a file.
#[derive(Debug, Clone, PartialEq)]
pub struct Import<'c> {
    /// All of it, with the `;`.
    pub place: Range<usize>,
    pub name: &'c str,
    /// What it asks of the file, as blocks.
    pub around: Vec<String>,
    /// It stands behind a rule.
    pub is_late: bool,
    /// Its name is in a `url()`.
    pub is_url: bool,
}

/// The words in quotes that a text starts with, and what stands behind them.
pub fn quoted(text: &str) -> Option<(&str, &str)> {
    let quote = text.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    text[1..].split_once(quote)
}

/// The names behind a rule such as `@plugin`, outside of comments.
pub fn named<'c>(css: &'c str, rule: &str) -> Vec<&'c str> {
    let (mut out, mut at) = (Vec::new(), 0);
    while let Some(next) = find(css, at, &['@']) {
        out.extend(css[next..].strip_prefix(rule).and_then(|rest| quoted(rest.trim_start())).map(|(name, _)| name));
        at = next + 1;
    }
    out
}

/// The variables that a rule such as `@property --angle { … }` makes.
pub fn registered(css: &str) -> impl Iterator<Item = &str> {
    let places = css.match_indices("@property").map(|(i, rule)| css[i + rule.len()..].trim_start());
    places.filter_map(|rest| rest.split(|c: char| c.is_whitespace() || c == '{').next()).filter(|name| name.starts_with("--"))
}

/// The name in `"theme.css"`, `url("theme.css")` or `url(theme.css)`, what stands behind it, and whether it is in a `url()`.
fn imported(text: &str) -> Option<(&str, &str, bool)> {
    let text = &text[next(text, 0)..];
    if let Some((name, behind)) = quoted(text) {
        return Some((name, behind, false));
    }
    let inside = text.get(..4).filter(|start| start.eq_ignore_ascii_case("url(")).map(|_| text[4..].trim_start())?;
    let (name, behind) = quoted(inside).map(|(name, rest)| Some((name, rest.split_once(')')?.1))).unwrap_or_else(|| inside.split_once(')'))?;
    Some((name.trim_end(), behind, true))
}

/// Every `@import` that brings in a file. Behind a rule Tailwind 4 only follows a name in quotes, and a browser follows none, so
/// a `url()` does nothing there. With Tailwind 3 it does, because webpack takes all of them to the top of the file.
pub fn imports(css: &str, tailwind: u32) -> Vec<Import<'_>> {
    let (mut out, mut is_late) = (Vec::new(), false);
    let Some(last) = css.rfind("@import") else { return out };
    let mut at = next(css, 0);
    while at <= last {
        // The last line of a file needs no `;`.
        let end = find(css, at, &[';', '{']).unwrap_or(css.len());
        let is_block = css[end..].starts_with('{');
        let behind = if is_block { block_end(css, end) } else { (end + 1).min(css.len()) };
        if let Some((name, asks, is_url)) = css[at..end].strip_prefix("@import").and_then(imported)
            && !is_block && !name.is_empty() && !(is_late && is_url && tailwind > 3)
        {
            out.push(Import { place: at..behind, name, around: around(&without_comments(asks)), is_late, is_url });
        }
        is_late |= is_block;
        at = next(css, behind);
    }
    out
}

/// What stands behind the name in an `@import`, as the blocks that say the same around the rules of that file, the outer
/// one first: `layer(base) print` gives `@media print` and `@layer base`.
pub fn around(import: &str) -> Vec<String> {
    let (mut layer, mut supports, mut media) = (None, None, Vec::new());
    for word in split(import, char::is_whitespace) {
        let (name, inside) = word.split_once('(').map_or((word, None), |(name, rest)| (name, rest.strip_suffix(')')));
        match (name.to_ascii_lowercase().as_str(), inside) {
            // Settings for Tailwind.
            ("source" | "theme" | "prefix", Some(_)) | ("important" | "reference", None) => {}
            ("layer", name) if media.is_empty() => layer = Some(format!("@layer {}", name.unwrap_or_default().trim()).trim_end().to_string()),
            ("supports", Some(what)) if media.is_empty() => {
                supports = Some(if what.starts_with('(') { format!("@supports {what}") } else { format!("@supports ({what})") });
            }
            _ => media.push(word),
        }
    }
    let media = (!media.is_empty()).then(|| format!("@media {}", media.join(" ")));
    supports.into_iter().chain(media).chain(layer).collect()
}

/// A stylesheet inside these blocks.
pub fn inside(around: &[String], css: &str) -> String {
    let css = css.trim_start_matches('\u{feff}');
    if around.is_empty() { css.to_string() } else { format!("{} {{ {css}\n{}", around.join(" { "), "}".repeat(around.len())) }
}

/// The declarations of a stylesheet that has these blocks around it. Every one keeps its place in the file.
pub fn declarations_inside(around: &[String], css: &str) -> Vec<Declaration> {
    let mut all = declarations(css);
    all.iter_mut().for_each(|d| _ = d.context.splice(0..0, around.iter().cloned()));
    all
}

/// Whether a rule is for every element that has the focus.
pub fn is_for_focus(d: &Declaration) -> bool {
    let is_global = |s: &str| matches!(s.trim(), ":focus-visible" | "*:focus-visible" | ":focus" | "*:focus" | ":where(:focus-visible)");
    d.context.last().is_some_and(|selector| selector.split(',').any(is_global))
}

/// True when a rule for every element shows focus in a way that `outline-none` does not undo.
pub fn has_global_focus_style(css: &str) -> bool {
    properties(css).iter().any(|d| {
        let visible = !matches!(d.value.as_str(), "none" | "0" | "unset" | "initial");
        // Utilities sit in a later layer than base styles, so a layered outline loses to them.
        let layered = d.context.iter().any(|c| c.starts_with("@layer"));
        is_for_focus(d) && visible && (d.name == "box-shadow" || !layered && matches!(d.name.as_str(), "outline" | "outline-width" | "outline-style"))
    })
}

/// Every declaration in a stylesheet.
pub fn properties(css: &str) -> Vec<Declaration> {
    let css = without_comments(css);
    let mut out = Vec::new();
    scan(&css, &mut |stack, place, opens| {
        let text = &css[place.clone()];
        let trimmed = text.trim_start();
        if let Some((name, value)) = trimmed.split_once(':')
            && !opens
            && !trimmed.starts_with('@')
        {
            let value = value.trim();
            // Written with or without a space.
            let plain = value.rsplit_once('!').filter(|(_, last)| last.trim().eq_ignore_ascii_case("important")).map(|(v, _)| v.trim_end());
            out.push(Declaration {
                context: stack.to_vec(),
                name: name.trim().to_string(),
                value: plain.unwrap_or(value).to_string(),
                important: plain.is_some(),
                offset: place.start + (text.len() - trimmed.len()),
            });
        }
    });
    out
}

/// Gets the blocks around a piece of a stylesheet, where the piece is, and whether a block starts behind it.
type Visit<'a> = dyn FnMut(&[String], Range<usize>, bool) + 'a;

/// Goes through a stylesheet without comments, and gives every line in it, and what stands in front of every block.
pub(crate) fn scan(css: &str, found: &mut Visit<'_>) {
    let mut stack: Vec<String> = Vec::new();
    let (mut start, mut quote, mut depth) = (0, None, 0i32);
    let mut escaped = false;
    for (i, c) in css.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match (quote, c) {
            (_, '\\') => escaped = true,
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            (None, '{') => {
                found(&stack, start..i, true);
                stack.push(css[start..i].split_whitespace().collect::<Vec<_>>().join(" "));
                (start, depth) = (i + 1, 0);
            }
            (None, ';') if depth <= 0 => {
                found(&stack, start..i, false);
                start = i + 1;
            }
            (None, '}') => {
                found(&stack, start..i, false);
                stack.pop();
                (start, depth) = (i + 1, 0);
            }
            _ => {}
        }
    }
}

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
    is_default: bool,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_in_quotes_say_nothing() {
        for (value, want) in [
            ("var(--a) \"var(--b)\" var(--c)", "var(--a) \"        \" var(--c)"), ("'#fff'", "'    '"), ("'it\\'s #fff' #000", "'          ' #000"),
            ("\"\"", "\"\""), ("'ø' x", "'  ' x"), ("it's #fff", "it's #fff"), ("'a' it's", "' ' it's"), ("#fff", "#fff"),
        ] {
            assert_eq!(without_strings(value), want, "{value}");
            assert_eq!(without_strings(value).len(), value.len());
        }
    }

    #[test]
    fn an_import_can_ask_something_of_its_file() {
        for (behind, want) in [
            ("", vec![]), (" ", vec![]), ("layer(base)", vec!["@layer base"]), ("layer", vec!["@layer"]), ("print", vec!["@media print"]),
            ("screen and (min-width: 2000px)", vec!["@media screen and (min-width: 2000px)"]), ("print, (width >= 40rem)", vec!["@media print, (width >= 40rem)"]),
            ("supports(display: grid)", vec!["@supports (display: grid)"]), ("supports((a: b) and (c: d))", vec!["@supports (a: b) and (c: d)"]),
            ("layer(kit.base) supports(display: grid) print", vec!["@supports (display: grid)", "@media print", "@layer kit.base"]),
            ("source(none)", vec![]), ("layer(theme) theme(static) prefix(tw) important", vec!["@layer theme"]),
        ] {
            assert_eq!(around(behind), want, "{behind}");
        }
        let blocks = around("layer(base) print");
        let own = declarations_inside(&blocks, ":root { --a: 1 }");
        assert_eq!((own[0].context.clone(), own[0].offset), (vec!["@media print".into(), "@layer base".into(), ":root".into()], 8));
        let read = declarations(&inside(&blocks, ":root { --a: 1 } /* end */"));
        assert_eq!((read.len(), &read[0].context), (1, &own[0].context), "as text it says the same");
        assert_eq!(inside(&[], "a {}"), "a {}");
        // Windows editors put a mark in front of a file, and it is no part of a selector.
        assert_eq!(inside(&["@layer base".into()], "\u{feff}a {}"), inside(&["@layer base".into()], "a {}"));
    }

    #[test]
    fn every_way_to_import_a_file() {
        let css = "\u{feff}/* @import \"no.css\"; */
@charset \"utf-8\";
@layer theme, base;
@import \"tailwindcss\" /* @import 'no.css'; */;
@import './one.css' layer(base) /* wide; */ print;
@import url(\"./two.css\") screen;
@import url( three.css?a;b ) ;
@import\"four.css\";@import /* here */ URL('five.css') layer;
@import url(https://x.com/a:wght@400;500&b);
@custom-variant dark (&:is(.dark *));
@theme { --a: \"} @import 'no.css';\"; .b { @import \"no.css\"; } }
@import url(\"late-url.css\");
@import \"late.css\" layer(base);
.a { content: \"{\"; } /* @import \"no.css\"; */
@import 'last.css'";
        let of = |tailwind: u32| imports(css, tailwind).into_iter().map(|i| format!("{} {}{}", i.name, i.around.join(" "), if i.is_late { " late" } else { "" })).collect::<Vec<_>>();
        let first = ["tailwindcss ", "./one.css @media print @layer base", "./two.css @media screen", "three.css?a;b ", "four.css ", "five.css @layer", "https://x.com/a:wght@400;500&b "];
        assert_eq!(of(4), [&first[..], &["late.css @layer base late", "last.css  late"]].concat());
        assert_eq!(of(3), [&first[..], &["late-url.css  late", "late.css @layer base late", "last.css  late"]].concat());
        let places: Vec<&str> = imports(css, 4).into_iter().map(|i| &css[i.place]).collect();
        assert_eq!((places[1], places[4], places[8]), ("@import './one.css' layer(base) /* wide; */ print;", "@import\"four.css\";", "@import 'last.css'"));
        for none in ["", "@import", "@import;", "@import \"\";", "@important \"a.css\";", "/* @import \"a.css\";", "a { @import \"a.css\"; }", "@import \"a.css\" {}"] {
            assert_eq!(imports(none, 4), [], "{none}");
        }
        // Without its other half a quote ends with the line, and a block with the file.
        assert_eq!(imports("a { content: \"x; }\n}\n@import \"b.css\";", 4)[0].name, "b.css");
        assert_eq!(imports("a { @media print { }\n@import \"b.css\";", 4), []);
    }

    #[test]
    fn a_comment_in_quotes_is_text() {
        let css = "@source \"../packages/*/src\"; /* it's */ a { --x: '/* no */'; --y: \"a\\\"/*b\"; }\nb { --z: ' /* yes */\n} /* open";
        let found: Vec<&str> = comments(css).into_iter().map(|place| &css[place]).collect();
        assert_eq!(found, ["/* it's */", "/* open"], "a quote that stays open ends with its line");
        let plain = without_comments(css);
        assert_eq!((plain.len(), plain.matches('\n').count()), (css.len(), 2));
        assert_eq!(plain.replace("          ", ""), css.replace("/* it's */", "").replace("/* open", "       "));
        let names: Vec<String> = declarations("@source \"../*/src\";\n:root { --a: 1; }\n/* end */").into_iter().map(|d| d.name).collect();
        assert_eq!(names, ["--a"]);
    }

    const CSS: &str = r#"
@import "tailwindcss";
/* :root { --ghost: red; } */
@theme inline { --color-primary: var(--primary); --color-ink: var(--shop-ink); --color-lost: var(--nope, #123456); }
:root { --primary: oklch(0.6 0.12 150); --icon: url("data:a;b}c"); --radius: 0.5rem }
.dark { --primary: oklch(0.72 0.12 47) !important; }
.party { --primary: #ff0000; }
.dark .party { --primary: #00ff00; }
.card { --pad: 4px; }
@media print { :root { --primary: black; } }
@layer base { :root { --shop-ink: #222; } }
@layer base { [data-theme="dark"] { --shop-ink: #eee; --primary: #000; } }
"#;

    fn theme() -> Theme {
        Theme::parse(CSS)
    }

    #[test]
    fn a_line_that_clears_a_part_of_the_theme() {
        let t = Theme::parse("@theme { --color-red-500: red; --radius-md: 6px; --color-*: initial; --color-ink: #111; }");
        assert_eq!(t.everywhere().into_iter().collect::<Vec<_>>(), ["--color-ink", "--radius-md"]);
        assert_eq!(t.utilities["--color-*"], "initial");
        assert_eq!(Theme::parse(".x { --a: 1 } .dark { --b: 1 } :root { --c: 1 }").everywhere().into_iter().collect::<Vec<_>>(), ["--b", "--c"]);
    }

    #[test]
    fn scanner_survives_strings_and_comments() {
        let d = declarations(CSS);
        assert!(d.iter().all(|d| d.name != "--ghost"));
        assert_eq!(d.iter().find(|d| d.name == "--icon").unwrap().value, r#"url("data:a;b}c")"#);
        assert_eq!(d.iter().find(|d| d.name == "--radius").unwrap().value, "0.5rem");
        let p = d.iter().find(|d| d.name == "--primary").unwrap();
        assert!(CSS[p.offset..].starts_with("--primary: oklch(0.6 "));
    }

    #[test]
    fn global_focus_styles() {
        assert!(has_global_focus_style(":focus-visible { outline: none; box-shadow: var(--ring); }"));
        assert!(has_global_focus_style("*:focus-visible { outline: 2px solid red; }"));
        assert!(!has_global_focus_style("@layer base { :focus-visible { outline: 2px solid red; } }"));
        assert!(!has_global_focus_style(":focus-visible { outline: none; }"));
        assert!(!has_global_focus_style(".input:focus-visible { box-shadow: 0 0 0 2px red; }"));
    }

    #[test]
    fn finds_modes_and_ignores_component_variables() {
        let t = theme();
        let names: Vec<String> = t.modes(|v| v == "--primary").into_iter().map(|m| m.name).collect();
        assert_eq!(names, ["light", "dark", "party", "party-dark"]);
        // The way back to the default, for one part of a page.
        let t = Theme::parse(":root { --a: red; } [data-contrast=\"more\"] { --a: blue; } [data-contrast=\"standard\"] { --a: red; }");
        let names: Vec<String> = t.modes(|_| true).into_iter().map(|m| m.name).collect();
        assert_eq!(names, ["default", "contrast-more"]);
    }

    #[test]
    fn colours_follow_the_mode() {
        let t = theme();
        let hex: Vec<String> = t
            .modes(|v| v == "--primary")
            .iter()
            .map(|m| t.utility_color(m, "primary").unwrap().hex())
            .collect();
        assert_eq!(hex, ["#439458", "#e28c61", "#ff0000", "#00ff00"]);
        let m = &t.modes(|_| false)[1];
        assert_eq!(t.utility_color(m, "ink").unwrap().hex(), "#eeeeee");
        assert_eq!(t.utility_color(m, "lost").unwrap().hex(), "#123456");
        assert!(t.utility_color(m, "unknown").is_none());
    }

    #[test]
    fn dark_in_other_words() {
        let night = |css: &str| -> Vec<(String, String)> {
            let t = Theme::parse(css);
            t.modes(|_| true).iter().map(|m| (m.name.clone(), t.raw(m, "--a").unwrap_or("nothing").to_string())).collect()
        };
        let both = [("light".to_string(), "1".to_string()), ("dark".into(), "2".into())];
        for css in [
            ":root { --a: 1 } @media (prefers-color-scheme:dark) { :root { --a: 2 } }",
            ":root { --a: 1; @variant dark { --a: 2 } }",
            "@custom-variant dark (&:is(.dark *, .dark)); :root { --a: 1; @variant dark { --a: 2 } }",
            ":root { --a: 1; &.dark { --a: 2 } }",
            ":root { --a: 1 } @media (prefers-color-scheme: dark) { :root:not([data-theme=\"light\"]) { --a: 2 } } :root[data-theme=\"dark\"] { --a: 2 }",
            ":root { --a: 1; @variant md { --a: 3 } } .dark { --a: 2 } @supports not (color: lab(0 0 0)) { :root { --a: 4 } }",
        ] {
            assert_eq!(night(css), both, "{css}");
        }
        let light = ":root { --a: 2 } @media (prefers-color-scheme: light) { :root { --a: 1 } }";
        assert_eq!(night(light), [both[1].clone(), both[0].clone()], "dark is the default here");
        // The same class on the same element, and one of them in a layer.
        assert_eq!(night(":root { --a: 1 } @layer base { .dark { --a: 2 } }")[1].1, "1");
    }

    #[test]
    fn a_dark_mode_with_a_name_of_its_own() {
        let names = |t: &Theme| t.modes(|v| v == "--background").into_iter().map(|m| m.name).collect::<Vec<_>>();
        let css = ":root { --background: white; } .dusk { --background: black; }";
        let mut t = Theme::parse(css);
        assert_eq!(names(&t), ["default", "dusk"]);
        let dusk = t.modes(|v| v == "--background").remove(1);
        t.make_dark(&dusk);
        assert_eq!(names(&t), ["light", "dark"]);
        assert_eq!(t.raw(&t.modes(|_| true)[1], "--background"), Some("black"));
        let variant = Theme::parse(&format!("@custom-variant dark (&:where(.dusk, .dusk *));\n{css}"));
        assert_eq!(names(&variant), ["light", "dark"], "the variant says what it is");
    }

    #[test]
    fn a_light_block_that_repeats_the_root_is_no_theme_of_its_own() {
        let t = Theme::parse(":root { --background: white } .light { --background: white } .dark { --background: black }");
        let names: Vec<_> = t.modes(|_| true).into_iter().map(|m| (m.name, m.is_default)).collect();
        assert_eq!(names, [("light".into(), true), ("dark".into(), false)]);
        // Colours with names of their own count too.
        let t = Theme::parse(":root { --ink: white } .light { --ink: black }");
        let names: Vec<_> = t.modes(|_| false).into_iter().map(|m| (m.name, m.is_default)).collect();
        assert_eq!(names, [("dark".into(), true), ("light".into(), false)]);
    }

    /// A part that stays light on a dark page is light on a light page too, so what follows its colours is as well.
    #[test]
    fn a_part_that_repeats_the_light_colours() {
        let names = |css: &str| Theme::parse(&format!(":root {{ --background: white; --ink: black }} .dark {{ --background: black; --ink: white }} {css}"))
            .modes(|_| true).into_iter().map(|m| m.name).collect::<Vec<_>>();
        assert_eq!(names(".receipt { --background: white; --ink: black }"), ["light", "dark", "receipt", "receipt-dark"]);
        assert_eq!(names(".inverse { --background: black; --ink: white }"), ["light", "dark", "inverse"]);
        assert_eq!(names(".receipt { --background: red }"), ["light", "dark", "receipt", "receipt-dark"]);
    }

    #[test]
    fn a_dark_mode_that_only_classes_have() {
        let mut t = Theme::parse(":root { --background: white }");
        t.add_dark();
        let modes = t.modes(|_| true);
        assert_eq!(modes.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["light", "dark"]);
        assert_eq!(t.raw(&modes[1], "--background"), Some("white"), "no variable changes in it");
    }

    #[test]
    fn dark_first_themes() {
        let t = Theme::parse("@theme { --color-ink: #111 } .light { --color-ink: #111 } .dark { --color-ink: #eee }");
        assert_eq!(t.modes(|_| true)[0].name, "light", "the theme is on the page too");
        for css in [
            ":root { --background: #000 } [data-theme='light'] { --background: #fff }",
            ":root { --background: #123 } .dark { --background: #000 } .light { --background: #fff }",
        ] {
            let t = Theme::parse(css);
            let got: Vec<_> = t.modes(|_| true).iter().map(|m| (m.name.clone(), t.utility_color(m, "background").unwrap().hex())).collect();
            assert_eq!(got, [("dark".into(), "#000000".into()), ("light".into(), "#ffffff".into())], "{css}");
        }
        for css in [
            ":root, .light { --background: #fff } .dark { --background: #000 }",
            // One of them is set again later, by hand or by another tool.
            ":root, .light { --background: #fff; --ink: #000 } .dark { --background: #000; --ink: #fff } :root { --background: #eee }",
            // The system can also change what has nothing to do with the dark theme.
            ":root { --background: #fff } .dark { --background: #000 } @media (prefers-color-scheme: light) { :root { --shade: #0001 } }",
        ] {
            assert_eq!(Theme::parse(css).modes(|_| true)[0].name, "light", "{css}");
        }
        // The page always has one of the two classes here.
        let t = Theme::parse(":root { --line: 1px } .light { --background: #fff } .dark { --background: #000; --line: 2px }");
        let got: Vec<_> = t.modes(|_| true).iter().map(|m| (m.name.clone(), t.raw(m, "--background").map(str::to_string))).collect();
        assert_eq!(got, [("light".into(), Some("#fff".into())), ("dark".into(), Some("#000".into()))]);
        assert_eq!(t.overrides(&t.modes(|_| true)[0]).get("--background"), Some(&"#fff"));
    }

    #[test]
    fn a_brand_in_light_and_dark() {
        // The dark theme is on the page itself, and nothing says `.dark`.
        let t = Theme::parse(":root { --background: #000 } .light { --background: #fff } [data-brand=\"festival\"] { --ink: #abc }");
        assert_eq!(t.modes(|_| true).iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["dark", "light", "brand-festival", "brand-festival-dark"]);
    }

    /// A setting goes on top of the theme that a page starts with, and on top of the other one. Another theme takes their place.
    #[test]
    fn settings_on_top_of_a_design_that_starts_dark() {
        let t = Theme::parse(":root, .dark { --background: #000 } .light { --background: #fff } [data-season=\"festival\"] { --ink: #abc } .party { --ink: #cba }");
        let modes = t.modes(|_| true);
        let got: Vec<_> = modes.iter().map(|m| (m.name.as_str(), m.is_dark(), m.is_setting(), t.raw(m, "--background").unwrap_or_default())).collect();
        assert_eq!(got[..2], [("dark", true, false, "#000"), ("light", false, false, "#fff")]);
        assert_eq!(got[2..4], [("party", true, false, "#000"), ("party-dark", true, false, "#000")]);
        assert_eq!(got[4..], [("season-festival", true, true, "#000"), ("season-festival-dark", true, true, "#000")]);
        let light = modes[4].over(&modes[1]);
        assert_eq!((light.name.as_str(), light.is_dark(), t.raw(&light, "--background"), t.raw(&light, "--ink")), ("season-festival", false, Some("#fff"), Some("#abc")));
    }

    #[test]
    fn tailwind_3_triples_and_loops() {
        let t = Theme::parse(":root{--primary: 24.6 95% 53.1%; --a: var(--b); --b: var(--a); --c: hsl(var(--primary) / 0.5)}");
        let m = &t.modes(|_| false)[0];
        assert_eq!(m.name, "default");
        assert_eq!(t.utility_color(m, "primary").unwrap().hex(), "#f97316");
        assert_eq!(t.color(m, "var(--c)").unwrap().hex(), "#f9731680");
        assert!(t.color(m, "var(--a)").is_none());
    }
}
