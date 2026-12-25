//! What the theme of a config says, one name at a time.

use super::settle::Hold;
use super::{Tailwind3, is_word, says_opacity, simple, unquoted};
use crate::adopt::{Three, forwards};
use crate::app::styles::Origin;
use crate::design::values;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use trueline_check::config::{Config, Entry};
use trueline_export::tailwind3::{DARK_MODE, Name, OWN, bare, names};
use trueline_tokens::Color;
use trueline_tokens::css::{Mode, declarations, without_comments};
use trueline_tokens::names::{namespace, theme_variable};

pub(super) const QUOTES: [char; 3] = ['"', '\'', '`'];

/// What becomes of a value that is written out in the config.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Part {
    /// Passes on the variable with the same name, so it goes when that one does.
    Same,
    /// Goes to the tokens, with these variables.
    Moves(Vec<(String, String)>),
    /// Fonts of which one is set by code, such as those of Next.js.
    Fonts(Vec<String>),
    /// Uses this variable, which has another value on a part of the page. A token would have one value for all of it.
    Local(String),
    /// A token could have it, and it has to stay for this reason.
    Kept(String),
    Stays,
    /// The same as in Tailwind itself, so there is nothing to say about it.
    Own,
}

impl Part {
    pub(super) fn is_token(&self) -> bool {
        matches!(self, Self::Same | Self::Moves(_) | Self::Fonts(_))
    }
}

/// What a class can do with the opacity of its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Opacity {
    None,
    /// `bg-primary/50`
    Takes,
    /// Also `bg-opacity-50`
    Follows,
    /// It has one already, and another one comes in its place.
    Replaces,
}

pub(super) fn opacity(text: &str) -> Opacity {
    if text.contains("<alpha-value>") {
        return Opacity::Follows;
    }
    match Color::parse_css(text).filter(|_| simple(text)) {
        Some(c) if c.alpha < 1.0 => Opacity::Replaces,
        Some(_) if says_opacity(text) => Opacity::Takes,
        Some(_) => Opacity::Follows,
        None if text.starts_with("hsl") || text.starts_with("rgb") => Opacity::Takes,
        None => Opacity::None,
    }
}

/// The variables that a text reads.
pub(super) fn reads(text: &str) -> impl Iterator<Item = &str> {
    text.split("var(").skip(1).filter_map(|t| t.trim_start().split([',', ')', ' ']).next()).filter(|n| n.starts_with("--"))
}

/// The paths in `theme('colors.primary.DEFAULT')` and `theme(spacing.4)`.
pub(super) fn paths(text: &str) -> impl Iterator<Item = String> {
    text.split("theme(").skip(1).filter_map(|rest| {
        let rest = rest.trim_start_matches(['"', '\'', '`', '\\']);
        let path = rest.split(['"', '\'', '`', ')', ',', '/', ' ', '\\']).next()?;
        path.contains('.').then(|| path.replace('[', ".").replace(']', ""))
    })
}

/// The same in the head of a rule, such as `@media (min-width: theme('screens.md'))`, where no variable works.
pub(super) fn paths_in_rules(css: &str) -> Vec<String> {
    let css = without_comments(css);
    let heads = css.match_indices('{').filter_map(|(i, _)| css[..i].rsplit([';', '{', '}']).next());
    heads.filter(|h| h.trim_start().starts_with('@')).flat_map(paths).collect()
}

/// Where Tailwind gets a part of its theme from: `backgroundColor` has every colour, and `padding` every size.
pub(super) fn source(key: &str) -> &str {
    match key {
        "fill" | "stroke" | "gradientColorStops" => "colors",
        "borderSpacing" | "flexBasis" | "gap" | "height" | "inset" | "margin" | "maxHeight" | "minHeight" | "minWidth" | "padding" | "scrollMargin"
        | "scrollPadding" | "size" | "space" | "textIndent" | "translate" | "width" => "spacing",
        "divideWidth" => "borderWidth",
        "backdropBlur" => "blur",
        _ if key.ends_with("Color") => "colors",
        _ if key.ends_with("Opacity") => "opacity",
        _ => key,
    }
}

