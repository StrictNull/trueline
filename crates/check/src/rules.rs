//! The rules. Each works on plain facts, never on the syntax tree.

use crate::class::{self, Class, classes, is_size_prefix, is_spacing_prefix};
use crate::component::{self, Design};
use crate::finding::{By, Contrast, Finding, Fix, Level, RENDERED, RULES, Status};
use crate::names::{self, Names};
#[cfg(feature = "fs")]
use crate::names3::Names3;
use crate::source::{Attr, AttrValue, CLASS_FUNCTIONS, Comment, Content, Element, Facts, ICON_PACKAGES, Picture, Place, Text, is_of, is_own};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::LazyLock;
use trueline_contracts::words::suggest;
use trueline_tokens::cascade::{Fact, Rule};
use trueline_tokens::css::{self, Mode, Theme};
use trueline_tokens::{Color, contrast, shadcn};

/// Tailwind's own colours, from tailwindcss 4.3.5 (MIT, Tailwind Labs).
static PALETTE_CSS: LazyLock<BTreeMap<String, String>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/tailwind-palette.json")).expect("bundled palette is valid"));
static PALETTE: LazyLock<HashMap<String, Color>> =
    LazyLock::new(|| PALETTE_CSS.iter().filter_map(|(k, v)| Some((k.clone(), Color::parse_css(v)?))).collect());

/// Those of Tailwind 3 have the same names and other values. From tailwindcss 3.4.19 (MIT, Tailwind Labs).
#[cfg(feature = "fs")]
static PALETTE3: LazyLock<HashMap<String, Color>> = LazyLock::new(|| {
    let all: BTreeMap<String, String> = serde_json::from_str(include_str!("../data/tailwind3-palette.json")).expect("bundled palette is valid");
    all.into_iter().filter_map(|(name, value)| Some((name, Color::parse_css(&value)?))).collect()
});

/// Tailwind's colours in the version that an app has. A page in the browser only knows the newest.
pub fn palette_of(tailwind: u32) -> &'static HashMap<String, Color> {
    #[cfg(feature = "fs")]
    if tailwind < 4 {
        return &PALETTE3;
    }
    _ = tailwind;
    &PALETTE
}

/// How far two colours are from each other for the eye.
fn distance(a: &Color, b: &Color) -> f64 {
    let lab = |c: &Color| {
        let [l, chroma, hue] = c.oklch();
        [l, chroma * hue.to_radians().cos(), chroma * hue.to_radians().sin(), c.alpha]
    };
    lab(a).iter().zip(lab(b)).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt()
}

pub fn unseen_note(mode: &str) -> String {
    format!(" Nothing in this app turns on {mode} mode, so this is only a warning.")
}

/// Whether `dark:` counts. On a page that starts dark it does in every theme but the light one, whatever their names.
fn is_dark(mode: &Mode) -> bool {
    mode.is_dark() || mode.name.ends_with("dark")
}

pub const BORDER_NOTE: &str = " Only required when the border is all that shows where the field is.";

/// `slate-800`, `red-500` and so on.
pub fn palette_names() -> impl Iterator<Item = &'static str> {
    PALETTE.keys().map(String::as_str)
}

/// `--color-slate-800` and so on, with their values. Tailwind 4 has a variable for each of its colours.
pub fn palette_variables() -> impl Iterator<Item = (String, String)> {
    PALETTE_CSS.iter().map(|(name, value)| (format!("--color-{name}"), value.clone()))
}

/// What the rules need to know about the project.
pub struct Context {
    pub theme: Theme,
    pub modes: Vec<Mode>,
    /// Modes nobody sees. Problems there only warn.
    pub unseen: BTreeSet<String>,
    /// Every custom property defined in any stylesheet or set from code.
    pub variables: BTreeSet<String>,
    /// Those that code sets, or a stylesheet that the main one does not bring in. That can be for one part of a page.
    pub set_apart: BTreeSet<String>,
    /// Classes that some script takes away or asks for.
    pub looked_up: BTreeSet<String>,
    /// A stylesheet or a config was not read, so nothing is certain to look the same with another class.
    pub is_part: bool,
    /// Starts of names built at runtime, such as `--color-` in `--color-${key}`.
    pub variable_prefixes: BTreeSet<String>,
    pub files: Files,
    pub tailwind: u32,
    /// A global style shows focus even where a class removes the outline.
    pub global_focus: bool,
    /// Every class name that exists. `None` when the theme is only partly known.
    pub names: Option<Names>,
    /// The same for an app on Tailwind 3.
    #[cfg(feature = "fs")]
    pub names3: Option<Names3>,
    /// Only in projects that have adopted Trueline.
    pub design: Option<Design>,
}

/// A size that a project has a name for.
#[derive(Clone, Copy)]
struct OwnSize {
    px: f64,
    /// It is written out in rem, and the same everywhere.
    is_fixed: bool,
}

/// What `p-4` is in a project that has no `4` of its own.
#[derive(Clone, Copy, PartialEq)]
enum Steps {
    /// 1rem, as in Tailwind itself.
    Usual,
    /// Another size, or nobody knows.
    Other,
    /// Nothing, because the theme only has names of its own.
    Gone,
}

/// The names that a project has for the sizes behind a prefix, such as `gutter` for `p-gutter`, and what the other steps are.
type Sizes = (BTreeMap<String, Option<OwnSize>>, Steps);

/// The files with code, by the last part of their path: `card` for `src/ui/card.tsx`. Each with its path as an import has it, and
/// whether the last of two classes for the same thing wins in it.
#[derive(Default)]
pub struct Files(HashMap<String, Vec<(String, bool)>>);

/// `ui/card` for `@/ui/card`, `../ui/card` and `ui/card/index.tsx`.
fn module(path: &str) -> &str {
    let path = path.trim_start_matches(['.', '/', '~', '#', '@']);
    let path = ["tsx", "jsx", "ts", "js", "mts", "mjs"].iter().find_map(|end| path.strip_suffix(end)?.strip_suffix('.')).unwrap_or(path);
    path.strip_suffix("/index").unwrap_or(path)
}

impl Files {
    /// Tailwind-merge makes the last class win, and so does the `cn` that a project makes of it.
    pub fn new<'a>(all: impl Iterator<Item = (&'a str, &'a Facts)> + Clone) -> Self {
        let is_merge = |from: &str| ["tailwind-merge", "tailwind-variants"].iter().any(|p| is_of(from, p));
        let list = |is_one: &dyn Fn(&Facts) -> bool| {
            let mut files: HashMap<String, Vec<(String, bool)>> = HashMap::new();
            for (file, facts) in all.clone() {
                let path = module(file);
                files.entry(path.rsplit('/').next().unwrap_or(path).into()).or_default().push((path.into(), is_one(facts)));
            }
            Self(files)
        };
        let helpers = list(&|f| f.imports.iter().any(|from| is_merge(from)));
        let is_from_there = |name: &str, from: &str| CLASS_FUNCTIONS.contains(&name) && (is_merge(from) || is_own(from) && helpers.all(from));
        list(&|f| f.origins.iter().any(|(name, o)| is_from_there(name, &o.from)))
    }

    /// Whether it is so in every file that this import can mean.
    fn all(&self, import: &str) -> bool {
        let path = module(import);
        let is_it = |file: &str| file.strip_suffix(path).is_some_and(|start| start.is_empty() || start.ends_with('/'));
        let mut found = self.0.get(path.rsplit('/').next().unwrap_or(path)).into_iter().flatten().filter(|(file, _)| is_it(file)).peekable();
        found.peek().is_some() && found.all(|(_, is_one)| *is_one)
    }
}

impl Context {
    fn styles(&self) -> impl Iterator<Item = &str> {
        self.theme.utilities.keys().filter_map(|k| k.strip_prefix("--")?.strip_suffix("--font-weight"))
    }

    /// The text style of this project with the size of `text-sm` in Tailwind and with the weight that the text has. One for titles is
    /// for a title, or for text that is as large as one.
    fn style_with(&self, usual: &str, weight: f64, is_title: bool) -> Option<String> {
        let px = usual_size(usual)?;
        let is_it = |style: &str| {
            let size = self.ends(&format!("--{style}")).is_some_and(|[_, large]| (large - px).abs() < 1e-6);
            size && self.weight(style).is_some_and(|w| (w - weight).abs() < 1.0)
        };
        let styles = self.styles().filter(|style| is_it(style) && (is_title || px >= 20.0 || !is_for_titles(style)));
        styles.min_by_key(|style| (is_for_titles(style) != is_title, *style)).map(|style| names::unescaped(style).into_owned())
    }

    /// The text style that goes from one size on a phone to another one on a wide screen.
    fn style_across(&self, small: f64, large: f64) -> Option<String> {
        let is_it = |style: &str| self.ends(&format!("--{style}")).is_some_and(|[from, to]| (from - small).abs() < 1.0 && (to - large).abs() < 1.0);
        self.styles().filter(|style| is_it(style)).min().map(|style| names::unescaped(style).into_owned())
    }

    /// `md`, and the names that the theme has for such widths.
    fn is_width(&self, variant: &str) -> bool {
        matches!(variant, "sm" | "md" | "lg" | "xl" | "2xl") || variant.starts_with("min-[") || self.theme.defines(&format!("--breakpoint-{variant}"))
    }

    /// The weight that a text style brings along.
    fn weight(&self, style: &str) -> Option<f64> {
        self.theme.expand(self.modes.first()?, self.theme.utilities.get(&format!("--{style}--font-weight"))?)?.trim().parse().ok()
    }

    /// The text style of this project that comes closest to `text-sm` as Tailwind has it.
    fn text_style(&self, usual: &str) -> Option<&'static str> {
        const STYLES: [(&str, &str); 9] = [
            ("text-xs", "text-caption-md"), ("text-sm", "text-body-sm"), ("text-base", "text-body-md"), ("text-lg", "text-body-lg"),
            ("text-xl", "text-heading-md"), ("text-2xl", "text-title-md"), ("text-3xl", "text-title-lg"), ("text-4xl", "text-display-md"),
            ("text-5xl", "text-display-lg"),
        ];
        let at = STYLES.iter().position(|(name, _)| *name == usual)?;
        // An app that had its look already has its own sizes in the styles for titles. On a wide screen these are the largest.
        let off = |style: &str| Some((self.ends(&format!("--{style}"))?[1] / usual_size(usual)?).ln().abs());
        let titles = STYLES[4..].iter().filter(|_| at >= 4).filter_map(|(_, style)| Some((*style, off(style)?)));
        let closest = titles.min_by(|(_, a), (_, b)| a.total_cmp(b)).map(|(style, _)| style);
        closest.or(Some(STYLES[at].1)).filter(|style| self.theme.defines(&format!("--{style}")))
    }

    /// Whether a class of Tailwind exists here, as far as that is known. A theme can take names away.
    fn has(&self, class: &str) -> bool {
        let class = class::parse(class, 0);
        #[cfg(feature = "fs")]
        if let Some(names) = &self.names3 {
            return names.missing(&class).is_none();
        }
        self.names.as_ref().is_none_or(|n| n.has(&class))
    }

    /// The corner or letter spacing that is closest to a raw one, and its size. Those of this project go before Tailwind's.
    fn closest(&self, prefix: &str, px: f64) -> Option<(String, f64)> {
        let (space, usual) = match prefix {
            "tracking" => ("--tracking-", &TRACKING[..]),
            p if p.starts_with("rounded") => ("--radius-", if self.tailwind >= 4 { &RADIUS[..] } else { &RADIUS[1..7] }),
            _ => return None,
        };
        let own = self.theme.utilities.keys().filter_map(|k| k.strip_prefix(space)).filter(|n| !n.contains("--"));
        let own = own.filter_map(|n| Some((names::unescaped(n), self.own_size(&format!("{space}{n}"))?)));
        let usual = usual.iter().filter(|(n, _)| !self.theme.defines(&format!("{space}{n}")) && self.has(&format!("{prefix}-{n}")));
        let usual = usual.map(|(n, size)| ((*n).into(), if prefix == "tracking" { size * 16.0 } else { *size }));
        let (name, size) = own.chain(usual).min_by(|a, b| (a.1 - px).abs().total_cmp(&(b.1 - px).abs()))?;
        ((size - px).abs() <= px.abs() * 0.35).then(|| (format!("{prefix}-{name}"), size))
    }

    /// The size in a variable of the theme of this project, when it is the same in every mode and on every screen.
    fn own_size(&self, variable: &str) -> Option<f64> {
        self.ends(variable).filter(|[small, large]| small == large).map(|[size, _]| size)
    }

    /// The smallest and the largest size in a variable, which are two in `clamp(1rem, 4vw, 2rem)`, when they are the same in every mode.
    fn ends(&self, variable: &str) -> Option<[f64; 2]> {
        let of = |m: &Mode| {
            let value = self.theme.raw(m, variable).or_else(|| self.theme.utilities.get(variable).map(String::as_str))?;
            let text = self.theme.expand(m, value)?;
            let Some(inner) = text.trim().strip_prefix("clamp(").and_then(|v| v.strip_suffix(')')) else { return Some([pixels(text.trim())?; 2]) };
            let (small, rest) = inner.split_once(',')?;
            Some([pixels(small.trim())?, pixels(rest.rsplit_once(',')?.1.trim())?])
        };
        let mut sizes = self.modes.iter().map(of);
        let first = sizes.next()??;
        sizes.all(|s| s == Some(first)).then_some(first)
    }

    /// Whether a text size has this many pixels, as far as that is known. One that the theme does not have is Tailwind's own.
    fn is_text_size(&self, class: &str, px: f64) -> bool {
        let variable = format!("--{class}");
        let size = if self.theme.defines(&variable) { self.own_size(&variable) } else { usual_size(class) };
        size.is_some_and(|s| (s - px).abs() < 1e-6)
    }

    /// Whether WCAG counts text with these classes as large: from 24px, and from 18.66px in bold. Of a text style that follows the width
    /// of the screen the smallest size counts.
    fn is_large(&self, words: &[Class<'_>]) -> bool {
        let always = || words.iter().rev().filter(|c| c.variants.is_empty());
        let size = |c: &Class<'_>| {
            let variable = format!("--{}", c.base);
            match c.arbitrary() {
                Some((_, value)) => absolute(&value).filter(|(_, unit)| *unit != "em").map(|(px, _)| px),
                None if self.theme.defines(&variable) => self.ends(&variable).map(|[small, _]| small),
                None => usual_size(c.base),
            }
        };
        let Some((style, px)) = always().filter(|c| c.base.starts_with("text-")).find_map(|c| Some((c.base, size(c)?))) else { return false };
        let is_bold = || match always().find(|c| c.base.starts_with("font-")) {
            Some(_) => always().any(|c| matches!(c.base, "font-bold" | "font-extrabold" | "font-black")),
            None => self.weight(style).is_some_and(|w| w >= 700.0),
        };
        px >= 24.0 || px >= 18.66 && is_bold()
    }

    /// What to add to the offer of a text style that has another size than the text has now.
    fn other_size(&self, style: &str, now: f64) -> String {
        let round = |px: f64| (px * 100.0).round() / 100.0;
        let Some([small, large]) = self.ends(&format!("--{style}")).map(|ends| ends.map(round)).filter(|ends| *ends != [round(now); 2]) else { return String::new() };
        let size = if small == large { format!("{large}px") } else { format!("{small}px to {large}px") };
        format!(" `{style}` has {size} here, and this has {}px.", round(now))
    }

    /// The class for a text size: a text style, another size that this project has itself, or Tailwind's own.
    fn text_class(&self, px: f64) -> Option<String> {
        let is_right = |class: &str| self.own_size(&format!("--{class}")).is_some_and(|s| (s - px).abs() < 1e-6);
        let usual = size_name("text", px, "px");
        let style = usual.as_deref().and_then(|n| self.text_style(n));
        if let Some(style) = style.filter(|s| is_right(s)) {
            return Some(style.into());
        }
        let sizes = self.theme.utilities.keys().filter_map(|k| k.strip_prefix("--")).filter(|k| k.starts_with("text-") && !k.contains("--"));
        let own = sizes.filter(|k| is_right(k)).min_by_key(|k| (!k.starts_with("text-body-"), *k)).map(|k| names::unescaped(k).into_owned());
        // The closest one, for a text style that follows the width of the screen or has another size here.
        own.or_else(|| style.map(str::to_string)).or_else(|| usual.filter(|n| !self.theme.defines(&format!("--{n}")) && self.has(n)))
    }

    /// The colour of the page.
    fn page(&self, mode: &Mode) -> Option<Color> {
        self.theme.utility_color(mode, &self.name_here("background"))
    }

    /// Whether this colour can be read as text on the page in every mode where the class counts, as far as that is known.
    fn is_text_color(&self, name: &str, c: &Class<'_>) -> bool {
        let of = |m: &Mode| Some(contrast::ratio(&self.lookup(m, name)?, &self.page(m)?));
        let only_dark = c.has_variant(|v| v == "dark");
        self.modes.iter().filter(|m| !only_dark || is_dark(m)).all(|m| of(m).is_none_or(|ratio| ratio >= 4.5))
    }

    /// Whether a gray for text clearly belongs to the supporting text of this project, and not to its normal text.
    fn is_muted(&self, prefix: &str, name: &str, c: &Class<'_>) -> bool {
        let far = |m: &Mode, to: &str| {
            let [a, b] = [self.lookup(m, name)?, self.lookup(m, to)?].map(|c| c.oklch()[0]);
            Some((a - b).abs())
        };
        let only_dark = c.has_variant(|v| v == "dark");
        let mode = self.modes.iter().find(|m| is_dark(m) == only_dark);
        let [muted, normal] = ["muted-foreground", "foreground"].map(|name| self.name_here(name));
        prefix == "text" && mode.is_some_and(|m| far(m, &muted).zip(far(m, &normal)).is_some_and(|(muted, normal)| muted * 2.0 < normal))
    }

    /// Every rule in the main stylesheets that sets a variable.
    fn rules(&self, variable: &str) -> impl Iterator<Item = &Rule> {
        self.theme.cascade.rules.get(variable).into_iter().flatten()
    }

    fn sizes(&self, prefix: &str) -> Sizes {
        #[cfg(feature = "fs")]
        if let Some(names) = &self.names3 {
            let Some((own, is_all)) = names.own(prefix) else { return (BTreeMap::new(), Steps::Other) };
            let size = |value: &str| Some(OwnSize { px: pixels(value.trim())?, is_fixed: value.trim().ends_with("rem") });
            let own = own.into_iter().map(|(name, value)| (name.to_string(), value.and_then(size))).collect();
            return (own, if is_all { Steps::Gone } else { Steps::Usual });
        }
        let theme = &self.theme.utilities;
        let size = |variable: &str, value: &str| {
            let is_alone = self.rules(variable).all(Rule::is_theme) && !self.set_apart.contains(variable);
            Some(OwnSize { px: self.own_size(variable)?, is_fixed: is_alone && value.trim().ends_with("rem") })
        };
        // Names from a package are in here too, and their size is not known.
        let mut own: BTreeMap<String, Option<OwnSize>> = self.names.iter().flat_map(|n| n.own(prefix)).map(|name| (name.clone(), None)).collect();
        let mut seen = BTreeSet::new();
        for (variable, value) in theme {
            let Some(name) = names::spaces(prefix).iter().find_map(|space| variable.strip_prefix(space.as_str())) else { continue };
            let name = names::unescaped(name);
            // With both `--spacing-4` and `--padding-4` it is not certain which of them wins.
            let is_first = seen.insert(name.clone());
            own.insert(name.into_owned(), size(variable, value).filter(|_| is_first));
        }
        let is_cleared = ["--*", "--spacing-*"].iter().any(|all| theme.get(*all).is_some_and(|v| v == "initial"))
            || self.theme.cascade.gone.contains("--spacing");
        let is_usual = self.rules("--spacing").all(|r| absolute(r.value.trim()) == Some((4.0, "rem"))) && !self.set_apart.contains("--spacing");
        let steps = match () {
            _ if is_cleared && !theme.contains_key("--spacing") => Steps::Gone,
            _ if is_usual => Steps::Usual,
            _ => Steps::Other,
        };
        (own, steps)
    }

    /// The class for a space, and whether it is certain to be as large as this. With `--spacing-4: 1.5rem` in the theme `p-4`
    /// is not 1rem, and then another name of the project can be. `None` when nobody knows its size.
    fn space_class(&self, prefix: &str, px: f64, (own, steps): &Sizes) -> Option<(String, Option<bool>)> {
        let step = scale_step(px, self.tailwind)?;
        let class = |name: &str| format!("{prefix}-{name}");
        let same = |size: &Option<OwnSize>| size.filter(|s| (s.px - px).abs() < 1e-6);
        match names::spellings(&step).find_map(|name| own.get(name.as_ref())) {
            None if *steps != Steps::Gone => Some((class(&step), (*steps == Steps::Usual).then_some(true))),
            Some(size) if same(size).is_some() => Some((class(&step), size.map(|s| s.is_fixed))),
            _ => own.iter().find(|(_, size)| same(size).is_some()).map(|(name, _)| (class(name), Some(false))),
        }
    }

    /// Whether a class with this name of the theme always shows what the variable behind it holds at that place. Without
    /// `inline` Tailwind reads it once, for the page as a whole, and a block such as `.night` that sets it again changes nothing.
    fn follows(&self, name: &str, variable: &str) -> bool {
        let Some(entry) = self.theme.cascade.theme.get(name) else {
            // From a config of Tailwind 3, where a class has the value itself.
            return true;
        };
        let is_set_once = || self.rules(name).all(Rule::is_theme) && self.is_set_on_page(variable);
        entry.inline || is_set_once() && ![name, variable].iter().any(|v| self.set_apart.contains(*v))
    }

    /// The class for a variable of the theme, such as `bg-moss` for `--color-moss`. `None` when that is no name to use, when Tailwind does
    /// not see it in the code, and when the class means something else or more.
    fn class_of(&self, prefix: &str, variable: &str) -> Option<String> {
        let name = names::unescaped(variable.strip_prefix("--color-")?);
        let class = format!("{prefix}-{name}");
        let is_name = names::is_found(&name) && !is_palette(&name) && !self.is_private(&name);
        let goes_first = || self.special(prefix, &name).is_some() || self.theme.utilities.contains_key(&format!("--{class}"));
        // With a colour called `base`, `text-base` is still a size.
        let is_taken = || self.names.as_ref().unwrap_or(&Names::default()).is_taken(&class) || self.is_own_class(&class);
        (is_name && !goes_first() && !is_taken()).then_some(class)
    }

    /// Whether `bg-moss` shows the colour that the theme has under the name `moss`.
    fn has_class_for(&self, prefix: &str, name: &str) -> bool {
        self.class_of(prefix, &format!("--color-{name}")).is_some()
    }

    /// The value that the theme has under a name for only this kind of class: `text-moss` takes `--text-color-moss` before `--color-moss`,
    /// and with Tailwind 3 what stands in `textColor`. `None` inside when it is not written out.
    fn special(&self, prefix: &str, name: &str) -> Option<Option<&str>> {
        #[cfg(feature = "fs")]
        if let Some(names) = &self.names3 {
            return names.special(prefix, name);
        }
        let spaces = names::before_colors(prefix).into_iter();
        spaces.flat_map(|space| names::spellings(name).map(move |n| format!("{space}{n}"))).find_map(|own| self.theme.utilities.get(&own)).map(|value| Some(value.as_str()))
    }

    /// A rule of the app itself has this name too.
    fn is_own_class(&self, class: &str) -> bool {
        #[cfg(feature = "fs")]
        if let Some(names) = &self.names3 {
            return names.is_own(&class::parse(class, 0));
        }
        self.names.as_ref().is_some_and(|n| n.is_own_class(class))
    }

    /// A raw value of the design, which stands behind the names that say what a colour is for.
    fn is_private(&self, name: &str) -> bool {
        self.design.as_ref().is_some_and(|d| d.private.contains_key(name.trim_start_matches("primitive-")))
    }

    /// Whether only the page as a whole gives this variable a value.
    fn is_set_on_page(&self, variable: &str) -> bool {
        let is_on_page = |r: &Rule| r.cases.iter().all(|c| c.facts.get(&Fact::Root) == Some(&true));
        self.rules(variable).next().is_some() && self.rules(variable).all(is_on_page)
    }

    /// The colour that the app itself has behind `bg-<name>`. What a config of Tailwind 3 writes out is in no rule.
    fn own_color(&self, mode: &Mode, name: &str) -> Option<Color> {
        let of_config = self.theme.utilities.get(&format!("--color-{name}")).filter(|_| self.tailwind < 4);
        of_config.and_then(|value| self.theme.color(mode, value)).or_else(|| self.theme.utility_color(mode, name))
    }

    /// The colour behind `bg-<name>`: the theme first, then Tailwind's palette.
    fn lookup(&self, mode: &Mode, name: &str) -> Option<Color> {
        names::spellings(name).find_map(|n| self.own_color(mode, &n)).or_else(|| palette_of(self.tailwind).get(name).copied())
    }

    /// The colour that a class such as `text-moss` shows.
    fn shown(&self, mode: &Mode, prefix: &str, name: &str) -> Option<Color> {
        match self.special(prefix, name) {
            Some(value) => self.theme.color(mode, value?),
            None => self.lookup(mode, name),
        }
    }

    /// The name that this design has for something. When the app uses the usual one for something else, it has `ui-` in front of it.
    fn name_here(&self, name: &str) -> String {
        let other = format!("ui-{name}");
        if self.has_color(&other) { other } else { name.to_string() }
    }

    /// Strong colours that the app has a name for, such as that of its main button.
    fn shades(&self) -> Vec<Shade> {
        // Names that say what a colour is for, and not that it is the one of the brand.
        const OTHERS: [&str; 16] = [
            "border", "chart", "danger", "destructive", "error", "foreground", "info", "input", "link", "marker", "ring", "selected", "selection", "sidebar",
            "success", "warning",
        ];
        let names = self.theme.utilities.keys().filter_map(|k| k.strip_prefix("--color-")).map(names::unescaped);
        let mut names: Vec<_> = names.filter(|name| !is_palette(name) && !self.is_private(name) && !name.split(['-', '_']).any(|word| OTHERS.contains(&word))).collect();
        names.sort_by_key(|name| (!matches!(&**name, "primary" | "ui-primary"), name.len(), name.clone()));
        let strong = |name: &str| {
            let colors: Vec<Option<Color>> = self.modes.iter().map(|m| self.own_color(m, name)).collect();
            let color = colors.iter().flatten().next().filter(|c| c.oklch()[1] >= 0.1)?;
            let near = palette_of(self.tailwind).iter().min_by(|(_, a), (_, b)| distance(a, color).total_cmp(&distance(b, color)))?;
            Some(Shade { name: name.to_string(), hue: near.0.split('-').next().unwrap_or_default(), colors })
        };
        names.iter().filter_map(|name| strong(name)).collect()
    }

    /// Whether the theme of this project has the colour behind `bg-<name>`.
    fn has_color(&self, name: &str) -> bool {
        names::spellings(name).any(|n| self.theme.defines(&format!("--color-{n}")))
    }

    /// Whether a text is a list of classes. Outside of `className` and `cn()` only its words can tell: more of them have to be
    /// classes of Tailwind or the theme than any other words. `card-title` can be a class of the app, so it says nothing.
    fn is_class_list(&self, text: &Text) -> bool {
        match &text.place {
            Place::Class => return true,
            Place::Compared => return false,
            Place::Attribute(name) if is_for_people(name) => return false,
            _ => {}
        }
        let in_theme = |c: &Class<'_>| names::variables(c.base).any(|v| self.theme.utilities.contains_key(&v));
        let in_app = |c: &Class<'_>| self.names.as_ref().is_some_and(|n| n.has(c));
        #[cfg(feature = "fs")]
        let in_app = |c: &Class<'_>| in_app(c) || self.names3.as_ref().is_some_and(|n| n.is_own(c));
        let can_be_own = |c: &Class<'_>| c.base.contains(['-', '[']) || !c.variants.is_empty() && !c.base.is_empty();
        let (mut known, mut other) = (0, 0);
        for c in classes(&text.text).filter(|c| glued(text, c) == (false, false)) {
            if names::is_tailwind(&c) || in_theme(&c) || in_app(&c) {
                known += 1;
            } else if !can_be_own(&c) {
                other += 1;
            }
        }
        known > other
    }
}

