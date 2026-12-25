//! Which value of the app every token gets.

use super::look::{Look, forwards};
use super::text_styles::UNDER;
use super::{BREAKPOINT, READING, SIDEBAR, SMALLEST};
use crate::app::styles;
use crate::app::taken::Code;
use crate::design::project::resolver;
use crate::design::values::{Literal, length_on, literal, normal, number, show};
use crate::look::paint::{INHERIT, PILL};
use crate::look::purpose::{self, BODY, BOX, CARD, CONTROL, GUTTER, HEADING, HEIGHT, LINE, MAIN, MUTED, PAGE, POPUP, ROOM, TEXT};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use trueline_export::tailwind::{DARK_VARIANT, is_in_theme};
use trueline_tokens::css::Mode;
use trueline_tokens::dtcg::{Tokens, calc};
use trueline_tokens::names::{css_variable, is_private, namespace, other_name, theme_variable};
use trueline_tokens::{Color, EXTENSION};

/// A token that the recipe already has.
pub(super) struct Slot {
    pub(super) path: String,
    pub(super) kind: String,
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
    pub(super) parts: BTreeSet<String>,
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
pub(super) struct Plan<'l> {
    pub(super) look: &'l Look,
    pub(super) slots: BTreeMap<String, Slot>,
    /// Variable, token path.
    pub(super) tokens: BTreeMap<String, String>,
    /// `--color-coal` next to `--coal`. The exporter writes these by itself.
    pub(super) aliases: BTreeMap<String, String>,
    /// Tokens that need another name, because the app uses theirs for something else: token path, variable.
    pub(super) renamed: BTreeMap<String, String>,
    /// The variable this app has for supporting text, when it has the name of a background.
    pub(super) quiet: Option<String>,
    /// Breakpoints that would change the app, also under another name: `container` has a width for each of them.
    pub(super) without: Vec<String>,
    /// A variable that nothing on the pages uses, and the one that has its value there: `--color-primary` and `--color-brand`.
    pub(super) twins: BTreeMap<String, String>,
    bounds: &'l Bounds,
}

/// What `init` says when it found nothing for one of these.
pub(super) const THINGS: [(&str, &str); 7] = [
    (CARD, "the colour of cards"), (LINE, "lines"), (MUTED, "supporting text"), (CONTROL, "corners of buttons"), (BOX, "corners of cards"),
    (HEIGHT, "heights of buttons"), (GUTTER, "the edge of a page"),
];

impl<'l> Plan<'l> {
    pub(super) fn new(look: &'l Look, recipe: &BTreeMap<String, Value>, bounds: &'l Bounds) -> Result<Self, String> {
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

    pub(super) fn value(&self, name: &str, mode: &Mode) -> Option<Literal> {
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
    pub(super) fn extras(&self, name: &str, mode: &Mode, l: &Literal) -> Vec<(&'static str, Value)> {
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

    pub(super) fn moves(&self, name: &str) -> bool {
        let stays = |name: &str| self.bounds.keep.contains(name);
        !stays(name) && (self.tokens.contains_key(name) || self.aliases.get(name).is_some_and(|short| !stays(short)))
    }

    /// Tokens that no variable names, but the code shows: token path and value in this mode.
    pub(super) fn purposes(&self, mode: usize) -> Vec<(&'static str, Value)> {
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
    pub(super) fn token(&self, name: &str) -> Option<String> {
        let of_font = || self.slots.get(name).map_or_else(|| format!("custom.{}", &name[2..]), |slot| slot.path.clone());
        self.tokens.get(name).cloned().or_else(|| self.look.purposes[0].fonts.contains_key(name).then(of_font))
    }

    /// The value of a variable, or of what the code writes out.
    pub(super) fn shown(&self, mode: &Mode, value: &str) -> Option<String> {
        if value.starts_with("--") { self.look.text(mode, value) } else { self.look.theme.expand(mode, value) }
    }

    /// The variable or font that a token gets from the app, by its name or by what its code shows.
    fn source(&self, path: &str) -> Option<&str> {
        let named = self.tokens.iter().find(|(_, p)| *p == path).map(|(name, _)| name);
        named.or_else(|| self.look.purposes[0].tokens.get(path)).map(String::as_str)
    }

    /// The font of some titles as the value of a token, when it is not the one that all titles have. Nothing stands for the font
    /// of the page.
    pub(super) fn font(&self, font: &str) -> Option<Value> {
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

    /// Height and corner of the app's own fields where buttons have others, and the corner of its dialogs where menus have another
    /// one, in words for the guide and for what `init` says. New fields have those of buttons, and new dialogs that of menus.
    pub(super) fn shapes(&self, now: &Tokens) -> [Option<(String, String)>; 5] {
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
    pub(super) fn class_of(&self, style: &str) -> String {
        self.renamed.get(style).map_or_else(|| format!("text-{}", style["type.".len()..].replace('.', "-")), |name| name[2..].to_string())
    }

    /// `border-[var(--line)]` is `border-line` in the new theme, and `check --fix` writes it so.
    pub(super) fn by_name(&self, classes: &str) -> String {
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
    pub(super) fn written_out(&self, path: &str) -> Option<&'static str> {
        let found = &self.look.purposes[0];
        let on = found.on_page.get(path)?;
        let is_named = self.tokens.values().any(|other| other == path);
        found.tokens.get(path).filter(|name| !is_named && self.token(name).is_none()).map(|_| *on)
    }

    /// The text style that gets the size of the text on the page, and that size in rem. A phone zooms in on a field with less
    /// than 16 px, and fields have the usual style there. So when the app has smaller text, the small style is the normal one.
    pub(super) fn text(&self) -> Option<(&'static str, f64)> {
        let rem = self.look.purposes[0].text?;
        if rem < 1.0 { Some((UNDER, rem.max(SMALLEST))) } else { (rem > 1.0).then_some((READING, rem)) }
    }

    /// The colour that the app draws something in, when it is another one than new parts get from the token.
    pub(super) fn other(&self, i: usize, now: &Tokens, path: &str) -> Option<&String> {
        let name = self.look.purposes[i].drawn.get(path)?.0.as_ref()?;
        let (own, new) = (self.look.color(&self.look.modes[i], name)?, now.color(path)?);
        // In letters one near black looks like another.
        let is_near = path == TEXT && (own.oklch()[0] - new.oklch()[0]).abs() < 0.1 && purpose::apart(&own, &new) < 0.1;
        (own.hex() != new.hex() && !is_near).then_some(name)
    }

    /// The colour of the page or of a card in a mode, when the app says it.
    pub(super) fn surface(&self, path: &str, mode: usize) -> Option<Color> {
        let named = self.tokens.iter().find(|(_, other)| *other == path).map(|(name, _)| name);
        named.or_else(|| self.look.purposes[mode].tokens.get(path)).and_then(|name| self.look.color(&self.look.modes[mode], name))
    }

    /// Every token that the app decides in a mode: with a name, with what its code shows, or because it follows from one of
    /// those. The second part has the values that no variable gives.
    pub(super) fn decided(&self, mode: usize) -> (BTreeSet<String>, Vec<(String, Value)>) {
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
