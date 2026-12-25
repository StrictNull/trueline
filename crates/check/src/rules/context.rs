//! What an app has for the rules to go by: its sizes, colours and classes.

use super::colors::Shade;
use super::palette::{distance, is_palette, palette_of};
use super::sizes::{RADIUS, TRACKING, absolute, is_for_titles, pixels, scale_step, size_name, usual_size};
use super::{glued, is_dark, is_for_people};
use crate::class::{self, Class, classes};
use crate::component::Design;
#[cfg(feature = "fs")]
use crate::names3::Names3;
use crate::names::{self, Names};
use crate::source::{CLASS_FUNCTIONS, Facts, Place, Text, is_of, is_own};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use trueline_tokens::cascade::{Fact, Rule};
use trueline_tokens::css::{Mode, Theme};
use trueline_tokens::{Color, contrast};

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
pub(super) struct OwnSize {
    px: f64,
    /// It is written out in rem, and the same everywhere.
    is_fixed: bool,
}

/// What `p-4` is in a project that has no `4` of its own.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Steps {
    /// 1rem, as in Tailwind itself.
    Usual,
    /// Another size, or nobody knows.
    Other,
    /// Nothing, because the theme only has names of its own.
    Gone,
}

/// The names that a project has for the sizes behind a prefix, such as `gutter` for `p-gutter`, and what the other steps are.
pub(super) type Sizes = (BTreeMap<String, Option<OwnSize>>, Steps);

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
    pub(super) fn all(&self, import: &str) -> bool {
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
    pub(super) fn style_with(&self, usual: &str, weight: f64, is_title: bool) -> Option<String> {
        let px = usual_size(usual)?;
        let is_it = |style: &str| {
            let size = self.ends(&format!("--{style}")).is_some_and(|[_, large]| (large - px).abs() < 1e-6);
            size && self.weight(style).is_some_and(|w| (w - weight).abs() < 1.0)
        };
        let styles = self.styles().filter(|style| is_it(style) && (is_title || px >= 20.0 || !is_for_titles(style)));
        styles.min_by_key(|style| (is_for_titles(style) != is_title, *style)).map(|style| names::unescaped(style).into_owned())
    }

    /// The text style that goes from one size on a phone to another one on a wide screen.
    pub(super) fn style_across(&self, small: f64, large: f64) -> Option<String> {
        let is_it = |style: &str| self.ends(&format!("--{style}")).is_some_and(|[from, to]| (from - small).abs() < 1.0 && (to - large).abs() < 1.0);
        self.styles().filter(|style| is_it(style)).min().map(|style| names::unescaped(style).into_owned())
    }

    /// `md`, and the names that the theme has for such widths.
    pub(super) fn is_width(&self, variant: &str) -> bool {
        matches!(variant, "sm" | "md" | "lg" | "xl" | "2xl") || variant.starts_with("min-[") || self.theme.defines(&format!("--breakpoint-{variant}"))
    }

    /// The weight that a text style brings along.
    fn weight(&self, style: &str) -> Option<f64> {
        self.theme.expand(self.modes.first()?, self.theme.utilities.get(&format!("--{style}--font-weight"))?)?.trim().parse().ok()
    }

    /// The text style of this project that comes closest to `text-sm` as Tailwind has it.
    pub(super) fn text_style(&self, usual: &str) -> Option<&'static str> {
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
    pub(super) fn has(&self, class: &str) -> bool {
        let class = class::parse(class, 0);
        #[cfg(feature = "fs")]
        if let Some(names) = &self.names3 {
            return names.missing(&class).is_none();
        }
        self.names.as_ref().is_none_or(|n| n.has(&class))
    }

    /// The corner or letter spacing that is closest to a raw one, and its size. Those of this project go before Tailwind's.
    pub(super) fn closest(&self, prefix: &str, px: f64) -> Option<(String, f64)> {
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
    pub(super) fn is_text_size(&self, class: &str, px: f64) -> bool {
        let variable = format!("--{class}");
        let size = if self.theme.defines(&variable) { self.own_size(&variable) } else { usual_size(class) };
        size.is_some_and(|s| (s - px).abs() < 1e-6)
    }

    /// Whether WCAG counts text with these classes as large: from 24px, and from 18.66px in bold. Of a text style that follows the width
    /// of the screen the smallest size counts.
    pub(super) fn is_large(&self, words: &[Class<'_>]) -> bool {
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
    pub(super) fn other_size(&self, style: &str, now: f64) -> String {
        let round = |px: f64| (px * 100.0).round() / 100.0;
        let Some([small, large]) = self.ends(&format!("--{style}")).map(|ends| ends.map(round)).filter(|ends| *ends != [round(now); 2]) else { return String::new() };
        let size = if small == large { format!("{large}px") } else { format!("{small}px to {large}px") };
        format!(" `{style}` has {size} here, and this has {}px.", round(now))
    }

    /// The class for a text size: a text style, another size that this project has itself, or Tailwind's own.
    pub(super) fn text_class(&self, px: f64) -> Option<String> {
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
    pub(super) fn page(&self, mode: &Mode) -> Option<Color> {
        self.theme.utility_color(mode, &self.name_here("background"))
    }

    /// Whether this colour can be read as text on the page in every mode where the class counts, as far as that is known.
    pub(super) fn is_text_color(&self, name: &str, c: &Class<'_>) -> bool {
        let of = |m: &Mode| Some(contrast::ratio(&self.lookup(m, name)?, &self.page(m)?));
        let only_dark = c.has_variant(|v| v == "dark");
        self.modes.iter().filter(|m| !only_dark || is_dark(m)).all(|m| of(m).is_none_or(|ratio| ratio >= 4.5))
    }

    /// Whether a gray for text clearly belongs to the supporting text of this project, and not to its normal text.
    pub(super) fn is_muted(&self, prefix: &str, name: &str, c: &Class<'_>) -> bool {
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

    pub(super) fn sizes(&self, prefix: &str) -> Sizes {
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
    pub(super) fn space_class(&self, prefix: &str, px: f64, (own, steps): &Sizes) -> Option<(String, Option<bool>)> {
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
    pub(super) fn follows(&self, name: &str, variable: &str) -> bool {
        let Some(entry) = self.theme.cascade.theme.get(name) else {
            // From a config of Tailwind 3, where a class has the value itself.
            return true;
        };
        let is_set_once = || self.rules(name).all(Rule::is_theme) && self.is_set_on_page(variable);
        entry.inline || is_set_once() && ![name, variable].iter().any(|v| self.set_apart.contains(*v))
    }

    /// The class for a variable of the theme, such as `bg-moss` for `--color-moss`. `None` when that is no name to use, when Tailwind does
    /// not see it in the code, and when the class means something else or more.
    pub(super) fn class_of(&self, prefix: &str, variable: &str) -> Option<String> {
        let name = names::unescaped(variable.strip_prefix("--color-")?);
        let class = format!("{prefix}-{name}");
        let is_name = names::is_found(&name) && !is_palette(&name) && !self.is_private(&name);
        let goes_first = || self.special(prefix, &name).is_some() || self.theme.utilities.contains_key(&format!("--{class}"));
        // With a colour called `base`, `text-base` is still a size.
        let is_taken = || self.names.as_ref().unwrap_or(&Names::default()).is_taken(&class) || self.is_own_class(&class);
        (is_name && !goes_first() && !is_taken()).then_some(class)
    }

    /// Whether `bg-moss` shows the colour that the theme has under the name `moss`.
    pub(super) fn has_class_for(&self, prefix: &str, name: &str) -> bool {
        self.class_of(prefix, &format!("--color-{name}")).is_some()
    }

    /// The value that the theme has under a name for only this kind of class: `text-moss` takes `--text-color-moss` before `--color-moss`,
    /// and with Tailwind 3 what stands in `textColor`. `None` inside when it is not written out.
    pub(super) fn special(&self, prefix: &str, name: &str) -> Option<Option<&str>> {
        #[cfg(feature = "fs")]
        if let Some(names) = &self.names3 {
            return names.special(prefix, name);
        }
        let spaces = names::before_colors(prefix).into_iter();
        spaces.flat_map(|space| names::spellings(name).map(move |n| format!("{space}{n}"))).find_map(|own| self.theme.utilities.get(&own)).map(|value| Some(value.as_str()))
    }

    /// A rule of the app itself has this name too.
    pub(super) fn is_own_class(&self, class: &str) -> bool {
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
    pub(super) fn shown(&self, mode: &Mode, prefix: &str, name: &str) -> Option<Color> {
        match self.special(prefix, name) {
            Some(value) => self.theme.color(mode, value?),
            None => self.lookup(mode, name),
        }
    }

    /// The name that this design has for something. When the app uses the usual one for something else, it has `ui-` in front of it.
    pub(super) fn name_here(&self, name: &str) -> String {
        let other = format!("ui-{name}");
        if self.has_color(&other) { other } else { name.to_string() }
    }

    /// Strong colours that the app has a name for, such as that of its main button.
    pub(super) fn shades(&self) -> Vec<Shade> {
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
    pub(super) fn has_color(&self, name: &str) -> bool {
        names::spellings(name).any(|n| self.theme.defines(&format!("--color-{n}")))
    }

    /// Whether a text is a list of classes. Outside of `className` and `cn()` only its words can tell: more of them have to be
    /// classes of Tailwind or the theme than any other words. `card-title` can be a class of the app, so it says nothing.
    pub(super) fn is_class_list(&self, text: &Text) -> bool {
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
