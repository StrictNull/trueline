//! How an app looks: its themes, and what each colour, corner and font in them is for.

use super::TAILWIND;
use crate::app::fonts::{Loaded, next_font, on_body};
use crate::app::styles::{self, Origin, Sheet};
use crate::app::taken::sources;
use crate::design::values::normal;
use crate::look::paint::{Names, rounded, widths};
use crate::look::parts::Parts;
use crate::look::purpose::{self, BODY, MAIN, PAGE, Purposes, Shown, TEXT};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use trueline_check::class;
use trueline_check::project::{hidden_theme, is_checked};
use trueline_check::source::{self, Place};
use trueline_project::packages::is_in;
use trueline_recipe::{Paint, Recipe};
use trueline_tokens::Color;
use trueline_tokens::cascade::{self, Case, Fact, split};
use trueline_tokens::contrast::ratio;
use trueline_tokens::css::{Declaration, Mode, Theme};
use trueline_tokens::shadcn::is_theme_color;

/// Names of backgrounds in shadcn that other apps give to a colour for text.
const EITHER: [&str; 3] = ["--muted", "--secondary", "--accent"];

/// How an app looks today.
pub struct Look {
    pub sheets: Vec<Sheet>,
    /// Tailwind's own theme. It differs between versions, down to the default font.
    pub(super) tailwind: String,
    pub theme: Theme,
    /// The default first.
    pub(super) modes: Vec<Mode>,
    /// Variables that the app sets itself.
    pub(super) own: BTreeSet<String>,
    /// Variables that Tailwind or an installed package sets.
    pub(super) others: BTreeSet<String>,
    /// Variables that a stylesheet of a package sets on the page, outside of a layer. That line stays, and wins from a theme.
    pub(super) outside: BTreeSet<String>,
    /// Those of `EITHER` that this app has for text, and never behind it.
    pub(super) inks: Vec<&'static str>,
    /// What the code uses the app's own colours and fonts for, in each mode.
    pub(super) purposes: Vec<Purposes>,
    /// The theme that the page always has, when nobody gets to see the default one.
    pub(super) always: Option<String>,
    pub(super) loaded: Loaded,
    /// Its stylesheets or a plugin have rules for how something looks, and not only variables, or its code gives the page a colour.
    /// CSS modules and inline styles count too.
    pub has_look: bool,
    /// For an app on Tailwind 3.
    pub three: Option<Three>,
}

/// In Tailwind 3 a class and a variable are two things, also when they have the same name.
#[derive(Debug, Default)]
pub struct Three {
    /// Variables of colours that hold something else than three numbers, or whose class does more with them.
    pub forms: BTreeMap<String, &'static str>,
    /// Variables that stay where they are, because a class with that name has another value.
    pub apart: BTreeSet<String>,
    /// What comments in the config say about a variable.
    pub notes: BTreeMap<String, String>,
    /// The config has a look of its own, also when all of it stays there.
    pub has_look: bool,
    /// And colours are a part of that.
    pub has_colors: bool,
}

/// Whether a colour is used for text, and whether it is used as a background.
fn uses(text: &str, name: &str) -> (bool, bool) {
    let (short, read) = (&name[2..], [format!("({name})"), format!("(--color-{})", &name[2..])]);
    let words = text.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | ';' | '{' | '}' | ',' | '<' | '>'));
    let prefixes: BTreeSet<&str> =
        words.filter_map(|w| class::parse(w, 0).color_name()).filter(|(_, color)| *color == short).map(|(prefix, _)| prefix).collect();
    let behind = |l: &str| (l.contains("background") || l.contains("bg-")) && read.iter().any(|r| l.contains(r));
    (prefixes.contains("text"), ["bg", "from", "via", "to"].iter().any(|p| prefixes.contains(p)) || text.lines().any(behind))
}

/// What `light-dark(a, b)` shows in a light or a dark theme, or the value itself.
pub(super) fn side(value: &str, is_dark: bool) -> &str {
    let both = value.trim().strip_prefix("light-dark(").and_then(|rest| rest.strip_suffix(')'));
    let parts = both.map(|both| cascade::split(both, |c| c == ','));
    parts.filter(|parts| parts.len() == 2).map_or(value, |parts| parts[usize::from(is_dark)].trim())
}

