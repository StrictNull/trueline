//! Which class names exist: Tailwind's own, the ones from the theme, and the ones in stylesheets.
//!
//! Only looks at names that start like a token class, such as `bg-` or `rounded-`.

use crate::class::Class;
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;
use trueline_contracts::words::nearest;

/// Written by data/tailwind.mjs, from Tailwind itself.
#[derive(Deserialize)]
pub(crate) struct Tailwind {
    pub prefixes: HashMap<String, Prefix>,
    /// Names in Tailwind's default theme, for Tailwind 4 without the palette.
    pub defaults: BTreeMap<String, Vec<String>>,
    /// Whole names that do not depend on a theme, such as `text-center`.
    pub names: BTreeSet<String>,
    /// Classes that look like any other word, such as `flex`.
    #[serde(default)]
    pub words: HashSet<String>,
}

#[derive(Deserialize)]
pub(crate) struct Prefix {
    pub themes: Vec<String>,
    /// Values that work without a theme: `integer`, `quarter`, `fraction`, `percent`.
    pub bare: Vec<String>,
}

static TAILWIND: LazyLock<Tailwind> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/tailwind-classes.json")).expect("bundled class names are valid")
});

/// Everyday words that Tailwind uses as a prefix. `top-bar` is more likely a name of someone's own.
pub(crate) const WORDS: [&str; 13] =
    ["block", "inline", "columns", "from", "via", "to", "start", "end", "top", "right", "bottom", "left", "size"];

#[derive(Debug, Default)]
pub struct Names {
    /// Per theme space, such as `--color-`: the names after it. Tailwind's defaults are not in here.
    own: BTreeMap<String, BTreeSet<String>>,
    /// Theme spaces that were emptied with `--color-*: initial`.
    cleared: BTreeSet<String>,
    /// Single names that were taken away: `--breakpoint-2xl: initial`.
    gone: BTreeSet<String>,
    /// Classes from stylesheets and `@utility`.
    classes: BTreeSet<String>,
    /// `tab-` from `@utility tab-*`.
    open: Vec<String>,
    /// A part that every class of a plugin has in it.
    parts: Vec<&'static str>,
}

impl Tailwind {
    /// Every split of `border-t-red-500` whose first half is a prefix in Tailwind, longest prefix first.
    pub fn splits<'a>(&'static self, base: &'a str) -> impl Iterator<Item = (&'a str, &'a str, &'static Prefix)> {
        base.rmatch_indices('-').filter_map(|(i, _)| {
            let (prefix, value) = (&base[..i], &base[i + 1..]);
            (!value.is_empty()).then_some((prefix, value, self.prefixes.get(prefix)?))
        })
    }
}

fn splits(base: &str) -> impl Iterator<Item = (&str, &str, &'static Prefix)> {
    TAILWIND.splits(base)
}

/// Plugins with classes that start like those of Tailwind, and the part that tells them apart: `fill-mode-both`, `pt-safe`.
#[cfg(feature = "fs")]
const OF_PLUGINS: [(&str, &str); 4] =
    [("tailwindcss-animate", "fill-mode-"), ("tailwindcss-safe-area", "-safe"), ("tailwindcss-radix", "-radix-"), ("tailwind-scrollbar", "scrollbar-")];

/// The part that tells classes of plugins apart, for the plugins that a config or stylesheet names.
#[cfg(feature = "fs")]
pub(crate) fn of_plugins(text: &str) -> impl Iterator<Item = &'static str> {
    OF_PLUGINS.iter().filter(move |(plugin, _)| text.contains(plugin)).map(|(_, part)| *part)
}

/// What a class calls a name in the theme: `0.5` for the end of `--color-brand-0\.5`. CSS needs the backslash.
pub(crate) fn unescaped(name: &str) -> Cow<'_, str> {
    if name.contains('\\') { name.replace('\\', "").into() } else { name.into() }
}

/// How the name in a class can be written in the theme. Tailwind also takes `--color-brand-0_5` for `bg-brand-0.5`.
pub(crate) fn spellings(name: &str) -> impl Iterator<Item = Cow<'_, str>> {
    let dotted = name.contains('.').then(|| [name.replace('.', "\\."), name.replace('.', "_")]);
    std::iter::once(name.into()).chain(dotted.into_iter().flatten().map(Cow::Owned))
}

