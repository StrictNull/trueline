//! Turns the theme an app already has into token files. Nothing on screen may change.

use crate::fonts::{Loaded, next_font, on_body};
use crate::paint::{FROM_FILE, INHERIT, Names, PILL, rounded, widths};
use crate::parts::Parts;
use crate::project::{RESOLVER, resolver};
use crate::purpose::{
    self, BODY, BOX, CARD, CONTROL, FIELD_EDGE, GUTTER, HEADING, HEIGHT, HOVER, LINE, MAIN, MUTED, OVERLAY, PAGE, POPUP, Purposes, ROOM, SHADOW, SIDE, Shown, TEXT, Title,
};
use crate::styles::{self, Origin, Sheet};
use crate::taken::{Code, sources};
use crate::values::{Literal, length, length_on, literal, normal, number, show};
use serde_json::{Value, json};
use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use trueline_check::class;
use trueline_check::project::{hidden_theme, is_checked};
use trueline_check::source::{self, Place};
use trueline_export::tailwind::{DARK_VARIANT, is_in_theme};
use trueline_project::packages::is_in;
use trueline_recipe::{Paint, Recipe};
use trueline_tokens::cascade::{self, Case, Fact, split};
use trueline_tokens::contrast::{ratio, ratio_on};
use trueline_tokens::css::{Declaration, Mode, Theme};
use trueline_tokens::dtcg::{Pair, Tokens, calc, font_weight, merge, reference};
use trueline_tokens::names::{css_variable, is_private, namespace, other_name, theme_variable};
use trueline_tokens::resolver::{Input, Resolver};
use trueline_tokens::shadcn::is_theme_color;
use trueline_tokens::{Color, EXTENSION};

/// Tailwind's own theme, for when it is not installed yet. Without it `rounded-md` or `tracking-tight` would change in an app
/// that never mentions them in its stylesheet, and nobody would know which colour `bg-indigo-600` has.
pub const TAILWIND: &str = include_str!("../data/tailwind4.css");

/// Names of backgrounds in shadcn that other apps give to a colour for text.
const EITHER: [&str; 3] = ["--muted", "--secondary", "--accent"];