/// `var(--primary)` and `hsl(var(--primary))` only pass on another variable.
pub fn forwards(value: &str) -> Option<&str> {
    let inner = value.strip_prefix("hsl(").and_then(|v| v.strip_suffix(')')).unwrap_or(value).trim();
    let name = inner.strip_prefix("var(")?.strip_suffix(')')?.trim();
    (name.starts_with("--") && !name.contains([',', '('])).then_some(name)
}

/// A colour of a theme by the name that shadcn gives it.
fn is_color(variable: &str) -> bool {
    is_theme_color(variable) || is_theme_color(&variable.replacen("--color-", "--", 1))
}

/// `--shadow-2xl: initial` in a theme: Tailwind has no such name then.
pub(super) fn takes_away(d: &Declaration) -> bool {
    d.value == "initial" && !d.name.ends_with('*') && d.context.last().is_some_and(|c| c.starts_with("@theme"))
}

pub(super) fn dark(page: &Color) -> bool {
    page.oklch()[0] < 0.5
}

impl Look {
    /// `tailwind` is the theme of the installed version, and `outside` has the folders of other apps that use these stylesheets.
    pub fn new(sheets: Vec<Sheet>, tailwind: Option<String>, outside: &[PathBuf]) -> Self {
        let tailwind = tailwind.unwrap_or_else(|| TAILWIND.into());
        let theme = styles::theme(&tailwind, &sheets);
        let [own, others, free] = [(); 3].map(|()| BTreeSet::new());
        let (inks, purposes, loaded) = (Vec::new(), Vec::new(), Loaded::default());
        let mut me = Self { modes: theme.modes(is_color), sheets, tailwind, theme, own, others, outside: free, inks, purposes, always: None, loaded, has_look: false, three: None };
        me.find_names();
        me.inks = me.find_inks();
        me.find_purposes(outside);
        me
    }

    /// The variables that are set on the page in some mode.
    fn find_names(&mut self) {
        self.others.extend(self.theme.utilities.keys().cloned());
        for sheet in &self.sheets {
            let sets = |d: &Declaration| !takes_away(d) && !self.applies(&d.context).is_empty();
            let lines: Vec<Declaration> = sheet.declarations().into_iter().filter(sets).collect();
            let is_free = |d: &&Declaration| !d.context.iter().any(|c| c.starts_with("@layer") || c.starts_with("@theme"));
            if sheet.origin != Origin::App {
                self.outside.extend(lines.iter().filter(is_free).map(|d| d.name.clone()));
            }
            let names = lines.into_iter().map(|d| d.name);
            if sheet.origin == Origin::Package { self.others.extend(names) } else { self.own.extend(names) }
        }
        self.others.retain(|n| !self.own.contains(n));
    }

    /// A theme can have any name, such as `.dark-mode` or `[data-theme=night]`, when it changes the colour of the page. The only
    /// one beside a light page is the dark one when its page is dark.
    fn find_themes(&mut self, page: &str) {
        let find = |theme: &Theme| theme.modes(|v| is_color(v) || v == page);
        let mut modes = find(&self.theme);
        if modes == self.modes {
            return;
        }
        if let [first, other] = modes.as_slice()
            && [first, other].map(|m| self.color(m, page).is_some_and(|c| dark(&c))) == [false, true]
        {
            self.theme.make_dark(other);
            modes = find(&self.theme);
        }
        self.modes = modes;
        self.find_names();
    }

    fn sets_color(&self, name: &str) -> bool {
        self.own.contains(name) || self.own.contains(&name.replacen("--", "--color-", 1))
    }