/// Where a class for a colour looks before `--color-`: `--text-color-moss` for `text-moss`. Asked of Tailwind 4 itself.
pub(crate) fn before_colors(prefix: &str) -> Vec<String> {
    let one = |space: &str| vec![format!("--{space}-")];
    match prefix {
        "bg" | "from" | "via" | "to" => one("background-color"),
        "divide" => ["--divide-color-", "--border-color-"].map(str::to_string).into(),
        "decoration" => one("text-decoration-color"),
        "shadow" | "inset-shadow" => one("box-shadow-color"),
        "ring" | "inset-ring" => one("ring-color"),
        "fill" | "stroke" => one(prefix),
        p if p.starts_with("mask-") => one("background-color"),
        p if p == "border" || p.starts_with("border-") => one("border-color"),
        p => one(&format!("{p}-color")),
    }
}

/// The parts of the theme where a class with this start finds its names: `--spacing-` and `--padding-` for `p`.
pub(crate) fn spaces(prefix: &str) -> &'static [String] {
    TAILWIND.prefixes.get(prefix).map_or(&[], |p| &p.themes)
}

/// Whether Tailwind itself has this class, with a name from its own theme or a value in brackets. `group` and `peer` make
/// nothing, but other classes ask for them, and `prose` is of a plugin that comes from Tailwind.
pub(crate) fn is_tailwind(c: &Class<'_>) -> bool {
    let takes = |prefix: &str| TAILWIND.prefixes.contains_key(prefix);
    matches!(c.base, "group" | "peer" | "prose") || TAILWIND.words.contains(c.base) || Names::default().has(c)
        || c.arbitrary().is_some_and(|(prefix, _)| takes(prefix))
}

/// The variables that can be behind a class: `text-card` comes from `--color-card` or `--text-card`.
pub fn variables(base: &str) -> impl Iterator<Item = String> + use<'_> {
    let by_theme = splits(base).flat_map(|(_, value, p)| p.themes.iter().flat_map(move |space| spellings(value).map(move |v| format!("{space}{v}"))));
    // Tailwind has no names for whole transitions, so ours are classes with a variable of their own.
    by_theme.chain(base.starts_with("transition-").then(|| format!("--{base}")))
}

/// `p-4` and `leading-6` count in steps of `--spacing`.
pub fn counts_steps(base: &str) -> bool {
    let is_number = |v: &str| v.starts_with(|c: char| c.is_ascii_digit()) && v.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    splits(base).any(|(prefix, value, p)| is_number(value) && p.bare.iter().any(|b| b == "quarter") && !prefix.ends_with("opacity"))
}

/// Every class that comes from a variable: `--radius-card` gives `rounded-card`, `rounded-t-card` and so on.
pub fn classes_of(variable: &str) -> Vec<String> {
    let of = |(prefix, p): (&String, &Prefix)| {
        let name = p.themes.iter().find_map(|space| variable.strip_prefix(space.as_str()))?.split("--").next()?;
        (!name.is_empty()).then(|| format!("{prefix}-{}", unescaped(name)))
    };
    TAILWIND.prefixes.iter().filter_map(of).collect()
}

/// Whether Tailwind sees a class with this name in the code. It does not see `bg-grønn` and `bg-surface.raised`.
pub fn is_found(name: &str) -> bool {
    let is_digit = |i: Option<usize>| i.and_then(|i| name.as_bytes().get(i)).is_some_and(u8::is_ascii_digit);
    let fits = |(i, b): (usize, u8)| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_') || b == b'.' && is_digit(i.checked_sub(1)) && is_digit(Some(i + 1));
    !name.starts_with('_') && !name.ends_with('-') && name.bytes().enumerate().all(fits)
}

/// What a class is called when its variable has another name. `names` holds the usual variable and the other one.
pub fn renamed(base: &str, names: &BTreeMap<String, String>) -> Option<String> {
    let by_theme = splits(base).find_map(|(prefix, value, p)| {
        let new = |space: &String| spellings(value).find_map(|v| names.get(&format!("{space}{v}")))?.strip_prefix(space.as_str());
        p.themes.iter().find_map(|space| Some(format!("{prefix}-{}", unescaped(new(space)?))))
    });
    by_theme.or_else(|| Some(names.get(&format!("--{base}")).filter(|_| base.starts_with("transition-"))?[2..].to_string()))
}