/// Attributes with words that people read or hear.
fn is_for_people(attribute: &str) -> bool {
    let name = attribute.to_ascii_lowercase();
    let ends = ["label", "title", "placeholder", "description", "tooltip", "message", "hint", "caption", "heading"];
    // `classNameTitle` holds classes.
    name == "alt" || name.starts_with("aria-") || ends.iter().any(|end| name.ends_with(end)) && !name.contains("class")
}

/// Whether an expression goes on in front of a class or behind it, as in `bg-${color}-500`.
fn glued(text: &Text, c: &Class<'_>) -> (bool, bool) {
    (text.open_start && c.start == 0, text.open_end && c.start + c.full.len() == text.text.len())
}

pub(crate) struct Draft {
    pub rule: &'static str,
    pub level: Level,
    pub start: usize,
    pub found: String,
    pub message: String,
    pub wcag: Option<&'static str>,
    pub fix: Option<Fix>,
    pub ratio: Option<f64>,
}

/// Someone has to look first at whether the new text does the same there.
fn leave_to_agent(drafts: &mut [Draft]) {
    drafts.iter_mut().filter_map(|d| d.fix.as_mut()).filter(|f| f.by == By::Trueline).for_each(|f| f.by = By::Agent);
}

/// A strong colour with a name, in every mode, and the hue of Tailwind that it is closest to.
struct Shade {
    name: String,
    hue: &'static str,
    colors: Vec<Option<Color>>,
}

struct Report<'a> {
    file: &'a str,
    context: &'a Context,
    facts: &'a Facts,
    /// Those of every prefix that was needed. A theme can have a thousand names, and a file as many sizes.
    sizes: HashMap<String, Sizes>,
    /// The strong colours of the app, when something needed them.
    shades: Option<Vec<Shade>>,
    out: Vec<Draft>,
}

pub fn is_palette(name: &str) -> bool {
    name.contains('-') && PALETTE.contains_key(name)
}

/// A length in pixels, for absolute units only. Percentages and viewport units describe layout.
fn absolute(value: &str) -> Option<(f64, &'static str)> {
    for (unit, scale) in [("rem", 16.0), ("em", 16.0), ("px", 1.0), ("pt", 4.0 / 3.0)] {
        if let Some(n) = value.strip_suffix(unit) {
            return n.trim().parse::<f64>().ok().map(|n| (n * scale, unit));
        }
    }
    None
}

/// The same for `calc()` with two parts, as in `calc(0.625rem - 2px)`.
fn pixels(value: &str) -> Option<f64> {
    let Some(sum) = value.strip_prefix("calc(").and_then(|v| v.strip_suffix(')')) else { return Some(absolute(value)?.0) };
    let (a, rest) = sum.trim().split_once(' ')?;
    let (sign, b) = rest.trim().split_once(' ')?;
    let (a, b) = (absolute(a)?.0, b.trim());
    match sign {
        "+" => Some(a + absolute(b)?.0),
        "-" => Some(a - absolute(b)?.0),
        "*" => Some(a * b.parse::<f64>().ok()?),
        "/" => Some(a / b.parse::<f64>().ok()?),
        _ => None,
    }
}

/// First literal colour in a CSS value, or `None` when it only uses variables.
pub fn raw_color(value: &str) -> Option<String> {
    let value = &*css::without_strings(value);
    let bytes = value.as_bytes();
    // `var(--x, #fff)` only falls back to the literal, and `url(#id)` is a reference.
    let excused = |i: usize| {
        let before = &value[..i];
        before.ends_with("url(") || before.rfind("var(").is_some_and(|v| !before[v..].contains(')'))
    };
    let joined = |i: usize| i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || matches!(bytes[i - 1], b'/' | b'&' | b'-'));
    for (i, _) in value.match_indices('#') {
        let len = bytes[i + 1..].iter().take_while(|b| b.is_ascii_hexdigit()).count();
        let continues = bytes.get(i + 1 + len).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'-');
        if matches!(len, 3 | 4 | 6 | 8) && !continues && !joined(i) && !excused(i) {
            return Some(value[i..i + 1 + len].to_string());
        }
    }
    for f in ["rgba(", "rgb(", "hsla(", "hsl(", "oklch(", "oklab(", "hwb(", "lab(", "lch("] {
        for (i, _) in value.match_indices(f) {
            let end = value[i..].find(')').map_or(value.len(), |e| i + e + 1);
            let literal = value[i + f.len()..end].starts_with(|c: char| c.is_ascii_digit() || c == '.');
            if literal && !joined(i) && !excused(i) {
                return Some(value[i..end].to_string());
            }
        }
    }
    None
}

/// Words behind `text-` that are no colour.
const SIZES: [&str; 14] = ["xs", "sm", "base", "lg", "xl", "left", "center", "right", "justify", "start", "end", "balance", "pretty", "nowrap"];

/// The variable in `var(--primary)` and in `hsl(var(--primary))`, which is how a theme for Tailwind 3 uses three numbers.
fn passes_on(value: &str) -> Option<&str> {
    let inner = value.strip_prefix("hsl(").and_then(|v| v.strip_suffix(')')).unwrap_or(value);
    let var = inner.strip_prefix("var(")?.strip_suffix(')')?;
    (var.starts_with("--") && !var.contains([',', '('])).then_some(var)
}

/// Whether text in this shade is for a tint. A light one in light mode is for the filled colour.
fn is_on_tint(shade: u32, dark: bool) -> bool {
    shade > 200 || dark
}

/// Whether a background is a tint of a status. The text on it tells, because the two have to go together. Without that, it is how
/// light the background is and how much of the page shows through.
fn is_tint(text: &Text, role: &str, shade: u32, c: &Class<'_>) -> bool {
    let dark = c.has_variant(|v| v == "dark");
    let by_text = classes(&text.text).filter(|t| t.variants == c.variants).find_map(|t| match t.color_name()? {
        ("text", "white") => (!dark).then_some(false),
        ("text", name) => {
            let (hue, shade) = name.rsplit_once('-')?;
            (status_role(hue) == Some(role)).then(|| is_on_tint(shade.parse().unwrap_or(500), dark))
        }
        _ => None,
    });
    let faint = c.opacity().is_some_and(|o| o <= 0.2 || o <= 0.5 && shade <= 400);
    by_text.unwrap_or(faint || shade <= 200 || shade >= 900 && dark)
}

/// What a status is called in a design of Trueline, by how a class uses it: as text, as a tint, around it, or filled.
fn status_name(role: &str, prefix: &str, shade: u32, is_tint: bool, c: &Class<'_>) -> String {
    match prefix {
        "text" if !is_on_tint(shade, c.has_variant(|v| v == "dark")) => format!("{role}-foreground"),
        "text" => format!("{role}-subtle-foreground"),
        "bg" if is_tint => format!("{role}-subtle"),
        p if p.starts_with("border") || p == "divide" => format!("{role}-border"),
        _ => role.to_string(),
    }
}

fn status_role(hue: &str) -> Option<&'static str> {
    Some(match hue {
        "emerald" | "green" | "lime" | "teal" => "success",
        "amber" | "yellow" | "orange" => "warning",
        "red" | "rose" => "destructive",
        "blue" | "sky" | "cyan" | "indigo" => "info",
        _ => return None,
    })
}

fn neutral_name(prefix: &str, shade: u32) -> Option<&'static str> {
    match prefix {
        "text" if shade >= 600 => Some("foreground"),
        "text" if shade >= 400 => Some("muted-foreground"),
        "bg" if shade <= 100 => Some("muted"),
        p if p.starts_with("border") || p == "divide" => (shade <= 300).then_some("border"),
        _ => None,
    }
}

fn scale_step(px: f64, tailwind: u32) -> Option<String> {
    if px == 1.0 {
        return Some("px".into());
    }
    let step = px / 4.0;
    let on_scale = if tailwind >= 4 {
        (step * 2.0).fract() == 0.0
    } else {
        [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 20.0,
         24.0, 28.0, 32.0, 36.0, 40.0, 44.0, 48.0, 52.0, 56.0, 60.0, 64.0, 72.0, 80.0, 96.0].contains(&step)
    };
    (on_scale && step >= 0.0).then(|| format!("{step}"))
}

const TEXT_SIZES: [(&str, f64); 13] = [
    ("xs", 12.0), ("sm", 14.0), ("base", 16.0), ("lg", 18.0), ("xl", 20.0), ("2xl", 24.0), ("3xl", 30.0),
    ("4xl", 36.0), ("5xl", 48.0), ("6xl", 60.0), ("7xl", 72.0), ("8xl", 96.0), ("9xl", 128.0),
];
/// Text styles for something that stands above other things.
fn is_for_titles(style: &str) -> bool {
    style.split('-').any(|word| matches!(word, "heading" | "title" | "display"))
}

/// A heading, or a component or part of one that is called a title.
fn is_title(e: &Element) -> bool {
    let is_named = |name: &str| ["title", "heading"].iter().any(|word| name.to_ascii_lowercase().ends_with(word));
    matches!(e.name.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "legend") || is_named(&e.name) || e.text("data-slot").is_some_and(is_named)
}

/// The weight of `font-medium` as Tailwind has it.
fn usual_weight(class: &str) -> Option<f64> {
    const WEIGHTS: [&str; 9] = ["thin", "extralight", "light", "normal", "medium", "semibold", "bold", "extrabold", "black"];
    let name = class.strip_prefix("font-")?;
    WEIGHTS.iter().position(|w| *w == name).map(|i| (i as f64 + 1.0) * 100.0)
}

/// The size of `text-sm` as Tailwind has it.
fn usual_size(class: &str) -> Option<f64> {
    TEXT_SIZES.iter().find(|(name, _)| class.strip_prefix("text-") == Some(*name)).map(|(_, px)| *px)
}

/// Tailwind 3 has these from `sm` to `3xl`, with other sizes for the smallest ones.
const RADIUS: [(&str, f64); 8] =
    [("xs", 2.0), ("sm", 4.0), ("md", 6.0), ("lg", 8.0), ("xl", 12.0), ("2xl", 16.0), ("3xl", 24.0), ("4xl", 32.0)];
const TRACKING: [(&str, f64); 6] =
    [("tighter", -0.05), ("tight", -0.025), ("normal", 0.0), ("wide", 0.025), ("wider", 0.05), ("widest", 0.1)];

fn size_name(prefix: &str, px: f64, unit: &str) -> Option<String> {
    let same = |v: f64, w: f64| (v - w).abs() < 1e-6;
    match prefix {
        "text" => TEXT_SIZES.iter().find(|(_, v)| same(*v, px)).map(|(n, _)| format!("text-{n}")),
        "tracking" if unit == "em" => {
            TRACKING.iter().find(|(_, v)| same(*v * 16.0, px)).map(|(n, _)| format!("tracking-{n}"))
        }
        _ => None,
    }
}

/// Default variables that Tailwind 4 itself provides.
pub(crate) fn is_provided(name: &str, tailwind: u32, variables: &BTreeSet<String>) -> bool {
    const RUNTIME: [&str; 16] = [
        "--radix-", "--tw-", "--reach-", "--headlessui-", "--rdp-", "--toast-", "--anchor-", "--available-",
        "--transform-origin", "--positioner-", "--popup-", "--active-tab-", "--accordion-panel-",
        "--collapsible-panel-", "--drawer-", "--cell-size",
    ];
    RUNTIME.iter().any(|p| name.starts_with(p)) || is_guess(name, tailwind, variables)
}

/// Whether a variable can be one of Tailwind 4 and nobody can tell, because Tailwind is not installed.
pub(crate) fn is_guess(name: &str, tailwind: u32, variables: &BTreeSet<String>) -> bool {
    const TAILWIND: [&str; 17] = [
        "--color-", "--spacing", "--text-", "--font-", "--radius-", "--breakpoint-", "--container-", "--ease-",
        "--shadow-", "--animate-", "--blur-", "--leading-", "--tracking-", "--perspective-", "--aspect-",
        "--default-", "--drop-shadow-",
    ];
    // With Tailwind installed its theme was read, and every name in it is known.
    tailwind >= 4 && !variables.contains("--color-red-500") && !variables.contains(name) && TAILWIND.iter().any(|p| name.starts_with(p))
}

fn is_interactive(e: &Element) -> bool {
    matches!(e.name.as_str(), "button" | "a" | "input" | "select" | "textarea" | "summary")
        || ["Button", "Link", "Trigger", "Checkbox", "Switch", "NavLink"].iter().any(|n| e.name.ends_with(n))
}

fn is_field(e: &Element) -> bool {
    matches!(e.name.as_str(), "input" | "textarea" | "select" | "Input" | "Textarea")
}

/// The controls of shadcn that need a label as much as a text field does. A select says which value it has, and not of what.
/// A box with something inside is one of the app's own, with its label in it.
fn is_choice(e: &Element) -> bool {
    e.name == "SelectTrigger" || matches!(e.name.as_str(), "Checkbox" | "Switch" | "Slider") && !e.has_children
}

fn is_button_like(e: &Element) -> bool {
    matches!(e.name.as_str(), "button" | "a" | "Button" | "Link" | "NavLink" | "IconButton")
}

/// Any of these gives an element an accessible name.
fn has_name(e: &Element) -> bool {
    ["aria-label", "aria-labelledby", "title"].iter().any(|a| e.has(a))
}

fn is_named(e: &Element) -> bool {
    // A project's own component usually turns these into a name.
    has_name(e) || !e.is_native() && ["label", "tooltip", "ariaLabel", "srText"].iter().any(|a| e.has(a))
}

/// Written out as on, as in `aria-hidden="true"` and `disabled`. What `disabled={busy}` is changes while the app runs.
fn is_on(e: &Element, attribute: &str) -> bool {
    match e.attr(attribute).map(|a| &a.value) {
        Some(AttrValue::True) => true,
        Some(AttrValue::Text(t)) => t == "true" || t == attribute,
        _ => false,
    }
}

fn handles_keys(e: &Element) -> bool {
    ["onKeyDown", "onKeyUp", "onKeyPress"].iter().any(|k| e.attr(k).is_some())
}

const ARIA: &str = "react-aria-components";

/// Packages with a field that connects the label in it to the control: the names of such fields, and of the label.
/// No `htmlFor` and `id` are needed there.
const FIELDS: [(&str, &[&str], &[&str]); 5] = [
    ("@headlessui/react", &["Field", "Switch.Group", "SwitchGroup"], &["Label", "Switch.Label", "SwitchLabel"]),
    (
        ARIA,
        &["TextField", "NumberField", "SearchField", "ColorField", "DateField", "TimeField", "ComboBox", "Select", "DatePicker", "DateRangePicker"],
        &["Label"],
    ),
    ("radix-ui", &["Form.Field", "Form.FormField"], &["Form.Label", "Form.FormLabel"]),
    ("@radix-ui/react-form", &["Field", "FormField"], &["Label", "FormLabel"]),
    ("@base-ui/react", &["Field.Root"], &["Field.Label"]),
];

struct PackageField {
    package: &'static str,
    /// Whether it has a name for its control: `None` when it has none, and `Some(false)` when nobody can see that here.
    has_name: Option<bool>,
}

/// Packages with components that have no classes of their own, or that keep the last one.
const HANDS_ON: [&str; 17] = [
    "next", "react-router", "react-router-dom", "@tanstack/react-router", "wouter", "motion", "framer-motion", "radix-ui", "@radix-ui",
    "@base-ui/react", "@base-ui-components/react", "@headlessui/react", "react-aria-components", "@ariakit/react", "cmdk", "vaul", "@unpic/react",
];

/// Roles whose keys work through an element around them, and the roles of that one.
const OPERATED: [(&str, &[&str]); 5] = [
    ("tab", &["tablist"]), ("radio", &["radiogroup"]), ("menuitemradio", &["menu", "menubar"]), ("menuitemcheckbox", &["menu", "menubar"]),
    ("row", &["grid", "treegrid", "table"]),
];

/// The other element that a variant asks for its state, and that state: `group`, `row` and `focus` for `group-focus/row`.
fn asked(variant: &str) -> Option<(&str, Option<&str>, &str)> {
    let (mark, state) = variant.split_once('-').filter(|(mark, _)| matches!(*mark, "group" | "peer" | "in"))?;
    let (state, name) = state.rsplit_once('/').filter(|(_, name)| !name.contains(']')).map_or((state, None), |(s, n)| (s, Some(n)));
    Some((mark, name, state))
}

fn is_focus(state: &str) -> bool {
    state.contains("focus") || state.contains("highlighted")
}

/// Classes for left and right, and the ones that flip with the language.
const DIRECTIONS: [(&str, &str); 20] = [
    ("ml-", "ms-"), ("mr-", "me-"), ("pl-", "ps-"), ("pr-", "pe-"), ("left-", "start-"), ("right-", "end-"),
    ("border-l", "border-s"), ("border-r", "border-e"), ("rounded-l", "rounded-s"), ("rounded-r", "rounded-e"),
    ("rounded-tl", "rounded-ss"), ("rounded-tr", "rounded-se"), ("rounded-br", "rounded-ee"), ("rounded-bl", "rounded-es"),
    ("text-left", "text-start"), ("text-right", "text-end"), ("scroll-ml-", "scroll-ms-"), ("scroll-mr-", "scroll-me-"),
    ("scroll-pl-", "scroll-ps-"), ("scroll-pr-", "scroll-pe-"),
];

/// Whether a class is one of these, such as `border-l` and `border-l-2`, but not `border-lime-500`.
fn is_in_direction(class: &str, start: &str) -> bool {
    class.strip_prefix(start).is_some_and(|rest| start.ends_with('-') || rest.is_empty() || rest.starts_with('-'))
}

/// What a class that flips was called before somebody made it do that: `hover:pr-[7px]` for `hover:pe-[7px]`.
pub(crate) fn physical(class: &str) -> Option<String> {
    let c = class::parse(class, 0);
    let (from, to) = DIRECTIONS.iter().find(|(_, to)| is_in_direction(c.base, to))?;
    Some(rewrite(&c, &c.base.replacen(to, from, 1)))
}

/// Whether a class gives something to see when an element has focus: this one, or another that the class asks for.
fn is_for_focus(c: &Class<'_>) -> bool {
    let is_nothing = matches!(c.base, "outline-hidden" | "outline-0" | "ring-0" | "ring-offset-0")
        || ["-none", "-transparent"].iter().any(|end| c.base.ends_with(end)) || c.base.starts_with("outline-offset-");
    c.has_variant(is_focus) && !is_nothing
        && ["ring", "border", "outline", "bg-", "shadow", "underline", "text-", "scale", "decoration", "opacity"].iter().any(|p| c.base.starts_with(p))
}

/// Whether `outline-none` on the same element keeps this outline away. It leaves one without a style in Tailwind 4, and a transparent
/// one in Tailwind 3, so there only a class for exactly that brings it back.
fn is_kept_away(c: &Class<'_>, all: &[Class<'_>], tailwind: u32) -> bool {
    let is_style = matches!(c.base, "outline-solid" | "outline-dashed" | "outline-dotted" | "outline-double");
    let is_color = || c.color_name().is_some_and(|(_, name)| !is_style && !name.starts_with(|c: char| c.is_ascii_digit()))
        || c.arbitrary().is_some_and(|(_, value)| absolute(&value).is_none());
    let is_back = if tailwind >= 4 { is_style } else { is_color() };
    let holds = |none: &Class<'_>| none.variants.iter().all(|v| c.variants.contains(v) || is_focus(v) && !v.contains("not-"));
    c.base.starts_with("outline") && !is_back && all.iter().any(|none| matches!(none.base, "outline-none" | "outline-hidden") && holds(none))
}

/// The elements whose focus another one shows, as in `<a class="group outline-none"><span class="group-focus-visible:ring-2">`.
#[derive(Default)]
struct Shown {
    own: BTreeSet<usize>,
    /// Here also the focus of everything inside, as with `group-focus-within:`.
    within: BTreeSet<usize>,
}

/// `e => e.stopPropagation()` only shields a parent and does nothing for the user.
fn only_stops_events(code: &str) -> bool {
    let body: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let Some((_, body)) = body.split_once("=>") else { return false };
    let body = body.trim_matches(['{', '}', ';']);
    !body.is_empty()
        && body.split(';').all(|s| s.ends_with(".stopPropagation()") || s.ends_with(".preventDefault()"))
}