/// A value in a theme that a stylesheet can have, which a group of values is not.
pub(super) fn is_text(theme: &Value, path: &str) -> bool {
    let found = path.split('.').try_fold(theme, |v, key| v.get(key).or_else(|| v.get(key.parse::<usize>().ok()?)));
    found.is_some_and(|v| v.is_string() || v.is_number() || v.is_array())
}

impl Tailwind3 {
    pub(super) fn part(&self, path: &[String], name: &Name) -> Part {
        let part = self.shared(path, name);
        if let Some(why) = Some(&part).filter(|p| p.is_token()).and_then(|p| self.reason(path, name, p)) {
            return Part::Kept(why);
        }
        // Of a colour, the class still has the variable in it.
        let texts = name.texts.iter().filter(|_| part.is_token() && !(name.path[0] == "colors" && part == Part::Same));
        let local = texts.flat_map(|(_, text)| reads(text)).find(|n| self.local.contains(*n));
        match local {
            Some(variable) if !matches!(part, Part::Fonts(_)) => Part::Local(variable.to_string()),
            _ => part,
        }
    }

    /// The same, for the page as a whole.
    fn shared(&self, path: &[String], name: &Name) -> Part {
        let own = names(&json!({ &name.path[0]: OWN[&name.path[0]] }));
        if own.iter().any(|n| n.variable == name.variable && n.texts == name.texts) {
            return Part::Own;
        }
        let texts: Vec<(String, String)> = name.texts.iter().map(|(end, text)| (format!("{}{end}", name.variable), bare(text))).collect();
        let is_color = name.path[0] == "colors";
        if texts.iter().all(|(n, text)| forwards(text) == Some(n) && self.css.defines(n)) && !is_color {
            return Part::Same;
        }
        // The app has a variable with this name, and something else in the class.
        if texts.iter().any(|(n, _)| self.css.defines(n) && !(is_color && forwards(&texts[0].1) == Some(n))) {
            return Part::Stays;
        }
        let text = &texts[0].1;
        match name.path[0].as_str() {
            "fontFamily" if reads(text).any(|n| !self.css.defines(n)) => Part::Fonts(text.split(", ").map(unquoted).collect()),
            "colors" => match forwards(text) {
                // A class that does not work now, because it has numbers without `hsl()`, has to stay that way.
                Some(n) if self.holds(n) != Some(if text.starts_with("hsl") { Hold::Numbers } else { Hold::Whole }) => Part::Stays,
                Some(n) if n == name.variable => Part::Same,
                Some(_) => Part::Moves(texts),
                None if text.contains("var(") => Part::Stays,
                None => match Color::parse_css(text) {
                    Some(c) if c.alpha == 1.0 || !simple(text) => Part::Moves(texts),
                    _ => Part::Stays,
                },
            },
            // The order of screens matters, and only a config can give one to a new name.
            "screens" => {
                let known = OWN["screens"].get(&name.path[1]).is_some();
                if known && path[1] == "extend" && text.ends_with("px") { Part::Moves(texts) } else { Part::Stays }
            }
            _ => Part::Moves(texts),
        }
    }