    fn find_purposes(&mut self, outside: &[PathBuf]) {
        // The buttons can be in another package of the repository, which Tailwind is told to read.
        let own = Path::new(".").canonicalize().unwrap_or_default();
        let is_other = |f: &PathBuf| f.canonicalize().is_ok_and(|f| f.is_dir() && !own.starts_with(&f) && !is_in(&own, &f) && !f.iter().any(|part| part == "node_modules"));
        let named = self.sheets.iter().filter(|s| s.origin != Origin::Package).flat_map(sources);
        let folders: BTreeSet<PathBuf> = named.chain(outside.iter().cloned()).filter(is_other).collect();
        let folders = folders.iter().map(PathBuf::as_path).chain([Path::new(".")]);
        // Stories and tests show buttons in colours that no page has.
        let is_code = |folder: &Path, f: &PathBuf| is_checked(f.strip_prefix(folder).unwrap_or(f));
        let code: Vec<PathBuf> = folders.flat_map(|folder| styles::files(folder, &["tsx", "jsx", "ts", "js"]).into_iter().filter(move |f| is_code(folder, f))).collect();
        let code: Vec<_> = code.iter().filter_map(|f| fs::read_to_string(f).ok().map(|text| (source::read(f, &text), text))).map(|(f, t)| (t, f)).collect();
        // Tailwind's own colours count too: buttons are `bg-indigo-600` in many apps.
        let variables = self.own.iter().chain(&self.others).filter_map(|name| {
            let Some(class) = name.strip_prefix("--color-") else {
                return ["--font-", "--shadow-"].iter().any(|start| name.starts_with(start)).then(|| (name[2..].to_string(), name.clone()));
            };
            let short = format!("--{class}");
            Some((class.to_string(), if self.own.contains(&short) && self.same(name, &short) { short } else { name.clone() }))
        }).chain([("rounded".to_string(), rounded(&self.theme))]).collect();
        let plain = |css: &str| self.theme.expand(&self.modes[0], css);
        let named = self.own.iter().chain(&self.others).chain(self.theme.defaults.keys());
        let page = styles::rem(&self.sheets).map_or(16.0, |(_, pixels)| pixels);
        let names = Names { variables, plain: &plain, page, widths: widths(named, &plain) };
        let html = fs::read_to_string("index.html").unwrap_or_default();
        let parts = Parts::read(&self.sheets, &code, &html, &names);
        if let Some(page) = purpose::page(&parts, &|name| self.color(&self.modes[0], name)).filter(|page| self.own.contains(page)) {
            self.find_themes(&page);
        }
        // Classes such as `dark:bg-black` make a dark theme, also when no variable changes in it.
        if self.modes.len() == 1 && !self.dark_variant().is_empty() && purpose::turns_dark(&parts, &|name| self.color(&self.modes[0], name)) {
            self.theme.add_dark();
            self.modes = self.theme.modes(is_color);
        }
        // The switch of Trueline itself is there before anything uses it.
        let (texts, facts): (Vec<&str>, Vec<_>) = code.iter().filter(|(_, f)| !f.path.ends_with("theme-switch.tsx")).map(|(text, facts)| (text.as_str(), facts)).unzip();
        if let [first, other] = self.modes.iter().filter(|m| m.own().is_none()).collect::<Vec<_>>()[..] {
            self.always = hidden_theme(&html, [first, other], &texts, &facts).filter(|hidden| *hidden == first).map(|_| other.name.clone());
        }
        let colors: Vec<_> = self.modes.iter().map(|mode| |name: &str| self.color(mode, name)).collect();
        let themes: Vec<Shown> = self.modes.iter().zip(&colors).map(|(m, color)| Shown { is_dark: m.name.ends_with("dark"), color }).collect();
        let mut found = purpose::find(&parts, &themes);
        let used = found[0].fonts_in_use();
        let all: BTreeSet<&String> = self.own.iter().filter(|n| n.starts_with("--font-")).chain(used.iter().filter(|n| n.starts_with("--"))).collect();
        // `var(--font-lora), serif` in a variable of the app, or a rule with the variable of the framework itself.
        let behind = |n: &str| self.theme.raw(&self.modes[0], n).map_or(Some(n.to_string()), |raw| Some(raw.strip_prefix("var(")?.split([')', ',']).next()?.trim().into()));
        let unknown: Vec<(String, String)> = all.into_iter().filter(|n| self.text(&self.modes[0], n).is_none()).filter_map(|n| Some((n.clone(), behind(n)?))).collect();
        // Titles with the font of the text get it from the page.
        let body = behind(found[0].tokens.get(BODY).map_or("--font-sans", String::as_str));
        let titles = unknown.iter().filter(|(n, behind)| used.contains(n) && Some(behind) != body.as_ref());
        found[0].on_body = titles.filter_map(|(_, behind)| Some((behind.clone(), on_body(&code, behind)?))).collect();
        found[0].fonts = unknown.into_iter().filter_map(|(n, behind)| Some((n, next_font(&code, &behind)?))).collect();
        // A stylesheet that only JavaScript or a page in HTML loads can have fonts too.
        let others = styles::files(Path::new("."), &["css", "html"]).into_iter().filter_map(|f| fs::read_to_string(f).ok());
        let texts: Vec<String> = self.sheets.iter().map(|s| s.css.clone()).chain(others).collect();
        self.loaded = Loaded::read(texts.iter().chain(code.iter().map(|(text, _)| text)).map(String::as_str));
        // A new app has neither.
        let has_modules = || styles::files(Path::new("."), &["css", "scss", "sass", "less"]).iter().any(|f| f.to_string_lossy().contains(".module."));
        let is_look = |place: &Place| matches!(place, Place::Style(key) if ["color", "background", "backgroundColor", "fontFamily", "fontSize"].contains(&key.as_str()));
        let has_styles = || code.iter().any(|(_, facts)| !facts.is_without_stylesheet() && facts.texts.iter().any(|t| is_look(&t.place)));
        let is_painted = parts.have_looks() || found[0].tokens.contains_key(PAGE) || styles::has_components(&self.sheets);
        self.has_look = is_painted || has_modules() || has_styles();
        self.purposes = found;
    }