/// tailwind-merge knows this name without being told: `rounded-md`, `text-4xl` and `p-3`, and any colour or font.
pub fn merges(variable: &str) -> bool {
    let Some((space, name)) = trueline_tokens::names::namespace(variable) else { return true };
    let name = unescaped(name);
    let size = name.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    matches!(space, "--color-" | "--font-") || name.is_empty() || matches!(size, "" | "xs" | "sm" | "md" | "lg" | "xl")
        || TAILWIND.defaults.get(space).is_some_and(|d| d.iter().any(|n| *n == name))
}

fn is_bare(prefix: &Prefix, value: &str) -> bool {
    let whole = |v: &str| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit());
    let takes = |kind: &str| prefix.bare.iter().any(|b| b == kind);
    let percent = value.strip_suffix('%').is_some_and(|v| whole(v) && takes("percent"));
    let quarter = value.split_once('.').is_some_and(|(a, b)| whole(a) && matches!(b, "25" | "5" | "75") && takes("quarter"));
    whole(value) && takes("integer") || percent || quarter
}

impl Names {
    /// `variables` are the names inside `@theme`.
    pub fn new<'a>(variables: impl IntoIterator<Item = (&'a str, &'a str)>, sheets: impl IntoIterator<Item = &'a str> + Clone) -> Self {
        let mut me = Self::made(variables, sheets.clone());
        sheets.into_iter().for_each(|css| me.add_selectors(css));
        me
    }

    /// Only what Tailwind makes: from its own names, the theme and `@utility`, and not the other rules in the stylesheets.
    pub fn made<'a>(variables: impl IntoIterator<Item = (&'a str, &'a str)>, sheets: impl IntoIterator<Item = &'a str>) -> Self {
        let mut me = Self::default();
        let spaces: BTreeSet<&String> = TAILWIND.prefixes.values().flat_map(|p| &p.themes).collect();
        for (name, value) in variables {
            if value == "initial" && !name.ends_with('*') {
                me.gone.insert(name.to_string());
                spaces.iter().filter_map(|s| Some((s, name.strip_prefix(s.as_str())?))).for_each(|(s, n)| _ = me.own.get_mut(*s).is_some_and(|own| own.remove(unescaped(n).as_ref())));
                continue;
            }
            me.gone.remove(name);
            for space in spaces.iter().filter(|s| name.starts_with(s.as_str())) {
                match &name[space.len()..] {
                    "*" if value == "initial" => {
                        me.cleared.insert((*space).clone());
                        me.own.remove(*space);
                    }
                    rest if !rest.contains("--") => drop(me.own.entry((*space).clone()).or_default().insert(unescaped(rest).into())),
                    _ => {}
                }
            }
            if name == "--*" && value == "initial" {
                me.cleared.extend(spaces.iter().map(|s| (*s).clone()));
                me.own.clear();
            }
        }
        for css in sheets {
            for (i, at) in css.match_indices("@utility ") {
                let name = css[i + at.len()..].split(|c: char| c.is_whitespace() || c == '{').next().unwrap_or_default();
                match name.strip_suffix('*') {
                    Some(start) => me.open.push(start.to_string()),
                    None => drop(me.classes.insert(name.to_string())),
                }
            }
        }
        me
    }

    /// Classes that a plugin brings.
    #[cfg(feature = "fs")]
    pub(crate) fn add_plugins(&mut self, css: &str) {
        self.parts.extend(of_plugins(css));
    }

    /// Every `.name` in a text. Code can hold them too, as in `querySelector(".text-target")`.
    pub fn add_selectors(&mut self, text: &str) {
        self.classes.extend(text.match_indices('.').filter_map(|(i, _)| class_name(&text[i + 1..])).filter(|n| n.contains('-')));
    }

    #[cfg(feature = "fs")]
    pub(crate) fn into_classes(self) -> BTreeSet<String> {
        self.classes
    }

    /// The names that a theme gives to the values behind a prefix, also a theme in a package.
    pub(crate) fn own(&self, prefix: &str) -> impl Iterator<Item = &String> {
        spaces(prefix).iter().filter_map(|space| self.own.get(space)).flatten()
    }

    fn in_theme(&self, prefix: &Prefix, value: &str) -> bool {
        prefix.themes.iter().any(|space| {
            let default = || TAILWIND.defaults.get(space).is_some_and(|d| d.iter().any(|n| n == value));
            let palette = || space == "--color-" && crate::rules::is_palette(value);
            let stays = || !self.cleared.contains(space) && !self.gone.contains(&format!("{space}{value}"));
            self.own.get(space).is_some_and(|n| spellings(value).any(|v| n.contains(v.as_ref()))) || (default() || palette()) && stays()
        })
    }

    /// Something else in Tailwind already has this class name.
    pub fn is_taken(&self, base: &str) -> bool {
        TAILWIND.names.contains(base)
            || splits(base).any(|(_, value, p)| {
                let other = Prefix { themes: p.themes.iter().filter(|t| *t != "--color-").cloned().collect(), bare: p.bare.clone() };
                self.in_theme(&other, value)
            })
    }

    /// A stylesheet of the app has a rule or a `@utility` with this name.
    pub fn is_own_class(&self, class: &str) -> bool {
        self.classes.contains(class)
    }

    pub fn has(&self, c: &Class<'_>) -> bool {
        self.open.iter().any(|o| c.base.starts_with(o)) || self.has_name(c)
    }

    /// The same without what `@utility text-*` may take, because only Tailwind knows which values those are.
    pub fn has_name(&self, c: &Class<'_>) -> bool {
        let number = |v: &str| v.bytes().all(|b| b.is_ascii_digit());
        let fraction = c.modifier.is_some_and(number);
        let exists = |(_, value, p): (&str, &str, &Prefix)| {
            is_bare(p, value) || self.in_theme(p, value) || fraction && number(value) && p.bare.iter().any(|b| b == "fraction")
        };
        let whole = TAILWIND.names.contains(c.base) || self.classes.contains(c.base) || self.parts.iter().any(|part| c.base.contains(part));
        whole || splits(c.base).any(exists)
    }

    /// `Some` when neither Tailwind nor the project has this class, with the name that was probably meant.
    pub fn missing(&self, c: &Class<'_>) -> Option<Option<String>> {
        let base = c.base;
        let (prefix, value, meant) = splits(base).next()?;
        let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'%');
        if !base.bytes().all(plain) || self.has(c) {
            return None;
        }
        // The project's own names first. After that Tailwind's, but never a raw colour. Its own theme can be among the names too.
        let theme = || meant.themes.iter().filter_map(|s| self.own.get(s)).flatten().map(String::as_str).filter(|n| !crate::rules::is_palette(n));
        let classes = self.classes.iter().filter_map(|c| c.strip_prefix(prefix)?.strip_prefix('-'));
        let near = without_shade(value, theme()).or_else(|| nearest(value, theme().chain(classes))).map(|n| format!("{prefix}-{n}")).or_else(|| {
            let defaults = meant.themes.iter().filter_map(|s| TAILWIND.defaults.get(s)).flatten().filter(|n| self.in_theme(meant, n)).map(|n| format!("{prefix}-{n}"));
            let start = format!("{prefix}-");
            // Who writes `rounded-lg` where the theme took it away does not mean `rounded-l`.
            let is_typo = !Names::default().has(c);
            let all: BTreeSet<String> = defaults.chain(TAILWIND.names.iter().filter(|n| is_typo && n.starts_with(&start)).cloned()).collect();
            nearest(base, all.iter().map(String::as_str)).map(str::to_string)
        });
        if near.is_none() && WORDS.contains(&prefix) { None } else { Some(near) }
    }
}