    /// Whether Tailwind keeps a rule in a layer: one of its selectors has no class, or a class that code or `safelist` mentions.
    pub(super) fn mentions(&self, selectors: &str) -> bool {
        let classes = |s: &str| s.split('.').skip(1).filter_map(|c| c.split(|c: char| !is_word(c)).next()).map(str::to_string).collect::<Vec<_>>();
        let all: Vec<Vec<String>> = selectors.split(',').map(classes).collect();
        let code = || self.code.iter().filter(|(path, _)| *path != self.file && !path.ends_with(".css")).map(|(_, text)| text);
        // `dark` on its own is a mention, and in `dark:flex` it is not.
        let parts = |text: &'_ String, class: &str| {
            text.split(|c: char| !(is_word(c) || matches!(c, ':' | '/' | '@'))).any(|w| w.trim_end_matches(':') == class)
        };
        // Tailwind takes the list of the first that has one, and does not put them together.
        let safe = [&self.config].into_iter().chain(&self.presets).find_map(|c| c.safelist.as_ref());
        let is_safe = |class: &String| safe.is_some_and(|list| list.contains(class));
        all.iter().any(Vec::is_empty) || all.iter().flatten().any(|class| is_safe(class) || code().any(|text| parts(text, class)))
    }

    pub(super) fn entry_at(&self, path: &[String]) -> Option<&Entry> {
        self.config.entry(&path.iter().map(String::as_str).collect::<Vec<_>>())
    }

    /// The comment on a name. One on `primary` as a whole is about its `DEFAULT`, and names that only this app has take one
    /// from any group around them.
    pub(super) fn note(&self, path: &[String], part: &Part) -> Option<&String> {
        let top = match part {
            Part::Same if path.ends_with(&["DEFAULT".into()]) => path.len() - 1,
            Part::Same => path.len(),
            _ => if path[1] == "extend" { 3 } else { 2 },
        };
        (top..=path.len()).rev().find_map(|end| self.entry_at(&path[..end])?.note.as_ref())
    }

    /// The variables that the app sets.
    pub(super) fn declared(&self) -> BTreeSet<String> {
        self.sheets.iter().filter(|s| s.origin != Origin::Package).flat_map(|s| declarations(&s.css)).map(|d| d.name).collect()
    }

    /// The config says something about the look, although nothing of it may become a token.
    fn has_look(&self) -> bool {
        let says = |c: &Config| c.is_made() || OWN.as_object().is_some_and(|own| own.keys().any(|key| c.says(key)));
        !self.config.others.is_empty() || [&self.config].into_iter().chain(&self.presets).any(says)
    }

    pub(super) fn three(&self, before: &[Name]) -> Three {
        let has_colors = [&self.config].into_iter().chain(&self.presets).any(|c| c.says("colors"));
        let mut out = Three { has_look: self.has_look(), has_colors, ..Three::default() };
        out.apart.extend(self.has_its_own_dark().then(|| DARK_MODE.to_string()));
        for name in self.declared() {
            let hold = self.holds(&name);
            if hold == Some(Hold::Whole) {
                out.forms.insert(name.clone(), "whole");
            }
            // Numbers in one mode and a whole colour in another are no token.
            let is_mixed = hold.is_none() && self.modes.iter().any(|m| self.value(m, &name).is_some_and(|v| Color::parse_css(&v).is_some()));
            let class = theme_variable(&name, if hold.is_some() { "color" } else { "" });
            let other = |n: &&Name| {
                let text = bare(&n.texts[0].1);
                let shown = |text: Option<String>| text.as_deref().map(values::normal);
                let same = |m: &Mode| shown(self.css.expand(m, &text)) == shown(self.value(m, &name));
                n.variable == class && forwards(&text) != Some(&name) && !self.modes.iter().all(same)
            };
            if is_mixed || namespace(&class).is_some() && before.iter().any(|n| other(&n)) {
                out.apart.insert(name);
            }
        }
        for (path, name, part) in self.parts.iter().filter(|(.., part)| *part == Part::Same) {
            let text = bare(&name.texts[0].1);
            let behind = forwards(&text).unwrap_or(&name.variable).to_string();
            out.notes.extend(self.note(path, part).map(|note| (behind, note.clone())));
        }
        for (_, name, part) in self.parts.iter().filter(|(_, n, _)| n.path[0] == "colors") {
            let (raw, text) = (&name.texts[0].1, bare(&name.texts[0].1));
            let form = match part {
                Part::Same | Part::Moves(_) if raw.contains("<alpha-value>") => "opacity",
                Part::Moves(_) if text.starts_with("var(") || !text.contains("var(") && !simple(&text) => "whole",
                // Tailwind takes a colour apart that is written out, so its class follows `bg-opacity-50`.
                Part::Moves(_) if !text.contains("var(") && !says_opacity(&text) => "opacity",
                _ => continue,
            };
            let behind = forwards(&text).filter(|n| theme_variable(n, "color") == name.variable);
            out.forms.insert(behind.unwrap_or(&name.variable).to_string(), form);
        }
        out
    }
}