    /// What `dark:` follows: selectors, or the setting of the system.
    fn dark_variant(&self) -> Vec<String> {
        self.theme.cascade.theme_for("dark")
    }

    /// `--accent` is a pale background in shadcn. An app without `--primary` can have its main colour under that name, and
    /// another one a colour that stands out from the page too much to have text of a new component on it.
    pub(super) fn strong_by_a_quiet_name(&self) -> Vec<&'static str> {
        let mode = &self.modes[0];
        let main = self.purposes[0].tokens.get(MAIN).filter(|_| !self.sets_color("--primary"));
        let is_main = |n: &str| main.is_some_and(|main| main == n || main.strip_prefix("--color-") == Some(&n[2..]));
        let page = self.color(mode, "--background").or_else(|| self.color(mode, self.purposes[0].tokens.get(PAGE)?)).unwrap_or(Color::WHITE);
        let color = |n: &str| self.color(mode, n).or_else(|| self.color(mode, &n.replacen("--", "--color-", 1)));
        let is_strong = |n: &str| n != "--secondary" && !self.inks.contains(&n) && self.sets_color(n) && !self.sets_color(&format!("{n}-foreground"))
            && color(n).is_some_and(|c| ratio(&c.over(&page), &page) >= 1.5);
        EITHER.into_iter().filter(|n| is_main(n) || is_strong(n)).collect()
    }

    fn find_inks(&self) -> Vec<&'static str> {
        // A colour with its own text colour is a background, used or not.
        let mut inks: Vec<&'static str> =
            EITHER.into_iter().filter(|n| self.sets_color(n) && !self.sets_color(&format!("{n}-foreground"))).collect();
        if !inks.is_empty() {
            let code = styles::files(Path::new("."), &["css", "tsx", "ts", "jsx", "js", "mdx", "html"]);
            let code: Vec<String> = code.iter().filter_map(|f| fs::read_to_string(f).ok()).collect();
            inks.retain(|n| {
                let found: Vec<(bool, bool)> = code.iter().map(|text| uses(text, n)).collect();
                found.iter().any(|(ink, _)| *ink) && !found.iter().any(|(_, behind)| *behind)
            });
        }
        inks
    }

    /// The app sets variables of its own.
    pub fn has_theme(&self) -> bool {
        !self.own.is_empty() || self.three.as_ref().is_some_and(|t| t.has_look)
    }

    /// The variables with these stylesheets instead, on top of the same Tailwind.
    pub fn with(&self, sheets: &[Sheet]) -> Theme {
        styles::theme(&self.tailwind, sheets)
    }

    /// Names that the app has in its own `@theme`, which become classes.
    pub fn own_utilities(&self) -> BTreeSet<String> {
        self.own.iter().filter(|n| self.theme.utilities.contains_key(*n)).cloned().collect()
    }

    /// Fonts that new titles do not get as long as `<body>` has their variable, with what to put on `<html>` instead.
    pub fn fonts_on_body(&self) -> &BTreeMap<String, String> {
        &self.purposes[0].on_body
    }

    /// Variables with a font that only the framework sets, while the app runs. No stylesheet and no config has them.
    pub fn fonts_from_outside(&self) -> impl Iterator<Item = &String> {
        self.purposes[0].fonts.keys().filter(|name| !self.own.contains(*name) && !self.others.contains(*name))
    }

    /// The app names its own font, so it does not matter which one Tailwind has.
    pub fn sets(&self, name: &str) -> bool {
        self.own.contains(name)
    }

    /// Where Tailwind has a variable: `theme`, `inline`, or `none` for one outside of `@theme`.
    pub(super) fn place(&self, name: &str) -> &'static str {
        self.theme.cascade.theme.get(name).map_or("none", |e| if e.inline && !e.reads_itself(name) { "inline" } else { "theme" })
    }

    /// The code shows how high its buttons are.
    pub fn has_heights(&self) -> bool {
        self.purposes[0].tokens.contains_key("size.control.md")
    }

    pub fn mode_names(&self) -> Vec<&str> {
        self.modes.iter().map(|m| m.name.as_str()).collect()
    }

    /// The names in `@theme`, where Tailwind also keeps settings of its own, such as `--default-font-family`.
    pub(super) fn set_in_theme(&self) -> BTreeSet<String> {
        let in_theme = |d: &Declaration| d.context.iter().any(|c| c.starts_with("@theme"));
        self.sheets.iter().flat_map(Sheet::declarations).filter(in_theme).map(|d| d.name).collect()
    }

    /// The modes in which a block sets variables. Empty for the block of one component.
    pub fn applies(&self, context: &[String]) -> Vec<usize> {
        self.theme.applies(&self.modes, context)
    }

    /// The parts of a page where a stylesheet of the app sets variables: the selector of each, with its variables.
    pub fn parts(&self) -> BTreeMap<String, BTreeSet<String>> {
        let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for d in self.sheets.iter().filter(|s| s.origin != Origin::Package).flat_map(Sheet::declarations) {
            let cases = self.theme.cascade.cases(&d.context);
            let is_page = cases.iter().all(|c| c.facts.get(&Fact::Root) == Some(&true));
            // Nothing is inside `.card::before`, and `*` is everything.
            let selector = cascade::selector_of(&d.context).filter(|s| !is_page && !s.contains("::") && !s.contains('*')).unwrap_or_default();
            // In a list such as `.dark, .hero .panel` only some can be a mode.
            let own: Vec<&str> = split(&selector, |c| c == ',').into_iter().filter(|one| self.applies(&[one.to_string()]).is_empty()).collect();
            if !own.is_empty() {
                out.entry(own.join(", ")).or_default().insert(d.name);
            }
        }
        out
    }

    pub(super) fn text(&self, mode: &Mode, name: &str) -> Option<String> {
        self.theme.expand(mode, self.theme.raw(mode, name)?)
    }

    /// The colour of a variable, or one that is written out.
    pub(super) fn color(&self, mode: &Mode, name: &str) -> Option<Color> {
        if name.starts_with("--") { self.theme.color(mode, self.theme.raw(mode, name)?) } else { Color::parse_css(name) }
    }

    /// Both variables show the same thing in every mode.
    pub(super) fn same(&self, a: &str, b: &str) -> bool {
        self.modes.iter().all(|m| self.text(m, a).map(|t| normal(&t)) == self.text(m, b).map(|t| normal(&t)))
    }

    /// Both have one colour in every mode, also on a screen that shows more than sRGB.
    pub(super) fn is_one_color(&self, a: &str, b: &str) -> bool {
        let is_one = |m: &Mode| self.color(m, a).zip(self.color(m, b)).is_some_and(|(a, b)| a.in_srgb() && b.in_srgb() || a.css() == b.css());
        self.same(a, b) && self.modes.iter().all(is_one)
    }

    /// The colour of a variable that the app has under its usual name, and that nothing else explains.
    fn named_color(&self, name: &str) -> Option<Color> {
        let names = [name.to_string(), name.replacen("--", "--color-", 1)];
        let mine = names.iter().filter(|n| self.own.contains(*n) && !self.purposes[0].left_over.contains(name));
        mine.into_iter().find_map(|n| Color::parse_css(side(&self.text(&self.modes[0], n)?, self.modes[0].name.ends_with("dark"))))
    }

    /// The app has a main colour under its usual name, also one that cannot be read.
    pub fn has_main(&self) -> bool {
        ["--primary", "--color-primary"].iter().any(|n| self.own.contains(*n))
    }

    /// The main colour of the app, from its variables or its buttons.
    pub fn brand(&self) -> Option<Paint> {
        // Black buttons say nothing about the colour of links, so look for a colour that does.
        let used = self.purposes[0].brand.as_ref().and_then(|n| self.color(&self.modes[0], n));
        let brands: Vec<Color> = ["--primary", "--brand", "--ring", "--accent"].iter().filter_map(|n| self.named_color(n)).chain(used).collect();
        let brand = brands.iter().find(|c| c.oklch()[1] > 0.04).or(brands.first())?;
        Paint::parse(&brand.over(&Color::WHITE).css()).ok()
    }

    /// Whether the app has a colour of its own: in a variable, on its buttons, or in the config of Tailwind 3.
    pub fn has_colors(&self) -> bool {
        self.brand().is_some() || self.has_main() || self.own.iter().any(|n| self.color(&self.modes[0], n).is_some()) || self.three.as_ref().is_some_and(|t| t.has_colors)
    }

    /// A recipe that suits this app, for everything the app does not decide itself.
    pub fn recipe(&self) -> Recipe {
        let found = &self.purposes[0];
        let mut recipe = Recipe { pill: found.pill, ..Recipe::default() };
        recipe.typography.weight = found.weight.unwrap_or(recipe.typography.weight).min(700);
        let strength = |c: &Color| c.oklch()[1];
        // An app with a look and no strong colour in it would not want Trueline's blue. Its text has the only colour it has.
        let ink = || found.tokens.get(TEXT).filter(|_| self.has_look).and_then(|n| self.color(&self.modes[0], n));
        let ink = || Paint::parse(&ink()?.over(&Color::WHITE).css()).ok();
        recipe.brand = self.brand().or_else(ink).unwrap_or(recipe.brand);
        let page = found.tokens.get(PAGE).and_then(|n| self.color(&self.modes[0], n));
        let grey = ["--muted", "--border", "--background"].iter().filter_map(|n| self.named_color(n)).chain(page).max_by(|a, b| strength(a).total_cmp(&strength(b)));
        if let Some(grey) = grey.filter(|c| strength(c) < 0.05) {
            recipe.neutral.hue = Some(grey.oklch()[2].round());
            recipe.neutral.strength = (strength(&grey) / 0.02 * 10.0).round().min(10.0) / 10.0;
        }
        recipe
    }

    /// The mode that a block is about. In a list such as `.dark, .guest` that is another one for each selector.
    pub fn switches(&self, context: &[String]) -> Vec<(usize, Case)> {
        let modes = self.applies(context);
        let of = |case: &Case| modes.iter().copied().find(|mode| self.theme.holds(&self.modes[*mode], case));
        self.theme.cascade.cases(context).into_iter().filter_map(|case| Some((of(&case)?, case))).collect()
    }

    /// What switches each mode on, taken from the stylesheet: selectors, and media queries with the selector in them.
    /// Empty for a mode that is only a mix of two others.
    pub fn triggers(&self) -> Vec<Vec<String>> {
        let mut out: Vec<Vec<String>> = vec![Vec::new(); self.modes.len()];
        let own = self.sheets.iter().filter(|s| s.origin != Origin::Package).flat_map(Sheet::declarations);
        let mut blocks: Vec<Vec<String>> = own.map(|d| d.context).collect();
        blocks.dedup();
        for (mode, case) in blocks.iter().flat_map(|block| self.switches(block)) {
            let trigger = case.css().filter(|trigger| !out[mode].contains(trigger));
            out[mode].extend(trigger);
        }
        for (mode, triggers) in out.iter_mut().enumerate() {
            // A dark theme that only classes had so far, such as `dark:bg-black`.
            if triggers.is_empty() && self.modes[mode].name == "dark" && self.purposes[mode].tokens != self.purposes[0].tokens {
                triggers.extend(self.dark_variant());
            }
        }
        out
    }
}