impl Report<'_> {
    fn add(&mut self, rule: &'static str, level: Level, start: usize, found: impl Into<String>, message: impl Into<String>) -> &mut Draft {
        self.out.push(Draft { rule, level, start, found: found.into(), message: message.into(), wcag: None, fix: None, ratio: None });
        self.out.last_mut().expect("just added")
    }

    fn has_utility(&self, name: &str) -> bool {
        (self.context.has_color(name) || self.context.theme.defines(&format!("--{name}"))) && self.context.has(&format!("bg-{name}"))
    }

    fn class_rules(&mut self, text: &Text) {
        let before = self.out.len();
        for c in classes(&text.text) {
            let (glued_start, glued_end) = glued(text, &c);
            if glued_start || glued_end {
                self.dynamic_class(text, &c, glued_end);
                continue;
            }
            let at = text.start + c.start;
            self.palette(text, &c, at);
            self.arbitrary(&c, at);
            self.direction(text, &c, at);
            self.text_size(text, &c, at);
            self.thin_text(text, &c, at);
            if text.place == Place::Class {
                self.existence(&c, at);
            }
        }
        // Code can do something else with a text that only looks like a list of classes. And a part of the theme that was not
        // read can give a class another value.
        if text.place != Place::Class || self.context.is_part {
            leave_to_agent(&mut self.out[before..]);
        }
    }

    /// The element and everything around it.
    fn around(&self, i: usize) -> impl Iterator<Item = &Element> {
        std::iter::once(&self.facts.elements[i]).chain(self.facts.ancestors(i))
    }

    /// Screen readers skip it, together with everything around it that is hidden.
    fn is_hidden(&self, i: usize) -> bool {
        self.around(i).any(|e| is_on(e, "aria-hidden"))
    }

    /// A control that is always off, or something in one. WCAG asks for no contrast there.
    fn is_always_off(&self, i: usize) -> bool {
        const CONTROLS: [&str; 7] = ["button", "fieldset", "input", "optgroup", "option", "select", "textarea"];
        let is_control = |e: &Element| !e.is_native() || CONTROLS.contains(&e.name.as_str());
        self.around(i).any(|e| is_on(e, "aria-disabled") || is_control(e) && is_on(e, "disabled"))
    }

    /// Of a colour in a mask only the opacity or the lightness counts, so nobody sees it.
    fn is_in_mask(&self, text: &Text) -> bool {
        // Not `maskColor`, which is a colour that some components show.
        let is_mask = |key: &str| ["mask", "maskimage", "mask-image"].iter().any(|end| key.to_ascii_lowercase().ends_with(end));
        match &text.place {
            Place::Style(key) | Place::Property(key) if is_mask(key) => true,
            _ => text.element.is_some_and(|i| self.around(i).any(|e| matches!(e.name.as_str(), "mask" | "clipPath"))),
        }
    }

    /// A raw value used as a class, or a class that nothing defines.
    fn existence(&mut self, c: &Class<'_>, at: usize) {
        let context = self.context;
        if let Some((prefix, name)) = c.color_name()
            && !is_palette(name)
            && let Some(uses) = context.design.as_ref().and_then(|d| d.private.get(name.trim_start_matches("primitive-")))
        {
            let replace = uses.first().map(|n| rewrite(c, &format!("{prefix}-{n}")));
            self.private(c.full, uses, at).fix = Some(Fix { by: By::Agent, replace, options: Vec::new() });
            return;
        }
        #[cfg(feature = "fs")]
        if let Some(m) = context.names3.as_ref().and_then(|n| n.missing(c)) {
            let instead = m.instead.as_ref().filter(|i| !m.why.contains(&format!("`{i}`"))).map_or(String::new(), |i| format!(" Write `{i}`."));
            let d = self.add("unknown-token", Level::Block, at, c.full, format!("{}{instead}", m.why));
            d.fix = Some(Fix { by: By::Agent, replace: m.instead, options: Vec::new() });
            return;
        }
        let Some(near) = context.names.as_ref().and_then(|n| n.missing(c)) else { return };
        let message = match &near {
            Some(n) => format!("This class does not exist, so it does nothing. The nearest name is `{n}`."),
            None => "This class does not exist, so it does nothing. Use a name that the theme has.".to_string(),
        };
        let fix = Fix { by: By::Agent, replace: near.map(|n| rewrite(c, &n)), options: Vec::new() };
        self.add("unknown-token", Level::Block, at, c.full, message).fix = Some(fix);
    }

    fn private(&mut self, found: &str, uses: &[String], at: usize) -> &mut Draft {
        let names: Vec<String> = uses.iter().take(3).map(|n| format!("`{n}`")).collect();
        let hint = if names.is_empty() { String::new() } else { format!(" These have the same value: {}.", names.join(", ")) };
        self.add("private-token", Level::Block, at, found, format!("A raw value. Components use the names that say what a colour is for.{hint}"))
    }

    fn dynamic_class(&mut self, text: &Text, c: &Class<'_>, glued_end: bool) {
        let starts_utility = c.base.ends_with('-') || c.base.ends_with("-[");
        let prefix = c.base.trim_end_matches(['-', '[']);
        let known = class::COLOR_PREFIXES.contains(&prefix) || is_size_prefix(prefix);
        if glued_end && starts_utility && known && text.place == Place::Class {
            self.add("dynamic-class", Level::Warn, text.start + c.start, format!("{}${{…}}", c.full),
                "Built at runtime, so it cannot be checked, and Tailwind may not generate it. List the full class names instead.");
        }
    }

    /// The name that this theme has for a status, and the word for it in a sentence.
    fn status(&self, role: &'static str, text: &Text, prefix: &str, shade: u32, c: &Class<'_>) -> (&'static str, String) {
        // In a design of Trueline `destructive` is a button, and `danger` tells how something went.
        let own = if role == "destructive" { "danger" } else { role };
        let is_tint = prefix == "bg" && is_tint(text, role, shade, c);
        let here = |name: String| self.context.name_here(&name);
        if !self.has_utility(&here(format!("{own}-subtle-foreground"))) {
            let tint = if is_tint { "/10" } else { "" };
            return (role, format!("{role}{tint}"));
        }
        let in_button = text.element.is_some_and(|i| is_button_like(&self.facts.elements[i]));
        if own != role && in_button && prefix == "bg" && !is_tint {
            let on = if c.has_variant(|v| v.ends_with("hover")) { "-hover" } else { "" };
            return (role, here(format!("{role}{on}")));
        }
        (own, here(status_name(own, prefix, shade, is_tint, c)))
    }

    /// What the app calls the colour that is closest to this one, of those with the same hue, and how far away that is.
    fn shade(&mut self, color: &Color, hue: Option<&str>, c: &Class<'_>) -> Option<(String, f64)> {
        let context = self.context;
        let dark = c.has_variant(|v| v == "dark");
        let mode = context.modes.iter().position(|m| is_dark(m) == dark).unwrap_or(0);
        let shades = self.shades.get_or_insert_with(|| context.shades()).iter().filter(|s| hue.is_none_or(|hue| s.hue == hue));
        let far = |s: &Shade| s.colors.get(mode).copied().flatten().map(|own| if own.hex() == color.hex() { 0.0 } else { distance(&own, color) });
        shades.filter_map(|s| Some((s.name.clone(), far(s)?))).min_by(|(_, a), (_, b)| a.total_cmp(b))
    }

    /// `primary` has this colour, and in which themes when it is not the same in all of them.
    fn same_color(&mut self, own: &str, color: &Color, c: &Class<'_>) -> String {
        let context = self.context;
        let is_only_dark = c.has_variant(|v| v == "dark");
        let shades = self.shades.get_or_insert_with(|| context.shades());
        let colors = shades.iter().find(|s| s.name == own).map_or(&[][..], |s| &s.colors);
        let themes = context.modes.iter().zip(colors).filter(|(m, _)| !m.is_setting() && !context.unseen.contains(&m.name) && (!is_only_dark || is_dark(m)));
        let (same, other): (Vec<_>, Vec<_>) = themes.partition(|(_, own)| own.is_some_and(|own| own.hex() == color.hex()));
        match same.first() {
            Some((mode, _)) if !other.is_empty() => format!("`{own}` has the same colour in {} mode", mode.name),
            _ => format!("`{own}` has the same colour here"),
        }
    }

    /// `bg-orange-500` in an app that is orange itself is hardly a warning. What to say about it, and the name to use.
    fn own_shade(&mut self, text: &Text, c: &Class<'_>, prefix: &str, name: &str) -> Option<(String, Option<String>)> {
        let hue = name.split('-').next()?;
        let palette = palette_of(self.context.tailwind);
        let (own, far) = self.shade(palette.get(name)?, Some(hue), c).filter(|(own, _)| self.context.has_class_for(prefix, own))?;
        if far == 0.0 && c.modifier.is_none() {
            let is_faint = prefix == "text" && !self.context.is_text_color(&own, c);
            let more = if is_faint { ", but as text it is too faint on the page. Add a colour to the theme for text" } else { "" };
            return Some((format!("{}{more}.", self.same_color(&own, palette.get(name)?, c)), (!is_faint).then_some(own)));
        }
        // Under the pointer the main button has a colour of its own.
        let state = c.variants.iter().find_map(|v| match *v { "hover" => Some("hover"), "active" => Some("pressed"), _ => None });
        if let Some(state) = state {
            let is_rest = |other: &Class<'_>| other.variants.iter().eq(c.variants.iter().filter(|v| !matches!(**v, "hover" | "active")));
            let at_rest: Vec<&Color> = classes(&text.text).filter(is_rest).filter_map(|other| other.color_name().filter(|(p, _)| *p == prefix).and_then(|(_, name)| palette.get(name))).collect();
            let rest = at_rest.into_iter().find_map(|color| self.shade(color, None, c).filter(|(_, far)| *far == 0.0));
            if let Some((rest, then)) = rest.map(|(rest, _)| (rest.clone(), format!("{rest}-{state}"))).filter(|(_, then)| self.context.has_color(then)) {
                return Some((format!("`{then}` goes with `{rest}` here."), Some(then)));
            }
        }
        let near = if far < 0.07 { format!(", and `{own}` is the closest.") } else { format!(", `{own}`. Add a colour to the theme for another shade of it.") };
        Some((format!("This app has its own {hue}{near}"), None))
    }

    fn palette(&mut self, text: &Text, c: &Class<'_>, at: usize) {
        let Some((prefix, name)) = c.color_name() else { return };
        if matches!(name, "white" | "black") {
            // Shadows and overlays are black in every theme.
            if matches!(prefix, "bg" | "text" | "border") && c.modifier.is_none() && !c.has_variant(|v| v == "dark") {
                self.add("palette-class", Level::Warn, at, c.full, "Stays the same in every theme. Use a surface or text token.");
            }
            return;
        }
        if !is_palette(name) {
            return;
        }
        let (hue, shade) = name.rsplit_once('-').expect("palette names have a shade");
        let shade: u32 = shade.parse().unwrap_or(500);
        let status = status_role(hue).map(|role| self.status(role, text, prefix, shade, c));
        let exists = |t: &str| self.has_utility(t.trim_end_matches("/10"));
        let mut message = match &status {
            Some((role, t)) if !exists(t) => format!("Raw palette colour. If it means {role}, add a `{role}` token and use it. The theme has none yet."),
            Some((role, _)) => format!("Raw palette colour. Use the `{role}` token if that is what it means."),
            None => "Raw palette colour. Use a theme colour.".to_string(),
        };
        let neutral = || neutral_name(prefix, shade).map(|usual| self.context.name_here(if self.context.is_muted(prefix, name, c) { "muted-foreground" } else { usual }));
        let known = status.as_ref().filter(|(_, t)| exists(t)).map(|(role, _)| *role);
        let mut target = status.clone().map(|(_, t)| t).or_else(neutral).filter(|t| exists(t));
        if let Some((words, own)) = status.as_ref().and_then(|_| self.own_shade(text, c, prefix, name)) {
            let role = known.map(|role| format!(" Use the `{role}` token only if that is what it means.")).unwrap_or_default();
            let replace = own.map(|t| rewrite(c, &format!("{prefix}-{t}")));
            self.add("palette-class", Level::Block, at, c.full, format!("Raw palette colour. {words}{role}")).fix = Some(Fix { by: By::Agent, replace, options: Vec::new() });
            return;
        }
        // Text on a filled colour is not on the page, so nobody knows yet whether it can be read there.
        if let Some(t) = target.take_if(|t| prefix == "text" && !t.ends_with("-foreground") && !self.context.is_text_color(t, c)) {
            message = format!("Raw palette colour. `{t}` has this meaning, but as text it is too faint on the page. Add a colour to the theme for text with this meaning.");
        }
        let variants: String = c.variants.iter().map(|v| format!("{v}:")).collect();
        let replace = target.map(|t| format!("{variants}{prefix}-{t}"));
        let fix = Fix { by: By::Agent, replace, options: Vec::new() };
        self.add("palette-class", Level::Block, at, c.full, message).fix = Some(fix);
    }

    fn arbitrary(&mut self, c: &Class<'_>, at: usize) {
        let Some((prefix, value)) = c.arbitrary() else { return };
        let value = value.as_ref();
        self.variable_uses(value, at);

        if let Some(var) = passes_on(value) {
            if class::COLOR_PREFIXES.contains(&prefix) && self.context.variables.contains(var) {
                let class_of = |name: &str| self.context.class_of(prefix, name);
                // Two names can have one colour. The one that is written here comes first, and then those that point at it. Its class
                // reads the variable, and with `inline` it has the value instead. Then it stays behind where something changes the variable.
                let own = self.context.theme.cascade.theme.get(var);
                let own = own.and_then(|entry| Some((value == format!("var({var})") && !entry.inline && !entry.is_reference, class_of(var)?)));
                let aliases = self.context.theme.utilities.iter().filter(|(_, v)| passes_on(v) == Some(var));
                let aliases = aliases.filter_map(|(k, v)| Some((*v == value && self.context.follows(k, var), class_of(k)?)));
                let alias = own.into_iter().chain(aliases).min_by_key(|(same, _)| !same);
                // A variable that the code sets itself has no class, or one that is called after something else.
                if self.context.set_apart.contains(var) {
                    return;
                }
                // `shadow-[var(--x)]` is the whole shadow in Tailwind 4, and `shadow-x` only its colour.
                let is_shadow = prefix.ends_with("shadow") && !c.base.contains("color:") && (prefix != "shadow" || self.context.tailwind >= 4);
                let fix = match alias {
                    Some((true, class)) if !is_shadow => Fix::replace(By::Trueline, rewrite(c, &class)),
                    // `var(--primary)` shows nothing where the variable holds three numbers, and its class does. Or a part of
                    // the page has another value for the variable.
                    Some((_, class)) => Fix::replace(By::Agent, rewrite(c, &class)),
                    None => Fix::by(By::Agent),
                };
                self.add("token-syntax", Level::Warn, at, c.full, "This is already a token. Give it a class name so it reads like the others.").fix = fix;
            }
            return;
        }
        // Of a colour in a mask only the opacity counts.
        if value.starts_with("url(") || prefix == "mask" || prefix.starts_with("mask-") {
            return;
        }
        if let Some(color) = raw_color(value) {
            let own = Color::parse_css(&color.replace('_', " ")).filter(|_| color == value && class::COLOR_PREFIXES.contains(&prefix) && c.modifier.is_none());
            let own = own.and_then(|color| Some((self.shade(&color, None, c).filter(|(own, far)| *far == 0.0 && self.context.has_class_for(prefix, own))?.0, color)));
            let hint = own.as_ref().map_or("Use a colour token.".to_string(), |(own, color)| format!("{}.", self.same_color(own, color, c)));
            let own = own.map(|(own, _)| own);
            let fix = own.map_or_else(|| Fix::by(By::Agent), |own| Fix::replace(By::Agent, rewrite(c, &format!("{prefix}-{own}"))));
            self.add("raw-color", Level::Block, at, c.full, format!("`{color}` bypasses the theme. {hint}")).fix = fix;
            return;
        }
        if !is_size_prefix(prefix) {
            return;
        }
        if prefix == "leading" && value.parse::<f64>().is_ok() {
            self.add("raw-size", Level::Block, at, c.full, "Line height outside the type scale.").fix = Fix::by(By::Agent);
            return;
        }
        let Some((px, unit)) = absolute(value) else { return };
        if px == 0.0 {
            return;
        }
        // `mt-[-1rem]` is `-mt-4`. Letter spacing has names of its own below zero.
        let size = if prefix == "tracking" { px } else { px.abs() };
        let is_turned = size != px;
        let exists = !is_turned || class::can_be_negative(prefix);
        let space = is_spacing_prefix(prefix).then(|| self.sizes.entry(prefix.to_string()).or_insert_with(|| self.context.sizes(prefix)));
        let space = space.and_then(|sizes| self.context.space_class(prefix, size, sizes));
        let is_known_space = space.as_ref().is_none_or(|(_, is_certain)| is_certain.is_some());
        let is_same_space = space.as_ref().is_some_and(|(_, is_certain)| *is_certain == Some(true));
        // Tailwind 4 has every whole number of pixels for a line, as in `ring-3`.
        let is_line = self.context.tailwind >= 4 && unit == "px" && px.fract() == 0.0 && class::is_line_prefix(prefix);
        let name = match prefix {
            "text" => self.context.text_class(px),
            _ if is_line => Some(format!("{prefix}-{size}")),
            _ => space.map(|(name, _)| name).or_else(|| size_name(prefix, size, unit).filter(|n| self.context.has(n))),
        };
        let closest = self.context.closest(prefix, px);
        let is_same = |size: f64| (size - px).abs() < 1e-6;
        let name = closest.iter().find(|(_, size)| is_same(*size)).map(|(n, _)| n.clone()).or(name).filter(|_| exists);
        // A size in `em` follows the text around it.
        let is_exact = |n: &&str| match prefix {
            "tracking" => true,
            "text" => unit != "em" && self.context.is_text_size(n, px),
            _ => unit != "em" && is_known_space,
        };
        let minus = if is_turned != c.full.contains(&format!("-{}", c.base)) { "-" } else { "" };
        let same = name.as_deref().filter(is_exact).map(|n| format!("`{value}` has a name on the scale: `{minus}{n}`."));
        let other = name.as_deref().filter(|_| prefix == "text" && unit != "em").map_or(String::new(), |style| self.context.other_size(style, px));
        // Before 3.4 these had no steps from the spacing scale.
        let recent = self.context.tailwind < 4 && matches!(prefix, "min-w" | "min-h" | "max-w" | "size");
        let is_free = |class: &str| !self.context.is_own_class(class);
        let fix = match name.map(|n| if is_turned { negate(c, &n) } else { rewrite(c, &n) }) {
            // Text sizes also carry a line height, and px does not follow the user's font size.
            Some(n) if unit == "rem" && px.abs() != 1.0 && is_same_space && !recent && is_free(class::parse(&n, 0).base) => Fix::replace(By::Trueline, n),
            Some(n) => Fix::replace(By::Agent, n),
            None => Fix::by(By::Agent),
        };
        let hint = closest.filter(|_| fix.as_ref().is_none_or(|f| f.replace.is_none())).map_or(String::new(), |(name, size)| {
            let size = if unit == "em" { format!("{}em", (size / 16.0 * 1000.0).round() / 1000.0) } else { format!("{size}px") };
            format!(" The closest is `{name}` with {size}.")
        });
        let message = same.unwrap_or_else(|| format!("`{value}` is not on the scale. Use a size token.{hint}{other}"));
        self.add("raw-size", Level::Block, at, c.full, message).fix = fix;
        if prefix == "text" && px < 12.0 {
            self.add("small-text", Level::Warn, at, c.full, format!("Text at {px:.0} px is hard to read for many people. WCAG sets no minimum."));
        }
    }

    /// Tailwind's own sizes, in a project that has text styles for that.
    fn text_size(&mut self, text: &Text, c: &Class<'_>, at: usize) {
        let is_own = |c: &Class<'_>| self.context.theme.defines(&format!("--{}", c.base));
        if is_own(c) {
            return;
        }
        let why = "Tailwind's own size, which stays the same when the type of this project changes. Use a text style. It sets weight and line height too.";
        // `text-4xl sm:text-6xl` is one style that grows with the screen, when the project has that.
        let on_width = |c: &Class<'_>| matches!(c.variants.as_slice(), [one] if self.context.is_width(one));
        let sizes = classes(&text.text).filter(|other| (other.variants.is_empty() || on_width(other)) && !is_own(other)).filter_map(|other| Some((usual_size(other.base)?, other)));
        let (wide, phone): (Vec<_>, Vec<_>) = sizes.partition(|(_, other)| !other.variants.is_empty());
        let largest = wide.iter().map(|(px, _)| *px).fold(0.0, f64::max);
        let across = phone.last().filter(|(px, _)| *px < largest).and_then(|(px, first)| Some((first.start, *px, self.context.style_across(*px, largest)?)));
        if let Some((first, px, style)) = across.filter(|_| c.variants.is_empty() || on_width(c)) {
            if first == c.start {
                let others: Vec<String> = wide.iter().map(|(_, other)| format!("`{}`", other.full)).collect();
                let all = format!("{why} `{style}` goes from {px}px to {largest}px here, so {} can go too.", others.join(" and "));
                self.add("text-size", Level::Warn, at, c.full, all).fix = Fix::replace(By::Agent, rewrite(c, &style));
            }
            return;
        }
        let weight = classes(&text.text).filter(|other| other.variants == c.variants).find_map(|other| usual_weight(other.base));
        let is_title = text.element.is_some_and(|i| is_title(&self.facts.elements[i]));
        let exact = weight.and_then(|w| self.context.style_with(c.base, w, is_title));
        if let Some(style) = exact.or_else(|| self.context.text_style(c.base).map(str::to_string)) {
            let other = usual_size(c.base).map_or(String::new(), |now| self.context.other_size(&style, now));
            self.add("text-size", Level::Warn, at, c.full, format!("{why}{other}")).fix = Fix::replace(By::Agent, rewrite(c, &style));
        }
    }

    /// Thin letters. Light ones are fine when they are large.
    fn thin_text(&mut self, text: &Text, c: &Class<'_>, at: usize) {
        let Some(weight) = usual_weight(c.base).filter(|w| *w < 400.0) else { return };
        let is_light = weight >= 300.0;
        let is_large = || {
            let words: Vec<Class<'_>> = classes(&text.text).collect();
            self.context.is_large(&words) || text.element.is_some_and(|i| is_title(&self.facts.elements[i]))
        };
        if is_light && is_large() {
            return;
        }
        let limit = if is_light { " under 24 px" } else { "" };
        let message = format!("Letters this thin{limit} are hard to read for many people. Use weight 400 or more.");
        self.add("thin-text", Level::Warn, at, c.full, message).fix = Fix::by(By::Person);
    }

    fn direction(&mut self, text: &Text, c: &Class<'_>, at: usize) {
        let Some((from, to)) = DIRECTIONS.iter().find(|(from, _)| is_in_direction(c.base, from)) else { return };
        // Half from the left is half from the right too, for something that then moves back by half of its own width.
        let is_half = |c: &Class<'_>| c.base.ends_with("[50%]") || c.base.ends_with("[-50%]") || c.base.ends_with("-1") && c.modifier == Some("2");
        let moves_back = |c: &Class<'_>| {
            let is_sideways = c.base.starts_with("translate-") && !c.base.starts_with("translate-y");
            is_sideways && is_half(c) && (c.full.contains("-translate") || c.base.contains("[-")) == (*from == "left-")
        };
        let is_centred = matches!(*from, "left-" | "right-") && is_half(c) && classes(&text.text).any(|c| moves_back(&c));
        if is_centred || c.has_variant(|v| v == "rtl" || v == "ltr") {
            return;
        }
        self.add("physical-direction", Level::Warn, at, c.full, "Does not flip in right-to-left languages.").fix = Fix::replace(By::Agent, rewrite(c, &c.base.replacen(from, to, 1)));
    }

    /// Whether a component does the same with a class under another name. When a card puts the class it gets behind its own
    /// `p-6`, then `p-[1rem]` wins from that and `p-4` does not.
    fn is_same_in(&self, component: &str) -> bool {
        match self.facts.origin(component) {
            Some((from, _)) if !is_own(from) => HANDS_ON.iter().chain(&ICON_PACKAGES).any(|p| is_of(from, p)),
            Some((from, _)) => self.context.files.all(from),
            None => self.context.files.all(self.file),
        }
    }

    /// Tailwind orders classes that set the same property by their name, so a new name can change which one wins. Those
    /// replacements are for someone who knows which one is meant. `cn` keeps only the last one, but not every app has it.
    fn leave_ties(&mut self) {
        let (facts, context) = (self.facts, self.context);
        let mut lists: BTreeMap<Option<usize>, Vec<(usize, Class<'_>)>> = BTreeMap::new();
        for text in facts.texts.iter().filter(|t| t.place == Place::Class) {
            lists.entry(text.element).or_default().extend(classes(&text.text).map(|c| (text.start + c.start, c)));
        }
        // Other classes for the same thing can come from elsewhere, and then all of them have to go through `cn`. What stands on no
        // element, such as `contentClassName` and `cva()`, can go to every component here that takes one.
        let merges = context.files.all(self.file);
        let takes = |a: &Attr| a.name.ends_with("ClassName") || matches!(a.name.as_str(), "class" | "className") && matches!(a.value, AttrValue::Code(_));
        let is_apart = |e: &Element| !e.is_native() && !self.is_same_in(&e.name);
        let is_open = |element: &Option<usize>| match element.map(|i| &facts.elements[i]) {
            Some(e) => is_apart(e) || e.is_native() && e.gets_more && !merges,
            None => !merges || facts.elements.iter().any(|e| (e.spread || e.attrs.iter().any(takes)) && is_apart(e)),
        };
        let open: BTreeSet<Option<usize>> = lists.keys().filter(|element| is_open(element)).copied().collect();
        let is_color = |name: &str| match name.strip_prefix(['[', '(']) {
            Some(value) => absolute(value.trim_end_matches([']', ')'])).is_none(),
            None => {
                matches!(name, "transparent" | "current" | "inherit" | "white" | "black") || is_palette(name)
                    || context.has_color(name)
                    // The colours of Tailwind 3 can be in a script.
                    || context.tailwind < 4 && !name.starts_with(|c: char| c.is_ascii_digit()) && !SIZES.contains(&name)
            }
        };
        for d in &mut self.out {
            let Some(fix) = d.fix.as_mut().filter(|f| f.by == By::Trueline) else { continue };
            let Some(new) = &fix.replace else { continue };
            let Some((element, list, old)) = lists.iter().find_map(|(e, l)| Some((e, l, &l.iter().find(|(at, _)| *at == d.start)?.1))) else { continue };
            let Some((prefix, _)) = old.arbitrary() else { continue };
            let meets = |c: &Class<'_>| {
                let name = c.base.strip_prefix(prefix).and_then(|rest| rest.strip_prefix('-'));
                c.full != old.full && c.same_moment(old) && name.is_some_and(|n| d.rule != "token-syntax" || is_color(n))
            };
            let moves = |c: &Class<'_>| {
                class::by_name(old.full, c.full) != class::by_name(new, c.full) || context.tailwind < 4 && old.full.cmp(c.full) != new.as_str().cmp(c.full)
            };
            // A script that takes a class away knows it by its old name.
            let is_known_by_name = facts.looked_up.contains(old.full) || context.looked_up.contains(old.full);
            if open.contains(element) || is_known_by_name || list.iter().any(|(_, c)| meets(c) && moves(c)) {
                fix.by = By::Agent;
            }
        }
    }

    /// `var(--x)` where nothing defines `--x`.
    fn variable_uses(&mut self, value: &str, at: usize) {
        let value = css::without_strings(value);
        for (i, _) in value.match_indices("var(--") {
            let rest = &value[i + 4..];
            let end = rest.find([',', ')', ' ']).unwrap_or(rest.len());
            let name = &rest[..end];
            let has_fallback = rest[end..].starts_with(',');
            // `var(--color-${key})` is cut off by the expression.
            let cut_off = end == rest.len();
            let runtime = self.context.variable_prefixes.iter().any(|p| name.starts_with(p.as_str()));
            let raw = name[2..].trim_start_matches("color-").trim_start_matches("primitive-");
            if let Some(uses) = self.context.design.as_ref().and_then(|d| d.private.get(raw))
                && !self.context.variables.contains(name)
            {
                self.private(name, uses, at).fix = Fix::by(By::Agent);
                continue;
            }
            if name.len() < 3 || cut_off || has_fallback || runtime
                || self.context.variables.contains(name) || is_provided(name, self.context.tailwind, &self.context.variables)
            {
                continue;
            }
            self.add("unknown-token", Level::Block, at, name, "No stylesheet or component defines this variable.").fix = Fix::by(By::Agent);
        }
    }

    /// Text and background set in the same class list, measured in every theme.
    fn class_contrast(&mut self, text: &Text) {
        if text.open_start || text.open_end {
            return;
        }
        let words: Vec<Class<'_>> = classes(&text.text).collect();
        if words.iter().any(|c| c.base.starts_with("bg-gradient") || c.base.starts_with("bg-linear") || c.base == "bg-clip-text" || c.base == "text-transparent") {
            return;
        }
        let context = self.context;
        let element = text.element.map(|i| &self.facts.elements[i]);
        // An element without content shows no text, for example a coloured dot.
        if element.is_some_and(|e| e.content == Content::Empty && e.is_native() && !is_field(e)) || text.element.is_some_and(|i| self.is_always_off(i)) {
            return;
        }
        let icon_only = element.is_some_and(|e| matches!(e.content, Content::Icon | Content::Graphic));
        // The last colour class wins. `None` inside means it is set to something unreadable.
        let plain = |prefix: &str, dark: bool, mode: &Mode| {
            words.iter().rev().find_map(|c| {
                let right_mode = if dark { c.variants == ["dark"] } else { c.variants.is_empty() };
                if !right_mode {
                    return None;
                }
                if let Some((p, value)) = c.arbitrary().filter(|(p, _)| *p == prefix) {
                    // `text-[13px]` is a size, not a colour.
                    let sized = p == "text" && (absolute(&value).is_some() || value.starts_with("clamp(") || value.starts_with("length:"));
                    // A variable that the code sets itself has another colour there than in the theme.
                    let color = match passes_on(&value) {
                        Some(var) => (!context.set_apart.contains(var)).then(|| context.theme.color(mode, &value)).flatten(),
                        None => context.theme.color(mode, &value.replace('_', " ")),
                    };
                    return (!sized).then_some((c, color));
                }
                let (p, name) = c.color_name().filter(|(p, _)| *p == prefix)?;
                // One that only this kind of class has can be unreadable, and then the class still wins.
                let color = context.shown(mode, p, name);
                (color.is_some() || context.special(p, name).is_some()).then_some((c, color))
            })
        };
        let min = if icon_only || context.is_large(&words) { 3.0 } else { 4.5 };
        let mut worst: Vec<(bool, Draft)> = Vec::new();
        // A pair is reported once: the worst that people see, and when they see none, the worst of the others.
        let (unseen, seen): (Vec<&Mode>, Vec<&Mode>) = context.modes.iter().partition(|m| context.unseen.contains(&m.name));
        for mode in seen.into_iter().chain(unseen) {
            let dark = is_dark(mode);
            let pick = |p: &str| dark.then(|| plain(p, true, mode)).flatten().or_else(|| plain(p, false, mode));
            let (Some((fg, Some(mut f))), Some((bg, Some(mut b)))) = (pick("text"), pick("bg")) else { continue };
            let name = |c: &Class<'_>| c.color_name().map_or(String::new(), |(_, n)| n.to_string());
            let plain = fg.modifier.is_none() && bg.modifier.is_none();
            let at_tokens = || context.design.as_ref().is_some_and(|d| d.is_measured(self.file, &name(fg), &name(bg), min));
            if plain && (shadcn::is_known_pair(&name(fg), &name(bg)) || at_tokens()) {
                continue;
            }
            let (Some(fa), Some(ba)) = (fg.opacity(), bg.opacity()) else { continue };
            f.alpha *= fa;
            b.alpha *= ba;
            // What lies under a transparent background is unknown, so it has to fail on everything.
            let page = context.page(mode).unwrap_or(Color::WHITE);
            let below = if b.alpha < 1.0 { vec![page, Color::WHITE, Color::BLACK] } else { vec![page] };
            let best = below.iter().map(|under| contrast::ratio_on(&f, &b, under)).fold(0.0, f64::max);
            let hidden = context.unseen.contains(&mode.name);
            let found = format!("{} on {}", fg.full, bg.full);
            let known = worst.iter().position(|(_, d)| d.found == found);
            if best >= min || known.is_some_and(|i| worst[i].0 != hidden || worst[i].1.ratio <= Some(best)) {
                continue;
            }
            let options = if b.alpha >= 1.0 { contrast::options(&f, &b, &page, min) } else { Vec::new() };
            let what = if icon_only { "Icon" } else { "Text" };
            // Outside a control an icon is often decoration, which has no minimum.
            let certain = !hidden && (!icon_only || element.is_some_and(is_button_like));
            let note = if hidden { unseen_note(if mode.is_dark() { "dark" } else { "light" }) } else { String::new() };
            let draft = Draft {
                rule: if icon_only { "contrast-ui" } else { "contrast-text" },
                level: if certain { Level::Block } else { Level::Warn },
                start: text.start + fg.start,
                found,
                message: format!("{what} contrast is {:.2}:1 in {} mode and needs {min}:1.{note}", (best * 100.0).floor() / 100.0, mode.name),
                wcag: Some(if icon_only { "1.4.11 AA" } else { "1.4.3 AA" }),
                fix: Some(Fix { by: By::Agent, replace: None, options }),
                ratio: Some(best),
            };
            match known {
                Some(i) => worst[i].1 = draft,
                None => worst.push((hidden, draft)),
            }
        }
        self.out.extend(worst.into_iter().map(|(_, draft)| draft));
    }

    fn raw_values(&mut self, text: &Text, illustrations: &BTreeSet<usize>) {
        const ATTRS: [&str; 9] =
            ["fill", "stroke", "color", "stopColor", "stop-color", "floodColor", "backgroundColor", "bgcolor", "borderColor"];
        let (level, context) = match &text.place {
            Place::Style(_) => (Level::Block, "inline style"),
            Place::Attribute(a) if ATTRS.contains(&a.as_str()) => {
                let element = text.element.map(|i| &self.facts.elements[i]);
                if element.is_some_and(Element::is_in_scene) {
                    return;
                }
                let native = element.is_some_and(Element::is_native);
                // On a component it can be data, such as another company's brand colour.
                (if native { Level::Block } else { Level::Warn }, "attribute")
            }
            Place::Property(k) => {
                let k = k.to_ascii_lowercase();
                if !["color", "fill", "stroke", "background", "border"].iter().any(|w| k.contains(w)) {
                    return;
                }
                // Could be a chart or a style, but also data such as a user's chosen colour.
                (Level::Warn, "object")
            }
            _ => return,
        };
        self.variable_uses(&text.text, text.start);
        let Some(color) = raw_color(&text.text).filter(|_| !self.is_in_mask(text)) else { return };
        let art = text.element.is_some_and(|i| illustrations.contains(&i));
        let (level, message) = if art {
            (Level::Warn, "Fixed colour in an illustration with several colours. Fine for a logo.".to_string())
        } else {
            (level, format!("Literal colour in {context}. Use a colour token."))
        };
        self.add("raw-color", level, text.start, color, message).fix = Fix::by(By::Agent);
    }

    /// Elements inside an svg that uses three or more colours of its own.
    fn illustrations(&self) -> BTreeSet<usize> {
        let mut colors: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
        let mut members: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for t in &self.facts.texts {
            let (Some(i), Some(c)) = (t.element, raw_color(&t.text)) else { continue };
            let mut at = Some(i);
            let mut root = None;
            while let Some(p) = at {
                if self.facts.elements[p].name == "svg" {
                    root = Some(p);
                }
                at = self.facts.elements[p].parent;
            }
            if let Some(root) = root {
                colors.entry(root).or_default().insert(c.to_ascii_lowercase());
                members.entry(root).or_default().insert(i);
            }
        }
        colors.iter().filter(|(_, c)| c.len() >= 3).flat_map(|(r, _)| members[r].clone()).collect()
    }

    fn element_rules(&mut self) {
        let facts = self.facts;
        let labelled: BTreeSet<&str> = facts
            .elements
            .iter()
            .filter_map(|e| e.text("htmlFor"))
            .collect();
        let mut own_classes: HashMap<usize, Vec<Class<'_>>> = HashMap::new();
        for t in &facts.texts {
            if let (Some(i), Place::Class) = (t.element, &t.place) {
                own_classes.entry(i).or_default().extend(classes(&t.text));
            }
        }
        let shown = self.shown_elsewhere(&own_classes);
        let fields = self.fields_of_packages();
        for (i, e) in facts.elements.iter().enumerate() {
            let own = own_classes.get(&i).map_or(&[][..], Vec::as_slice);
            self.image_alt(i, e);
            if let Some(Element { name, .. }) = is_button_like(e).then_some(e)
                && e.content == Content::Icon
                && !is_named(e)
                && !e.spread
                // With `asChild` the child is the real control and gets its own finding.
                && e.attr("asChild").is_none()
            {
                let d = self.add("control-name", Level::Block, e.start, format!("<{name}>"), "Only contains an icon, so screen readers cannot say what it does. Add `aria-label`.");
                (d.wcag, d.fix) = (Some("4.1.2 A"), Fix::by(By::Agent));
            }
            self.field_label(i, e, own, &labelled, &fields);
            self.static_click(i, e, own);
            self.focus(i, e, own, &own_classes, &shown);
            if let Some(a) = e.attr("tabIndex")
                && (matches!(a.value, AttrValue::Number(n) if n > 0.0) || matches!(&a.value, AttrValue::Text(t) if t.parse::<i32>().is_ok_and(|n| n > 0)))
            {
                let d = self.add("tab-order", Level::Block, a.start, "tabIndex", "A positive tabIndex moves this ahead of everything else on the page.");
                (d.wcag, d.fix) = (Some("2.4.3 A"), Fix::by(By::Agent));
            }
            self.target(e, own);
        }
    }

    fn image_alt(&mut self, i: usize, e: &Element) {
        let (level, message) = match self.facts.picture(&e.name) {
            Some(Picture::Img) => (Level::Block, "Add `alt`. Use an empty one if the image is decoration."),
            Some(Picture::Unknown) => (Level::Warn, "If this puts an image on the page, add `alt`. Use an empty one if the image is decoration."),
            Some(Picture::Drawing) | None => return,
        };
        let is_decoration = || matches!(e.text("role"), Some("presentation" | "none")) || self.is_hidden(i);
        if e.attr("alt").is_some() || e.spread || has_name(e) || is_decoration() {
            return;
        }
        let d = self.add("image-alt", level, e.start, format!("<{}>", e.name), message);
        (d.wcag, d.fix) = (Some("1.1.1 A"), Fix::by(By::Agent));
    }

    fn field_label(&mut self, i: usize, e: &Element, own: &[Class<'_>], labelled: &BTreeSet<&str>, fields: &HashMap<usize, PackageField>) {
        if !is_field(e) && !is_choice(e) || e.spread || is_named(e) {
            return;
        }
        if matches!(e.text("type"), Some("hidden" | "submit" | "button" | "reset" | "image")) {
            return;
        }
        let class = |n: &str| own.iter().any(|c| c.base == n && c.variants.is_empty());
        // A visible button opens this one.
        let behind_button = e.text("type") == Some("file") && class("sr-only");
        // The row of a table or a list names the one that selects it, in React Aria.
        let selects = e.text("slot") == Some("selection");
        if class("hidden") || behind_button || selects || e.has("hidden") || e.has("aria-hidden") {
            return;
        }
        let wrapped = self.facts.ancestors(i).any(|a| {
            matches!(a.name.as_str(), "label" | "Label" | "Label.Root" | "FieldLabel" | "FormControl" | "Field.Root" | "FormField")
                // A project's own field wrapper with a label prop, such as <Field label="Name">.
                || (!a.is_native() && (a.has("label") || a.has("title") && a.name.contains("Field")))
        });
        let in_own = self.in_labelled_field(i, e);
        let in_field = in_own.or_else(|| self.in_field_of_package(i, e, fields));
        if wrapped || in_field == Some(true) {
            return;
        }
        let (level, message) = match e.attr("id").map(|a| &a.value) {
            Some(AttrValue::Text(id)) if labelled.contains(id.as_str()) => return,
            Some(AttrValue::Text(_)) => (Level::Warn, "Has an `id`, but no label in this file points to it."),
            Some(_) => return,
            // Such as <SettingRow title="Refunds"><Switch /></SettingRow>. The row can make a label of it.
            None if self.facts.ancestors(i).next().is_some_and(|a| !a.is_native() && a.has("title")) => {
                (Level::Warn, "Only named when the part around it makes a label of its title. If it does not, add `aria-label`.")
            }
            None if in_own.is_some() && e.is_native() => {
                (Level::Block, "The label in this field does not reach a plain element. Put it in a `FieldControl`, as in `<FieldControl render={<input />} />`, or connect the two with `htmlFor` and `id`.")
            }
            None if in_own.is_some() => {
                (Level::Warn, "Only named when it finds the field it is in, as Trueline's own controls do. If it does not, put it in a `FieldControl`: `<FieldControl render={<Input />} />`.")
            }
            None if in_field == Some(false) => {
                (Level::Warn, "Only named when the field around it knows its label: the `Label` of the same package, or an `aria-label` on the field. If there is none, add one.")
            }
            None if e.name == "SelectTrigger" => (Level::Block, "It says what is chosen, and not what for. Add a label or `aria-label`."),
            None if e.has("placeholder") => (Level::Block, "A placeholder is not a label: it disappears while typing. Add a label or `aria-label`."),
            None => (Level::Block, "Add a label or `aria-label`."),
        };
        let d = self.add("field-label", level, e.start, format!("<{}>", e.name), message);
        (d.wcag, d.fix) = (Some("1.3.1 A, 4.1.2 A"), Fix::by(By::Agent));
    }

    /// Whether the label in Trueline's own `Field` reaches this control without an `id`. It does for Trueline's controls, and for what a
    /// `FieldControl` holds. `None` outside of a field with a label.
    fn in_labelled_field(&self, i: usize, e: &Element) -> Option<bool> {
        let (elements, contracts) = (&self.facts.elements, &self.context.design.as_ref()?.contracts);
        let parents = || std::iter::successors(elements[i].parent, |p| elements[*p].parent);
        let is_field = |p: &usize| matches!(elements[*p].name.as_str(), "Field" | "FieldItem") && self.facts.descendants(*p).any(|e| e.name == "FieldLabel");
        let field = parents().find(is_field).filter(|_| contracts.contains("field"))?;
        let is_held = parents().take_while(|p| *p != field).any(|p| matches!(elements[p].name.as_str(), "FieldControl" | "Field.Control"));
        // A contract is about a component of the project. `SelectTrigger` is a part of `select`.
        let has_contract = |name: &str| {
            let name = component::kebab(name);
            contracts.iter().any(|c| name.trim_start_matches('-').strip_prefix(c.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('-')))
        };
        let is_known = || match self.facts.origin(&e.name) {
            Some((from, name)) => is_of(from, "@base-ui/react") || has_contract(&name),
            None => !e.is_native() && has_contract(&e.name),
        };
        Some(is_held || is_known())
    }

    /// The fields of packages in this file. A label from a file of the app can be the one of the package with other classes, and a
    /// spread can hold an `aria-label`.
    fn fields_of_packages(&self) -> HashMap<usize, PackageField> {
        let facts = self.facts;
        let field = |(i, e): (usize, &Element)| {
            let (from, name) = facts.origin(&e.name)?;
            let (package, _, labels) = FIELDS.iter().find(|(package, fields, _)| is_of(from, package) && fields.contains(&&*name))?;
            let is_label = |e: &Element| facts.origin(&e.name).is_some_and(|(from, name)| is_of(from, package) && labels.contains(&&*name));
            let can_be_label = |e: &Element| e.name == "Label" && facts.origin(&e.name).is_none_or(|(from, _)| is_own(from));
            // A field of React Aria hands its own `aria-label` to the control in it.
            let is_aria = *package == ARIA;
            let is_certain = facts.descendants(i).any(is_label) || is_aria && (e.has("aria-label") || e.has("aria-labelledby"));
            let is_possible = || facts.descendants(i).any(can_be_label) || is_aria && e.spread;
            Some((i, PackageField { package, has_name: (is_certain || is_possible()).then_some(is_certain) }))
        };
        facts.elements.iter().enumerate().filter_map(field).collect()
    }

    /// Whether a field of a package gives this control its name, as in `has_name` of the field.
    fn in_field_of_package(&self, i: usize, e: &Element, fields: &HashMap<usize, PackageField>) -> Option<bool> {
        let facts = self.facts;
        let parents = || std::iter::successors(facts.elements[i].parent, |p| facts.elements[*p].parent);
        let (at, field) = parents().find_map(|p| Some((p, fields.get(&p)?)))?;
        // Nothing tells a plain `<input>` its name, unless a control of the package hands it on: `<Form.Control asChild>`.
        let hands_on = |p: usize| facts.origin(&facts.elements[p].name).is_some_and(|(from, _)| is_of(from, field.package));
        field.has_name.filter(|_| !e.is_native() || parents().take_while(|p| *p != at).any(hands_on))
    }

    /// Whether an element around this one handles its keys, as in `<div role="tablist" onKeyDown={…}>` around a tab. When the
    /// tab list is a component or stands in another file, nobody can see here what it does.
    fn is_operated(&self, i: usize, e: &Element) -> bool {
        let Some((_, owners)) = OPERATED.iter().find(|(role, _)| e.text("role") == Some(role)) else { return false };
        let is_owner = |e: &&Element| e.text("role").map_or(e.name == "table" && owners.contains(&"table"), |role| owners.contains(&role));
        let owner = self.facts.ancestors(i).find(is_owner);
        owner.is_none_or(|o| !o.is_native() || o.spread) || self.facts.ancestors(i).any(handles_keys)
    }

    fn static_click(&mut self, i: usize, e: &Element, own: &[Class<'_>]) {
        const STATIC: [&str; 16] = [
            "div", "span", "li", "ul", "p", "section", "article", "tr", "td", "h1", "h2", "h3", "h4", "header", "main", "img",
        ];
        let Some(click) = e.attr("onClick") else { return };
        if !STATIC.contains(&e.name.as_str()) || e.spread || e.has("aria-hidden") {
            return;
        }
        // Items of a list box, menu or tree are operated through their parent.
        if matches!(e.text("role"), Some("presentation" | "none" | "option" | "menuitem" | "treeitem" | "gridcell")) || self.is_operated(i, e) {
            return;
        }
        if matches!(&click.value, AttrValue::Code(c) if only_stops_events(c)) {
            return;
        }
        if handles_keys(e) && e.has("role") && e.has("tabIndex") {
            return;
        }
        let covers = own.iter().any(|c| c.base == "inset-0") && own.iter().any(|c| matches!(c.base, "fixed" | "absolute"));
        let has_control = self.facts.descendants(i).any(is_interactive);
        let (level, message) = if covers {
            (Level::Warn, "Clicking the backdrop needs a keyboard equivalent, such as Escape.")
        } else if has_control {
            (Level::Warn, "Clickable with a mouse only. Fine if a control inside does the same thing.")
        } else {
            (Level::Block, "Cannot be reached or used with a keyboard. Use a button or a link.")
        };
        let d = self.add("static-click", level, e.start, format!("<{} onClick>", e.name), message);
        (d.wcag, d.fix) = (Some("2.1.1 A"), Fix::by(By::Agent));
    }

    fn focus(&mut self, i: usize, e: &Element, own: &[Class<'_>], all: &HashMap<usize, Vec<Class<'_>>>, shown: &Shown) {
        let removes = |c: &&Class<'_>| {
            let outline = matches!(c.base, "outline-none" | "outline-hidden" | "outline-0");
            let ring = matches!(c.base, "ring-0" | "ring-transparent") && c.has_variant(is_focus);
            if e.is_native() { outline } else { ring }
        };
        if !matches!(e.name.as_str(), "button" | "a" | "input" | "textarea" | "select" | "Button" | "Input" | "Textarea" | "Link") {
            return;
        }
        if matches!(&e.attr("tabIndex").map(|a| &a.value), Some(AttrValue::Number(n)) if *n < 0.0) || matches!(e.text("type"), Some("hidden")) {
            return;
        }
        let Some(cause) = own.iter().find(removes) else { return };
        // The global style survives, unless this element removes its shadow as well.
        if self.context.global_focus && !own.iter().any(|c| c.base == "shadow-none") {
            return;
        }
        // Keyboard focus tracked in code, such as `focused ? "bg-…" : ""`.
        if matches!(&e.attr("className").map(|a| &a.value), Some(AttrValue::Code(c)) if c.contains("ocused")) {
            return;
        }
        let tailwind = self.context.tailwind;
        let shows = |all: &[Class<'_>]| all.iter().any(|c| is_for_focus(c) && !is_kept_away(c, all, tailwind));
        if shows(own) || shown.own.contains(&i) || shown.within.contains(&i) {
            return;
        }
        // A wrapper often draws the ring with `focus-within`.
        let mut at = self.facts.elements[i].parent;
        while let Some(p) = at {
            if all.get(&p).is_some_and(|all| shows(all)) || shown.within.contains(&p) {
                return;
            }
            at = self.facts.elements[p].parent;
        }
        let start = self
            .facts
            .texts
            .iter()
            .find(|t| t.element == Some(i) && t.text.contains(cause.full))
            .map_or(e.start, |t| t.start + t.text.find(cause.full).unwrap_or(0));
        // WCAG accepts the blinking caret of a text field as a focus indicator.
        let typed = matches!(e.name.as_str(), "textarea" | "Textarea" | "Input")
            || e.name == "input" && !matches!(e.text("type"), Some("checkbox" | "radio" | "range" | "file" | "color" | "submit" | "button"));
        let (level, message) = if typed {
            (Level::Warn, "Only the text cursor shows focus.")
        } else {
            (Level::Block, "Hides the focus outline and shows nothing in its place.")
        };
        let advice = match own.iter().find(|c| is_for_focus(c)) {
            Some(c) if tailwind >= 4 => format!("Next to `{}`, `{}` also needs a style: add `focus-visible:outline-solid`.", cause.full, c.full),
            Some(c) => format!("Next to `{}`, `{}` also needs a colour.", cause.full, c.full),
            None => "Add a `focus-visible:` style.".to_string(),
        };
        let d = self.add("focus-removed", level, start, cause.full, format!("{message} {advice}"));
        (d.wcag, d.fix) = (Some("2.4.7 AA"), Fix::by(By::Agent));
    }

    fn shown_elsewhere(&self, all: &HashMap<usize, Vec<Class<'_>>>) -> Shown {
        let (elements, tailwind) = (&self.facts.elements, self.context.tailwind);
        let classes = |i: usize| all.get(&i).map_or(&[][..], Vec::as_slice);
        let marks = |i: usize, base: &'static str| classes(i).iter().filter(move |c| c.base == base && c.variants.is_empty()).map(|c| c.modifier);
        let is_within = |state: &str| state.contains("focus-within") || state.starts_with("has-");
        let mut out = Shown::default();
        // A component can know that something in it has focus.
        let mut add = |p: usize, is_within: bool| if is_within || !elements[p].is_native() { out.within.insert(p) } else { out.own.insert(p) };
        // What asks for a `peer` stands behind it, so this goes from the end to the start.
        let mut behind: HashMap<(Option<usize>, Option<&str>), bool> = HashMap::new();
        for (i, e) in elements.iter().enumerate().rev() {
            for is_within in marks(i, "peer").filter_map(|name| behind.get(&(e.parent, name))) {
                add(i, *is_within);
            }
            let around = || std::iter::successors(e.parent, |p| elements[*p].parent);
            let variants = classes(i).iter().filter(|c| is_for_focus(c) && !is_kept_away(c, classes(i), tailwind)).flat_map(|c| &c.variants);
            for (mark, name, state) in variants.filter_map(|v| asked(v)).filter(|(_, _, state)| is_focus(state)) {
                match mark {
                    "peer" => *behind.entry((e.parent, name)).or_default() |= is_within(state),
                    "group" => around().filter(|p| marks(*p, "group").any(|own| own == name)).for_each(|p| _ = add(p, is_within(state))),
                    // `in-focus-visible:` needs no mark on the element around it.
                    _ => around().for_each(|p| _ = add(p, false)),
                }
            }
        }
        out
    }

    /// What only shows when all classes of an element are known. A `cva` has no element, so each of its texts stands on its own.
    fn combined_rules(&mut self) {
        let facts = self.facts;
        let mut groups: BTreeMap<(Option<usize>, usize), Vec<Placed<'_>>> = BTreeMap::new();
        for t in facts.texts.iter().filter(|t| t.place == Place::Class) {
            let own = if t.element.is_some() { 0 } else { t.start };
            groups.entry((t.element, own)).or_default().extend(classes(&t.text).map(|c| (t.start + c.start, c)));
        }
        for all in groups.values() {
            self.out_of_reach(all);
            self.focus_of_a_mistake(all);
        }
    }

    /// A dialog in the middle of the screen grows at both ends, and the page behind it does not scroll.
    fn out_of_reach(&mut self, all: &[Placed<'_>]) {
        let one_of = |names: &[&str]| all.iter().find(|(_, c)| names.contains(&c.full));
        let starts = |parts: &[&str]| all.iter().any(|(_, c)| parts.iter().any(|p| c.base.starts_with(p)));
        let Some((at, top)) = one_of(&["top-1/2", "top-[50%]"]) else { return };
        let centred = one_of(&["-translate-y-1/2", "translate-y-[-50%]", "-translate-y-[50%]", "-translate-1/2"]).is_some();
        // Something small, such as a sign that the page loads, has no width of its own.
        let is_wide = starts(&["w-full", "max-w-", "min-w-", "w-["]);
        let is_limited = starts(&["max-h-", "h-", "size-", "overflow-y-", "overflow-auto", "overflow-scroll"]);
        if one_of(&["fixed"]).is_none() || !centred || !is_wide || is_limited {
            return;
        }
        let message = "When this is taller than the screen, its top and bottom cannot be reached, for example at 400% zoom. Add `max-h-dvh overflow-y-auto`.";
        let d = self.add("reflow", Level::Warn, *at, format!("fixed {}", top.full), message);
        (d.wcag, d.fix) = (Some("1.4.10 AA"), Fix::by(By::Agent));
    }

    /// Tailwind puts `aria-invalid:` after `focus-visible:`, so a field with a mistake can look the same with and without focus.
    fn focus_of_a_mistake(&mut self, all: &[Placed<'_>]) {
        #[derive(PartialEq, Eq, PartialOrd, Ord)]
        enum Shows {
            RingWidth,
            RingColor,
            Border,
            Other,
        }
        let shows = |c: &Class<'_>| {
            let b = c.base;
            let is_size = |rest: &str| rest.is_empty() || rest.starts_with(|c: char| c.is_ascii_digit()) || rest.starts_with('[') && absolute(rest.trim_matches(['[', ']'])).is_some();
            match b.strip_prefix("ring") {
                _ if matches!(b, "outline-none" | "outline-hidden" | "outline-0" | "ring-inset") || b.starts_with("ring-offset") => None,
                Some(rest) if is_size(rest.trim_start_matches('-')) => Some(Shows::RingWidth),
                Some(_) => Some(Shows::RingColor),
                None if b.starts_with("border") => Some(Shows::Border),
                None => ["outline", "bg-", "shadow", "underline", "text-", "scale", "decoration", "opacity"].iter().any(|p| b.starts_with(p)).then_some(Shows::Other),
            }
        };
        let is_wrong = |c: &Class<'_>| c.has_variant(|v| matches!(v, "aria-invalid" | "aria-[invalid=true]"));
        let has_focus = |c: &Class<'_>| c.has_variant(|v| matches!(v, "focus" | "focus-visible"));
        let set: BTreeSet<Shows> = all.iter().filter(|(_, c)| is_wrong(c) && c.variants.len() == 1).filter_map(|(_, c)| shows(c)).collect();
        let Some((at, ring)) = all.iter().find(|(_, c)| is_wrong(c) && c.variants.len() == 1 && shows(c) == Some(Shows::RingWidth)) else { return };
        let focus: Vec<Shows> = all.iter().filter(|(_, c)| has_focus(c)).filter_map(|(_, c)| shows(c)).collect();
        let both = all.iter().any(|(_, c)| has_focus(c) && is_wrong(c));
        if focus.is_empty() || both || focus.iter().any(|f| !set.contains(f)) {
            return;
        }
        let message = "With a mistake in it, this looks the same with and without keyboard focus, because `aria-invalid:` wins from `focus-visible:`. Add a class for both, such as `aria-invalid:focus-visible:ring-ring`.";
        let d = self.add("focus-removed", Level::Warn, *at, ring.full, message);
        (d.wcag, d.fix) = (Some("2.4.7 AA"), Fix::by(By::Agent));
    }

    /// Only certain when both sides are set and nothing adds padding.
    fn target(&mut self, e: &Element, own: &[Class<'_>]) {
        if !matches!(e.name.as_str(), "button" | "Button" | "IconButton") {
            return;
        }
        let px = |prefix: &str| {
            own.iter().rev().filter(|c| c.variants.is_empty()).find_map(|c| {
                let v = c.base.strip_prefix(prefix)?.strip_prefix('-')?;
                v.parse::<f64>().ok().map(|n| n * 4.0).or_else(|| absolute(v.strip_prefix('[')?.strip_suffix(']')?).map(|a| a.0))
            })
        };
        let (h, w) = (px("size").or_else(|| px("h")), px("size").or_else(|| px("w")));
        let grows = own.iter().any(|c| c.base.starts_with("min-") || c.base.starts_with("after:") || c.has_variant(|v| v == "after" || v == "before"));
        if let (Some(h), Some(w)) = (h, w)
            && h.min(w) < 24.0
            && !grows
        {
            let d = self.add("target-size", Level::Warn, e.start, format!("<{}> {w:.0}×{h:.0} px", e.name), "Smaller than 24 by 24 px. Only allowed with enough space around it.");
            (d.wcag, d.fix) = (Some("2.5.8 AA"), Fix::by(By::Agent));
        }
    }
}

/// Where a class starts in the file, and the class.
type Placed<'a> = (usize, Class<'a>);

/// Another class with everything around it: `hover:!-mt-[1rem]` with `mt-4` gives `hover:!-mt-4`.
fn rewrite(c: &Class<'_>, class: &str) -> String {
    let at = c.base.as_ptr() as usize - c.full.as_ptr() as usize;
    format!("{}{class}{}", &c.full[..at], &c.full[at + c.base.len()..])
}

/// The same with the opposite sign: `mt-[-1rem]` with `mt-4` gives `-mt-4`.
fn negate(c: &Class<'_>, class: &str) -> String {
    let at = c.base.as_ptr() as usize - c.full.as_ptr() as usize;
    match c.full[..at].strip_suffix('-') {
        Some(before) => format!("{before}{class}{}", &c.full[at + c.base.len()..]),
        None => rewrite(c, &format!("-{class}")),
    }
}

struct Lines(Vec<usize>);

impl Lines {
    fn new(src: &str) -> Self {
        Self(std::iter::once(0).chain(src.match_indices('\n').map(|(i, _)| i + 1)).collect())
    }

    fn at(&self, offset: usize) -> (usize, usize) {
        let line = self.0.partition_point(|s| *s <= offset);
        (line, offset - self.0[line - 1] + 1)
    }
}

pub fn position(src: &str, offset: usize) -> (usize, usize) {
    Lines::new(src).at(offset)
}

struct Allow {
    rules: Vec<String>,
    reason: bool,
    line: usize,
    applies_to: usize,
    start: usize,
}

fn allows(src: &str, comments: &[Comment], lines: &Lines) -> Vec<Allow> {
    let rows: Vec<&str> = src.lines().collect();
    comments.iter().filter_map(|c| {
        let body = c.text.trim_start_matches('*').trim().strip_prefix("trueline-allow")?;
        let (rules, reason) = body.split_once(':').unwrap_or((body, ""));
        let line = lines.at(c.start).0;
        // The next line that is not blank and not only a comment.
        let end = lines.at(c.end.saturating_sub(1)).0;
        let applies_to = (end..rows.len())
            .find(|i| {
                let r = rows[*i].trim();
                !r.is_empty() && !["//", "/*", "{/*"].iter().any(|c| r.starts_with(c))
            })
            .map_or(end, |i| i + 1);
        Some(Allow {
            rules: rules.split([',', ' ']).map(str::trim).filter(|r| !r.is_empty()).map(str::to_string).collect(),
            reason: reason.trim().len() >= 3,
            line,
            applies_to,
            start: c.start,
        })
    }).collect()
}

#[derive(Debug, Default)]
pub struct FileResult {
    pub findings: Vec<Finding>,
    /// Findings covered by a written exception.
    pub excepted: Vec<Finding>,
}

pub fn check_file(file: &str, src: &str, facts: &Facts, context: &Context) -> FileResult {
    check_with(file, src, facts, context, Vec::new())
}

/// `extra` holds what other rules found in this file. Exceptions in the code apply to it too.
pub(crate) fn check_with(file: &str, src: &str, facts: &Facts, context: &Context, extra: Vec<Draft>) -> FileResult {
    let mut r = Report { file, context, facts, sizes: HashMap::new(), shades: None, out: Vec::new() };
    let illustrations = r.illustrations();
    // What stands on the page is no list of classes, however much it looks like one.
    let is_shown = |attribute: &Option<String>| attribute.as_deref().is_none_or(is_for_people);
    let shown: BTreeSet<usize> = facts.wording.iter().filter(|w| is_shown(&w.attribute)).map(|w| w.start).collect();
    for text in &facts.texts {
        if !shown.contains(&text.start) && context.is_class_list(text) {
            r.class_rules(text);
            r.class_contrast(text);
        }
        r.raw_values(text, &illustrations);
    }
    r.leave_ties();
    r.element_rules();
    r.combined_rules();
    let mut drafts = r.out;
    drafts.extend(extra);
    if let Some(design) = &context.design
        && let Some(component) = design.components.get(file)
    {
        drafts.extend(component::compare(component, design, facts));
    }
    if facts.is_without_stylesheet() {
        // Its classes come from another theme, such as the one in `<Tailwind config={…}>` of an email.
        let is_name = |d: &Draft| matches!(d.rule, "unknown-token" | "private-token") && !d.found.starts_with("--");
        // `ms-4` does nothing in a picture and in some mail programs, and `ml-4` does.
        let is_value = |d: &Draft| d.rule.starts_with("raw-") || matches!(d.rule, "palette-class" | "small-text" | "text-size" | "physical-direction");
        drafts.retain(|d| !is_value(d) && !is_name(d));
    }
    if facts.is_drawing() {
        drafts.retain(|d| d.rule != "image-alt");
    }

    settle(file, src, &facts.comments, drafts)
}

/// Gives every finding its place, and sets those with a written exception apart.
pub(crate) fn settle(file: &str, src: &str, comments: &[Comment], mut drafts: Vec<Draft>) -> FileResult {
    let lines = Lines::new(src);
    let allows = allows(src, comments, &lines);
    let mut out = FileResult::default();
    let known: Vec<&str> = RULES.into_iter().chain(RENDERED).collect();
    for a in &allows {
        let wrong = a.rules.iter().find(|r| !known.contains(&r.as_str()));
        let message = match wrong {
            _ if !a.reason || a.rules.is_empty() => "An exception needs a rule and a reason: `trueline-allow raw-size: matches the printed ticket`.".into(),
            Some(wrong) => format!("There is no rule called `{wrong}`, so this exception does nothing. {}", suggest(wrong, &known)),
            None => continue,
        };
        drafts.push(Draft {
            rule: "exception-reason",
            level: Level::Block,
            start: a.start,
            found: "trueline-allow".into(),
            message,
            wcag: None,
            fix: Fix::by(By::Agent),
            ratio: None,
        });
    }
    for d in drafts {
        let (line, column) = lines.at(d.start);
        let finding = Finding {
            rule: d.rule,
            level: d.level,
            status: Status::New,
            file: file.to_string(),
            line,
            column,
            found: d.found,
            message: d.message,
            wcag: d.wcag,
            fix: d.fix,
            contrast: d.ratio.and_then(Contrast::of),
        };
        let allowed = allows.iter().any(|a| {
            a.reason && (a.line == line || a.applies_to == line) && a.rules.iter().any(|r| r == d.rule)
        });
        if allowed { out.excepted.push(finding) } else { out.findings.push(finding) }
    }
    out.findings.sort_by(|a, b| (a.line, a.column, a.rule).cmp(&(b.line, b.column, b.rule)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source;
    use std::path::Path;

    const CSS: &str = "
@theme inline { --color-primary: var(--primary); --color-ink: var(--shop-ink); --color-success: var(--success); }
:root { --background: #fff; --foreground: #111; --primary: #f97316; --primary-foreground: #fff; --shop-ink: #111; --shop-soft: #555; --success: #166534; }
.dark { --background: #111; --foreground: #eee; }";

    fn run(jsx: &str, change: impl Fn(&mut Context)) -> FileResult {
        run_file(&format!("import {{ Trash }} from 'lucide-react';\nexport const A = () => (<>\n{jsx}\n</>);"), change)
    }

    fn run_file(src: &str, change: impl Fn(&mut Context)) -> FileResult {
        let theme = Theme::parse(CSS);
        let mut context = Context {
            modes: theme.modes(shadcn::is_theme_color),
            theme,
            unseen: BTreeSet::new(),
            variables: ["--shop-ink", "--shop-soft", "--primary"].map(str::to_string).into(),
            set_apart: BTreeSet::new(),
            looked_up: BTreeSet::new(),
            is_part: false,
            variable_prefixes: BTreeSet::new(),
            files: Files::default(),
            tailwind: 4,
            global_focus: false,
            names: None,
            #[cfg(feature = "fs")]
            names3: None,
            design: None,
        };
        change(&mut context);
        let facts = source::read(Path::new("a.tsx"), src);
        assert!(!facts.failed, "did not parse: {src}");
        check_file("a.tsx", src, &facts, &context)
    }

    /// Rules that fired, with `!` for the ones that block.
    fn fired(jsx: &str) -> Vec<String> {
        marks(&run(jsx, |_| {}))
    }

    fn marks(r: &FileResult) -> Vec<String> {
        r.findings.iter().map(|f| format!("{}{}", f.rule, if f.level == Level::Block { "!" } else { "" })).collect()
    }

    /// What one rule says about each of these, as `!` when it blocks, `?` when it warns and nothing when it is quiet. The first
    /// part is what stands above the component.
    fn says(rule: &str, all: &[(&str, &str, &str)]) {
        for (above, jsx, want) in all {
            let r = run_file(&format!("{above}\nexport const A = () => (<>\n{jsx}\n</>);"), |_| {});
            let got: String = r.findings.iter().filter(|f| f.rule == rule).map(|f| if f.level == Level::Block { '!' } else { '?' }).collect();
            assert_eq!(got, *want, "{rule} for {above} {jsx}");
        }
    }

    fn replacement(class: &str) -> Option<(String, By)> {
        let r = run(&format!("<p className=\"{class}\">x</p>"), |_| {});
        r.findings.iter().find_map(|f| f.fix.as_ref().and_then(|x| Some((x.replace.clone()?, x.by))))
    }

    #[test]
    fn follows_the_scale_of_the_project() {
        let with = |css: &str, class: &str| {
            let theme = || Theme::parse(&format!("{CSS}\n{css}"));
            let r = run(&format!("<p className=\"{class}\">x</p>"), |c| {
                c.theme = theme();
                c.modes = c.theme.modes(shadcn::is_theme_color);
            });
            r.findings.iter().find_map(|f| Some((f.rule, f.fix.clone()?.replace?, f.fix.clone()?.by)))
        };
        let same = "@theme inline { --spacing: 0.25rem; }";
        assert_eq!(with(same, "p-[1rem]"), Some(("raw-size", "p-4".into(), By::Trueline)));
        assert_eq!(with("@theme inline { --spacing: 0.3rem; }", "p-[1rem]"), Some(("raw-size", "p-4".into(), By::Agent)));
        // Tailwind's own text sizes are fine until the project has text styles.
        assert_eq!(with(same, "text-sm"), None);
        let styles = "@theme inline { --text-body-sm: 0.875rem; }";
        assert_eq!(with(styles, "hover:text-sm"), Some(("text-size", "hover:text-body-sm".into(), By::Agent)));
        assert_eq!(with(styles, "text-xl"), None);
        assert_eq!(with(styles, "text-[14px]"), Some(("raw-size", "text-body-sm".into(), By::Agent)));
        // Here `text-sm` is a size of the project. It is not Tailwind's any more, and it is not 14px either.
        let own = "@theme { --text-sm: 0.75rem; }";
        assert_eq!(with(&format!("{own} {styles}"), "text-sm"), None);
        assert_eq!(with(&format!("{own} {styles}"), "text-[14px]"), Some(("raw-size", "text-body-sm".into(), By::Agent)));
        assert_eq!(with(&format!("{own} {styles}"), "text-[12px]"), Some(("raw-size", "text-sm".into(), By::Agent)));
        assert_eq!(with(own, "text-[14px]"), None);
        // A size that Tailwind does not have, and a text style that has the size of another one.
        assert_eq!(with("@theme { --text-lead: 1.375rem; }", "text-[22px]"), Some(("raw-size", "text-lead".into(), By::Agent)));
        let larger = "@theme { --text-body-sm: 1rem; --text-body-md: var(--lead); } :root { --lead: 18px }";
        assert_eq!(with(larger, "text-[16px]"), Some(("raw-size", "text-body-sm".into(), By::Agent)));
        assert_eq!(with(larger, "text-[14px]"), Some(("raw-size", "text-body-sm".into(), By::Agent)), "the closest one");
        assert_eq!(with(larger, "text-[18px]"), Some(("raw-size", "text-body-md".into(), By::Agent)));
        // Corners and letter spacing have few names, so the closest one is worth saying.
        let few = "@theme { --radius-card: 0.8rem; --radius-control: calc(var(--r) - 0.5px); --radius-full: 9999px; --tracking-caps: 0.08em; } :root { --r: 7.5px }";
        assert_eq!(with(few, "rounded-t-[12.8px]"), Some(("raw-size", "rounded-t-card".into(), By::Agent)));
        assert_eq!(with(few, "rounded-[7px]"), Some(("raw-size", "rounded-control".into(), By::Agent)));
        assert_eq!(with(few, "rounded-[2px]"), Some(("raw-size", "rounded-xs".into(), By::Agent)));
        assert_eq!(with(few, "tracking-[0.08em]"), Some(("raw-size", "tracking-caps".into(), By::Agent)));
        let says = |class: &str| {
            let r = run(&format!("<p className=\"{class}\">x</p>"), |c| {
                c.theme = Theme::parse(&format!("{CSS}\n{few}"));
                c.modes = c.theme.modes(shadcn::is_theme_color);
            });
            r.findings[0].message.clone()
        };
        assert_eq!(says("p-[1rem]"), "`1rem` has a name on the scale: `p-4`.");
        assert_eq!(says("sm:-mt-[1rem]"), "`1rem` has a name on the scale: `-mt-4`.");
        assert_eq!(says("mt-[-1rem]"), "`-1rem` has a name on the scale: `-mt-4`.");
        assert_eq!(says("tracking-[0.08em]"), "`0.08em` has a name on the scale: `tracking-caps`.");
        assert_eq!(says("rounded-[7.2px]"), "`7.2px` is not on the scale. Use a size token. The closest is `rounded-control` with 7px.");
        assert_eq!(says("tracking-[0.07em]"), "`0.07em` is not on the scale. Use a size token. The closest is `tracking-caps` with 0.08em.");
        assert_eq!(says("tracking-[0.35em]"), "`0.35em` is not on the scale. Use a size token.");
        assert_eq!(says("p-[7.3px]"), "`7.3px` is not on the scale. Use a size token.");
    }

    /// An app that had its look already has the sizes of its own titles in the text styles, so their names say little about them.
    #[test]
    fn large_text_gets_the_style_that_is_closest_in_size() {
        let with = |styles: &str, class: &str| {
            let r = run(&format!("<h1 className=\"{class}\">x</h1>"), |c| {
                c.theme = Theme::parse(&format!("{CSS}\n@theme inline {{ {styles} }}"));
                c.modes = c.theme.modes(shadcn::is_theme_color);
            });
            let f = r.findings.into_iter().next().unwrap();
            let size = f.message.split(". ").find(|s| s.starts_with("`text-")).unwrap_or_default().to_string();
            (f.fix.unwrap().replace.unwrap(), size)
        };
        let own = "--text-body-lg: 1.125rem; --text-heading-md: 0.875rem; --text-title-md: 1.125rem; --text-title-lg: 1.25rem;
--text-display-md: clamp(2.25rem, 1.957rem + 1.304vw, 3rem); --text-display-lg: clamp(2.75rem, 2.0652rem + 3.0435vw, 4.5rem);";
        let usual = own.replace("0.875rem", "1.125rem").replace("--text-title-md: 1.125rem; --text-title-lg: 1.25rem", "--text-title-md: 1.5rem; --text-title-lg: 1.875rem");
        for (styles, class, style, size) in [
            (own, "text-xl", "text-title-lg", ""), (own, "text-2xl", "text-title-lg", "`text-title-lg` has 20px here, and this has 24px."),
            (own, "md:text-5xl", "md:text-display-md", "`text-display-md` has 36px to 48px here, and this has 48px."),
            (own, "text-lg", "text-body-lg", ""),
            (&usual, "text-xl", "text-heading-md", "`text-heading-md` has 18px here, and this has 20px."),
            (&usual, "text-2xl", "text-title-md", ""), (&usual, "text-3xl", "text-title-lg", ""),
            (&usual, "text-4xl", "text-title-lg", "`text-title-lg` has 30px here, and this has 36px."),
            // A size that is written out gets the same words. One in em depends on the text around it.
            (own, "text-[20px]", "text-title-lg", ""), (own, "text-[1.5rem]", "text-title-lg", "`text-title-lg` has 20px here, and this has 24px."),
            (own, "text-[1.5em]", "text-title-lg", ""),
        ] {
            assert_eq!(with(styles, class), (style.to_string(), size.to_string()), "{class} with {styles}");
        }
    }

    #[test]
    fn a_size_with_a_weight_gets_the_style_that_has_both() {
        let styles = "--text-body-sm: 0.875rem; --text-body-sm--font-weight: 400; --text-label-md: 0.875rem; --text-label-md--font-weight: 500;
--text-label-lg: 1rem; --text-label-lg--font-weight: 500; --text-heading-md: 1.125rem; --text-heading-md--font-weight: 600; --text-body-lg: 1.125rem; --text-body-lg--font-weight: 400;";
        let with = |classes: &str| {
            fixes(classes, |c| {
                c.theme = Theme::parse(&format!("{CSS}\n@theme inline {{ {styles} }}"));
                c.modes = c.theme.modes(shadcn::is_theme_color);
            })
        };
        for (classes, style) in [
            ("text-sm", "text-body-sm?"), ("text-sm font-medium", "text-label-md?"), ("font-medium text-base", "text-label-lg?"), ("text-lg font-semibold", "text-body-lg?"),
            // Nothing here is small and bold, and a weight for another width says nothing about this one.
            ("text-sm font-bold", "text-body-sm?"), ("text-sm md:font-medium", "text-body-sm?"), ("md:text-sm md:font-medium", "md:text-label-md?"),
        ] {
            assert_eq!(with(classes), [style], "{classes}");
        }
        // The style of a title is for titles.
        for (element, style) in [("h3", "text-heading-md"), ("CardTitle", "text-heading-md"), ("span", "text-body-lg"), ("button", "text-body-lg")] {
            let found = run(&format!("<{element} className='text-lg font-semibold'>x</{element}>"), |c| {
                c.theme = Theme::parse(&format!("{CSS}\n@theme inline {{ {styles} }}"));
                c.modes = c.theme.modes(shadcn::is_theme_color);
            });
            let fixes: Vec<_> = found.findings.iter().filter(|f| f.rule == "text-size").filter_map(|f| f.fix.as_ref()?.replace.clone()).collect();
            assert_eq!(fixes, [style], "{element}");
        }
    }

    #[test]
    fn one_style_takes_the_place_of_two_sizes() {
        let styles = "--text-title-md: clamp(1.875rem, 1.6rem + 1vw, 2.25rem); --text-title-md--font-weight: 700; --text-title-lg: clamp(2.25rem, 1.663rem + 2.6087vw, 3.75rem); --text-title-lg--font-weight: 900;";
        let found = |classes: &str, styles: &str| -> Vec<(String, Option<String>)> {
            let of = run(&format!("<h1 className='{classes}'>x</h1>"), |c| {
                c.theme = Theme::parse(&format!("{CSS}\n@theme inline {{ {styles} }}"));
                c.modes = c.theme.modes(shadcn::is_theme_color);
            });
            of.findings.into_iter().filter(|f| f.rule == "text-size").map(|f| (f.found, f.fix.and_then(|fix| fix.replace))).collect()
        };
        let one = |found: &str, style: &str| vec![(found.to_string(), Some(style.to_string()))];
        assert_eq!(found("text-4xl font-black sm:text-6xl", styles), one("text-4xl", "text-title-lg"));
        assert_eq!(found("!text-4xl font-black sm:!text-6xl", styles), one("!text-4xl", "!text-title-lg"));
        assert_eq!(found("text-4xl sm:text-5xl lg:text-6xl", styles), one("text-4xl", "text-title-lg"));
        assert_eq!(found("text-3xl md:text-4xl", styles), one("text-3xl", "text-title-md"));
        // No style goes that far, and a size for the dark theme says nothing about the width.
        for classes in ["text-4xl sm:text-9xl", "text-4xl dark:text-6xl"] {
            assert_eq!(found(classes, styles)[0], one("text-4xl", "text-title-md")[0], "{classes}");
        }
        let own = found("text-4xl sm:text-6xl", &format!("{styles} --text-4xl: 2.5rem;"));
        assert!(own.iter().all(|(found, _)| found == "sm:text-6xl"), "the other one is a size of this app: {own:?}");
    }

    #[test]
    fn gray_text_gets_the_name_that_it_looks_like() {
        let css = "@theme inline { --color-foreground: var(--foreground); --color-muted-foreground: var(--soft); }
:root { --background: #fff; --foreground: #111; --soft: #666; } .dark { --background: #111; --foreground: #eee; --soft: #999; }";
        let with = |classes: &str| {
            fixes(classes, |c| {
                c.theme = Theme::parse(css);
                c.modes = c.theme.modes(shadcn::is_theme_color);
            })
        };
        for (class, name) in [
            ("text-gray-500", "text-muted-foreground?"), ("text-zinc-600", "text-muted-foreground?"), ("text-gray-900", "text-foreground?"), ("text-slate-800", "text-foreground?"),
            ("dark:text-gray-400", "dark:text-muted-foreground?"),
        ] {
            assert_eq!(with(class), [name], "{class}");
        }
    }

    /// The replacement for each class in a list, and whether it is certain to look the same.
    fn fixes(classes: &str, change: impl Fn(&mut Context)) -> Vec<String> {
        let show = |f: Fix| format!("{}{}", f.replace.unwrap_or_else(|| "-".into()), if f.by == By::Trueline { "" } else { "?" });
        run(&format!("<p className=\"{classes}\">x</p>"), change).findings.into_iter().filter_map(|f| f.fix).map(show).collect()
    }

    #[test]
    fn a_step_of_the_project_can_have_another_size() {
        let with = |css: &str, classes: &str| {
            fixes(classes, |c| {
                c.theme = Theme::parse(&format!("{CSS}\n{css}"));
                c.modes = c.theme.modes(shadcn::is_theme_color);
            }).join(" ")
        };
        let own = "@theme { --spacing-4: 1.5rem; --spacing-gutter: 1rem; --padding-2: 0.75rem; --inset-3: 1px; --spacing-6: 1.5rem; --spacing-13\\.5: 3rem; }";
        for (class, want) in [
            // The project calls 1rem something else, or has no name for this size.
            ("p-[1rem]", "p-gutter?"), ("-mt-[1rem]", "-mt-gutter?"), ("w-[1rem]", "w-gutter?"), ("p-[0.5rem]", "-?"), ("top-[0.75rem]", "-?"), ("p-[3.375rem]", "-?"),
            // These are as large as in Tailwind itself.
            ("m-[0.5rem]", "m-2"), ("p-[1.25rem]", "p-5"), ("m-[0.75rem]", "m-3"), ("p-[1.5rem]", "p-6"),
        ] {
            assert_eq!(with(own, class), want, "{class}");
        }
        // Another size for a part of the page, in one theme, or for nothing but the names of the project.
        assert_eq!(with("@theme { --spacing-4: 1rem; } .dense { --spacing-4: 0.5rem; }", "p-[1rem]"), "p-4?");
        assert_eq!(with(".dense { --spacing: 0.2rem; }", "p-[1rem]"), "p-4?");
        assert_eq!(with("@theme { --spacing-4: 1rem; } @media (width > 40rem) { :root { --spacing-4: 2rem; } }", "p-[1rem] m-[2rem]"), "p-4? m-8");
        assert_eq!(with("@theme { --spacing-*: initial; --spacing-gap: 2rem; }", "p-[1rem] m-[2rem]"), "-? m-gap?");
        assert_eq!(with("@theme { --spacing: initial; --spacing-gap: 2rem; }", "p-[1rem] m-[2rem]"), "-? m-gap?");
        assert_eq!(with("@theme { --spacing-*: initial; --spacing: 0.25rem; }", "p-[1rem]"), "p-4");
        assert_eq!(with("@theme { --spacing-4: 2rem; --spacing-4: initial; }", "p-[1rem]"), "p-4", "and then it is a step like the others");
        // What nobody read can set it too.
        assert_eq!(fixes("p-[1rem]", |c| c.is_part = true), ["p-4?"]);
        assert_eq!(fixes("p-[1rem]", |c| c.set_apart = ["--spacing".to_string()].into()), ["p-4?"]);
        assert_eq!(fixes("p-[1rem] m-[1rem]", |c| c.names = Some(Names::new([("--padding-4", "2rem")], []))), ["-?", "m-4"]);
    }

    #[test]
    fn no_class_that_the_theme_took_away() {
        let with = |css: &str| {
            fixes("text-[14px] tracking-[0.05em]", |c| {
                c.theme = Theme::parse(&format!("{CSS}\n{css}"));
                c.names = Some(Names::new(c.theme.names(), []));
            }).join(" ")
        };
        assert_eq!(with(""), "text-sm? tracking-wider?");
        assert_eq!(with("@theme { --text-*: initial; --text-lead: 1.5rem; --tracking-wider: initial; }"), "-? -?");
        assert_eq!(with("@theme { --*: initial; }"), "-? -?");
        assert_eq!(with("@theme { --text-*: initial; --text-tiny: 0.875rem; }"), "text-tiny? tracking-wider?");
    }

    #[cfg(feature = "fs")]
    #[test]
    fn a_step_in_a_config_can_have_another_size() {
        let with = |theme: &str, classes: &str| {
            let configs = [crate::config::Config::read(&format!("export default {{ content: [], theme: {theme} }}")).unwrap()];
            fixes(classes, |c| {
                c.tailwind = 3;
                c.names3 = Some(Names3::new(&configs, []));
            }).join(" ")
        };
        let own = "{ extend: { spacing: { 4: '1.5rem', gutter: '1rem' }, padding: { 2: '0.75rem' }, margin: { 6: '1.5rem' } } }";
        for (class, want) in [("p-[1rem]", "p-gutter?"), ("w-[1rem]", "w-gutter?"), ("p-[0.5rem]", "-?"), ("m-[0.5rem]", "m-2"), ("m-[1.5rem]", "m-6"), ("p-[1.25rem]", "p-5")] {
            assert_eq!(with(own, class), want, "{class}");
        }
        assert_eq!(with("{ spacing: { gutter: '1rem', wide: '2rem' } }", "p-[1rem] m-[0.5rem]"), "p-gutter? -?");
        assert_eq!(with("{ extend: { spacing: { ...steps } } }", "p-[1rem]"), "p-4?", "only running the config tells");
        assert_eq!(with("{ extend: { colors: { ink: '#111' } } }", "p-[1rem]"), "p-4");
    }

    #[test]
    fn a_class_reads_its_variable_where_the_theme_says() {
        let with = |css: &str, change: &dyn Fn(&mut Context)| {
            fixes("text-[var(--shop-soft)]", |c| {
                c.theme = Theme::parse(&format!("{CSS}\n{css}"));
                c.modes = c.theme.modes(shadcn::is_theme_color);
                change(c);
            }).join(" ")
        };
        let night = ".night { --shop-soft: #aaa; }";
        // The class has the value itself.
        assert_eq!(with(&format!("@theme inline {{ --color-soft: var(--shop-soft); }} {night}"), &|_| {}), "text-soft");
        // Tailwind reads it once for the page, so a part of the page with another value keeps the one of the page.
        let plain = "@theme { --color-soft: var(--shop-soft); }";
        assert_eq!(with(plain, &|_| {}), "text-soft");
        assert_eq!(with(&format!("{plain} @media (prefers-color-scheme: dark) {{ :root {{ --shop-soft: #aaa; }} }} html.dark {{ --shop-soft: #bbb; }}"), &|_| {}), "text-soft");
        for part in [night, ".dark { --shop-soft: #aaa; }", "body { --shop-soft: #aaa; }", "main { --shop-soft: #aaa; }", ".night { --color-soft: #aaa; }"] {
            assert_eq!(with(&format!("{plain} {part}"), &|_| {}), "text-soft?", "{part}");
        }
        assert_eq!(with(plain, &|c| c.set_apart = ["--color-soft".to_string()].into()), "text-soft?");
        // A class has the value of the page, and the code gives this variable another one.
        let rules = |css: &str| {
            let r = run("<p className='text-[var(--shop-soft)]'>x</p>", |c| {
                c.theme = Theme::parse(&format!("{CSS}\n{css}"));
                c.modes = c.theme.modes(shadcn::is_theme_color);
                c.set_apart = ["--shop-soft".to_string()].into();
            });
            r.findings.iter().map(|f| f.rule).collect::<Vec<_>>()
        };
        for css in [plain, "", "@theme inline { --color-soft: var(--shop-soft); }"] {
            assert_eq!(rules(css), [""; 0], "{css}");
        }
    }

    #[test]
    fn a_class_called_after_its_variable_comes_first() {
        let with = |css: &str, class: &str| {
            fixes(class, |c| {
                c.theme = Theme::parse(&format!("{CSS}\n{css}"));
                c.modes = c.theme.modes(shadcn::is_theme_color);
                c.variables.extend(["--color-moss", "--color-base"].map(String::from));
            }).join(" ")
        };
        // Two names for one colour. The class reads the variable, so it follows wherever that changes.
        let two = "@theme { --color-moss: #0f766e; --color-accent: var(--color-moss); }";
        for more in ["", ".night { --color-moss: #5eead4; }"] {
            assert_eq!(with(&format!("{two} {more}"), "bg-[var(--color-moss)] hover:text-(--color-moss)/50"), "bg-moss hover:text-moss/50", "{more}");
        }
        // Here the class has the value itself, and nobody knows everything that can give the variable another one.
        let inline = "@theme inline { --color-moss: var(--shop-moss); } :root { --shop-moss: #0f766e; }";
        for css in [inline, "@theme inline { --color-moss: #0f766e; }"] {
            assert_eq!(with(css, "bg-[var(--color-moss)]"), "bg-moss?", "{css}");
        }
        // The variable behind it is what the class has.
        assert_eq!(with(&inline.replace("shop-moss", "shop-ink"), "bg-[var(--shop-ink)]"), "bg-ink");
        assert_eq!(with("@theme inline { --color-moss: color-mix(in oklab, var(--shop-ink) 50%, white); }", "bg-[var(--color-moss)]"), "bg-moss?");
        // With `reference` nothing on the page has the variable.
        assert_eq!(with("@theme reference { --color-moss: #0f766e; }", "bg-[var(--color-moss)]"), "bg-moss?");
        // The class would be a size, or a colour where three numbers are.
        assert_eq!(["bg", "text"].map(|prefix| with("@theme { --color-base: #0f766e; }", &format!("{prefix}-[var(--color-base)]"))), ["bg-base", "-?"]);
        assert_eq!(with("@theme { --color-moss: 175 77% 26%; }", "bg-[hsl(var(--color-moss))]"), "bg-moss?");
    }

    #[test]
    fn a_class_that_says_something_else_is_no_replacement() {
        let with = |css: &str, class: &str, private: &[&str]| {
            let css = format!("{CSS}\n{css}");
            fixes(class, |c| {
                c.theme = Theme::parse(&css);
                c.modes = c.theme.modes(shadcn::is_theme_color);
                let names = ["--color-moss", "--color-gr\u{f8}nn", "--color-moss\\.pale", "--color-moss-1\\.5", "--color-_moss", "--color-gray-200", "--color-moss-500"];
                c.variables.extend(names.map(String::from));
                c.names = Some(Names::new(c.theme.names(), [css.as_str()]));
                c.design = (!private.is_empty()).then(|| Design { private: private.iter().map(|name| (name.to_string(), Vec::new())).collect(), ..Design::default() });
            }).join(" ")
        };
        let moss = "@theme { --color-moss: #0f766e; }";
        assert_eq!(with(moss, "bg-[var(--color-moss)] border-(--color-moss)", &[]), "bg-moss border-moss");
        for (more, want) in [
            // Tailwind takes these first.
            ("@theme { --background-color-moss: #fff; }", "-?"), ("@theme { --fill-moss: #fff; }", "bg-moss"),
            ("@theme { --text-color-moss: #fff; --border-color-moss: #fff; }", "bg-moss"),
            // The app has more in a class with this name.
            ("@utility bg-moss { font-weight: 700; }", "-?"), (".bg-moss { background-image: none; }", "-?"), (".text-moss { color: red; }", "bg-moss"),
        ] {
            assert_eq!(with(&format!("{moss} {more}"), "bg-[var(--color-moss)]", &[]), want, "{more}");
        }
        assert_eq!(with(".p-4 { padding: 3px; }", "p-[1rem] m-[1rem]", &[]), "p-4? m-4");
        // Tailwind does not see such a name in the code.
        for (name, want) in [("gr\u{f8}nn", "-?"), ("moss\\.pale", "-?"), ("_moss", "-?"), ("moss-1\\.5", "bg-moss-1.5")] {
            assert_eq!(with(&format!("@theme {{ --color-{name}: #0f766e; }}"), &format!("bg-[var(--color-{name})]"), &[]), want, "{name}");
        }
        // These would be a finding themselves.
        assert_eq!(with("@theme { --color-gray-200: #e4e4e7; }", "bg-[var(--color-gray-200)]", &[]), "-?");
        let steps = "@theme { --color-moss-500: #15803d; }";
        assert_eq!((with(steps, "bg-[var(--color-moss-500)]", &[]), with(steps, "bg-[var(--color-moss-500)]", &["moss-500"])), ("bg-moss-500".into(), "-?".into()));
        assert_eq!((with(steps, "bg-[#15803d]", &[]), with(steps, "bg-[#15803d]", &["moss-500"])), ("bg-moss-500?".into(), "-?".into()));
        // A raw colour gets no name either whose class shows another one.
        for (more, want) in [("", "bg-moss?"), ("@theme { --background-color-moss: #fff; }", "-?"), (".bg-moss { background-image: none; }", "-?")] {
            assert_eq!(with(&format!("@theme {{ --color-moss: #15803d; }} {more}"), "bg-[#15803d]", &[]), want, "{more}");
        }
        assert_eq!(with("@theme { --color-gr\u{f8}nn: #15803d; }", "bg-[#15803d]", &[]), "-?");
        // Of a picture nothing is left in a class for a colour.
        assert_eq!(["image", "color"].map(|kind| with(moss, &format!("bg-({kind}:--color-moss)"), &[])), ["", "bg-moss"]);
    }

    #[test]
    fn a_class_that_a_script_looks_for_keeps_its_name() {
        let fixed = |script: &str| {
            let r = run_file(&format!("export const A = () => <button className='p-[1rem]' onClick={{(e) => {script}}}>x</button>;"), |_| {});
            r.findings.iter().any(|f| f.fix.as_ref().is_some_and(|fix| fix.by == By::Trueline))
        };
        for (script, want) in [
            ("e.currentTarget.classList.remove('p-[1rem]')", false), ("e.currentTarget.classList.toggle('open', on('x'), 'p-[1rem]')", false),
            ("e.currentTarget.className.includes('p-[1rem]')", false), ("e.currentTarget.classList.remove('open')", true),
            ("e.currentTarget.classList.add('open')", true), ("(e.currentTarget?.classList)?.remove('p-[1rem]')", false),
            ("className.split(' ').includes('p-[1rem]')", false),
            ("[...e.currentTarget.classList].some((c) => c === 'p-[1rem]')", false), ("Array.from(e.currentTarget.classList).includes('p-[1rem]')", false),
            ("new Set(e.currentTarget.className.split(' ')).has('p-[1rem]')", false),
            ("[className, 'p-4'].filter(Boolean).includes('p-[1rem]')", true), ("[props.className, 'p-4'].join(' ')", true),
        ] {
            assert_eq!(fixed(script), want, "{script}");
        }
        // Code around a class can have the word `className` in it, and in the name of a function.
        for code in [
            "<p className={classNames('p-[1rem]', on && 'open')}>x</p>", "<div>{(() => { if (on) return <p className='p-[1rem]'>x</p>; return null; })()}</div>",
            "<div>{[{ icon: <i className='p-[1rem]' />, k: 1 }].map((x) => <b key={x.k}>{x.icon}</b>)}</div>",
        ] {
            let of = |looked_up: &[&str]| {
                let r = run_file(&format!("export const A = ({{ on }}) => {code};"), |c| c.looked_up = looked_up.iter().map(|s| s.to_string()).collect());
                r.findings.iter().find(|f| f.rule == "raw-size").and_then(|f| Some(f.fix.as_ref()?.by))
            };
            // Another file can look for it too.
            assert_eq!((of(&[]), of(&["p-[1rem]"])), (Some(By::Trueline), Some(By::Agent)), "{code}");
        }
    }

    #[test]
    fn a_variable_that_the_code_sets_has_no_known_colour() {
        let of = |set: &[&str]| {
            let r = run("<p className='bg-[var(--shop-soft)] text-(--shop-ink)'>x</p>", |c| {
                c.theme = Theme::parse(&CSS.replace("--shop-soft: #555", "--shop-soft: #333"));
                c.modes = c.theme.modes(shadcn::is_theme_color);
                c.set_apart = set.iter().map(|name| name.to_string()).collect();
            });
            r.findings.iter().any(|f| f.rule == "contrast-text")
        };
        assert!(of(&[]));
        assert!(!of(&["--shop-soft"]) && !of(&["--shop-ink"]));
        // Tailwind makes a space of `_`, and not in the name of a variable.
        let r = run("<p className='bg-[var(--shop_soft)] text-[rgb(0_0_0)]'>x</p>", |c| {
            c.theme = Theme::parse(&CSS.replace("--shop-soft: #555", "--shop_soft: #333"));
            c.modes = c.theme.modes(shadcn::is_theme_color);
        });
        assert!(r.findings.iter().any(|f| f.rule == "contrast-text"));
    }

    #[test]
    fn a_colour_of_tailwind_that_the_app_has_itself() {
        let fixes = |classes: &str, tailwind: u32, css: &str| {
            let found = run(&format!("<p className='{classes}'>x</p>"), |c| {
                c.theme = Theme::parse(&format!("{CSS}\n{css}"));
                c.modes = c.theme.modes(shadcn::is_theme_color);
                c.tailwind = tailwind;
            });
            let is_colour = |f: &&Finding| matches!(f.rule, "palette-class" | "raw-color");
            found.findings.iter().filter(is_colour).map(|f| (f.fix.as_ref().and_then(|fix| fix.replace.clone()).unwrap_or_default(), f.message.clone())).collect::<Vec<_>>()
        };
        let first = |classes: &str, tailwind: u32, css: &str| fixes(classes, tailwind, css).remove(0);
        // The main button of this app is `orange-500` of Tailwind 3.
        assert_eq!(first("bg-orange-500", 3, "").0, "bg-primary");
        assert_eq!(first("bg-[#f97316]", 3, "").0, "bg-primary");
        assert_eq!(first("md:border-[#F97316]", 4, "").0, "md:border-primary");
        assert!(first("bg-[#f97317]", 3, "").1.contains("Use a colour token."));
        let (name, words) = first("text-orange-500", 3, "");
        assert!(name.is_empty() && words.contains("`primary` has the same colour here, but as text it is too faint on the page."), "{words}");
        // The one of Tailwind 4 is only close to it.
        let (name, words) = first("bg-orange-500", 4, "");
        assert!(name.is_empty() && words.contains("This app has its own orange, and `primary` is the closest."), "{words}");
        // A tint of it is something else, in both directions.
        assert!(first("bg-[rgb(249_115_22/0.1)]", 3, "").1.contains("Use a colour token."));
        let tint = CSS.replace("--primary: #f97316;", "--primary: rgb(249 115 22 / 0.1);");
        let r = run("<p className='bg-orange-500'>x</p>", |c| {
            c.theme = Theme::parse(&tint);
            c.modes = c.theme.modes(shadcn::is_theme_color);
            c.tailwind = 3;
        });
        assert!(r.findings.iter().all(|f| !f.message.contains("the same colour")), "{:?}", r.findings);
        // At night it is not, unless nobody sees that, or the class is for the day only.
        let night = ".dark { --primary: #fdba74; }";
        for (class, words) in [("bg-orange-500", "`primary` has the same colour in light mode."), ("bg-[#f97316]", "`primary` has the same colour in light mode."), ("dark:bg-[#fdba74]", "`primary` has the same colour here.")] {
            assert!(first(class, 3, night).1.contains(words), "{class}: {}", first(class, 3, night).1);
        }
        // Under the pointer it is another one, when the theme has that.
        let hover = "@theme inline { --color-primary-hover: var(--primary-hover); --color-primary-pressed: var(--primary-pressed); } :root { --primary-hover: #dd5f0a; --primary-pressed: #b94d05; }";
        let both = fixes("bg-orange-500 hover:bg-orange-600 active:bg-orange-700", 3, hover);
        assert_eq!(both.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["bg-primary", "hover:bg-primary-hover", "active:bg-primary-pressed"]);
        assert_eq!(first("hover:bg-orange-600", 3, "").0, "");
        // A status stays one, and says that it is not the button.
        let warning = "@theme { --color-warning: #facc15; --color-warning-foreground: #111; }";
        let (name, words) = first("bg-orange-500", 3, warning);
        assert!(name == "bg-primary" && words.ends_with("Use the `warning` token only if that is what it means."), "{words}");
        assert_eq!(first("bg-yellow-400", 3, warning).0, "bg-warning");
    }

    #[test]
    fn the_names_of_this_design_come_first() {
        let css = ":root { --ui-border: #ccc; --ui-foreground: #222; --ui-muted-foreground: #555; --ui-background: #000; --muted-foreground: #777; --border: #eee; }
@theme inline { --color-ui-border: var(--ui-border); --color-ui-foreground: var(--ui-foreground); --color-ui-muted-foreground: var(--ui-muted-foreground);
--color-border: var(--border); --color-foreground: var(--foreground); --color-muted-foreground: var(--muted-foreground); }";
        let with = |classes: &str, css: &str| {
            fixes(classes, |c| {
                c.theme = Theme::parse(&format!("{CSS}\n{css}"));
                c.modes = c.theme.modes(shadcn::is_theme_color).into_iter().take(1).collect();
            })
        };
        for (class, usual, own) in [
            ("border-gray-200", "border-border?", "border-ui-border?"), ("text-gray-900", "text-foreground?", "text-ui-foreground?"),
            ("text-gray-500", "text-muted-foreground?", "text-ui-muted-foreground?"),
        ] {
            assert_eq!(with(class, css), [own], "{class}");
            assert_eq!(with(class, &css.replace("--color-ui-", "--color-other-")), [usual], "{class}");
        }
        // The page has such a name too, and it is dark in this app. Green text can be read there, and not on white.
        let dark = "@theme inline { --color-ui-background: var(--ui-background); } @theme { --color-success: #4ade80; }";
        assert_eq!(with("text-green-500", &css.replace("--ui-background: #000;", "")), ["text-success?"]);
        assert_eq!(with("text-green-500", &format!("{css} {dark}")), ["text-success?"]);
        assert_eq!(with("text-green-500", "@theme { --color-success: #4ade80; }"), ["-?"]);
    }

    #[test]
    fn tailwind_3_has_colours_of_its_own() {
        let ratio = |classes: &str, tailwind: u32| {
            let r = run(&format!("<p className='{classes}'>x</p>"), |c| c.tailwind = tailwind);
            let words = r.findings.into_iter().find(|f| f.rule == "contrast-text").map(|f| f.message).unwrap_or_default();
            words.split_once(" is ").and_then(|(_, rest)| rest.split_once(":1")).map(|(ratio, _)| ratio.to_string()).unwrap_or_default()
        };
        assert_eq!([3, 4].map(|v| ratio("bg-orange-500 text-white", v)), ["2.80", "2.89"]);
        assert_eq!([3, 4].map(|v| ratio("bg-black text-gray-700", v).is_empty()), [false; 2]);
        // This one is a little paler there, and just too faint.
        assert_eq!([3, 4].map(|v| ratio("bg-white text-indigo-500", v)), ["4.46", ""]);
        for name in ["white", "black", "slate-50", "rose-950"] {
            assert!([3, 4].iter().all(|v| palette_of(*v).contains_key(name)), "{name}");
        }
        let names = |v: u32| palette_of(v).keys().cloned().collect::<BTreeSet<_>>();
        assert!(names(3).is_subset(&names(4)), "{:?}", names(3).difference(&names(4)).collect::<Vec<_>>());
    }

    #[test]
    fn a_name_with_a_dot() {
        let theme = |c: &mut Context| {
            c.theme = Theme::parse(&format!("{CSS}\n@theme inline {{ --color-brand-0\\.5: #fed7aa; --color-brand-1_5: var(--my_color); }} :root {{ --my_color: #fff; }}"));
            c.modes = c.theme.modes(shadcn::is_theme_color);
            c.variables.insert("--my_color".into());
            c.names = Some(Names::new(c.theme.utilities.iter().map(|(k, v)| (k.as_str(), v.as_str())), []));
        };
        assert_eq!(fixes("text-ink bg-brand-0.5 border-brand-1.5", theme), [""; 0]);
        assert_eq!(fixes("bg-brand-0.6", theme), ["bg-brand-0.5?"]);
        let measured = run("<p className='bg-brand-0.5 text-white'>x</p>", theme);
        assert!(measured.findings.iter().any(|f| f.rule == "contrast-text"), "the colour behind it is known");
        assert!(run("<p className='w-[var(--my_color)]'>x</p>", theme).findings.is_empty(), "an underscore belongs to the name");
    }

    #[test]
    fn a_status_colour_that_can_be_read() {
        let statuses = |names: &[&str]| -> String {
            let of = |n: &&str| format!("--color-{n}: #111; ");
            format!("{CSS}\n@theme {{ {} }}", names.iter().map(of).collect::<String>())
        };
        let all = statuses(&["destructive", "destructive-hover", "danger", "danger-foreground", "danger-subtle", "danger-subtle-foreground", "danger-border",
            "warning", "warning-subtle", "warning-subtle-foreground"]);
        let suggested = |css: &str, jsx: &str| {
            let r = run(jsx, |c| {
                c.theme = Theme::parse(css);
                c.modes = c.theme.modes(shadcn::is_theme_color);
            });
            let of = |f: Finding| (f.rule == "palette-class").then(|| f.fix.unwrap().replace.unwrap_or_default());
            r.findings.into_iter().filter_map(of).collect::<Vec<_>>().join(" ")
        };
        let p = |class: &str| suggested(&all, &format!("<p className=\"{class}\">x</p>"));
        for (class, want) in [
            ("text-red-600", "text-danger-subtle-foreground"), ("dark:text-red-200", "dark:text-danger-subtle-foreground"), ("text-red-50", "text-danger-foreground"),
            ("bg-red-50", "bg-danger-subtle"), ("dark:bg-red-950", "dark:bg-danger-subtle"), ("bg-red-500/10", "bg-danger-subtle"), ("bg-red-500", "bg-danger"),
            ("border-s-red-300", "border-s-danger-border"), ("ring-amber-500", "ring-warning"), ("fill-red-500", "fill-danger"),
            // The page shows through a light one, and a background goes with the text on it.
            ("bg-red-300/40", "bg-danger-subtle"), ("bg-red-500/40", "bg-danger"), ("bg-red-300 text-red-900", "bg-danger-subtle text-danger-subtle-foreground"),
            ("bg-red-500/40 text-red-700", "bg-danger-subtle text-danger-subtle-foreground"), ("bg-red-500 text-red-50", "bg-danger text-danger-foreground"),
            ("dark:bg-red-800 dark:text-red-200", "dark:bg-danger-subtle dark:text-danger-subtle-foreground"),
        ] {
            assert_eq!(p(class), want, "{class}");
        }
        // A button that deletes something has colours of its own.
        assert_eq!(suggested(&all, "<button className='bg-red-600 hover:bg-red-700'>x</button>"), "bg-destructive hover:bg-destructive-hover");
        assert_eq!(suggested(&all, "<button className='bg-amber-500'>x</button>"), "bg-warning");
        // A theme from shadcn only has one name for it. As text that one is often too faint.
        let shadcn = |red: &str| format!("{CSS}\n@theme inline {{ --color-destructive: var(--destructive); }} :root {{ --destructive: {red}; }}");
        assert_eq!(suggested(&shadcn("#b91c1c"), "<p className='text-red-600'>x</p>"), "");
        assert_eq!(suggested(&shadcn("#b91c1c"), "<p className='bg-red-600'>x</p>"), "bg-destructive");
        assert_eq!(suggested(&shadcn("#b91c1c"), "<p className='bg-red-300/40'>x</p>"), "bg-destructive/10");
        let both = format!("{} .dark {{ --destructive: #fca5a5; }}", shadcn("#b91c1c"));
        assert_eq!(suggested(&both, "<p className='text-red-600'>x</p>"), "text-destructive");
        assert_eq!(suggested(&shadcn("#fca5a5"), "<p className='text-red-600 dark:text-red-300'>x</p>"), " dark:text-destructive");
    }

    #[test]
    fn every_rule_is_on_the_list() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for file in std::fs::read_dir(folder).unwrap().flatten() {
            let text = std::fs::read_to_string(file.path()).unwrap();
            for part in text.split("\", Level::").take(text.matches("\", Level::").count()) {
                let name = part.rsplit('"').next().unwrap();
                assert!(name == "\\" || crate::finding::RULES.contains(&name), "{name} is missing in finding.rs");
            }
        }
        assert!(crate::finding::RULES.is_sorted());
    }

    /// Everything in here is correct code. A finding is a false alarm.
    #[test]
    fn stays_quiet_about_correct_code() {
        for jsx in [
            "<p className='bg-primary/10 text-ink p-4 rounded-lg'>x</p>",
            "<p className='w-[calc(100%-2rem)] h-[40vh] w-[50%] grid-cols-[1fr_auto]'>x</p>",
            "<p className='w-[var(--radix-select-trigger-width)]'>x</p>",
            "<p className='text-[var(--missing,#fff)]'>x</p>",
            "<div className='absolute inset-0 bg-black/50' />",
            "<a href='#abc' id='#fff'>x</a>",
            "<button aria-label='Delete'><Trash /></button>",
            "<button><Trash /> Delete</button>",
            "<button><Trash /><span className='sr-only'>Delete</span></button>",
            "<IconButton label='Undo'><Trash /></IconButton>",
            "<Button {...props}><Trash /></Button>",
            "<label>Name <input /></label>",
            "<FieldLabel>Accept <Checkbox /></FieldLabel>",
            "<><Label htmlFor='n'>Name</Label><Input id='n' /></>",
            "<Input id={id} />",
            "<FormControl><Input /></FormControl>",
            "<input type='hidden' />",
            "<input type='file' className='sr-only' />",
            "<Field label='Name'><Input /></Field>",
            "<div role='option' tabIndex={-1} onClick={pick}>x</div>",
            "<div onClick={(e) => e.stopPropagation()}>x</div>",
            "<div role='button' tabIndex={0} onKeyDown={k} onClick={go}>x</div>",
            "<img src='a' alt='' />",
            "<button className='outline-none focus-visible:ring-2'>x</button>",
            "<div className='focus-within:ring-2'><select aria-label='a' className='outline-none' /></div>",
            "<button className={`outline-none ${focused ? 'bg-muted' : ''}`}>x</button>",
            "<div tabIndex={0}>x</div>",
            "<span className='bg-primary' />",
            "<span className='bg-primary text-white'><AcmeLogo className='size-5' /></span>",
            "<button><AcmeLogo className='size-5' /></button>",
        ] {
            let blocking: Vec<_> = fired(jsx).into_iter().filter(|r| r.ends_with('!')).collect();
            assert!(blocking.is_empty(), "{jsx} gave {blocking:?}");
        }
    }

    #[test]
    fn finds_what_it_should() {
        for (jsx, rule) in [
            ("<p className='text-emerald-500'>x</p>", "palette-class!"),
            ("<p className={on ? 'bg-red-50' : ''}>x</p>", "palette-class!"),
            ("<p className='text-white'>x</p>", "palette-class"),
            ("<p className='w-[37px]'>x</p>", "raw-size!"),
            ("<p className='leading-[0.98]'>x</p>", "raw-size!"),
            ("<p className='text-[10px]'>x</p>", "small-text"),
            ("<p className='font-extralight text-4xl'>x</p>", "thin-text"),
            ("<p className='font-light'>x</p>", "thin-text"),
            ("<p className='text-sm font-light'>x</p>", "thin-text"),
            ("<p className='bg-[#fff]'>x</p>", "raw-color!"),
            ("<p className='shadow-[0_1px_2px_rgba(0,0,0,0.1)]'>x</p>", "raw-color!"),
            ("<p style={{ color: '#fff' }}>x</p>", "raw-color!"),
            ("<path fill='#ff0000' />", "raw-color!"),
            ("<Swatch color='#ff0000' />", "raw-color"),
            ("<p className='text-[var(--shop-soft)]'>x</p>", "token-syntax"),
            ("<p className='text-[var(--nope)]'>x</p>", "unknown-token!"),
            ("<p className={`bg-${color}-500`}>x</p>", "dynamic-class"),
            ("<p className='ml-4'>x</p>", "physical-direction"),
            ("<img src='a' />", "image-alt!"),
            ("<button><Trash /></button>", "control-name!"),
            ("<input placeholder='Name' />", "field-label!"),
            ("<div><Label>Name</Label><Input /></div>", "field-label!"),
            ("<Input id='n' />", "field-label"),
            ("<div onClick={go}>x</div>", "static-click!"),
            ("<div onClick={go}><button>x</button></div>", "static-click"),
            ("<div className='fixed inset-0' onClick={close} />", "static-click"),
            ("<button className='outline-none'>x</button>", "focus-removed!"),
            ("<input aria-label='a' className='outline-none' />", "focus-removed"),
            ("<SelectTrigger><SelectValue /></SelectTrigger>", "field-label!"),
            ("<div><Label>Paid</Label><Switch checked={on} /></div>", "field-label!"),
            ("<SettingRow title='Paid'><Switch checked={on} /></SettingRow>", "field-label"),
            ("<Checkbox checked={on} className='focus-visible:ring-3 focus-visible:ring-ring/50 aria-invalid:ring-3 aria-invalid:ring-destructive/20' aria-label='a' />", "focus-removed"),
            ("<Popup className={cn('fixed top-1/2 left-1/2 w-full max-w-lg', '-translate-x-1/2 -translate-y-1/2', className)} />", "reflow"),
            ("<div tabIndex={2}>x</div>", "tab-order!"),
            ("<button className='size-4'>x</button>", "target-size"),
            ("<p className='bg-emerald-600 text-white'>x</p>", "contrast-text!"),
            ("<button className='bg-emerald-500 text-white' aria-label='a'><Trash /></button>", "contrast-ui!"),
            ("<span className='bg-emerald-500 text-white'><Trash /></span>", "contrast-ui"),
        ] {
            let got = fired(jsx);
            assert!(got.iter().any(|r| r == rule), "{jsx} should give {rule}, gave {got:?}");
        }
    }

    #[test]
    fn an_image_needs_alt_and_a_drawing_does_not() {
        says("image-alt", &[
            ("import { Image } from 'lucide-react';", "<Image />", ""),
            ("import { Image } from 'react-konva';", "<Image image={a} />", ""),
            ("import { Image } from '@react-pdf/renderer';", "<Image src='a' />", ""),
            ("import { Image } from '@acme/icons-react';", "<Image />", ""),
            ("import { Image } from './AppIcons';", "<Image />", ""),
            ("import { ImageResponse } from 'next/og';", "<img src='a' />", ""),
            ("import Image from 'next/image';", "<Image src='a' />", "!"),
            ("import { Image } from '@unpic/react';", "<Image src='a' />", "!"),
            ("import { Image } from '@/lexicon/image';", "<Image src='a' />", "!"),
            ("", "<Image src='a' />", "!"),
            ("import { Image } from 'acme-gallery';", "<Image src='a' />", "?"),
            ("import { Image } from 'acme-gallery';", "<Image src='a' alt='' />", ""),
            // Without `alt`, and still with a name or without a need for one.
            ("", "<img src='a' role='presentation' />", ""),
            ("", "<img src='a' role='none' />", ""),
            ("", "<img src='a' aria-hidden='true' />", ""),
            ("", "<span aria-hidden><img src='a' /></span>", ""),
            ("", "<img src='a' aria-label='Map' />", ""),
            ("", "<img src='a' aria-labelledby='map' />", ""),
            ("", "<img src='a' role='img' />", "!"),
            ("", "<img src='a' aria-hidden={quiet} />", "!"),
            ("", "<img src='a' aria-hidden='false' />", "!"),
            ("", "<img src='a' aria-label='' />", "!"),
        ]);
    }

    #[test]
    fn a_file_without_the_stylesheet_has_literal_values() {
        let found = |import: &str| {
            let r = run_file(&format!("{import}\nexport const A = () => <p style={{{{ color: '#fff' }}}} className='ml-4 p-[13px] text-red-500'>x</p>;"), |_| {});
            marks(&r)
        };
        for import in [
            "import { Html } from '@react-email/components';", "import { Html } from 'jsx-email';", "import { ImageResponse } from 'next/og';",
            "import { ImageResponse } from '@vercel/og';", "import satori from 'satori';", "import { Page, StyleSheet } from '@react-pdf/renderer';",
            "import * as Pdf from '@react-pdf/renderer';", "import { renderToBuffer, Document } from '@react-pdf/renderer';",
        ] {
            assert_eq!(found(import), [""; 0], "{import}");
        }
        // Nor does it have the names and the text styles of the app.
        let names = |c: &mut Context| {
            c.theme = Theme::parse("@theme { --text-body-sm: 0.875rem; }");
            c.names = Some(Names::new([("--color-ink", "#111")], []));
        };
        let named = |import: &str| marks(&run_file(&format!("{import}\nexport const A = () => <p className='bg-shop text-sm'>x</p>;"), names));
        assert_eq!(named("import { Tailwind } from '@react-email/components';"), [""; 0]);
        assert_eq!(named("import Image from 'next/image';"), ["unknown-token!", "text-size"]);
        // These stand on a page of the app.
        for import in ["import { PDFDownloadLink } from '@react-pdf/renderer';", "import type { Style } from '@react-pdf/renderer';", "import Image from 'next/image';"] {
            assert_eq!(found(import), ["raw-color!", "physical-direction", "raw-size!", "palette-class!"], "{import}");
        }
    }

    #[test]
    fn some_packages_connect_a_label_themselves() {
        let headless = "import { Field, Input, Label, Switch } from '@headlessui/react';";
        let aria = "import { Checkbox, Group, Input, Label, NumberField, TextField } from 'react-aria-components';";
        let radix = "import { Form, Label } from 'radix-ui';";
        let base = "import { Field } from '@base-ui/react/field'; import { Input } from '@base-ui/react/input';";
        let own = "import { TextField } from 'react-aria-components'; import { Input, Label } from './field';";
        says("field-label", &[
            (headless, "<Field><Label>Name</Label><Input /></Field>", ""),
            (headless, "<Switch.Group><Switch.Label>Mail</Switch.Label><Switch /></Switch.Group>", ""),
            ("import * as Headless from '@headlessui/react'; import { Input } from './input';", "<Headless.Field><Headless.Label>Name</Headless.Label><Input /></Headless.Field>", ""),
            (aria, "<TextField><Label>Name</Label><Input /></TextField>", ""),
            (aria, "<NumberField><Label>Count</Label><Group><Input /></Group></NumberField>", ""),
            (aria, "<TextField aria-label='Name'><Input /></TextField>", ""),
            (aria, "<Checkbox slot='selection' />", ""),
            (radix, "<Form.Field><Form.Label>Name</Form.Label><Form.Control asChild><input /></Form.Control></Form.Field>", ""),
            (radix, "<Label.Root>Name <input /></Label.Root>", ""),
            ("import * as Form from '@radix-ui/react-form';", "<Form.Field><Form.Label>Name</Form.Label><Form.Control asChild><textarea /></Form.Control></Form.Field>", ""),
            (base, "<Field.Root><Field.Label>Name</Field.Label><Input /></Field.Root>", ""),
            // The label can be the one of the package with other classes, and the props can hold a name.
            (own, "<TextField><Label>Name</Label><Input /></TextField>", "?"),
            (aria, "<TextField {...props}><Input /></TextField>", "?"),
            // No label, nothing that hands it on, and a field that does not connect anything.
            (headless, "<Field><Input /></Field>", "!"),
            (aria, "<TextField><Input /></TextField>", "!"),
            (aria, "<TextField><Label>Name</Label><input /></TextField>", "!"),
            (radix, "<Form.Field><Form.Label>Name</Form.Label><input /></Form.Field>", "!"),
            (headless, "<div><Label>Name</Label><Input /></div>", "!"),
            ("import { Field, Label } from './field'; import { Input } from './input';", "<Field><Label>Name</Label><Input /></Field>", "!"),
            ("import { Input } from '@headlessui/react'; import { Field, Label } from './field';", "<Field><Label>Name</Label><Input /></Field>", "!"),
        ]);
    }

    #[test]
    fn another_element_can_show_the_focus() {
        says("focus-removed", &[
            ("", "<button className='group outline-none'><b className='group-focus-visible:ring-2'>x</b></button>", ""),
            ("", "<button className='group/row outline-none'><b><i className='dark:group-focus/row:underline'>x</i></b></button>", ""),
            ("", "<button className='group/row group outline-none'><b className='group-focus-visible:ring-2'>x</b></button>", ""),
            ("", "<button className='outline-none'><b className='in-focus-visible:ring-2'>x</b></button>", ""),
            ("", "<div><input type='checkbox' aria-label='a' className='peer outline-none' /><i className='peer-focus-visible:ring-2' /></div>", ""),
            ("", "<div><input type='radio' aria-label='a' className='peer/one outline-none' />{on && <i className='peer-focus-visible/one:ring-2' />}</div>", ""),
            ("", "<label className='group'><input type='checkbox' className='outline-none' /><i className='group-focus-within:ring-2' /></label>", ""),
            ("", "<label className='group'><input type='checkbox' className='outline-none' /><i className='group-has-[:focus-visible]:ring-2' /></label>", ""),
            // A component can know that something in it has focus.
            ("", "<Group className='group'><button className='outline-none'>x</button><i className='group-focus-visible:ring-2' /></Group>", ""),
            // Nothing has the mark, it has another name, or it is around the element and never has focus itself.
            ("", "<button className='outline-none'><b className='group-focus-visible:ring-2'>x</b></button>", "!"),
            ("", "<button className='group/row outline-none'><b className='group-focus-visible:ring-2'>x</b></button>", "!"),
            ("", "<button className='group outline-none'><b className='group-focus-visible/row:ring-2'>x</b></button>", "!"),
            ("", "<div className='group'><button className='outline-none'>x</button><i className='group-focus-visible:ring-2' /></div>", "!"),
            // It stands somewhere else, or shows something else.
            ("", "<><button className='group outline-none'>x</button><b className='group-focus-visible:ring-2'>x</b></>", "!"),
            ("", "<div><i className='peer-focus-visible:ring-2' /><button className='peer outline-none'>x</button></div>", "!"),
            ("", "<div><button className='peer outline-none'>x</button><p><i className='peer-focus-visible:ring-2' /></p></div>", "!"),
            ("", "<button className='group outline-none'><b className='group-hover:underline'>x</b></button>", "!"),
            ("", "<button className='group outline-none'><b className='group-focus-visible:outline-none'>x</b></button>", "!"),
        ]);
    }

    /// After `outline-none` an outline has no style in Tailwind 4, and no colour in Tailwind 3. A width brings neither back.
    #[test]
    fn an_outline_that_does_not_come_back() {
        let says = |classes: &str, tailwind: u32| {
            let r = run(&format!("<button className='{classes}'>x</button>"), |c| c.tailwind = tailwind);
            r.findings.into_iter().find(|f| f.rule == "focus-removed").map(|f| f.message)
        };
        for (classes, is_shown) in [
            ("outline-none focus-visible:outline-2", [false, false]), ("outline-hidden focus-visible:outline-2", [false, false]),
            ("outline-none focus-visible:outline-solid", [true, false]), ("outline-none focus-visible:outline-primary", [false, true]),
            ("focus:outline-none focus-visible:outline-2 focus-visible:outline-dashed", [true, false]),
            ("outline-none focus-visible:outline-[var(--primary)]", [false, true]),
            ("outline-none focus-visible:outline-offset-2", [false, false]), ("outline-none focus:shadow-none", [false, false]),
            ("outline-none focus:bg-transparent", [false, false]), ("outline-none focus:bg-primary", [true, true]),
            // Here it only goes for people who use a mouse.
            ("not-focus-visible:outline-none focus-visible:outline-2", [true, true]),
        ] {
            assert_eq!([4, 3].map(|tailwind| says(classes, tailwind).is_none()), is_shown, "{classes}");
        }
        let with = |tailwind: u32| says("outline-none focus-visible:outline-2", tailwind).unwrap();
        let start = "Hides the focus outline and shows nothing in its place. Next to `outline-none`, `focus-visible:outline-2` also needs a";
        assert_eq!(with(4), format!("{start} style: add `focus-visible:outline-solid`."));
        assert_eq!(with(3), format!("{start} colour."));
    }

    /// What is centred is in the middle of a page that starts on the right too, and `start-1/2` would move it.
    #[test]
    fn half_of_the_width_is_the_same_from_both_sides() {
        says("physical-direction", &[
            ("", "<p className='absolute left-1/2 -translate-x-1/2'>x</p>", ""),
            ("", "<p className='absolute left-[50%] translate-x-[-50%]'>x</p>", ""),
            ("", "<p className='absolute right-1/2 translate-x-1/2'>x</p>", ""),
            ("", "<p className='absolute left-1/2 -translate-1/2'>x</p>", ""),
            ("", "<p className='absolute after:left-1/2 after:-translate-x-1/2'>x</p>", ""),
            ("", "<p className='absolute left-1/2'>x</p>", "?"),
            ("", "<p className='absolute left-1/2 -translate-y-1/2'>x</p>", "?"),
            ("", "<p className='absolute left-1/2 translate-x-1/2'>x</p>", "?"),
            ("", "<p className='absolute left-1/3 -translate-x-1/2'>x</p>", "?"),
        ]);
    }

    #[test]
    fn keys_can_work_through_a_parent() {
        says("static-click", &[
            ("", "<div role='tablist' onKeyDown={move}><div role='tab' onClick={pick}>x</div></div>", ""),
            ("", "<div onKeyDown={move}><ul role='menu'><li role='menuitemcheckbox' onClick={pick}>x</li></ul></div>", ""),
            ("", "<div role='radiogroup' {...keys}><div role='radio' onClick={pick}>x</div></div>", ""),
            // The parent is in another file, or a component.
            ("", "<div role='tab' onClick={pick}>x</div>", ""),
            ("", "<div role='radio' onClick={pick}>x</div>", ""),
            ("", "<div role='menuitemradio' onClick={pick}>x</div>", ""),
            ("", "<div role='row' onClick={pick}>x</div>", ""),
            ("", "<RadioGroup role='radiogroup'><div role='radio' onClick={pick}>x</div></RadioGroup>", ""),
            ("", "<div role='tablist'><div role='tab' onClick={pick}>x</div></div>", "!"),
            ("", "<div role='menu'><div><div role='menuitemradio' onClick={pick}>x</div></div></div>", "!"),
            ("", "<div {...props}><div role='grid'><div role='row' onClick={pick}>x</div></div></div>", "!"),
            ("", "<table><tbody><tr role='row' onClick={pick}><td>x</td></tr></tbody></table>", "!"),
            // Nothing around a button does its work.
            ("", "<div onKeyDown={move}><div role='button' onClick={pick}>x</div></div>", "!"),
        ]);
    }

    #[test]
    fn contrast_where_wcag_asks_for_none() {
        let faint = |jsx: &str| jsx.replace("CLASS", "className='bg-white text-[#ccc]'");
        for (jsx, want) in [
            ("<button disabled CLASS>x</button>", ""),
            ("<Button disabled CLASS>x</Button>", ""),
            ("<button aria-disabled='true' CLASS>x</button>", ""),
            ("<fieldset disabled><button><b CLASS>x</b></button></fieldset>", ""),
            ("<button disabled={busy} CLASS>x</button>", "!"),
            ("<button aria-disabled='false' CLASS>x</button>", "!"),
            // Screen readers skip it, and everybody else sees it.
            ("<p aria-hidden='true' CLASS>x</p>", "!"),
            ("<div aria-hidden><p CLASS>x</p></div>", "!"),
            // Only a control can be off.
            ("<p disabled CLASS>x</p>", "!"),
        ] {
            says("contrast-text", &[("", &faint(jsx), want)]);
            assert!(fired(&faint(jsx)).contains(&"raw-color!".to_string()), "the raw colour in {jsx}");
        }
    }

    #[test]
    fn nobody_sees_the_colour_of_a_mask() {
        says("raw-color", &[
            ("", "<svg><mask id='m'><g><rect fill='#fff' /></g></mask></svg>", ""),
            ("", "<svg><clipPath id='m'><rect fill='#fff' /></clipPath></svg>", ""),
            ("", "<p style={{ maskImage: 'linear-gradient(#000, #0000)', WebkitMaskImage: on ? 'linear-gradient(#000, #0000)' : 'none' }}>x</p>", ""),
            ("", "<p style={{ mask: 'linear-gradient(#000 0 0)', '--fade-mask': 'linear-gradient(#000, #0000)' }}>x</p>", ""),
            ("", "<p className='mask-[linear-gradient(#000,#0000)] mask-b-from-[#000] [mask-image:linear-gradient(#000,#0000)]'>x</p>", ""),
            ("", "<svg><mask id='m' /><rect fill='#fff' mask='url(#m)' /></svg>", "!"),
            ("", "<p style={{ backgroundImage: 'linear-gradient(#000, #0000)' }}>x</p>", "!"),
            ("", "<p className='bg-[linear-gradient(#000,#0000)]'>x</p>", "!"),
            ("const map = { maskColor: '#f00' };", "", "?"),
            // WebGL knows no stylesheet.
            ("", "<mesh><meshStandardMaterial color='#f00' /><pointLight color='#fff' /></mesh>", ""),
            ("", "<svg><linearGradient color='#f00' /><feFlood color='#f00' /></svg>", "!!"),
        ]);
        // A variable that nothing sets is a mistake there too.
        assert_eq!(fired("<p style={{ maskImage: 'linear-gradient(var(--nope), transparent)' }}>x</p>"), ["unknown-token!"]);
    }

    /// Outside of `className` and `cn()` only the words can tell.
    #[test]
    fn only_a_list_of_classes_is_read_as_one() {
        let found = |src: &str| run_file(src, |_| {}).findings.into_iter().map(|f| f.found).collect::<Vec<_>>();
        for src in [
            "const help = 'Write p-[1rem] and text-red-500 here';",
            "const help = 'bg-red-500 is a raw colour, so it needs another name';",
            "const is = (c) => c === 'bg-red-500' || c !== 'p-[1rem]' || 'bg-red-500' in c || ['bg-red-500', 'p-[1rem]'].includes(c);",
            "const is = (c) => c.includes('p-[1rem]') || c.startsWith('bg-red-500') || c.endsWith('bg-red-500') || c.indexOf('p-[1rem]') > 0;",
            "const to = (c) => c.replace('bg-red-500', 'bg-primary').split('p-[1rem]')[0].match('bg-red-500');",
            "const to = (c) => { switch (c) { case 'bg-red-500': return 1; } };",
            "const A = ({ c }) => <p className={cn(c === 'bg-red-500' && 'p-4', sizes['p-[1rem]'], c.includes('bg-red-500') ? 'p-2' : '')}>x</p>;",
            "const A = () => <p title='p-[1rem]' aria-label='bg-red-500' aria-description={`p-[1rem]`}>{'bg-red-500'} {on ? 'p-[1rem]' : `bg-red-500`}</p>;",
            "const A = () => <><img alt='bg-red-500' src='a' /><Input label='p-[1rem]' placeholder={on ? 'bg-red-500' : ''} /></>;",
            "const A = () => <p title={t('p-[1rem]')} aria-label={say(['bg-red-500'])}>x</p>;",
            "const done = () => toast.success('bg-red-500');",
        ] {
            assert_eq!(found(src), [""; 0], "{src}");
        }
        for (src, want) in [
            ("const looks = { active: 'bg-red-500 p-[1rem]', quiet: 'card-title text-red-600' };", &["bg-red-500", "p-[1rem]", "text-red-600"][..]),
            ("const look = 'inline-flex items-center hover:bg-red-500';", &["hover:bg-red-500"]),
            ("const look = 'group prose flex p-[1rem]';", &["p-[1rem]"]),
            ("const all = ['bg-red-500', `p-[1rem] ${more}`];", &["bg-red-500", "p-[1rem]"]),
            ("const A = () => <Card look='bg-red-500' title={<b className='p-[1rem]'>x</b>} />;", &["bg-red-500", "p-[1rem]"]),
            ("const A = () => <Card classNameTitle='bg-red-500' />;", &["bg-red-500"]),
            ("const to = (c) => c.replace('bg-primary', 'bg-red-500');", &["bg-red-500"]),
            ("const A = ({ c }) => <p className={c === 'a' ? 'bg-red-500' : { sm: 'p-[1rem]' }[c]}>x</p>;", &["bg-red-500", "p-[1rem]"]),
            // `className` is one, whatever stands in it.
            ("const A = () => <p className='some own words bg-red-500'>x</p>;", &["bg-red-500"]),
        ] {
            assert_eq!(found(src), want, "{src}");
        }
        // Names of the project count as well.
        let themed = |src: &str| {
            let names = |c: &mut Context| c.names = Some(Names::new([("--color-ink", "#111")], [".box-title {}", "@utility card { a: b }"]));
            run_file(src, names).findings.len()
        };
        assert_eq!((themed("const a = 'card ink text-ink w-[37px]';"), themed("const a = 'see ink w-[37px]';")), (1, 0));
    }

    /// `p-[1rem]` wins from the `p-6` of a card that puts one behind the other, and `p-4` does not.
    #[test]
    fn a_class_for_a_component_can_lose_there() {
        let files = [
            ("src/lib/utils.ts", "import { clsx } from 'clsx'; import { twMerge } from 'tailwind-merge'; export const cn = (...a) => twMerge(clsx(a));"),
            ("src/lib/names.ts", "export const cn = (...a) => a.join(' ');"),
            ("src/ui/card.tsx", "import { cn } from '@/lib/utils'; export const Card = ({ className }) => <div className={cn('p-6', className)} />;"),
            ("src/ui/box/index.tsx", "import { twMerge as cn } from 'tailwind-merge'; export const Box = ({ className }) => <div className={cn('p-6', className)} />;"),
            ("src/ui/tile.tsx", "export const Tile = ({ className }) => <div className={`p-6 ${className}`} />;"),
            ("src/ui/panel.tsx", "import { cn } from '../lib/names'; export const Panel = ({ className }) => <div className={cn('p-6', className)} />;"),
            ("src/ui/day.tsx", "import { format } from '@/lib/utils'; export const Day = ({ className }) => <div className={`p-6 ${className}`} />;"),
            ("src/shop/row.tsx", "import { cn } from '@/lib/utils'; export const Row = () => null;"),
            ("src/cart/row.tsx", "export const Row = () => null;"),
        ];
        let facts = files.map(|(name, src)| (name, source::read(Path::new(name), src)));
        let by = |import: &str, name: &str| {
            let src = format!("{import}
export const A = () => <{name} className='p-[1rem]' />;");
            run_file(&src, |c| c.files = Files::new(facts.iter().map(|(name, f)| (*name, f)))).findings[0].fix.as_ref().unwrap().by
        };
        for (import, name) in [
            ("import { Card } from '@/ui/card';", "Card"), ("import { Card } from '../ui/card.tsx';", "Card"), ("import { Box } from '~/ui/box';", "Box"),
            ("import { Row } from './shop/row';", "Row"), ("import Link from 'next/link';", "Link"), ("import { motion } from 'motion/react';", "motion.div"),
            ("import { X } from 'lucide-react';", "X"), ("", "div"),
        ] {
            assert_eq!(by(import, name), By::Trueline, "{import}");
        }
        for (import, name) in [
            ("import { Tile } from '@/ui/tile';", "Tile"), ("import { Panel } from '@/ui/panel';", "Panel"), ("import { Day } from '@/ui/day';", "Day"),
            // One of the two does not, a file that only exports others says nothing, and nobody knows this package.
            ("import { Row } from './row';", "Row"), ("import { Card } from '@/ui';", "Card"), ("import { Card } from '@acme/ui';", "Card"), ("", "Card"),
        ] {
            assert_eq!(by(import, name), By::Agent, "{import}");
        }
    }

    /// What `check --fix` changes has to look and work the same.
    #[test]
    fn only_class_lists_are_changed_without_a_question() {
        let by = |src: &str| {
            let facts = source::read(Path::new("a.tsx"), src);
            let fixes = run_file(src, |c| c.files = Files::new([("a.tsx", &facts)].into_iter())).findings.into_iter().filter_map(|f| f.fix);
            fixes.map(|f| (f.by, f.replace.unwrap())).collect::<Vec<_>>()
        };
        let (merge, apart) = ("import { twMerge as cn } from 'tailwind-merge';", "import { twMerge as cn } from 'tailwind-merge'; import { Card } from '@acme/ui';");
        for (import, src) in [
            ("", "const A = () => <p className='p-[1rem]'>x</p>;"), ("", "const A = () => <p {...rest} className='p-[1rem]'>x</p>;"),
            (merge, "const A = () => <div className={cn('p-[1rem]', b)} />;"), (merge, "const a = cva('p-[1rem]');"),
            (merge, "const a = { className: 'p-[1rem]' };"), (merge, "const a = { className: 'p-[1rem]' }; const A = () => <p {...a} />;"),
        ] {
            assert_eq!(by(&format!("{import} {src}")), [(By::Trueline, "p-4".to_string())], "{src}");
        }
        for (import, src) in [
            ("", "const a = 'p-[1rem]';"), ("", "const a = { sm: 'p-[1rem]' };"), ("", "const A = () => <Card room='p-[1rem]' />;"), ("", "set('p-[1rem]');"),
            // Another class can come along, and here both of them stay.
            ("", "const A = () => <div className={cn('p-[1rem]', b)} />;"), ("", "const A = () => <div className={`p-[1rem] ${b}`} />;"), ("", "const a = cva('p-[1rem]');"),
            // It ends up in a component of a package that nobody knows.
            (apart, "const A = () => <Card contentClassName='p-[1rem]' />;"), (apart, "const a = { className: 'p-[1rem]' }; const A = () => <Card {...a} />;"),
            (apart, "const a = cn('p-[1rem]'); const A = () => <Card className={a} />;"),
        ] {
            assert_eq!(by(&format!("{import} {src}")), [(By::Agent, "p-4".to_string())], "{src}");
        }
    }

    #[test]
    fn contrast_reads_the_whole_class_list() {
        let contrast = |jsx: &str| fired(jsx).iter().any(|r| r.starts_with("contrast"));
        assert!(!contrast("<p className='bg-white dark:text-orange-300 dark:bg-[#111]'>x</p>"));
        assert!(contrast("<p className='bg-white dark:text-orange-300'>x</p>"));
        assert!(!contrast("<p className='bg-emerald-600 text-white text-3xl'>x</p>"));
        // The page behind a transparent background is unknown, so only certain failures count.
        assert!(!contrast("<p className='bg-white/10 text-white'>x</p>"));
        assert!(!contrast("<p className='text-[13px] text-black bg-white'>x</p>"));
        // Measured once, on the theme itself.
        assert!(!contrast("<p className='bg-primary text-primary-foreground'>x</p>"));
        assert!(contrast("<p className='bg-primary text-white'>x</p>"));
    }

    /// WCAG asks 3:1 from 24px, and from 18.66px in bold. This grey has 3.54:1.
    #[test]
    fn large_text_can_be_fainter() {
        let fails = |classes: &str| {
            let own = "--text-title-lg: 1.875rem; --text-title-md: 1.25rem; --text-title-md--font-weight: 700; --text-title-sm: clamp(1rem, 4vw, 3rem); --text-3xl: 1rem;";
            let r = run(&format!("<p className='bg-white text-[#888] {classes}'>x</p>"), |c| {
                c.theme = Theme::parse(&format!("{CSS}\n@theme {{ {own} }}"));
                c.modes = c.theme.modes(shadcn::is_theme_color);
            });
            r.findings.iter().any(|f| f.rule == "contrast-text")
        };
        for classes in ["text-2xl", "text-title-lg", "text-[30px]", "text-[1.5rem]", "text-xl font-bold", "text-title-md", "text-[19px] font-black"] {
            assert!(!fails(classes), "{classes}");
        }
        for classes in ["", "text-xl", "text-xl font-semibold", "text-title-md font-normal", "text-title-sm", "text-[18px] font-bold", "text-[2em]", "text-3xl", "md:text-2xl"] {
            assert!(fails(classes), "{classes}");
        }
    }

    #[test]
    fn replacements_keep_variants_sign_and_opacity() {
        for (class, want, by) in [
            ("hover:text-[var(--shop-ink)]/50", "hover:text-ink/50", By::Trueline),
            ("md:-mt-[1rem]", "md:-mt-4", By::Trueline),
            ("md:!mt-[1rem]", "md:!mt-4", By::Trueline),
            ("mt-[1rem]!", "mt-4!", By::Trueline),
            ("sm:top-[-8rem]", "sm:-top-32", By::Trueline),
            ("!-mt-[-1rem]", "!mt-4", By::Trueline),
            ("p-[16px]", "p-4", By::Agent),
            ("ring-[3px]", "ring-3", By::Agent),
            ("sm:border-t-[14px]", "sm:border-t-14", By::Agent),
            ("underline-offset-[3px]", "underline-offset-3", By::Agent),
            ("-outline-offset-[1px]", "-outline-offset-1", By::Agent),
            // The whole shadow is not its colour.
            ("shadow-[var(--shop-ink)]", "shadow-ink", By::Agent),
            ("hover:drop-shadow-(--shop-ink)", "hover:drop-shadow-ink", By::Agent),
            ("shadow-(color:--shop-ink)", "shadow-ink", By::Trueline),
            ("ring-[var(--shop-ink)]", "ring-ink", By::Trueline),
            ("text-[14px]", "text-sm", By::Agent),
            ("dark:bg-emerald-500", "dark:bg-success", By::Agent),
            ("ml-4", "ms-4", By::Agent),
            // Only the class itself, and not what it is about.
            ("[&_.left-nav]:left-4", "[&_.left-nav]:start-4", By::Agent),
            ("rounded-l-lg", "rounded-s-lg", By::Agent),
            ("sm:rounded-tl-lg", "sm:rounded-ss-lg", By::Agent),
            ("rounded-tr-lg", "rounded-se-lg", By::Agent),
            ("rounded-br-lg", "rounded-ee-lg", By::Agent),
            ("rounded-bl", "rounded-es", By::Agent),
        ] {
            assert_eq!(replacement(class), Some((want.to_string(), by)), "{class}");
        }
        // There is no warning token in this theme, so no class is suggested.
        assert_eq!(replacement("text-amber-500"), None);
        // Nor is there half a pixel in the scale. Tailwind 3 has few steps for lines, and there both classes for a shadow are the same.
        assert_eq!(replacement("border-[1.5px]"), None);
        assert_eq!(fixes("ring-[3px] shadow-[var(--shop-ink)]", |c| c.tailwind = 3), ["-?", "shadow-ink"]);
    }

    /// Classes that together do what they should, close to those that do not.
    #[test]
    fn classes_that_work_together() {
        let quiet = |jsx: &str| {
            let found = fired(jsx);
            assert!(!found.iter().any(|r| r.starts_with("reflow") || r.starts_with("focus-removed")), "{jsx} gave {found:?}");
        };
        let ring = "focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 aria-invalid:border-destructive";
        for classes in [
            // Only the colour changes, and the ring itself comes with focus.
            format!("{ring} aria-invalid:ring-destructive/20"),
            // The colour of the ring or of the edge still comes with focus.
            format!("{ring} aria-invalid:ring-3"),
            "focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 aria-invalid:ring-3 aria-invalid:ring-destructive/20".to_string(),
            format!("{ring} aria-invalid:ring-3 aria-invalid:ring-destructive/20 aria-invalid:focus-visible:ring-ring"),
            format!("{ring} aria-invalid:ring-3 aria-invalid:ring-destructive/20 focus-visible:outline-2"),
        ] {
            quiet(&format!("<Checkbox aria-label='a' className='{classes}' />"));
        }
        let centred = "fixed top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2";
        for classes in [
            format!("{centred} w-full max-h-[85vh]"),
            format!("{centred} w-full overflow-y-auto h-dvh"),
            // A sign that the page loads.
            format!("{centred} text-muted-foreground"),
            // On the page itself, which scrolls.
            centred.replace("fixed", "absolute") + " w-full",
            "fixed top-4 inset-x-0 w-full".to_string(),
        ] {
            quiet(&format!("<Popup className='{classes}' />"));
        }
        let own = format!("<Popup look={{cva('{centred} w-full', {{ variants: {{ size: {{ sm: 'max-w-sm' }} }} }})}} />");
        assert!(fired(&own).contains(&"reflow".to_string()), "in a list of its own");
    }

    #[test]
    fn a_replacement_never_changes_which_class_wins() {
        let by = |jsx: &str| {
            let fixes = run(jsx, |_| ()).findings.into_iter().filter(|f| f.found.contains('[')).filter_map(|f| f.fix);
            fixes.map(|f| f.by).collect::<Vec<_>>()
        };
        let one = |classes: &str| by(&format!("<p className=\"{classes}\">x</p>"));
        for classes in [
            "text-[var(--shop-ink)] text-current", "hover:text-[var(--shop-ink)] hover:text-current", "w-[8rem] w-40", "w-40 w-[8rem]",
        ] {
            assert_eq!(one(classes), [By::Agent], "{classes}");
        }
        for classes in [
            // It wins or loses as before, or the other one is about something else.
            "text-[var(--shop-ink)] text-white", "w-[8rem] w-24", "text-[var(--shop-ink)] text-lg text-center", "w-[8rem] md:w-40", "w-[8rem] w-40!", "p-[1rem] px-8",
        ] {
            assert_eq!(one(classes), [By::Trueline], "{classes}");
        }
        assert_eq!(by("<p className={`w-[8rem] ${wide ? \"w-40\" : \"\"}`}>x</p>"), [By::Agent], "in another text of the same list");
        assert_eq!(by("<p className=\"w-[8rem]\"><b className=\"w-40\">x</b></p>"), [By::Trueline], "another element");
    }

    #[test]
    fn invented_and_raw_names() {
        let found = |class: &str, adopted: bool| {
            let r = run(&format!("<p className=\"{class}\">x</p>"), |c| {
                c.names = Some(Names::new([("--color-ink", "#111"), ("--color-paper", "#fff")], [".fancy-box {}"]));
                c.design = adopted.then(|| Design { private: [("brand-600".to_string(), vec!["primary".to_string()])].into(), ..Design::default() });
            });
            let text = |f: &Finding| format!("{} {}", f.rule, f.fix.as_ref().and_then(|x| x.replace.clone()).unwrap_or_default());
            r.findings.iter().map(text).collect::<Vec<_>>()
        };
        assert_eq!(found("hover:!bg-papr/50", false), ["unknown-token hover:!bg-paper/50"]);
        assert_eq!(found("bg-paper text-ink fancy-box top-bar p-3.5 group", true), Vec::<String>::new());
        assert_eq!(found("bg-brand-600/50", true), ["private-token bg-primary/50"]);
        assert_eq!(found("bg-(--primitive-brand-600)", true), ["private-token "]);
        // Without a design folder nothing is private, and the name just does not exist.
        assert_eq!(found("bg-brand-600", false), ["unknown-token "]);
    }

    #[test]
    fn what_a_design_already_settles() {
        let contract = |name: &str| {
            let yaml = format!("contract: 1\nname: {name}\nsummary: x\ncategory: forms\nparts: {{ root: {{ required: true }} }}\nstates: [rest]
tokens: {{ root: {{ background: color.surface.page, color: color.text.default }} }}
accessibility: {{ role: checkbox, contrast: [{{ part: root.color, on: root, min: 4.5 }}] }}\nguidance: {{ do: [x], avoid: [x] }}\n");
            trueline_contracts::Contract::parse(&yaml).unwrap()
        };
        let rules = |jsx: &str, name: Option<&str>| {
            let r = run(jsx, |c| {
                let part = |name: &str| component::Component { contract: contract(name), file: String::new(), borrowed: BTreeSet::new() };
                c.design = name.map(|n| Design {
                    contracts: [n.to_string()].into(),
                    components: [("a.tsx".to_string(), part(n))].into(),
                    colors: [("background".to_string(), "color.text.default".to_string())].into(),
                    ..Design::default()
                });
            });
            r.findings.iter().map(|f| f.rule).filter(|r| !r.starts_with("contract-")).collect::<Vec<_>>()
        };
        // A tick that only shows on a checked background, which the contract measures.
        let tick = "<p className='bg-white text-background'>x</p>";
        assert!(rules(tick, None).contains(&"contrast-text"));
        assert!(!rules(tick, Some("tick")).contains(&"contrast-text"));
        // The tokens measure this pair, whatever the project calls it. What they need for a line is too little for text.
        let measured = |on: &str, min: f64| {
            let names = [("background", "color.text.default"), ("white", "color.surface.page")];
            let r = run(tick, |c| {
                c.design = Some(Design {
                    colors: names.map(|(class, token)| (class.to_string(), token.to_string())).into(),
                    measured: [(("color.text.default".to_string(), on.to_string()), min)].into(),
                    ..Design::default()
                });
            });
            !r.findings.iter().any(|f| f.rule == "contrast-text")
        };
        assert!(measured("color.surface.page", 4.5) && !measured("color.surface.page", 3.0) && !measured("color.surface.raised", 4.5));
    }

    /// Trueline's `Field` gives its label to controls that know it, and a plain `<input>` does not.
    #[test]
    fn a_label_reaches_what_the_field_knows() {
        let found = |control: &str, contracts: &[&str]| {
            let imports = "import { Input } from \"@/components/ui/input\"; import { Input as Plain } from \"@base-ui/react/input\";";
            let jsx = format!("<Field><FieldLabel>Name</FieldLabel>{control}</Field>");
            let r = run_file(&format!("{imports} export const A = () => {jsx};"), |c| {
                c.design = Some(Design { contracts: contracts.iter().map(|n| n.to_string()).collect(), ..Design::default() });
            });
            r.findings.iter().filter(|f| f.rule == "field-label").map(|f| f.level).collect::<Vec<_>>()
        };
        assert_eq!(found("<Input />", &["field", "input"]), []);
        assert_eq!(found("<Select><SelectTrigger /></Select>", &["field", "select"]), []);
        assert_eq!(found("<Checkbox />", &["field", "checkbox"]), []);
        assert_eq!(found("<Plain />", &["field"]), []);
        // One that the project had already. It can be made with Base UI, and then it knows the field too.
        assert_eq!(found("<Input />", &["field"]), [Level::Warn]);
        assert_eq!(found("<FieldControl render={<Input />} />", &["field"]), []);
        assert_eq!(found("<FieldControl render={<input type=\"email\" />} />", &["field"]), []);
        assert_eq!(found("<input type=\"email\" />", &["field", "input"]), [Level::Block]);
        assert_eq!(found("<div><textarea /></div>", &["field", "input"]), [Level::Block]);
        assert_eq!(found("<input id=\"name\" /><label htmlFor=\"name\">Name</label>", &["field"]), []);
        // A field of the project itself, without a contract.
        assert_eq!(found("<Input />", &["input"]), [Level::Block]);
    }

    #[test]
    fn exceptions_need_a_reason() {
        let r = run("{/* trueline-allow raw-size: matches the printed ticket */}\n<p className='w-[302px]'>x</p>\n<p className='w-[303px]'>x</p>", |_| {});
        assert_eq!(r.excepted.len(), 1);
        assert_eq!(r.findings.iter().map(|f| f.found.as_str()).collect::<Vec<_>>(), ["w-[303px]"]);
        let r = run("{/* trueline-allow raw-size */}\n<p className='w-[302px]'>x</p>", |_| {});
        assert_eq!(r.findings.iter().map(|f| f.rule).collect::<Vec<_>>(), ["exception-reason", "raw-size"]);
        // A name that does not exist would let nothing through, and nobody would see why.
        let r = run("{/* trueline-allow raw-sizes: ticket */}\n<p className='w-[302px]'>x</p>", |_| {});
        assert_eq!(r.findings.iter().map(|f| f.rule).collect::<Vec<_>>(), ["exception-reason", "raw-size"]);
        assert_eq!(r.findings[0].message, "There is no rule called `raw-sizes`, so this exception does nothing. Did you mean `raw-size`?");
        let r = run("{/* trueline-allow target-size: the map has a list beside it */}\n<p>x</p>", |_| {});
        assert_eq!(r.findings.len(), 0, "a rule that only the browser knows is one too");
        // It covers one rule, not everything on the line.
        let r = run("{/* trueline-allow raw-size: ticket */}\n<p className='w-[302px] bg-[#fff]'>x</p>", |_| {});
        assert_eq!(r.findings.iter().map(|f| f.rule).collect::<Vec<_>>(), ["raw-color"]);
    }

    #[test]
    fn project_settings_matter() {
        let count = |jsx: &str, change: fn(&mut Context)| run(jsx, change).findings.len();
        assert_eq!(count("<button className='outline-none'>x</button>", |c| c.global_focus = true), 0);
        assert_eq!(count("<button className='outline-none shadow-none'>x</button>", |c| c.global_focus = true), 1);
        assert_eq!(count("<p style={{ fill: 'var(--color-sold)' }}>x</p>", |c| c.tailwind = 3), 1);
        assert_eq!(count("<p style={{ fill: 'var(--color-sold)' }}>x</p>", |c| {
            c.tailwind = 3;
            c.variable_prefixes.insert("--color-".into());
        }), 0);
        // Tailwind 4 provides --spacing, Tailwind 3 does not.
        let jsx = "<p className='gap-[calc(var(--spacing)*4)]'>x</p>";
        assert_eq!((count(jsx, |_| {}), count(jsx, |c| c.tailwind = 3)), (0, 1));
    }

    #[test]
    fn logos_may_have_fixed_colours() {
        let logo = "<svg><path fill='#ea4335' /><path fill='#4285f4' /><path fill='#34a853' /></svg>";
        assert!(fired(logo).iter().all(|r| r == "raw-color"));
        assert!(fired("<svg><path fill='#ea4335' /></svg>").iter().any(|r| r == "raw-color!"));
    }

    #[test]
    fn literal_colours() {
        assert_eq!(raw_color("linear-gradient(90deg, #fff 0%, red)").as_deref(), Some("#fff"));
        assert_eq!(raw_color("0_1px_2px_rgba(0,0,0,0.1)").as_deref(), Some("rgba(0,0,0,0.1)"));
        for ok in ["hsl(var(--primary))", "var(--x)", "'#fff'", "\"rgb(0,0,0)\"", "#main", "/page#abc", "#12", "url(#abc)", "oklch(from var(--x) l c h)", "&#123;"] {
            assert_eq!(raw_color(ok), None, "{ok}");
        }
    }
}