/// How an app looks today.
pub struct Look {
    pub sheets: Vec<Sheet>,
    /// Tailwind's own theme. It differs between versions, down to the default font.
    tailwind: String,
    pub theme: Theme,
    /// The default first.
    modes: Vec<Mode>,
    /// Variables that the app sets itself.
    own: BTreeSet<String>,
    /// Variables that Tailwind or an installed package sets.
    others: BTreeSet<String>,
    /// Variables that a stylesheet of a package sets on the page, outside of a layer. That line stays, and wins from a theme.
    outside: BTreeSet<String>,
    /// Those of `EITHER` that this app has for text, and never behind it.
    inks: Vec<&'static str>,
    /// What the code uses the app's own colours and fonts for, in each mode.
    purposes: Vec<Purposes>,
    /// The theme that the page always has, when nobody gets to see the default one.
    always: Option<String>,
    loaded: Loaded,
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
fn side(value: &str, is_dark: bool) -> &str {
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
fn takes_away(d: &Declaration) -> bool {
    d.value == "initial" && !d.name.ends_with('*') && d.context.last().is_some_and(|c| c.starts_with("@theme"))
}

fn dark(page: &Color) -> bool {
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
    fn strong_by_a_quiet_name(&self) -> Vec<&'static str> {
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
    fn place(&self, name: &str) -> &'static str {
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
    fn set_in_theme(&self) -> BTreeSet<String> {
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

    fn text(&self, mode: &Mode, name: &str) -> Option<String> {
        self.theme.expand(mode, self.theme.raw(mode, name)?)
    }

    /// The colour of a variable, or one that is written out.
    fn color(&self, mode: &Mode, name: &str) -> Option<Color> {
        if name.starts_with("--") { self.theme.color(mode, self.theme.raw(mode, name)?) } else { Color::parse_css(name) }
    }

    /// Both variables show the same thing in every mode.
    fn same(&self, a: &str, b: &str) -> bool {
        self.modes.iter().all(|m| self.text(m, a).map(|t| normal(&t)) == self.text(m, b).map(|t| normal(&t)))
    }

    /// Both have one colour in every mode, also on a screen that shows more than sRGB.
    fn is_one_color(&self, a: &str, b: &str) -> bool {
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
fn way_back(look: &Look, triggers: &[String], parts: &BTreeSet<String>) -> Vec<String> {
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

/// A token that the recipe already has.
struct Slot {
    path: String,
    kind: String,
    unit: Option<String>,
    /// Its value there, with references.
    usual: Value,
}

/// The app has this variable for something else, in the form of the stylesheet or in the one that Tailwind reads.
fn is_taken(avoid: &BTreeSet<String>, variable: &str, kind: &str) -> bool {
    let theme = theme_variable(variable, kind);
    let is_part = |n: &String, of: &str| n.strip_prefix(of).is_some_and(|rest| rest.is_empty() || rest.starts_with("--"));
    avoid.iter().any(|n| is_part(n, variable) || is_part(n, &theme))
}

/// What the new design has to work around, so that nothing looks different. `init` finds out by trying.
pub struct Bounds {
    /// Names that no new token may have, because the code uses them for something else.
    pub avoid: BTreeSet<String>,
    /// Variables that stay in the stylesheet of the app, and `@custom-variant dark`. A token with the name has the same value.
    pub keep: BTreeSet<String>,
    /// Where Tailwind has a variable of the app, when that is not where Trueline would write it.
    places: BTreeMap<String, &'static str>,
    /// Selectors that parts of a page answer to, such as `.light`.
    parts: BTreeSet<String>,
}

impl Bounds {
    pub fn new(look: &Look, code: &Code) -> Self {
        // `dark:` in the code goes on asking what it asks today, which can be something else than the tokens do.
        let own = look.three.is_none() && (look.theme.cascade.defines_dark() || code.asks_dark);
        let apart = look.three.iter().flat_map(|t| t.apart.iter().cloned());
        // Tokens have no word for `!important`.
        let forced = look.theme.cascade.rules.iter().filter(|(_, rules)| rules.iter().any(|r| r.important)).map(|(name, _)| name.clone());
        let keep = own.then(|| DARK_VARIANT.to_string()).into_iter().chain(apart).chain(forced).collect();
        // A template of shadcn had one red under both names. Then this one is for red text on a page, and not for the words on a red button.
        let is_unseen = |m: &Mode| look.color(m, "--destructive-foreground").zip(look.color(m, "--destructive")).is_some_and(|(words, on)| words.hex() == on.hex());
        let avoid = look.modes.iter().any(is_unseen).then(|| "--destructive-foreground".to_string()).into_iter().collect();
        Self { avoid, keep, places: BTreeMap::new(), parts: code.parts.clone() }
    }

    /// Takes the next way to keep a variable as it is: in the same place in Tailwind, or else in the stylesheet of the
    /// app. False when there is nothing left to try.
    pub fn narrow(&mut self, look: &Look, name: &str, is_token: bool) -> bool {
        // Tailwind 3 has no such places.
        let has_places = is_token && look.three.is_none() && !self.keep.contains(name);
        if has_places && self.places.insert(name.into(), look.place(name)).is_none() {
            return true;
        }
        // The line that stays is where it was, so the class for it can be here again.
        self.places.remove(name);
        self.keep.insert(name.into())
    }
}

/// `calc(var(--radius) - 2px)` is a value with one sum behind it: `var(--radius)` and `- 2px`.
fn sum(value: &str) -> Option<(&str, String)> {
    let inner = value.trim().strip_prefix("calc(")?.strip_suffix(')')?.trim();
    let end = if inner.starts_with("var(") { inner.find(')')? + 1 } else { inner.find(|c: char| c.is_whitespace() || c == '*' || c == '/')? };
    let rest = inner[end..].trim();
    let sign = rest.chars().next().filter(|c| "+-*/".contains(*c))?;
    let rule = format!("{sign} {}", rest[1..].trim());
    calc(&json!({ "value": 100, "unit": "px" }), &rule).ok()?;
    Some((&inner[..end], rule))
}

/// Which variable becomes which token.
struct Plan<'l> {
    look: &'l Look,
    slots: BTreeMap<String, Slot>,
    /// Variable, token path.
    tokens: BTreeMap<String, String>,
    /// `--color-coal` next to `--coal`. The exporter writes these by itself.
    aliases: BTreeMap<String, String>,
    /// Tokens that need another name, because the app uses theirs for something else: token path, variable.
    renamed: BTreeMap<String, String>,
    /// The variable this app has for supporting text, when it has the name of a background.
    quiet: Option<String>,
    /// Breakpoints that would change the app, also under another name: `container` has a width for each of them.
    without: Vec<String>,
    /// A variable that nothing on the pages uses, and the one that has its value there: `--color-primary` and `--color-brand`.
    twins: BTreeMap<String, String>,
    bounds: &'l Bounds,
}

/// What `init` says when it found nothing for one of these.
const THINGS: [(&str, &str); 7] = [
    (CARD, "the colour of cards"), (LINE, "lines"), (MUTED, "supporting text"), (CONTROL, "corners of buttons"), (BOX, "corners of cards"),
    (HEIGHT, "heights of buttons"), (GUTTER, "the edge of a page"),
];
const SIDEBAR: &str = "--sidebar-background";
pub const BREAKPOINT: &str = "--breakpoint-";
const EDGE: &str = "color.action.primary.border";
const CHOSEN: &str = "color.surface.selected";
const SECTION: &str = "space.section";
const MARKER: &str = "color.marker";
const LINK: &str = "color.text.link";
/// The style of long texts, of the text in components, and of what stands on buttons.
const READING: &str = "body.md";
const READING_STYLE: &str = "type.body.md";
const LARGE: &str = "body.lg";
const LARGE_STYLE: &str = "type.body.lg";
const SMALL_STYLE: &str = "type.body.sm";
const LABEL_STYLE: &str = "type.label.md";
/// No text of ours is smaller than 12 px.
const SMALLEST: f64 = 0.75;

impl<'l> Plan<'l> {
    fn new(look: &'l Look, recipe: &BTreeMap<String, Value>, bounds: &'l Bounds) -> Result<Self, String> {
        let (avoid, keep) = (&bounds.avoid, &bounds.keep);
        let r = resolver(recipe)?;
        let known = r.resolve(&r.inputs()[0]).map_err(|p| format!("{}: {}", p.path, p.message))?;
        let strong: Vec<&str> = look.strong_by_a_quiet_name().into_iter().chain(look.purposes[0].left_over.iter().copied()).collect();
        let is_other = |name: &str| look.inks.contains(&name) || strong.contains(&name);
        // The whole family gets another name, because `accent-pressed` beside an `accent` of the app looks like a part of that. An app
        // with `muted` for its supporting text gives `muted-foreground` the same colour.
        let firsts: Vec<&str> = strong.iter().chain(look.inks.iter().filter(|n| **n != "--muted")).copied().collect();
        let is_part = |name: &str| firsts.iter().any(|first| name.strip_prefix(first).is_some_and(|rest| rest.starts_with('-')));
        // A text style takes up several variables, so one of them cannot also be a token of its own.
        let (mut slots, mut styles, mut renamed, mut without) = (BTreeMap::new(), Vec::new(), BTreeMap::new(), Vec::new());
        for (path, t) in known.tokens.iter().filter(|(p, _)| !is_private(p)) {
            let usual = css_variable(path, &t.extensions);
            let mut name = usual.clone();
            if name.starts_with(BREAKPOINT) && avoid.contains(&name) {
                without.push(path.clone());
                continue;
            }
            let is_own = |n: &str| look.own.contains(n) || look.own.contains(&theme_variable(n, &t.kind));
            while is_other(&name) || name == usual && t.kind == "color" && is_part(&usual) || is_taken(avoid, &name, &t.kind) || name != usual && is_own(&name) {
                name = other_name(&name);
            }
            if name != usual {
                renamed.insert(path.clone(), name.clone());
            }
            if t.kind == "typography" {
                styles.push(name);
            } else {
                let unit = t.extensions[EXTENSION]["unit"].as_str().map(str::to_string);
                slots.insert(name, Slot { path: path.clone(), kind: t.kind.clone(), unit, usual: t.source.clone() });
            }
        }
        let mut me = Self { look, slots, tokens: BTreeMap::new(), aliases: BTreeMap::new(), renamed, quiet: None, without, twins: BTreeMap::new(), bounds };
        // shadcn calls it `--sidebar-background` in its theme for Tailwind 3, also after an upgrade.
        if look.own.contains(SIDEBAR) && !look.own.contains("--sidebar")
            && let Some(slot) = me.slots.remove("--sidebar")
        {
            me.renamed.insert(slot.path.clone(), SIDEBAR.into());
            me.slots.insert(SIDEBAR.into(), slot);
        }
        let in_theme = look.set_in_theme();
        for name in look.own.iter().chain(&look.others) {
            let short = name.strip_prefix("--color-").map(|n| if n == "sidebar" && me.slots.contains_key(SIDEBAR) { SIDEBAR.into() } else { format!("--{n}") });
            let slot = me.slots.get(name).or_else(|| me.slots.get(short.as_ref()?));
            if slot.is_some() && me.has_no_class(name) {
                continue;
            }
            if let Some(short) = short.filter(|s| look.own.contains(s)) {
                if look.own.contains(name) && look.same(name, &short) {
                    me.aliases.insert(name.clone(), short);
                }
            } else if let Some(slot) = slot {
                // An app that has `--color-primary` and no `--primary` keeps that name, also for its scripts.
                if look.own.contains(name) && !me.slots.contains_key(name) {
                    me.renamed.insert(slot.path.clone(), name.clone());
                }
                me.tokens.insert(name.clone(), slot.path.clone());
            } else if look.own.contains(name) && !keep.contains(name)
                && !(namespace(name).is_none() && in_theme.contains(name))
                && name[2..].chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
                && !styles.iter().any(|s| name.strip_prefix(s.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with("--")))
            {
                me.tokens.insert(name.clone(), format!("custom.{}", &name[2..]));
            }
        }
        // Quiet text has a token already. An accent is a colour of the app's own.
        if !me.tokens.values().any(|p| p == MUTED) {
            let names = look.inks.iter().filter(|n| **n != "--accent").flat_map(|n| [(*n).to_string(), n.replacen("--", "--color-", 1)]);
            let quiet = names.into_iter().find(|n| look.own.contains(n) && (keep.contains(n) || me.tokens.contains_key(n)));
            me.tokens.extend(quiet.iter().map(|n| (n.clone(), MUTED.to_string())));
            me.quiet = quiet.filter(|n| !keep.contains(n));
        }
        // A variable without a token form can be what another one refers to, so repeat until nothing changes.
        loop {
            let lost: Vec<String> = me.tokens.keys().filter(|n| look.modes.iter().any(|m| me.value(n, m).is_none())).cloned().collect();
            if lost.is_empty() {
                break;
            }
            me.tokens.retain(|n, _| !lost.contains(n));
        }
        let kept = std::mem::take(&mut me.aliases);
        me.aliases = kept.into_iter().filter(|(_, short)| me.tokens.contains_key(short)).collect();
        // The app has the name that a template gives its main button or its text, and its pages have another name for the same colour.
        // Two copies would let somebody change the token, and see nothing happen. In the stylesheet both keep a value of their own,
        // because a script, or another app with this stylesheet, may change one of them.
        for path in [MAIN, TEXT].into_iter().filter(|_| look.three.is_none()) {
            let named = me.tokens.iter().find(|(_, own)| *own == path).map(|(name, _)| name.clone());
            let other = look.purposes[0].tokens.get(path).map(|name| me.aliases.get(name).unwrap_or(name).clone());
            if let Some((named, other)) = named.zip(other)
                && named != other && me.tokens.contains_key(&other) && look.is_one_color(&named, &other) && !me.leads(&named, &other) && !me.leads(&other, &named)
            {
                me.twins.insert(named, other);
            }
        }
        Ok(me)
    }

    /// Whether a variable passes on another one in some theme, also through others.
    fn leads(&self, name: &str, to: &str) -> bool {
        let next = |mode: &Mode, name: &str| {
            let to = self.twins.get(name).map(String::as_str).or_else(|| forwards(self.look.theme.raw(mode, name)?))?;
            Some(self.aliases.get(to).map_or(to, String::as_str).to_string())
        };
        self.look.modes.iter().any(|mode| {
            let mut seen = BTreeSet::new();
            std::iter::successors(next(mode, name), |name| next(mode, name)).take_while(|name| seen.insert(name.clone())).any(|name| name == to)
        })
    }

    fn value(&self, name: &str, mode: &Mode) -> Option<Literal> {
        let l = self.typed(name, mode)?;
        (!self.is_odd(name, &l) || self.look.place(name) == "none").then_some(l)
    }

    /// A colour in `:root` has no classes. If one of its name is in the code all the same, it would start to work.
    fn has_no_class(&self, name: &str) -> bool {
        self.look.own.contains(name) && is_taken(&self.bounds.avoid, name, "color")
    }

    /// Tailwind 4 would read a colour called `--text-quiet` as a size. An app that has `--color-text-quiet` for it has the classes.
    fn is_odd(&self, name: &str, l: &Literal) -> bool {
        let is_other = || namespace(name).is_some_and(|(space, _)| space != "--color-");
        l.kind == "color" && self.look.three.is_none() && is_other() && !self.aliases.values().any(|short| short == name)
    }

    /// What else a token has to say to be written as it was: its place, its sum, and the form of a colour.
    fn extras(&self, name: &str, mode: &Mode, l: &Literal) -> Vec<(&'static str, Value)> {
        let raw = self.look.theme.raw(mode, name).unwrap_or_default();
        let place = self.bounds.places.get(name).copied().or_else(|| (self.is_odd(name, l) || self.has_no_class(name)).then_some("none"));
        let in_theme = || place.map_or_else(|| is_in_theme(name, l.kind == "color"), |place| place == "theme");
        let place = if self.look.three.is_none() && self.look.outside.contains(name) && in_theme() { Some("both") } else { place };
        let is_triple = l.kind == "color" && self.look.three.is_none() && self.look.text(mode, name).is_some_and(|t| t.trim().starts_with(|c: char| c.is_ascii_digit()));
        let rule = sum(raw).filter(|_| l.kind == "dimension").map(|(_, rule)| json!(rule));
        [("tailwind", place.map(|p| json!(p))), ("calc", rule), ("form", is_triple.then(|| json!("numbers"))), ("var", self.twins.contains_key(name).then(|| json!(false)))].into_iter().filter_map(|(k, v)| Some((k, v?))).collect()
    }

    fn typed(&self, name: &str, mode: &Mode) -> Option<Literal> {
        let raw = self.look.theme.raw(mode, name)?;
        let text = self.look.theme.expand(mode, raw)?;
        let twin = self.twins.get(name).map(|other| format!("var({other})"));
        let raw = twin.as_deref().unwrap_or(raw);
        let slot = self.tokens.get(name).and_then(|path| self.slots.values().find(|s| s.path == *path));
        let fits = |l: Literal| match slot {
            Some(s) => l.fits(&s.kind, s.unit.as_deref()),
            None => Some(l),
        };
        let target = |raw: &str| {
            let to = forwards(raw).map(|t| self.aliases.get(t).map_or(t, String::as_str)).filter(|t| *t != name)?;
            let (path, l) = (self.tokens.get(to)?, self.value(to, mode)?);
            Some(Literal { value: json!(format!("{{{path}}}")), ..l })
        };
        let summed = sum(raw).and_then(|(before, _)| target(before).or_else(|| literal(name, before))).filter(|l| l.kind == "dimension");
        fits(summed.or_else(|| target(raw)).or_else(|| literal(name, text.trim()))?)
    }

    fn moves(&self, name: &str) -> bool {
        let stays = |name: &str| self.bounds.keep.contains(name);
        !stays(name) && (self.tokens.contains_key(name) || self.aliases.get(name).is_some_and(|short| !stays(short)))
    }

    /// Tokens that no variable names, but the code shows: token path and value in this mode.
    fn purposes(&self, mode: usize) -> Vec<(&'static str, Value)> {
        let (mode, found) = (&self.look.modes[mode], &self.look.purposes[mode].tokens);
        let named = |path: &str| self.tokens.iter().find(|(_, p)| *p == path).map(|(name, _)| name);
        // The text on another button says nothing about this one. Two names for one colour are the same button.
        let same = |name: &str| found.get(MAIN).is_some_and(|other| self.look.same(name, other));
        let same_button = named(MAIN).is_none_or(|name| same(name));
        let wanted = found.iter().filter(|(path, _)| named(path).is_none() && (same_button || !path.starts_with("color.action.primary.")));
        let from_next = |name: &str| self.look.purposes[0].fonts.get(name).filter(|font| *font != INHERIT).cloned().unwrap_or_else(|| name.into());
        let font = |name: &str| self.shown(mode, name).map_or_else(|| from_next(name), |text| normal(&text));
        let usual = font("--font-sans");
        let wanted = wanted.filter(|(path, name)| **path != BODY || font(name) != usual);
        let value = |path: &str, name: &str| {
            if let Some(token) = self.token(name) {
                return Some(json!(format!("{{{token}}}")));
            }
            // Tailwind's own values are no tokens here, and neither is what the code writes out.
            let text = self.shown(mode, name)?;
            let usual = if [HEADING, BODY].contains(&path) { "--font-heading" } else { "--radius" };
            let found = literal(if name.starts_with("--") { name } else { usual }, text.trim())?;
            // A corner in `em` has no form in a token.
            let slot = self.slots.values().find(|s| s.path == path)?;
            found.fits(&slot.kind, slot.unit.as_deref()).map(|l| l.value)
        };
        // `--font-heading` for headings is what that token stands for already.
        let is_other = |(path, name): &(&&str, &String)| self.token(name).is_none_or(|token| token != **path);
        wanted.filter(is_other).filter_map(|(path, name)| Some((*path, value(path, name)?))).collect()
    }

    /// The token that stands for a variable. A font that only the framework sets has one with its name, so that others can point at it.
    fn token(&self, name: &str) -> Option<String> {
        let of_font = || self.slots.get(name).map_or_else(|| format!("custom.{}", &name[2..]), |slot| slot.path.clone());
        self.tokens.get(name).cloned().or_else(|| self.look.purposes[0].fonts.contains_key(name).then(of_font))
    }

    /// The value of a variable, or of what the code writes out.
    fn shown(&self, mode: &Mode, value: &str) -> Option<String> {
        if value.starts_with("--") { self.look.text(mode, value) } else { self.look.theme.expand(mode, value) }
    }

    /// The variable or font that a token gets from the app, by its name or by what its code shows.
    fn source(&self, path: &str) -> Option<&str> {
        let named = self.tokens.iter().find(|(_, p)| *p == path).map(|(name, _)| name);
        named.or_else(|| self.look.purposes[0].tokens.get(path)).map(String::as_str)
    }

    /// The font of some titles as the value of a token, when it is not the one that all titles have. Nothing stands for the font
    /// of the page.
    fn font(&self, font: &str) -> Option<Value> {
        let look = |font: &str| self.shown(&self.look.modes[0], font).map(|text| normal(&text));
        let body = self.source(BODY).unwrap_or("--font-sans");
        let (own, all) = (if font.is_empty() { body } else { font }, self.source(HEADING).unwrap_or(body));
        if own == all || look(own).is_some_and(|text| Some(text) == look(all)) {
            return None;
        }
        if own == body {
            return Some(json!(format!("{{{BODY}}}")));
        }
        let written = || Some(literal("--font-heading", look(own)?.trim())?.value);
        self.token(own).map(|token| json!(format!("{{{token}}}"))).or_else(written)
    }

    /// What new components take from the code, for the person who has to judge it.
    fn words(&self, files: &BTreeMap<String, Value>, default: &Input) -> Result<Vec<String>, String> {
        let usual = Recipe::default().files();
        let usual = resolver(&usual)?;
        let (usual, now) = (resolve(&usual, &usual.inputs()[0])?, resolve(&resolver(files)?, default)?);
        let shows = |t: &Tokens, path: &str| t.color(path).map(|c| c.hex()).or_else(|| Some(t.tokens.get(path)?.value.to_string()));
        let (first, found) = (self.purposes(0), &self.look.purposes);
        // What the usual design of Trueline has too needs no words.
        let differs = first.iter().filter(|(path, _)| shows(&usual, path) != shows(&now, path) && !(*path == MAIN && found[0].rival.is_some()));
        let mut out: Vec<String> = differs.filter_map(|(path, _)| {
            let said = found[0].said.get(path)?;
            // The app does not follow this token, so one change is not enough.
            let twice = || self.written_out(path).and_then(|_| Some(format!("{}, and it is still written out there, so change it in both places)", said.strip_suffix(')')?)));
            Some(twice().unwrap_or_else(|| said.clone()))
        }).collect();
        if let Some([(main, n), (other, more)]) = &found[0].rival {
            out.push(format!("the main button is {main} (on {n} of yours), but {more} of yours are {other}"));
        }
        out.extend(self.twins.iter().map(|(name, other)| {
            let what = if self.tokens.get(name).is_some_and(|path| path == MAIN) { "main button" } else { "text" };
            format!("your {what} has {other}, so the token of {name} points at that one now")
        }));
        if let Some(theme) = &self.look.always {
            out.insert(0, format!("the app always shows its {theme} theme, so nobody sees the values of {}", self.look.modes[0].name));
        }
        // Trueline's own go the other way where the text would get too faint on a paler button.
        if let ([Some(page), Some(rest), Some(hover)], true) = ([PAGE, MAIN, HOVER].map(|path| now.color(path)), found[0].fades) {
            let [far, near] = [&hover, &rest].map(|c| (c.oklch()[0] - page.oklch()[0]).abs());
            let way = if hover.oklch()[0] < rest.oklch()[0] { "darker" } else { "lighter" };
            out.extend((far > near).then(|| format!("your main button gets paler under the pointer, and new ones {way}, so that their text stays readable")));
        }
        let unit = styles::rem(&self.look.sheets).map_or(16.0, |(_, pixels)| pixels);
        let px = |rem: f64| (rem * unit * 10.0).round() / 10.0;
        if let Some((name, rem)) = found[0].common {
            out.push(format!("most of your buttons are {}px, {}", px(rem), if name == "sm" { "the small size" } else { "the large size" }));
        }
        let [height, corner, dialog, menu, room] = self.shapes(&now).map(|shape| shape.map(|(_, words)| words));
        let new_corner = || format!("have a corner of {}px", px(length_on(&show(&now.tokens[POPUP].value), unit).map_or(0.0, |l| l.rem())));
        let fields: Vec<String> = [height, corner].into_iter().flatten().collect();
        if !fields.is_empty() {
            out.push(format!("fields are {}, but new ones are like buttons", joined(&fields)));
        }
        out.extend(match (dialog, menu) {
            (Some(dialog), Some(menu)) => Some(format!("dialogs are {dialog}, and menus {menu}, but new ones {}", new_corner().replacen("have", "share", 1))),
            (Some(dialog), None) => Some(format!("dialogs are {dialog}, but new ones {}", if found[0].menu.is_some() { "are like menus".into() } else { new_corner() })),
            (None, Some(menu)) => Some(format!("menus are {menu}, but new ones {}", if found[0].dialog.is_some() { "are like dialogs".into() } else { new_corner() })),
            (None, None) => None,
        });
        out.extend(room.map(|room| format!("dialogs have {room} of space inside, but new ones are like cards")));
        out.extend(found[0].capitals.as_ref().map(|em| {
            let wide = if matches!(em.as_str(), "" | "0em") { String::new() } else { format!(" with {em} between the letters") };
            format!("your buttons are in capitals{wide}, and new ones are not")
        }));
        let size = |t: &Tokens, style: &str| t.tokens.get(&format!("type.{style}")).map(|t| show(&t.value["fontSize"]));
        if let Some((style, rem)) = self.text().filter(|(style, _)| size(&now, style) != size(&usual, style)) {
            let why = found[0].text.filter(|own| *own < rem).map_or("as on the page".into(), |own| format!("the page has {}px, and that is hard to read", px(own)));
            out.push(format!("{} is {}px ({why})", if style == UNDER { "text in components" } else { "normal text" }, px(rem)));
        }
        out.extend(found[0].text_weight.map(|weight| format!("normal text has a weight of {weight} (as on the page)")));
        out.extend(self.words_of_titles(&usual, &now));
        let [page, part] = found[0].letters.each_ref().map(Option::as_deref);
        let shaped = if page == part { vec![("titles", page)] } else { vec![("titles of pages", page), ("titles of parts of a page", part)] };
        out.extend(shaped.into_iter().filter_map(|(what, class)| Some(format!("{what} have {}, which also sets the shape of the letters, and new ones do not", class?))));
        out.extend(self.other(0, &now, TEXT).map(|name| format!("titles are {name}, but new ones have the colour of the text")));
        // What people have to choose themselves, or leave as it is.
        let is_open = |path: &str| !self.tokens.values().any(|p| p == path) && !first.iter().any(|(p, _)| *p == path);
        // A browser skips a line with such a font, also when it has others.
        let is_lost = |font: &&String| self.token(font).is_none() && self.shown(&self.look.modes[0], font).is_none();
        let lost = |path: &str| found[0].tokens.get(path).filter(|_| is_open(path)).filter(is_lost);
        let text = lost(BODY);
        for (what, font) in [("text has Tailwind's own font", text), ("headings have the font of the text", lost(HEADING).filter(|font| Some(*font) != text))] {
            out.extend(font.map(|font| format!("{what}, because your line with {} needs a variable that no file here sets", purpose::first_font(font))));
        }
        if is_open(MAIN) {
            let main = now.color(MAIN).map(|c| c.hex()).unwrap_or_default();
            out.push(format!("no button stands out as the main one, so new ones are {main}"));
        }
        let open: Vec<String> = THINGS.iter().filter(|(path, _)| is_open(path) && !(*path == CONTROL && found[0].pill)).filter_map(|(path, what)| {
            Some(format!("{what} (now {})", show(&now.tokens.get(*path)?.value)))
        }).collect();
        if !open.is_empty() {
            out.push(format!("nothing clear was found for {}", joined(&open)));
        }
        if self.surface(PAGE, 0).is_none() {
            let page = now.color(PAGE).map(|c| c.hex()).filter(|hex| hex != "#ffffff").unwrap_or_else(|| "white".into());
            out.push(format!("the page is {page} (your code does not clearly say another colour)"));
        }
        for (i, mode) in self.look.modes.iter().enumerate().skip(1) {
            let own = self.purposes(i).into_iter().filter(|(path, _)| found[i].tokens.get(path) != found[0].tokens.get(path));
            let own: Vec<_> = own.filter_map(|(path, _)| found[i].said.get(path).cloned()).collect();
            if !own.is_empty() {
                let file = files[RESOLVER]["modifiers"]["theme"]["contexts"][&mode.name][0]["$ref"].as_str().unwrap_or(DARK);
                out.push(format!("in {} {} (design/{file})", mode.name, joined(&own)));
            }
        }
        Ok(out)
    }

    /// Height and corner of the app's own fields where buttons have others, and the corner of its dialogs where menus have another
    /// one, in words for the guide and for what `init` says. New fields have those of buttons, and new dialogs that of menus.
    fn shapes(&self, now: &Tokens) -> [Option<(String, String)>; 5] {
        let found = &self.look.purposes[0];
        let unit = styles::rem(&self.look.sheets).map_or(16.0, |(_, pixels)| pixels);
        let rem = |css: &str| {
            let text = if css.starts_with("--") { self.look.text(&self.look.modes[0], css)? } else { css.into() };
            length_on(&text, unit).map(|l| l.rem())
        };
        let new = |path: &str| rem(&show(&now.tokens.get(path)?.value));
        let is_off = |own: f64, new: f64| (own - new).abs() * unit >= 1.0;
        let height = found.field[0].as_deref().and_then(rem).filter(|own| new(HEIGHT).is_some_and(|new| is_off(*own, new)));
        let height = height.map(|h| (format!("are {}rem high", (h * 100.0).round() / 100.0), format!("{}px high", (h * unit).round())));
        // From here on any corner is fully round.
        const ROUND: f64 = 6.0;
        let corner = |own: &Option<String>, path: &str| {
            let name = own.as_deref()?;
            let size = if name == PILL { ROUND } else { rem(name)?.min(ROUND) };
            // Fully round buttons have a corner of half their height, and more than that looks the same.
            let is_round = |new: f64| path == CONTROL && found.pill && size > new;
            new(path).filter(|new| is_off(size, new.min(ROUND)) && !is_round(*new))?;
            let round = format!("{}px round at the corners", (size * unit * 10.0).round() / 10.0);
            Some(match name.strip_prefix("--radius-") {
                _ if name == PILL => ("have `rounded-full`".into(), "fully round".into()),
                Some(class) => (format!("have `rounded-{class}`"), round),
                None => (format!("have corners of {}rem", number(size)), round),
            })
        };
        let room = found.room.as_deref().and_then(rem).filter(|own| new(ROOM).is_some_and(|new| is_off(*own, new)));
        let room = room.map(|room| (format!("have {}rem", number(room)), format!("{}px", (room * unit).round())));
        [height, corner(&found.field[1], CONTROL), corner(&found.dialog, POPUP), corner(&found.menu, POPUP), room]
    }

    /// The class for a text style, which has another name when the app uses the usual one for something else.
    fn class_of(&self, style: &str) -> String {
        self.renamed.get(style).map_or_else(|| format!("text-{}", style["type.".len()..].replace('.', "-")), |name| name[2..].to_string())
    }

    /// `border-[var(--line)]` is `border-line` in the new theme, and `check --fix` writes it so.
    fn by_name(&self, classes: &str) -> String {
        let named = |class: &str| {
            let (before, rest) = class.split_once("[var(--").filter(|_| self.look.three.is_none())?;
            let (name, after) = rest.split_once(")]")?;
            let variable = format!("--{name}");
            let color = self.value(&variable, &self.look.modes[0]).filter(|l| l.kind == "color" && self.tokens.contains_key(&variable))?;
            let has_class = self.bounds.places.get(&variable) != Some(&"none") && !self.is_odd(&variable, &color) && !self.has_no_class(&variable);
            has_class.then(|| format!("{before}{}{after}", &theme_variable(&variable, "color")["--color-".len()..]))
        };
        classes.split(' ').map(|class| named(class).unwrap_or_else(|| class.to_string())).collect::<Vec<_>>().join(" ")
    }

    /// Where the page says a colour itself, when no token stands for that. A new value of the token leaves the page as it is.
    fn written_out(&self, path: &str) -> Option<&'static str> {
        let found = &self.look.purposes[0];
        let on = found.on_page.get(path)?;
        let is_named = self.tokens.values().any(|other| other == path);
        found.tokens.get(path).filter(|name| !is_named && self.token(name).is_none()).map(|_| *on)
    }

    /// The text style that gets the size of the text on the page, and that size in rem. A phone zooms in on a field with less
    /// than 16 px, and fields have the usual style there. So when the app has smaller text, the small style is the normal one.
    fn text(&self) -> Option<(&'static str, f64)> {
        let rem = self.look.purposes[0].text?;
        if rem < 1.0 { Some((UNDER, rem.max(SMALLEST))) } else { (rem > 1.0).then_some((READING, rem)) }
    }

    /// The colour that the app draws something in, when it is another one than new parts get from the token.
    fn other(&self, i: usize, now: &Tokens, path: &str) -> Option<&String> {
        let name = self.look.purposes[i].drawn.get(path)?.0.as_ref()?;
        let (own, new) = (self.look.color(&self.look.modes[i], name)?, now.color(path)?);
        // In letters one near black looks like another.
        let is_near = path == TEXT && (own.oklch()[0] - new.oklch()[0]).abs() < 0.1 && purpose::apart(&own, &new) < 0.1;
        (own.hex() != new.hex() && !is_near).then_some(name)
    }

    /// Tokens that say what new parts look like, while the app has parts that look different, and how to describe them then.
    fn exceptions(&self, files: &BTreeMap<String, Value>, themes: &[(usize, Input)]) -> Result<Vec<(&'static str, String)>, String> {
        let r = resolver(files)?;
        let all = themes.iter().map(|(i, input)| Ok((*i, resolve(&r, input)?))).collect::<Result<Vec<_>, String>>()?;
        let found = &self.look.purposes[0];
        let [height, corner, dialog, menu, room] = self.shapes(&all[0].1).map(|shape| shape.map(|(words, _)| words));
        let mut out: Vec<(&str, String)> = Vec::new();
        let mut say = |path: &'static str, words: Option<String>| out.extend(words.map(|words| (path, words)));
        let common = found.common.map(|(name, rem)| {
            let class = self.renamed.get(&format!("size.control.{name}")).map_or_else(|| format!("control-{name}"), |own| own.replacen("--spacing-", "", 1));
            format!("Most buttons in this app are {}rem, as in `h-{class}`.", number(rem))
        });
        say(HEIGHT, match (height, common) {
            (Some(own), common) => Some(format!("Buttons. Fields in this app {own}.{}", common.map(|words| format!(" {words}")).unwrap_or_default())),
            (None, common) => common.map(|words| format!("Buttons, inputs and selects. {words}")),
        });
        say(CONTROL, corner.map(|own| format!("Buttons. Fields in this app {own}.")));
        say(POPUP, match (dialog, menu) {
            (Some(dialog), Some(menu)) => Some(format!("New dialogs and menus. Dialogs in this app {dialog}, and menus {menu}.")),
            (Some(dialog), None) => Some(format!("Menus and popovers. Dialogs in this app {dialog}.")),
            (None, Some(menu)) => Some(format!("Dialogs. Menus in this app {menu}.")),
            (None, None) => None,
        });
        let new = if found.mixed.contains(ROOM) { "new " } else { "" };
        say(ROOM, match room {
            Some(own) => Some(format!("Padding inside {new}cards. Dialogs in this app {own}.")),
            None => (!new.is_empty()).then(|| "Padding inside new cards and dialogs.".into()),
        });
        let layout = found.layout.map(|(phone, wide)| {
            let wide = match wide {
                Some(wide) if wide == phone => String::new(),
                Some(wide) => format!(", and {}rem on a wide screen", number(wide)),
                None => " on a phone, and not always the same on a wide screen".into(),
            };
            format!(" Pages inside the layout of this app get {}rem from it{wide}.", number(phone))
        });
        say(GUTTER, match (found.wide_edge, layout) {
            (Some(Some(wide)), layout) => Some(format!("Page edge on a phone. On a wide screen, pages in this app have {}rem.{}", number(wide), layout.unwrap_or_default())),
            // The layout is all that is known, and says it itself.
            (Some(None), Some(layout)) => Some(format!("Page edge on a phone.{layout}")),
            (Some(None), None) => Some("Page edge on a phone. On a wide screen, pages in this app do not all have the same.".into()),
            (None, Some(layout)) => Some(format!("Page edge.{layout}")),
            _ => found.mixed.contains(GUTTER).then(|| "Page edge of a new page.".into()),
        });
        say(SECTION, (!self.tokens.values().any(|own| own == SECTION)).then(|| "Between sections of a new page.".into()));
        let guesses = self.purposes(0);
        let shows = |name: &str| self.shown(&self.look.modes[0], name).map(|text| normal(&text));
        // The page can have the font of the theme, and then nothing was guessed. It is a second place all the same.
        let is_usual = |path: &str| path == BODY && found.tokens.get(BODY).and_then(|font| shows(font)).is_some_and(|font| shows("--font-sans") == Some(font));
        let in_both = |path: &str| {
            let on = found.in_both.get(path).filter(|_| guesses.iter().any(|(own, _)| *own == path) || is_usual(path))?;
            Some(format!("It is written out {on} too, so change it in both places."))
        };
        say(BODY, in_both(BODY).map(|words| format!("Font of the text. {words}")));
        say(HEADING, in_both(HEADING).map(|words| format!("Font of titles. {words}")));
        // A font can come from a variable that nothing here sets. No token has that, so the line of the app stays, and counts.
        for (path, name) in [("font.family.sans", "--font-sans"), ("font.family.serif", "--font-serif"), ("font.family.mono", "--font-mono")] {
            let stays = self.look.own.contains(name) && !self.tokens.contains_key(name) && self.look.three.is_none();
            let own = self.look.theme.raw(&self.look.modes[0], name).filter(|_| !found.fonts.contains_key(name));
            say(path, stays.then(|| match own.filter(|raw| forwards(raw).is_some()) {
                Some(raw) => format!("The stylesheet of the app sets `{name}` itself, to `{}`. The class has that font, so change it there.", raw.trim()),
                None => format!("The stylesheet of the app sets `{name}` itself, so change it there too."),
            }));
        }
        say(MAIN, found.rival.as_ref().zip(found.rival_class.as_ref()).map(|([(_, n), (_, more)], class)| {
            format!("The one main action on a screen. {more} buttons in this app have `{}`, and {n} have this one.", self.by_name(class))
        }));
        say(SHADOW, match &found.shadow {
            Some((class, _)) if class == "shadow-raised" => None,
            Some((class, all)) => {
                let what = if class.is_empty() { "no shadow".into() } else { format!("`{class}`") };
                Some(format!("New cards. {} in this app have {what}.", if *all { "Those" } else { "Most of those" }))
            }
            None => found.mixed.contains(SHADOW).then(|| "New cards.".into()),
        });
        say(LABEL_STYLE, found.capitals.as_ref().map(|em| {
            let wide = if matches!(em.as_str(), "" | "0em") { String::new() } else { format!(" with {em} between the letters") };
            format!("Buttons, fields and tabs. Buttons in this app are in capitals{wide}.")
        }));
        if let Some((_, rem)) = self.text().filter(|(style, _)| *style == UNDER) {
            let unit = styles::rem(&self.look.sheets).map_or(16.0, |(_, pixels)| pixels);
            say(SMALL_STYLE, Some("Normal text of this app, and supporting text.".into()));
            let px = |rem: f64| (rem * unit * 10.0).round() / 10.0;
            let like = found.text.filter(|own| *own < rem).map_or(format!("{}px, as in `{}`", px(rem), self.class_of(SMALL_STYLE)), |own| format!("{}px, and new parts have `{}`", px(own), self.class_of(SMALL_STYLE)));
            say(READING_STYLE, Some(format!("Long texts to read. Normal text in this app is {like}.")));
        } else if let Some(small) = found.small {
            let style = if small < 1.0 { SMALL_STYLE } else { LARGE_STYLE };
            let like = all[0].1.tokens.get(style).and_then(|t| length(&show(&t.value["fontSize"]))).is_some_and(|l| (l.rem() - small).abs() < 1e-6);
            let like = if like { format!(", as in `{}`", self.class_of(style)) } else { String::new() };
            say(READING_STYLE, Some(match small < 1.0 {
                true => format!("Long texts to read. Most text in this app is smaller, often {}rem{like}.", number(small)),
                false => format!("Normal reading text. Most text in this app is larger, often {}rem{like}.", number(small)),
            }));
        }
        let page = |path: &str| self.written_out(path).map(|on| format!("It is written out {} too, so change it in both places.", if on.contains(' ') { "in the code" } else { "on the page" }));
        let always = self.look.always.as_ref().map(|theme| format!("This app always shows its {theme} theme, so people see the values of that one."));
        let words = [page(PAGE), always].into_iter().flatten().collect::<Vec<_>>().join(" ");
        say(PAGE, (!words.is_empty()).then(|| format!("The page itself. {words}")));
        say(TEXT, page(TEXT).map(|words| format!("Normal text. {words}")));
        for (path, (name, class)) in &found.drawn {
            if name.is_some() && !all.iter().any(|(i, now)| self.other(*i, now, path).is_some()) {
                continue;
            }
            let class = self.by_name(class);
            out.push((path, match *path {
                OVERLAY => format!("Menus and popovers. Dialogs in this app have `{class}`{}.", if name.is_none() { ", which lets the page through" } else { "" }),
                SIDE => format!("For a new sidebar. The one in this app has `{class}`."),
                FIELD_EDGE => {
                    let page = all[0].1.color(PAGE).unwrap_or(Color::WHITE);
                    let own = name.as_ref().and_then(|name| self.look.color(&self.look.modes[0], name));
                    let is_pale = own.is_some_and(|own| ratio_on(&own, &page, &page) < 3.0);
                    let why = if is_pale { ", which is paler than the 3:1 that WCAG asks for" } else { "" };
                    format!("Edges of inputs, checkboxes and outline buttons. Fields in this app have `{class}`{why}.")
                }
                CARD => format!("Cards and panels. Many in this app have `{class}`, which lets the page through."),
                TEXT => format!("Normal text. Titles in this app have `{class}`.{}", page(TEXT).map(|words| format!(" {words}")).unwrap_or_default()),
                _ => format!("Selected text. This app has a colour of its own for it, in `{class}`."),
            }));
        }
        Ok(out)
    }

    /// The size of new titles where the app decides it and where it does not, and a font that only some of them have.
    fn words_of_titles(&self, usual: &Tokens, now: &Tokens) -> Vec<String> {
        let found = &self.look.purposes[0];
        let unit = styles::rem(&self.look.sheets).map_or(16.0, |(_, pixels)| pixels);
        let px = |rem: &f64| format!("{}px", (rem * unit * 10.0).round() / 10.0);
        let size = |t: &Tokens, style: &str| t.tokens.get(&format!("type.{style}")).and_then(|t| length(&show(&t.value["fontSize"]))).map_or(0.0, |l| l.rem());
        let place = |of: &str| match of {
            "dialogs" => "in dialogs".into(),
            "sections" => "above sections".into(),
            _ => format!("on {of}"),
        };
        let range = |[small, wide]: &[f64; 2]| if small < wide { format!("{} to {}", px(small), px(wide)) } else { px(wide) };
        let own: Vec<(&str, &Title)> = LEVELS[..3].iter().filter_map(|style| Some((*style, found.titles.get(style)?))).collect();
        let mut fonts: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for title in own.iter().map(|(_, title)| *title).chain(&found.large) {
            if let Some((font, token)) = title.font.as_ref().and_then(|font| Some((font, self.font(font)?))) {
                let is_body = token == json!(format!("{{{BODY}}}"));
                fonts.entry(if is_body { "the font of the text".into() } else { purpose::first_font(font) }).or_default().push(place(title.of));
            }
        }
        let (same, moved): (Vec<_>, Vec<_>) = own.into_iter().partition(|(style, title)| size(now, style) == title.size[1]);
        let mut out = Vec::new();
        if same.iter().any(|(style, title)| title.size[1] != size(usual, style)) {
            let same: Vec<String> = same.iter().map(|(_, title)| format!("{} {}", range(&title.size), place(title.of))).collect();
            out.push(format!("titles are {} (as in your own)", joined(&same)));
        }
        let least = size(now, UNDER);
        let (small, moved): (Vec<_>, Vec<_>) = moved.into_iter().partition(|(style, title)| title.size[1] < least && size(now, style) == least);
        out.extend(moved.iter().map(|(style, title)| {
            format!("titles are {} {}, so that no part of a page has a larger one (yours are {})", px(&size(now, style)), place(title.of), range(&title.size))
        }));
        if !small.is_empty() {
            let (places, mut yours): (Vec<String>, Vec<String>) = small.iter().map(|(_, title)| (place(title.of), range(&title.size))).unzip();
            yours.dedup();
            out.push(format!("titles are {} {}, so that the text under them is not larger (yours are {})", px(&least), joined(&places), joined(&yours)));
        }
        out.extend(found.others.as_ref().filter(|title| title.capitals).map(|title| {
            let size = if title.size[1] > 0.0 { format!(" of {}", px(&title.size[1])) } else { String::new() };
            format!("titles {} are small capitals{size}, and new ones are not", place(title.of))
        }));
        let upper: Vec<String> = LEVELS[..3].iter().filter_map(|style| found.titles.get(style)).filter(|title| title.is_upper).map(|title| place(title.of)).collect();
        if !upper.is_empty() {
            out.push(format!("titles {} are in capitals, and new ones are not", joined(&upper)));
        }
        let open = found.unclear.iter().map(|(style, of, sizes)| (size(now, style), size(usual, style), of, sizes)).filter(|(new, _, _, sizes)| **sizes != [*new]);
        let (mut yours, mut news, mut is_usual) = (Vec::new(), Vec::new(), true);
        for (new, own, of, sizes) in open {
            // Two of the same size would have been clear.
            let sizes = match sizes.as_slice() {
                [one] => format!("the only one is {}", px(one)),
                [first, _, .., last] if sizes.len() > 2 => format!("yours are {} to {}", px(first), px(last)),
                all => format!("yours are {}", joined(&all.iter().map(px).collect::<Vec<_>>())),
            };
            yours.push(format!("{} ({sizes})", place(of)));
            news.push(px(&new));
            is_usual &= new == own;
        }
        if !yours.is_empty() {
            let whose = if is_usual { "Trueline's own " } else { "" };
            out.push(format!("no clear size was found for titles {}, so new ones have {whose}{}", joined(&yours), joined(&news)));
        }
        out.extend(fonts.into_iter().map(|(font, places)| format!("titles {} have {font}", joined(&places))));
        out
    }

    /// The colour of the page or of a card in a mode, when the app says it.
    fn surface(&self, path: &str, mode: usize) -> Option<Color> {
        let named = self.tokens.iter().find(|(_, other)| *other == path).map(|(name, _)| name);
        named.or_else(|| self.look.purposes[mode].tokens.get(path)).and_then(|name| self.look.color(&self.look.modes[mode], name))
    }

    /// Every token that the app decides in a mode: with a name, with what its code shows, or because it follows from one of
    /// those. The second part has the values that no variable gives.
    fn decided(&self, mode: usize) -> (BTreeSet<String>, Vec<(String, Value)>) {
        let mut all: BTreeSet<String> = self.tokens.values().cloned().collect();
        // A guess that is the same as the recipe leaves the token to the recipe, which has other values for other densities.
        // Heights belong together, so one that differs takes the others along.
        let guesses = self.purposes(mode);
        let group = |path: &'static str| if path.starts_with("size.control.") { "size.control" } else { path };
        let differs = |(path, value): &&(&str, Value)| !self.slots.values().any(|s| s.path == *path && s.usual == *value);
        let own: BTreeSet<&str> = guesses.iter().filter(differs).map(|(path, _)| group(path)).collect();
        let own = guesses.into_iter().filter(|(path, _)| own.contains(group(path)));
        let mut values: Vec<(String, Value)> = own.map(|(path, value)| (path.to_string(), value)).collect();
        all.extend(values.iter().map(|(path, _)| path.clone()));
        let [page, card] = [PAGE, CARD].map(|path| self.surface(path, mode));
        let mut follow = |path: String, from: &str| {
            if all.contains(from) && all.insert(path.clone()) {
                values.push((path, json!(format!("{{{from}}}"))));
            }
        };
        // A recipe gives a pale fill a darker edge. Around a colour of the app that would be a line in another colour.
        for name in ["primary", "danger"] {
            follow(format!("color.action.{name}.border"), &format!("color.action.{name}.bg"));
        }
        // Cards have the colour of the page, but nobody wants all of them in a strong one. What lies on top, and what people write
        // in, has the lightest colour of the two.
        let lightness = |c: Option<Color>| c.map_or(0.0, |c| c.oklch()[0]);
        let on_top = if lightness(card) > lightness(page) { CARD } else { PAGE };
        if page.is_none_or(|c| c.oklch()[1] < 0.05) {
            follow(CARD.into(), PAGE);
        }
        if on_top == CARD || page.is_none_or(|c| c.oklch()[1] < 0.05) {
            follow("color.surface.overlay".into(), on_top);
            follow("color.surface.field".into(), on_top);
        }
        (all, values)
    }
}

/// `a, b and c`
pub fn joined(words: &[impl Borrow<str>]) -> String {
    match words {
        [others @ .., last] if !others.is_empty() => format!("{} and {}", others.join(", "), last.borrow()),
        _ => words.concat(),
    }
}

pub fn at<'v>(doc: &'v Value, path: &str) -> Option<&'v Value> {
    path.split('.').try_fold(doc, |v, key| v.get(key))
}

pub fn put(doc: &mut Value, path: &str, token: Value) {
    let mut slot = doc;
    for key in path.split('.') {
        if !slot.is_object() {
            *slot = json!({});
        }
        slot = &mut slot[key];
    }
    *slot = token;
}

/// Removes how a colour is written, and what is empty without that.
fn drop_form(token: &mut Value) {
    let Some(all) = token.get_mut("$extensions").and_then(Value::as_object_mut) else { return };
    let ours = all.get_mut(EXTENSION).and_then(Value::as_object_mut);
    if ours.is_some_and(|o| o.shift_remove("form").is_some() && o.is_empty()) {
        all.shift_remove(EXTENSION);
    }
    if all.is_empty() {
        token.as_object_mut().expect("it has extensions").shift_remove("$extensions");
    }
}

/// Removes a token, and the groups that are empty without it.
pub fn remove(doc: &mut Value, path: &str) {
    let Some(group) = doc.as_object_mut() else { return };
    match path.split_once('.') {
        None => _ = group.shift_remove(path),
        Some((key, rest)) => {
            if let Some(child) = group.get_mut(key) {
                remove(child, rest);
                if child.as_object().is_some_and(|c| c.keys().all(|k| k.starts_with('$'))) {
                    group.shift_remove(key);
                }
            }
        }
    }
}

/// Every token in a file: path, token.
fn tokens<'v>(doc: &'v Value, path: &str, out: &mut Vec<(String, &'v Value)>) {
    if doc.get("$value").is_some() {
        return out.push((path.to_string(), doc));
    }
    for (key, child) in doc.as_object().into_iter().flatten().filter(|(k, _)| !k.starts_with('$')) {
        tokens(child, &if path.is_empty() { key.clone() } else { format!("{path}.{key}") }, out);
    }
}

/// Adds the words of a comment to what a token is for.
pub fn describe(token: &mut Value, note: &str) {
    let known = token["$description"].as_str().map(|d| format!("{d} ")).unwrap_or_default();
    token["$description"] = json!(format!("{known}{note}"));
}

/// Takes away what the usual value of a token was made from. The app has a value of its own for it.
fn drop_origin(token: &mut Value) {
    let about = token["$description"].as_str().and_then(|d| d.split_once(MADE_FROM)).map(|(about, _)| json!(about));
    if let Some(about) = about {
        token["$description"] = about;
    }
}

/// A token file that begins with what the app says about its theme.
fn with_words(doc: Value, words: Option<&Vec<String>>) -> Value {
    let Some(words) = words else { return doc };
    let mut out = json!({ "$description": words.join(" ") });
    merge(&mut out, &doc);
    out
}

pub struct Adopted {
    /// Token files, by their path in `design/`.
    pub files: BTreeMap<String, Value>,
    /// The app's stylesheets without the variables that are tokens now.
    pub sheets: BTreeMap<PathBuf, String>,
    /// Variables that are tokens now, with the other names for them.
    pub moved: BTreeSet<String>,
    /// Variables that stay in the stylesheet, because the app would look different without them there.
    pub left: Vec<String>,
    /// Variables with a token of their own, which the generated stylesheet sets now.
    pub names: BTreeSet<String>,
    /// What new components take from the code, in words.
    pub purposes: Vec<String>,
    /// Parts of Tailwind's own theme that the app switches off, such as `--color-*`.
    pub clear: Vec<String>,
    /// Stylesheets of other packages in the repository.
    pub shared: Vec<Shared>,
}

/// A stylesheet of another package, which stays as it is.
pub struct Shared {
    pub path: PathBuf,
    /// How many of its variables are tokens now.
    pub moved: usize,
    /// Those that the app still has from there.
    pub left: Vec<String>,
}

const DARK: &str = "tokens/modes/dark.json";
/// What follows this in a description is about the usual value of a token.
pub const MADE_FROM: &str = " Made from ";
/// What the description of a text style says when its size does that.
pub const SHRINKS: &str = "Shrinks on small screens.";
/// What the file with the ranges says in an app that has colours of its own.
pub const NOT_THESE: &str = "They are for what the app has no colour for. Its own colours are in semantic.json, and a change here does not reach them.";
const TITLES: [&str; 6] = ["display.lg", "display.md", "title.lg", "title.md", "heading.md", "heading.sm"];
/// Those that have an order: a page never has a smaller title than something in it.
const LEVELS: [&str; 4] = ["title.lg", "title.md", "heading.md", "heading.sm"];
const LABELS: [&str; 3] = ["label.lg", "label.md", "label.sm"];
/// The text that components have under their titles.
const UNDER: &str = "body.sm";
const WEIGHTS: [(u16, &str); 4] = [(400, "regular"), (500, "medium"), (600, "semibold"), (700, "bold")];
pub const SEMANTIC: &str = "tokens/semantic.json";
const PRIMITIVE: &str = "tokens/primitive.json";

pub fn adopt(look: &Look, recipe: &BTreeMap<String, Value>, bounds: &Bounds) -> Result<Adopted, String> {
    let plan = Plan::new(look, recipe, bounds)?;
    let mut sheets = BTreeMap::new();
    let mut notes: BTreeMap<(String, usize), String> = BTreeMap::new();
    let mut moved = BTreeSet::new();
    // What the app writes in a mode of its own, by mode. It stays there, also when the value is the same. So does what a package
    // writes there: its line stays, and on a part of a page with that mode it wins when the tokens say nothing about it.
    let own_name = |name: &str| plan.aliases.get(name).cloned().unwrap_or_else(|| name.to_string());
    let mut written = BTreeSet::new();
    for d in look.sheets.iter().filter(|s| s.origin != Origin::App).flat_map(Sheet::declarations) {
        let modes = look.applies(&d.context);
        if modes.first().is_some_and(|mode| *mode != 0) {
            written.extend(modes.into_iter().map(|mode| (mode, own_name(&d.name))));
        }
    }
    let mut clear = Vec::new();
    // What the app says about a whole theme, by mode.
    let mut about: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let first = look.sheets.iter().take_while(|s| Some(&s.path) != look.sheets.last().map(|main| &main.path)).count();
    for (i, sheet) in look.sheets.iter().enumerate().filter(|(_, s)| s.origin == Origin::App && s.is_last()) {
        // Behind the tokens this line would switch them off too. Only what the main stylesheet starts with comes before them.
        let clears = |d: &Declaration| i >= first && (takes_away(d) || d.name.ends_with('*') && d.value == "initial");
        let modes = |d: &Declaration| look.applies(&[sheet.around.as_slice(), &d.context].concat());
        let taken = styles::take(&sheet.css, |d| clears(d) || plan.moves(&d.name) && !modes(d).is_empty());
        for (block, note) in taken.notes {
            let first = taken.lines.iter().find(|(d, _)| d.context.contains(&block));
            about.entry(first.and_then(|(d, _)| modes(d).first().copied()).unwrap_or(0)).or_default().push(note);
        }
        for (d, note) in taken.lines {
            if clears(&d) {
                clear.push(d.name);
                continue;
            }
            let name = own_name(&d.name);
            let modes = modes(&d);
            if modes[0] != 0 {
                written.extend(modes.iter().map(|m| (*m, name.clone())));
            }
            // A variable and the name that `@theme` has for it can both have one.
            if let Some(note) = note {
                notes.entry((name, modes[0])).and_modify(|n: &mut String| if !n.contains(&note) { *n = format!("{n} {note}") }).or_insert(note);
            }
            moved.insert(d.name);
        }
        sheets.insert(sheet.path.clone(), taken.css);
    }
    for (name, note) in look.three.iter().flat_map(|t| &t.notes) {
        notes.entry((name.clone(), 0)).and_modify(|n| *n = format!("{n} {note}")).or_insert_with(|| note.clone());
    }

    let note_of = |name: &str, mode: usize| notes.get(&(name.to_string(), mode)).or_else(|| notes.get(&(name.to_string(), 0)));

    let mut files = recipe.clone();
    let recipe_dark = files.remove(DARK).unwrap_or_default();
    let light = recipe[SEMANTIC].clone();
    let is_dark = |mode: usize| plan.surface(PAGE, mode).map_or(look.modes[mode].name == "dark", |c| dark(&c));
    let dark_first = is_dark(0);
    let mut semantic = light.clone();
    if dark_first {
        merge(&mut semantic, &recipe_dark);
    }

    // What the app does not say about its surfaces follows from its page.
    let (decided, purposes) = plan.decided(0);
    for (path, value) in &purposes {
        put(&mut semantic, &format!("{path}.$value"), value.clone());
        semantic.pointer_mut(&format!("/{}", path.replace('.', "/"))).into_iter().for_each(drop_origin);
    }
    write_styles(&mut semantic, &plan);

    let make = |name: &str, path: &str, mode: usize, l: Literal| -> Value {
        let mut token = at(&light, path).cloned().unwrap_or_else(|| json!({}));
        drop_origin(&mut token);
        let is_new = !path.starts_with("custom.");
        if !is_new && !l.value.as_str().is_some_and(|v| v.starts_with('{')) {
            token["$type"] = json!(l.kind);
        }
        token["$value"] = l.value.clone();
        if let Some(note) = note_of(name, mode) {
            describe(&mut token, note);
        } else if token["$description"].is_null() {
            token.as_object_mut().expect("a token is an object").shift_remove("$description");
        }
        if let Some(extensions) = l.extensions().filter(|_| !is_new) {
            token["$extensions"] = extensions;
        }
        for (key, value) in plan.extras(name, &look.modes[mode], &l) {
            token["$extensions"][EXTENSION][key] = value;
        }
        if let Some(three) = &look.three {
            // The modes take this over from the default.
            match three.forms.get(name).filter(|_| mode == 0) {
                Some(form) => token["$extensions"][EXTENSION]["form"] = json!(form),
                None => drop_form(&mut token),
            }
        }
        token
    };
    for (name, path) in &plan.tokens {
        if let Some(l) = plan.value(name, &look.modes[0]) {
            put(&mut semantic, path, make(name, path, 0, l));
        }
    }

    // A font can be in a variable that only exists while the app runs. The app keeps that line, and the token has the
    // name of the font as far as the code gives it. If nothing sets the variable, people see what Tailwind has.
    let usual = Theme::parse(&look.tailwind);
    let from_next = &look.purposes[0].fonts;
    let names: BTreeSet<&String> = look.own.iter().chain(from_next.keys()).filter(|n| !plan.moves(n)).collect();
    for (name, slot) in names.into_iter().filter_map(|n| Some((n, plan.slots.get(n)?))).filter(|(_, slot)| slot.kind == "fontFamily") {
        let after = usual.utilities.get(name).and_then(|v| literal(name, v)).and_then(|l| l.value.as_array().cloned()).unwrap_or_default();
        // Tailwind has no `--font-heading`, so there a font from a file is all that the token can stand for.
        let own = from_next.get(name).filter(|font| *font != INHERIT || after.is_empty()).map(|f| json!(f));
        let fonts: Vec<Value> = own.into_iter().chain(after).collect();
        if fonts == [json!(INHERIT)] {
            put(&mut semantic, &format!("{}.$description", slot.path), json!(FROM_FILE));
        }
        if !fonts.is_empty() {
            put(&mut semantic, &format!("{}.$value", slot.path), json!(fonts));
        }
    }
    for (name, font) in look.purposes[0].fonts.iter().filter(|(n, _)| !plan.slots.contains_key(*n)) {
        let mut token = json!({ "$type": "fontFamily", "$value": [font] });
        if font == INHERIT {
            token["$description"] = json!(FROM_FILE);
        }
        if look.place(name) == "none" {
            token["$extensions"] = json!({ EXTENSION: { "tailwind": "none" } });
        }
        put(&mut semantic, &format!("custom.{}", &name[2..]), token);
    }
    // An app that switches Tailwind's names off has its own lists on the page, unless a token has the name again.
    for name in ["--font-sans", "--font-mono"].into_iter().filter(|n| look.three.is_none() && !look.theme.utilities.contains_key(*n)) {
        if let Some((slot, list)) = plan.slots.get(name).zip(usual.utilities.get(name).and_then(|v| literal(name, v))) {
            put(&mut semantic, &format!("{}.$value", slot.path), list.value);
        }
    }
    plan.without.iter().for_each(|path| remove(&mut semantic, path));

    if let Some(name) = plan.quiet.as_ref().filter(|n| plan.tokens.contains_key(*n)) {
        let own = json!({ "$value": format!("{{{MUTED}}}"), "$description": "The name this app has for supporting text." });
        put(&mut semantic, &format!("custom.{}", &name[2..]), own);
    }
    for (path, name) in &plan.renamed {
        path.split('.').fold(&mut semantic, |v, key| &mut v[key])["$extensions"][EXTENSION]["css"] = json!(name);
    }

    let mut contexts = json!({ look.modes[0].name.clone(): [] });
    let mut selectors = json!({});
    let mut themes: Vec<(usize, String, BTreeSet<String>)> = Vec::new();
    for (i, (mode, triggers)) in look.modes.iter().zip(look.triggers()).enumerate().skip(1) {
        if triggers.is_empty() {
            continue;
        }
        let mut doc = json!({ "color": { "$type": "color" } });
        let usual = |path: &str| at(&recipe_dark, path).filter(|_| is_dark(i)).or_else(|| at(&light, path)).cloned().unwrap_or_default();
        if is_dark(i) != dark_first {
            let mut both = Vec::new();
            tokens(&recipe_dark, "", &mut both);
            both.iter().for_each(|(path, _)| put(&mut doc, path, usual(path)));
        }
        let (here, values) = plan.decided(i);
        for path in &here {
            remove(&mut doc, path);
        }
        // What the code only shows in the default theme says nothing about this one.
        for path in decided.difference(&here) {
            put(&mut doc, path, usual(path));
        }
        for (path, value) in values.into_iter().filter(|v| !purposes.contains(v)) {
            put(&mut doc, &format!("{path}.$value"), value);
        }
        for (name, path) in &plan.tokens {
            let (now, base) = (plan.value(name, mode), plan.value(name, &look.modes[0]));
            if let Some(l) = now.filter(|l| Some(l) != base.as_ref() || written.contains(&(i, name.clone()))) {
                put(&mut doc, path, make(name, path, i, l));
            }
        }
        doc = with_words(doc, about.get(&i));
        // A theme that is called `compact` or `more-contrast` is not the mode of Trueline with that name.
        let mut file = format!("tokens/modes/{}.json", mode.name);
        while files.contains_key(&file) {
            file = file.replacen("modes/", "modes/theme-", 1);
        }
        contexts[&mode.name] = json!([{ "$ref": file }]);
        let mut choose = |name: &str, list: Vec<String>| {
            // Dark and light have these selectors anyway, and any other name has an attribute.
            let usual = if matches!(name, "dark" | "light") { format!(".{name}") } else { format!("[data-theme=\"{name}\"]") };
            if list != [usual] {
                selectors[name] = if let [one] = list.as_slice() { json!(one) } else { json!(list) };
            }
        };
        if themes.is_empty() {
            choose(&look.modes[0].name, way_back(look, &triggers, &bounds.parts));
        }
        choose(&mode.name, triggers);
        files.insert(file.clone(), doc);
        themes.push((i, file, here));
    }
    // The guide asks for sentence case, also on buttons, and a class of the app makes capitals of it.
    let found = &look.purposes[0];
    let upper = match (found.capitals.is_some(), found.titles.values().any(|title| title.is_upper)) {
        (true, true) => Some("Buttons and titles"),
        (true, false) => Some("Buttons"),
        (false, true) => Some("Titles"),
        (false, false) => None,
    };
    if let Some(what) = upper.filter(|_| semantic["voice"].is_object()) {
        semantic["voice"]["$extensions"][EXTENSION]["case"] = json!(format!("Write every text in sentence case. {what} in this app get their capitals from a class."));
    }
    files.insert(SEMANTIC.into(), with_words(semantic, about.get(&0)));
    if look.has_colors() {
        describe(&mut files.get_mut(PRIMITIVE).ok_or("the recipe has no ranges")?["primitive"], NOT_THESE);
    }

    // The app has no other modes yet, so they may not change what it has. No class of the app reads a colour that was only
    // found in its code, so for more contrast that one gets stronger.
    let stays = |path: &&String| !path.starts_with("color.") || plan.tokens.values().any(|own| own == *path);
    let others: Vec<String> = files.keys().filter(|f| f.starts_with("tokens/modes/") && themes.iter().all(|(_, t, _)| t != *f)).cloned().collect();
    for file in others {
        for path in decided.iter().filter(stays) {
            remove(files.get_mut(&file).expect("the name comes from this map"), path);
        }
    }

    let doc = files.get_mut(RESOLVER).ok_or("the recipe has no resolver file")?;
    if themes.is_empty() {
        // One theme is not a choice, and the format asks for two or more.
        doc["modifiers"].as_object_mut().and_then(|m| m.shift_remove("theme"));
        if let Some(order) = doc["resolutionOrder"].as_array_mut() {
            order.retain(|r| r["$ref"] != "#/modifiers/theme");
        }
    } else {
        doc["modifiers"]["theme"] = json!({ "contexts": contexts, "default": look.modes[0].name });
        if selectors.as_object().is_some_and(|s| !s.is_empty()) {
            doc["modifiers"]["theme"]["$extensions"] = json!({ EXTENSION: { "selectors": selectors } });
        }
    }

    let first = resolver(&files)?.inputs()[0].clone();
    let theme = |name: &str| if themes.is_empty() { first.clone() } else { [("theme".to_string(), name.to_string())].into() };
    let mut all: Themes = vec![(theme(&look.modes[0].name), SEMANTIC.to_string(), decided)];
    all.extend(themes.iter().map(|(i, file, here)| (theme(&look.modes[*i].name), file.clone(), here.clone())));
    // The edge of a main button may change when the page swallows it. A checkbox has nothing else that shows.
    all.iter_mut().filter(|_| !plan.tokens.values().any(|path| path == EDGE)).for_each(|(_, _, decided)| _ = decided.remove(EDGE));
    follow(&mut files, &all)?;
    readable(&mut files, &all)?;
    chosen(&mut files, &all)?;
    marks(&mut files, &all)?;
    for (_, file, _) in all.iter().filter(|(_, _, decided)| decided.contains(MAIN) && !decided.contains(EDGE)) {
        let doc = files.get_mut(file).ok_or("a mode has no file")?;
        // It moved to a step of its own, and no longer goes along with the button.
        if at(doc, &format!("{EDGE}.$value")).and_then(reference).is_some_and(|to| to.starts_with("primitive.")) {
            put(doc, &format!("{EDGE}.$description"), json!("Edge of the main button. Made from the colour of the button, so change both together."));
        }
    }
    write_loaded(&mut files, &all[0].0, &look.loaded)?;
    let named = |n: &&String| !plan.moves(n) && !n.ends_with('*');
    let mut left: Vec<String> = look.own.iter().filter(named).cloned().collect();
    let each: Vec<(usize, Input)> = [0].into_iter().chain(themes.iter().map(|(i, ..)| *i)).zip(all.iter().map(|(input, ..)| input.clone())).collect();
    for (path, words) in plan.exceptions(&files, &each)? {
        let name = plan.tokens.iter().find(|(_, own)| *own == path).map(|(name, _)| name);
        for ((_, file, _), (mode, _)) in all.iter().zip(&each) {
            let doc = files.get_mut(file).ok_or("a mode has no file")?;
            if file == SEMANTIC || at(doc, &format!("{path}.$description")).is_some() {
                // A comment of the app says more about it.
                let note = name.and_then(|name| note_of(name, *mode)).map(|note| format!(" {note}")).unwrap_or_default();
                put(doc, &format!("{path}.$description"), json!(format!("{words}{note}")));
            }
        }
    }
    let purposes = plan.words(&files, &all[0].0)?;
    let names_in = |s: &Sheet| -> BTreeSet<String> {
        let all = Sheet { part: None, ..s.clone() }.declarations();
        all.into_iter().filter(|d| !look.applies(&d.context).is_empty()).map(|d| d.name).collect()
    };
    let is_other = |s: &&Sheet| s.origin == Origin::Workspace;
    // One that a stylesheet of the app sets as well is the app's own.
    let own: BTreeSet<String> = look.sheets.iter().filter(|s| !is_other(s)).flat_map(|s| s.declarations()).map(|d| d.name).collect();
    let shared = look.sheets.iter().filter(is_other).filter(|s| s.is_last()).map(|s| {
        let all = names_in(s);
        let left = left.iter().filter(|name| all.contains(*name) && !own.contains(*name)).cloned().collect();
        Shared { path: s.path.clone(), moved: all.iter().filter(|name| plan.moves(name)).count(), left }
    });
    let shared: Vec<Shared> = shared.filter(|s| s.moved > 0).collect();
    left.retain(|name| !shared.iter().any(|s| s.left.contains(name)));
    let names = plan.tokens.keys().filter(|n| plan.moves(n)).cloned().collect();
    Ok(Adopted { files, sheets, moved, left, names, purposes, clear, shared })
}

/// The themes of the app, with the file that each one writes to and the tokens that the app decides in it.
type Themes = Vec<(Input, String, BTreeSet<String>)>;

/// The size of each title on a phone and on a wide screen. What the app shows stays, but a page has no smaller title than a part of
/// it, and none is smaller than the text under it. The others stay on their side of those.
fn in_order(usual: &BTreeMap<&str, f64>, titles: &BTreeMap<&str, Title>) -> Vec<[f64; 2]> {
    let size = |t: &Title| if t.size[1] < usual[UNDER] { [usual[UNDER]; 2] } else { t.size };
    let mut own = LEVELS.map(|style| titles.get(style).map(|t| (size(t), t.uses)));
    if let [Some((page, n)), Some((part, m)), ..] = &mut own && page[1] < part[1] {
        if n < m { *page = *part } else { *part = *page }
    }
    let mut out: Vec<[f64; 2]> = Vec::new();
    for (i, style) in LEVELS.iter().enumerate() {
        let below = own[i + 1..].iter().flatten().map(|(size, _)| *size).next();
        let size = own[i].map(|(size, _)| size).unwrap_or_else(|| {
            let size = below.filter(|b| b[1] > usual[style]).unwrap_or([usual[style]; 2]);
            out.last().copied().filter(|above| above[1] < size[1]).unwrap_or(size)
        });
        out.push(size);
    }
    out
}

fn rem(n: f64) -> Value {
    json!({ "value": number(n), "unit": "rem" })
}

/// The app has 700 under the name bold, so another weight than these four says its own number. Regular is what the page has.
fn weigh(found: &Purposes, weight: u16) -> Value {
    let name = WEIGHTS.iter().find(|(n, _)| *n == weight && (*n != 400 || found.text_weight.is_none()));
    name.map_or(json!(weight), |(_, name)| json!(format!("{{font.weight.{name}}}")))
}

/// Weight, space between the letters and font of a text style, as far as the titles of the app agree about them.
fn dress(semantic: &mut Value, plan: &Plan, style: &str, title: &Title, size: f64) {
    let spacing = title.spacing.or(plan.look.purposes[0].spacing).map(|em| rem(em * size));
    let font = title.font.as_ref().and_then(|font| plan.font(font));
    for (field, value) in [("fontWeight", title.weight.map(|weight| weigh(&plan.look.purposes[0], weight))), ("letterSpacing", spacing), ("fontFamily", font)] {
        value.into_iter().for_each(|value| put(semantic, &format!("type.{style}.$value.{field}"), value));
    }
}

/// What the text styles have from the app's own titles, buttons and labels.
fn write_styles(semantic: &mut Value, plan: &Plan) {
    let found = &plan.look.purposes[0];
    if let Some((style, size)) = plan.text() {
        put(semantic, &format!("type.{style}.$value.fontSize"), rem(size));
    }
    if let Some(weight) = found.text_weight {
        put(semantic, "font.weight.regular.$value", json!(weight));
    }
    let mut sizes: BTreeMap<&str, f64> = TITLES.iter().chain(&LABELS).chain(&[UNDER]).filter_map(|style| {
        Some((*style, at(semantic, &format!("type.{style}.$value.fontSize.value"))?.as_f64()?))
    }).collect();
    // Larger text needs less space between its lines, and the text styles of the recipe say how much.
    let line = |style: &&str| (sizes[style], at(semantic, &format!("type.{style}.$value.lineHeight")).cloned().unwrap_or_default());
    let lines: Vec<(f64, Value)> = TITLES.iter().map(line).collect();
    // Titles, and large text, stay larger than the text on the page.
    if let Some((_, text)) = plan.text().filter(|(style, _)| *style == READING) {
        for (style, more) in [(LARGE, 1.125), ("heading.sm", 1.0), ("heading.md", 1.125), ("title.md", 1.25), ("title.lg", 1.5)] {
            let usual = at(semantic, &format!("type.{style}.$value.fontSize.value")).and_then(Value::as_f64).unwrap_or_default();
            let size = usual.max((text * more * 16.0).round() / 16.0);
            put(semantic, &format!("type.{style}.$value.fontSize"), rem(size));
            sizes.entry(style).and_modify(|known| *known = size);
        }
    }
    // The largest text of the recipe shrinks on a phone, and titles that do so in the app go the same way.
    let shrinks = at(semantic, "type.display.lg.$extensions").cloned().unwrap_or_default();
    for style in TITLES {
        let mut set = |field: &str, value: Value| put(semantic, &format!("type.{style}.$value.{field}"), value);
        // Regular is what the page has, and that can be another weight than the 400 of the titles.
        found.weight.filter(|w| *w > 700 || *w == 400 && found.text_weight.is_some()).iter().for_each(|weight| set("fontWeight", weigh(found, *weight)));
        found.spacing.iter().for_each(|em| set("letterSpacing", rem(em * sizes[style])));
    }
    let titles: Vec<(&str, [f64; 2])> = LEVELS.into_iter().zip(in_order(&sizes, &found.titles)).collect();
    // The title of a landing page is no smaller than that of other pages.
    let largest = titles.first().filter(|(_, [_, wide])| *wide > sizes["display.lg"]).map(|(_, size)| ("display.lg", *size));
    for (style, [small, wide]) in titles.into_iter().chain(largest) {
        if wide != sizes[style] {
            let near = |size: &f64| (size - wide).abs();
            let line = lines.iter().min_by(|(a, _), (b, _)| near(a).total_cmp(&near(b))).map(|(_, line)| line.clone());
            let mut set = |field: &str, value: Value| put(semantic, &format!("type.{style}.$value.{field}"), value);
            set("fontSize", rem(wide));
            set("lineHeight", line.unwrap_or_default());
            found.spacing.iter().for_each(|em| set("letterSpacing", rem(em * wide)));
        }
        // Things smaller than a card look like cards when the app says nothing else about them.
        let title = found.titles.get(style).or_else(|| found.titles.get("heading.md").filter(|_| style == "heading.sm"));
        title.into_iter().for_each(|title| dress(semantic, plan, style, title, wide));
        if small < wide {
            let token = format!("type.{style}").split('.').fold(&mut *semantic, |v, key| &mut v[key]);
            token["$extensions"] = shrinks.clone();
            token["$extensions"][EXTENSION]["fluid"]["min"] = rem(small);
            if !token["$description"].as_str().is_some_and(|about| about.contains(SHRINKS)) {
                describe(token, SHRINKS);
            }
        }
    }
    for (style, large) in ["display.lg", "display.md"].into_iter().zip(found.large.iter().cycle()) {
        let size = at(semantic, &format!("type.{style}.$value.fontSize.value")).and_then(Value::as_f64).unwrap_or(sizes[style]);
        dress(semantic, plan, style, large, size);
    }
    let (weight, size) = &found.label;
    let size = size.as_deref().and_then(length).map(|l| l.rem());
    for style in LABELS {
        let mut set = |field: &str, value: Value| put(semantic, &format!("type.{style}.$value.{field}"), value);
        weight.iter().for_each(|weight| set("fontWeight", weigh(found, *weight)));
        // The small one is never larger than the usual one, and the large one never smaller.
        if let Some(size) = size {
            let own = sizes[style];
            set("fontSize", rem(match style { "label.sm" => own.min(size), "label.lg" => own.max(size), _ => size }));
        }
    }
    if let Some(Title { size: [small, wide], weight, of, capitals, .. }) = &found.others {
        let decides = if *of == "sections" { "Dialog" } else { "Section" };
        let size = if small < wide { format!("{small}rem to {wide}rem") } else { format!("{wide}rem") };
        let size = match (capitals, *wide > 0.0) {
            (true, true) => format!("small capitals of {size}"),
            (true, false) => "small capitals".into(),
            _ => size,
        };
        let weight = weight.map_or(String::new(), |n| format!(" with weight {n}"));
        let token = &mut semantic["type"]["title"]["md"];
        let shrinks = if token["$extensions"][EXTENSION]["fluid"].is_object() { format!(" {SHRINKS}") } else { String::new() };
        token["$description"] = json!(format!("{decides} title.{shrinks} Titles of {of} in this app are {size}{weight}."));
    }
    for (style, _) in found.titles.iter().filter(|(_, title)| title.is_upper) {
        describe(style.split('.').fold(&mut semantic["type"], |v, key| &mut v[key]), "Those in this app are in capitals.");
    }
    // Where the app has no usual size, new titles have one of Trueline, and this is where people look it up.
    let range = |sizes: &[f64], word: &str| match sizes {
        [one] => format!("{}rem", number(*one)),
        [one, other] => format!("{}rem {word} {}rem", number(*one), number(*other)),
        _ => format!("{}rem to {}rem", number(sizes[0]), number(sizes[sizes.len() - 1])),
    };
    let mut say = |style: &str, sizes: &[f64], words: String| {
        let token = style.split('.').fold(&mut semantic["type"], |v, key| &mut v[key]);
        let is_known = token["$value"]["fontSize"]["value"].as_f64().is_some_and(|size| sizes.iter().all(|own| (own - size).abs() < 1e-6));
        if !is_known {
            describe(token, &words);
        }
    };
    for (style, of, sizes) in &found.unclear {
        let one = of.strip_suffix('s').unwrap_or(of);
        say(style, sizes, match sizes.as_slice() {
            [_] => format!("The only title of a {one} in this app is {}.", range(sizes, "")),
            _ => format!("Titles of {of} in this app are {}, with no usual size.", range(sizes, "or")),
        });
    }
    for (style, sizes) in ["display.lg", "display.md"].into_iter().zip(&found.large_sizes).filter(|(_, sizes)| !sizes.is_empty()) {
        say(style, sizes, format!("Those in this app are {}.", range(sizes, "and")));
    }
    for (style, class) in ["lg", "md"].into_iter().zip(&found.letters).filter_map(|(style, class)| Some((style, class.as_ref()?))) {
        describe(&mut semantic["type"]["title"][style], &format!("Titles in this app also have `{class}`, for the shape of their letters."));
    }
}

/// A font that is loaded in 400 and 700 has nothing else, and the browser takes one of these for a style that asks for 600.
fn write_loaded(files: &mut BTreeMap<String, Value>, default: &Input, loaded: &Loaded) -> Result<(), String> {
    let now = resolve(&resolver(files)?, default)?;
    let styles = now.tokens.iter().filter(|(_, t)| t.kind == "typography").filter_map(|(path, t)| {
        let family = &t.value["fontFamily"];
        let family = family.as_str().or_else(|| family[0].as_str())?;
        let weight = font_weight(&t.value["fontWeight"])? as u16;
        Some((path.clone(), loaded.nearest(family, weight).filter(|n| *n != weight)?))
    });
    let semantic = files.get_mut(SEMANTIC).ok_or("the recipe has no tokens")?;
    for (path, weight) in styles.collect::<Vec<_>>() {
        put(semantic, &format!("{path}.$value.fontWeight"), json!(weight));
    }
    Ok(())
}

fn resolve(r: &Resolver, input: &Input) -> Result<Tokens, String> {
    r.resolve(input).map_err(|p| format!("{}: {}", p.path, p.message))
}

/// Hover and pressed colours for the colours of the app. Apps like these use the colour at 90% over the page.
fn follow(files: &mut BTreeMap<String, Value>, themes: &Themes) -> Result<(), String> {
    let mut found: Vec<(String, Vec<(String, Value)>)> = Vec::new();
    {
        let r = resolver(files)?;
        for (input, file, decided) in themes {
            let all = resolve(&r, input)?;
            if let Some(p) = all.problems.first() {
                return Err(format!("the imported theme does not fit together. {}: {}", p.path, p.message));
            }
            let get = |path: &str| all.color(path);
            let Some(page) = get("color.surface.page") else { continue };
            let mut out: Vec<(String, Value)> = Vec::new();
            // As it is written, because rounding can take the last bit of contrast away.
            let mix = |c: &Color, amount: f64, below: &Color| {
                let mixed = Color { alpha: amount, ..*c }.over(below);
                Color::parse_css(&mixed.hex()).unwrap_or(mixed)
            };
            // A colour that moves away from its text always stays readable.
            let away = |text: &Color, bg: &Color| if text.oklch()[0] > bg.oklch()[0] { Color::BLACK } else { Color::WHITE };
            // As far as the text on it stays readable, or as weak as it was.
            let reads = |fg: &Color, c: &Color, before: &Color| ratio(fg, c) >= ratio(fg, before).min(4.5);
            let steps = |to: &Color, amount: f64, from: &Color| [1.0, 0.7, 0.45].map(|part| mix(to, amount * part, from));
            // On white there is nothing further away from the text, and then a button that reacts matters more.
            let retreat = |fg: &Color, from: &Color, amount: f64| {
                Some(mix(&away(fg, from), amount, from)).filter(|c| purpose::distance(c, from) >= 0.01).unwrap_or_else(|| mix(fg, amount, from))
            };
            let nearer = |fg: &Color, from: &Color, amount: f64| steps(fg, amount, from).into_iter().find(|c| reads(fg, c, from)).unwrap_or_else(|| retreat(fg, from, amount));
            // What comes after the colour under the pointer: further in the same direction. When the text has no room there it is the
            // usual one, or one on the way back.
            let beyond = |fg: &Color, rest: &Color, hover: &Color, usual: &Color| {
                let is_lighter = |a: &Color, b: &Color| a.oklch()[0] > b.oklch()[0];
                let mut ways = [(*fg, 0.08), (away(fg, hover), 0.12)];
                if is_lighter(hover, rest) != is_lighter(fg, hover) {
                    ways.reverse();
                }
                let shows = |c: &Color| purpose::distance(c, rest).min(purpose::distance(c, hover));
                let [on, back] = ways.map(|(to, amount)| [1.0, 2.0].map(|part| steps(&to, amount * part, hover)).concat());
                let half = mix(rest, 0.5, hover);
                let all: Vec<Color> = on.into_iter().chain([*usual]).chain(back).chain([half]).filter(|c| reads(fg, c, hover)).collect();
                let best = all.iter().find(|c| shows(c) >= 0.02).or_else(|| all.iter().max_by(|a, b| shows(a).total_cmp(&shows(b))));
                best.copied().filter(|c| purpose::distance(c, hover) >= 0.01).unwrap_or_else(|| retreat(fg, hover, 0.12))
            };
            // The text on a colour of the app: its own, or whichever is readable there when it has no name for that.
            let mut text = |path: String, bg: &Color| {
                let own = get(&path).unwrap_or(Color::BLACK);
                if decided.contains(&path) || ratio(&own, bg) >= 4.5 {
                    return own;
                }
                let sides = ["primitive.neutral.0", "primitive.neutral.950"].map(|p| (p, get(p).unwrap_or(Color::BLACK)));
                let (step, best) = sides.into_iter().max_by(|(_, a), (_, b)| ratio(a, bg).total_cmp(&ratio(b, bg))).expect("there are two");
                out.push((path, json!(format!("{{{step}}}"))));
                best
            };
            let mut new: Vec<(String, Color)> = Vec::new();
            for name in ["primary", "secondary", "danger"] {
                let path = |slot: &str| format!("color.action.{name}.{slot}");
                let Some(bg) = get(&path("bg")).filter(|_| decided.contains(&path("bg"))) else { continue };
                let bg = bg.over(&page);
                let rest = text(path("fg"), &bg);
                let fg = get(&path("fg-hover")).filter(|_| decided.contains(&path("fg-hover"))).unwrap_or(rest);
                // A pale colour would disappear in the page, so it goes towards its text instead. Where the text would be hard to read on
                // that, it goes along, unless the app decides one of the two.
                let is_pale = ratio(&bg, &page) < 1.3;
                let goes_along = is_pale && !["bg-hover", "fg-hover"].iter().any(|slot| decided.contains(&path(slot)));
                // These are new here, so they may not make the text harder to read.
                let shows = |c: &Color| (c.oklch()[0] - bg.oklch()[0]).abs() >= 0.01;
                let still = |c: Color, amount: f64| if shows(&c) && ratio(&fg, &c) >= 4.5 { c } else { mix(&away(&fg, &bg), amount, &bg) };
                let [hover, mut pressed] = match (goes_along, is_pale) {
                    (true, _) => [0.06, 0.12].map(|amount| mix(&fg, amount, &bg)),
                    (_, true) => [0.06, 0.12].map(|amount| nearer(&fg, &bg, amount)),
                    _ => [still(mix(&bg, 0.9, &page), 0.06), still(mix(&bg, 0.8, &page), 0.12)],
                };
                let reads_on_both = |text: &Color| ratio(text, &hover).min(ratio(text, &pressed)) >= 4.5;
                if goes_along && !reads_on_both(&fg) {
                    let to = away(&bg, &fg);
                    new.push((path("fg-hover"), (1..20).map(|i| mix(&to, f64::from(i) * 0.05, &fg)).find(reads_on_both).unwrap_or(to)));
                }
                if let Some(own) = get(&path("bg-hover")).filter(|_| decided.contains(&path("bg-hover"))) {
                    let own = own.over(&page);
                    let [rest, now, then] = [bg, own, pressed].map(|c| c.oklch()[0]);
                    let turns = (now - rest).abs() >= 0.01 && (then - now) * (now - rest) < 0.0;
                    // With another text under the pointer, the colour below it is what goes on while the button is pressed. A colour
                    // that is nearly the one under the pointer would not show that anything happens, and one that hides the text is worse.
                    if turns || purpose::distance(&pressed, &own) < 0.025 || !reads(&fg, &pressed, &own) || !is_pale && decided.contains(&path("fg-hover")) {
                        pressed = beyond(&fg, &bg, &own, &pressed);
                    }
                }
                new.extend([(path("bg-hover"), hover), (path("bg-pressed"), pressed)]);
            }
            let quiet = |slot: &str| format!("color.action.ghost.{slot}");
            if let Some(hover) = get(&quiet("bg-hover")).filter(|_| decided.contains(&quiet("bg-hover"))) {
                let hover = hover.over(&page);
                let fg = text(quiet("fg-hover"), &hover);
                let towards = mix(&fg, 0.08, &hover);
                let spoils = ratio(&fg, &towards) < 4.5 && ratio(&fg, &hover) >= 4.5;
                new.push((quiet("bg-pressed"), if spoils { mix(&away(&fg, &hover), 0.08, &hover) } else { towards }));
            }
            out.extend(new.into_iter().filter(|(path, _)| !decided.contains(path)).map(|(path, color)| (path, color.to_token())));
            // Text of the app can be weaker than Trueline's supporting text, which would then stand out more.
            let strength = |path: &str| get(path).map_or(0.0, |c| ratio(&c.over(&page), &page));
            if decided.contains(TEXT) && !decided.contains(MUTED) && strength(MUTED) > strength(TEXT) {
                out.push((MUTED.into(), json!(format!("{{{TEXT}}}"))));
            }
            found.push((file.clone(), out));
        }
    }
    let base: BTreeMap<String, Value> = found.first().map(|(_, l)| l.iter().cloned().collect()).unwrap_or_default();
    let usual = |path: &String| Some((path.clone(), at(&files[SEMANTIC], &format!("{path}.$value"))?.clone()));
    let usual: Vec<(String, Value)> = base.keys().filter(|path| path.ends_with(".fg-hover")).filter_map(usual).collect();
    for (i, (file, list)) in found.into_iter().enumerate() {
        let doc = files.get_mut(&file).ok_or("a mode has no file")?;
        // The text that goes along with a pale button in the first theme says nothing about the button in another one.
        for (path, value) in usual.iter().filter(|(path, _)| i > 0 && !list.iter().any(|(own, _)| own == path)) {
            if at(doc, &format!("{path}.$value")).is_none() {
                put(doc, &format!("{path}.$value"), value.clone());
            }
        }
        for (path, value) in list {
            if path.ends_with(".fg-hover") && value.is_object() {
                put(doc, &format!("{path}.$description"), json!("Text under the pointer and while it is pressed. Made from the text of the button, so change both together."));
            }
            if i > 0 && base.get(&path) == Some(&value) {
                remove(doc, &path);
            } else {
                put(doc, &format!("{path}.$value"), value);
            }
        }
    }
    Ok(())
}

/// The ramp of the palette that a colour comes from, unless the app decides it. True when it names the step itself.
fn ramp(raw: &Value, path: &str, decided: &BTreeSet<String>) -> Option<(String, bool)> {
    // The brand has the colour of the main button.
    if path == EDGE && !decided.contains(EDGE) {
        return Some(("brand".into(), true));
    }
    let mut path = path.to_string();
    for step in 0..8 {
        let to = reference(&at(raw, &path).filter(|_| !decided.contains(&path))?["$value"])?.to_string();
        if let Some((ramp, _)) = to.strip_prefix("primitive.").and_then(|p| p.split_once('.')) {
            return Some((ramp.to_string(), step == 0));
        }
        path = to;
    }
    None
}

/// The next colour of Trueline's own that is not readable in a theme, and the nearest step of its ramp that is.
fn unreadable(files: &BTreeMap<String, Value>, input: &Input, decided: &BTreeSet<String>, tried: &BTreeSet<String>) -> Result<Option<(String, Option<String>)>, String> {
    let r = resolver(files)?;
    let (all, raw) = (resolve(&r, input)?, r.merged(input).map_err(|p| format!("{}: {}", p.path, p.message))?);
    let page = all.color("color.surface.page").map_or(Color::WHITE, |c| c.over(&Color::WHITE));
    let (pairs, _) = all.contrast("color.surface.page");
    let sides = pairs.iter().filter(|p| !p.passes()).flat_map(|p| [&p.foreground, &p.background]);
    let ours = sides.filter(|p| !tried.contains(*p)).filter_map(|p| Some((p.clone(), ramp(&raw, p, decided)?)));
    // One that only follows another colour comes last, because that one may move too.
    let Some((path, (own, _))) = ours.min_by_key(|(_, (_, direct))| !direct) else { return Ok(None) };
    let steps = |ramp: &str| -> Vec<(String, Color)> {
        let names = at(&raw, &format!("primitive.{ramp}")).and_then(Value::as_object).into_iter().flatten().map(|(step, _)| format!("primitive.{ramp}.{step}"));
        names.filter_map(|name| all.color(&name).map(|c| (name, c))).collect()
    };
    let shows = |p: &Pair, fg: &Color, bg: &Color| ratio_on(fg, bg, &page) >= p.min;
    // What is written on this colour and nowhere else can still go from white to black.
    let has_text = |p: &Pair, bg: &Color| {
        let is_only_here = p.background == path && pairs.iter().all(|other| other.foreground != p.foreground || other.background == path);
        let text = ramp(&raw, &p.foreground, decided).filter(|_| is_only_here && !tried.contains(&p.foreground));
        text.is_some_and(|(ramp, _)| steps(&ramp).iter().any(|(_, fg)| shows(p, fg, bg)))
    };
    let passes = |c: &Color, with_text: bool| {
        let side = |name: &String| if *name == path { Some(*c) } else { all.color(name) };
        let mut mine = pairs.iter().filter(|p| p.foreground == path || p.background == path);
        mine.all(|p| side(&p.foreground).zip(side(&p.background)).is_some_and(|(fg, bg)| shows(p, &fg, &bg)) || with_text && has_text(p, c))
    };
    let (all_steps, now) = (steps(&own), all.color(&path));
    let away = |c: &Color| now.map_or(0.0, |n| (n.oklch()[0] - c.oklch()[0]).abs());
    let from = (0..all_steps.len()).min_by(|a, b| away(&all_steps[*a].1).total_cmp(&away(&all_steps[*b].1))).unwrap_or(0);
    // A light surface does not become black because the quiet text of the app is weak on all of them.
    let is_surface = pairs.iter().all(|p| p.foreground != path);
    let is_dark = |c: &Color| c.oklch()[0] < 0.5;
    let stays = |c: &Color| !is_surface || now.is_none_or(|now| is_dark(c) == is_dark(&now)) || is_dark(c) == is_dark(&page);
    let near = |with_text: bool| (0..all_steps.len()).filter(|i| stays(&all_steps[*i].1) && passes(&all_steps[*i].1, with_text)).min_by_key(|i| i.abs_diff(from));
    let step = near(false).or_else(|| near(true)).map(|i| all_steps[i].0.clone());
    Ok(Some((path, step)))
}

/// What Trueline adds has to be readable on the colours of the app, and its palette was made for other ones.
/// The colours of the app stay as they are, readable or not.
fn readable(files: &mut BTreeMap<String, Value>, themes: &Themes) -> Result<(), String> {
    for (input, file, decided) in themes {
        let mut tried = BTreeSet::new();
        while let Some((path, step)) = unreadable(files, input, decided, &tried)? {
            if let Some(step) = step {
                put(files.get_mut(file).ok_or("a mode has no file")?, &format!("{path}.$value"), json!(format!("{{{step}}}")));
            }
            tried.insert(path);
        }
    }
    Ok(())
}

/// A chosen row has to show on a page, on a card and in a menu. An app can have the very colour there that the palette gives to what is
/// chosen, and then the next step of the palette takes over. The palette of a nearly black button has none that fits in a dark theme, and
/// the greys do.
fn chosen(files: &mut BTreeMap<String, Value>, themes: &Themes) -> Result<(), String> {
    let mut found = Vec::new();
    let r = resolver(files)?;
    for (input, file, decided) in themes.iter().filter(|(_, _, decided)| !decided.contains(CHOSEN)) {
        let (all, raw) = (resolve(&r, input)?, r.merged(input).map_err(|p| format!("{}: {}", p.path, p.message))?);
        let (Some(now), Some((ramp, _))) = (all.color(CHOSEN), ramp(&raw, CHOSEN, decided)) else { continue };
        let page = all.color(PAGE).map_or(Color::WHITE, |c| c.over(&Color::WHITE));
        let around: Vec<Color> = [PAGE, CARD, OVERLAY].iter().filter_map(|path| all.color(path)).map(|c| c.over(&page)).collect();
        // Nobody sees less than this.
        let shows = |c: &Color| around.iter().all(|on| purpose::distance(c, on) >= 0.02);
        if shows(&now) {
            continue;
        }
        let (pairs, _) = all.contrast("color.surface.page");
        let reads = |c: &Color| pairs.iter().filter(|p| p.background == CHOSEN).all(|p| all.color(&p.foreground).is_some_and(|fg| ratio_on(&fg, c, &page) >= p.min.min(p.ratio)));
        let nearest = |ramp: &str| {
            let steps = at(&raw, &format!("primitive.{ramp}")).and_then(Value::as_object).into_iter().flatten().map(|(step, _)| format!("primitive.{ramp}.{step}"));
            let fits = steps.filter_map(|name| all.color(&name).map(|c| (name, c))).filter(|(_, c)| shows(c) && reads(c));
            fits.min_by(|(_, a), (_, b)| purpose::distance(a, &now).total_cmp(&purpose::distance(b, &now)))
        };
        found.extend(nearest(&ramp).or_else(|| nearest("neutral")).map(|(step, _)| (file, step)));
    }
    drop(r);
    for (file, step) in found {
        put(files.get_mut(file).ok_or("a mode has no file")?, &format!("{CHOSEN}.$value"), json!(format!("{{{step}}}")));
    }
    Ok(())
}

/// Whether links can have the colour of the main button in every theme. One that only has another button, such as an accent, can lie
/// over a dark page as well as over a light one.
fn links_can_follow(files: &BTreeMap<String, Value>, themes: &Themes) -> Result<bool, String> {
    let r = resolver(files)?;
    let all = themes.iter().map(|(input, ..)| resolve(&r, input)).collect::<Result<Vec<_>, _>>()?;
    let page = |theme: &Tokens| theme.color(PAGE).map_or(Color::WHITE, |c| c.over(&Color::WHITE));
    let accents = all.iter().zip(themes).skip(1).filter(|(theme, (_, _, decided))| decided.contains(MAIN) && !decided.contains(LINK) && page(theme).hex() == page(&all[0]).hex());
    Ok(accents.filter_map(|(theme, _)| theme.color(MAIN)).all(|button| all.iter().all(|under| {
        let (pairs, _) = under.contrast(PAGE);
        pairs.iter().filter(|p| p.foreground == LINK).all(|p| under.color(&p.background).is_some_and(|on| ratio_on(&button, &on, &page(under)) >= p.min))
    })))
}

/// Marks, such as the line under a chosen tab, have the colour of the main button of the app wherever that shows well enough. Links
/// that have it already change along with it.
fn marks(files: &mut BTreeMap<String, Value>, themes: &Themes) -> Result<(), String> {
    let links_follow = links_can_follow(files, themes)?;
    for (input, file, decided) in themes.iter().filter(|(_, _, decided)| decided.contains(MAIN)) {
        let all = resolve(&resolver(files)?, input)?;
        if links_follow && !decided.contains(LINK) && all.color(LINK).zip(all.color(MAIN)).is_some_and(|(link, button)| link.hex() == button.hex()) {
            put(files.get_mut(file).ok_or("a mode has no file")?, &format!("{LINK}.$value"), json!(format!("{{{MAIN}}}")));
        }
        if decided.contains(MARKER) {
            continue;
        }
        let page = all.color("color.surface.page").map_or(Color::WHITE, |c| c.over(&Color::WHITE));
        let Some(button) = all.color(MAIN) else { continue };
        let (pairs, _) = all.contrast("color.surface.page");
        let shows = |p: &Pair| all.color(&p.background).is_some_and(|on| ratio_on(&button, &on, &page) >= p.min);
        if pairs.iter().filter(|p| p.foreground == MARKER).all(shows) {
            put(files.get_mut(file).ok_or("a mode has no file")?, &format!("{MARKER}.$value"), json!(format!("{{{MAIN}}}")));
        }
    }
    Ok(())
}

/// Every variable that some element would get another value of with this theme, with the reason.
pub fn differences(before: &Look, after: &Theme) -> BTreeMap<String, String> {
    let (old, new) = (&before.theme.cascade, &after.cascade);
    let names: BTreeSet<&String> = old.rules.keys().chain(old.theme.keys()).collect();
    names.into_iter().filter_map(|n| Some((n.clone(), cascade::differs(old, new, n)?))).collect()
}