/// The selectors of a section that goes back to the default, such as `[data-theme=light]` in a dark app.
/// Without one of its own it follows from what switches another mode on. If the code has such a part already, it does
/// nothing there today, and it should not start to. So there is no way back then.
pub(super) fn way_back(look: &Look, triggers: &[String], parts: &BTreeSet<String>) -> Vec<String> {
    let blocks = look.sheets.iter().filter(|s| s.origin != Origin::Package).flat_map(Sheet::declarations);
    let default = blocks.filter(|d| look.applies(&d.context).first() == Some(&0)).flat_map(|d| look.theme.cascade.cases(&d.context));
    let own: BTreeSet<String> = default.filter_map(|c| c.css()).filter(|s| s.starts_with(['.', '['])).collect();
    if !own.is_empty() {
        return own.into_iter().collect();
    }
    let name = &look.modes[0].name;
    let attribute = |t: &String| Some(format!("[{}=\"{name}\"]", t.strip_prefix('[')?.split_once('=')?.0));
    let usual = || if matches!(name.as_str(), "dark" | "light") { format!(".{name}") } else { format!("[data-theme=\"{name}\"]") };
    let back = if let [one] = triggers { attribute(one) } else { None }.unwrap_or_else(usual);
    if parts.contains(&back) { Vec::new() } else { vec![back] }
}