/// `moss` for `moss-500`, out of habit, when a colour is called that.
pub(crate) fn without_shade<'v, 'n>(value: &'v str, mut names: impl Iterator<Item = &'n str>) -> Option<&'v str> {
    let (name, shade) = value.rsplit_once('-')?;
    (shade.len() > 1 && shade.bytes().all(|b| b.is_ascii_digit()) && names.any(|n| n == name)).then_some(name)
}

/// `card:hover {` gives `card`. Escaped signs are kept without their backslash.
fn class_name(css: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = css.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.extend(chars.next()),
            c if c.is_alphanumeric() || matches!(c, '-' | '_') => out.push(c),
            _ => break,
        }
    }
    (!out.is_empty() && !out.starts_with(|c: char| c.is_ascii_digit())).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class::parse;

    fn names(css: &str) -> Names {
        let theme = trueline_tokens::css::Theme::parse(css);
        Names::new(theme.names(), [css])
    }

    const CSS: &str = "@theme inline { --color-primary: var(--primary); --color-primary-foreground: x; --color-muted-foreground: x; }
@theme { --text-label-lg: 1rem; --text-label-lg--line-height: 1; --radius-button: 4px; --spacing-control-md: 2rem; --z-index-modal: 3; }
@utility transition-control { a: b }
@utility tab-* { a: b }
.text-fancy, .bg-grid:hover { a: b }";

    #[test]
    fn invented_names() {
        let n = names(CSS);
        for (class, want) in [
            ("bg-primry", Some("bg-primary")),
            ("text-label-xl", Some("text-label-lg")),
            ("rounded-buton", Some("rounded-button")),
            ("rounded-t-buton", Some("rounded-t-button")),
            ("border-e-primary-foregroud", Some("border-e-primary-foreground")),
            ("h-contrl-md", Some("h-control-md")),
            ("text-centre", Some("text-center")),
            ("shadow-mdd", Some("shadow-md")),
            ("transition-controls", Some("transition-control")),
            ("from-primry", Some("from-primary")),
            ("bg-surface", None),
            ("bg-red-550", None),
            ("text-opacity-50", None),
        ] {
            let got = n.missing(&parse(class, 0));
            assert_eq!(got, Some(want.map(str::to_string)), "{class}");
        }
    }

    /// What Tailwind brings comes before what the app takes away.
    #[test]
    fn a_theme_can_take_everything_away() {
        let usual = "@theme { --text-sm: 0.875rem; --radius-lg: 0.5rem; --color-red-500: red; }";
        for (own, gone) in [("--*: initial;", ["text-sm", "rounded-lg", "bg-red-500"].as_slice()), ("--text-*: initial;", &["text-sm"]), ("--radius-lg: initial;", &["rounded-lg"])] {
            let n = names(&format!("{usual} @theme {{ {own} --text-note: 1rem; }}"));
            for class in ["text-sm", "rounded-lg", "bg-red-500", "text-note"] {
                assert_eq!(n.has(&parse(class, 0)), !gone.contains(&class), "{class} after {own}");
            }
        }
    }

    /// With Tailwind installed its theme is there too.
    #[test]
    fn a_raw_colour_is_never_the_nearest_name() {
        let n = names("@theme { --color-red-500: red; --color-red-50: red; --color-sky-600: blue; --color-sea: #0d3245; --color-sun: #f2a33a; --color-primary: #111; }");
        for (class, want) in [
            ("text-sea-500", Some("text-sea")), ("hover:bg-sun-600", Some("bg-sun")), ("bg-red-550", None), ("text-se", Some("text-sea")), ("bg-primry-500", None),
        ] {
            assert_eq!(n.missing(&parse(class, 0)), Some(want.map(str::to_string)), "{class}");
        }
    }

    /// CSS needs a backslash in front of a dot, and Tailwind takes an underscore for one too. The class has a dot.
    #[test]
    fn names_with_a_dot() {
        let n = names("@theme { --color-brand-0\\.5: x; --color-brand-1_5: x; --text-2\\.5: 10px; --spacing-13\\.3: 1px; }");
        for class in ["bg-brand-0.5", "border-t-brand-0.5", "bg-brand-1.5", "bg-brand-1_5", "text-2.5", "p-13.3"] {
            assert_eq!(n.missing(&parse(class, 0)), None, "{class}");
        }
        assert_eq!(n.missing(&parse("bg-brand-0.6", 0)), Some(Some("bg-brand-0.5".into())));
        assert_eq!(n.missing(&parse("bg-brand-05", 0)), Some(Some("bg-brand-0.5".into())));
        assert!(variables("bg-brand-0.5").any(|v| v == "--color-brand-0\\.5"));
        assert!(classes_of("--color-brand-0\\.5").contains(&"bg-brand-0.5".to_string()));
        let new = [("--color-brand-0\\.5".to_string(), "--color-accent-0\\.5".to_string())].into();
        assert_eq!(renamed("bg-brand-0.5", &new).as_deref(), Some("bg-accent-0.5"));
        assert_eq!((merges("--spacing-13\\.5"), merges("--spacing-gutter")), (true, false));
    }

    #[test]
    fn real_names() {
        let n = names(CSS);
        for class in [
            "bg-primary", "bg-primary/50", "hover:-mt-3.5", "w-1/2", "-translate-x-1/2", "text-label-lg", "text-sm/6", "bg-red-500", "bg-white",
            "text-center", "border-t", "border-2", "border-t-3", "z-modal", "z-50", "opacity-35", "duration-250", "bg-linear-to-r", "bg-gradient-to-br",
            "font-stretch-50%", "from-10%", "max-w-2xl", "max-w-screen-lg", "max-w-xs", "rounded-tl-lg", "rounded", "shadow", "blur-sm", "drop-shadow-md",
            "transition-control", "tab-4", "text-fancy", "bg-grid", "flex", "nonsense-class", "top-bar", "left-panel", "inline-flex", "size-full",
            "text-[13px]", "bg-(--x)", "h-dvh", "min-h-svh", "tracking-tight", "ease-in-out", "outline-offset-2", "ring-offset-2", "space-y-2",
            "divide-y", "stroke-2", "border-x-transparent", "p-px", "m-auto", "leading-none", "bg-blend-multiply", "break-words",
        ] {
            assert_eq!(n.missing(&parse(class, 0)), None, "{class}");
        }
    }

    #[test]
    fn trueline_takes_no_class_from_tailwind() {
        let doc = trueline_export::defaults::file("tokens.resolver.json");
        let resolver = trueline_tokens::resolver::Resolver::new(&doc, |f| Ok(trueline_export::defaults::file(f))).ok().unwrap();
        let ours = trueline_export::tailwind::Tailwind::new(&resolver).unwrap_or_else(|p| panic!("{p:#?}")).class_names();
        let has = |space: &str, name: &str| TAILWIND.defaults.get(space).is_some_and(|d| d.iter().any(|n| n == name));
        let mut taken = Vec::new();
        for (space, names) in &ours {
            // A name from Tailwind's own theme is fine: init keeps the value that the app has. And full is full.
            for name in names.iter().filter(|n| !has(space, n) && *n != "full") {
                for (prefix, p) in TAILWIND.prefixes.iter().filter(|(_, p)| p.themes.iter().any(|t| t == space)) {
                    let class = format!("{prefix}-{name}");
                    if TAILWIND.names.contains(&class) || is_bare(p, name) || p.themes.iter().any(|t| t != space && has(t, name)) {
                        taken.push(class);
                    }
                }
            }
        }
        assert_eq!(taken, Vec::<String>::new(), "an app that uses these would look different after `trueline init`");
    }

    #[test]
    fn names_that_code_looks_for() {
        let mut n = names(CSS);
        assert!(n.missing(&parse("text-target", 0)).is_some());
        n.add_selectors("document.querySelector('.text-target')");
        assert_eq!(n.missing(&parse("text-target", 0)), None);
    }

    #[test]
    fn a_name_that_the_theme_takes_away() {
        let n = names("@theme { --breakpoint-2xl: initial; --radius-md: initial; --radius-md: 5px; --radius-*: initial; --radius-card: 1px; --color-red-500: initial; }");
        let gone = |class: &str| n.missing(&parse(class, 0)).is_some();
        assert_eq!(["max-w-screen-2xl", "bg-red-500", "rounded-md"].map(gone), [true; 3]);
        assert_eq!(["max-w-screen-xl", "max-w-2xl", "bg-red-600", "rounded-card"].map(gone), [false; 4]);
        assert_ne!(n.missing(&parse("max-w-screen-2xll", 0)), Some(Some("max-w-screen-2xl".into())), "nothing says to use a name that is gone");
    }

    #[test]
    fn a_cleared_theme() {
        let n = names("@theme { --color-*: initial; --color-ink: #111; }");
        assert_eq!(n.missing(&parse("bg-red-500", 0)), Some(None));
        assert_eq!(n.missing(&parse("bg-ink", 0)), None);
        assert_eq!(n.missing(&parse("bg-transparent", 0)), None);
    }

    #[test]
    fn a_colour_can_have_the_name_of_something_else() {
        let n = names("@theme { --color-base: #111; --color-ink: #111; }");
        assert!(n.is_taken("text-base") && !n.is_taken("bg-base") && !n.is_taken("text-ink"));
    }
}
