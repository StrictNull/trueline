//! Classes that do nothing, and classes of which one wins from the other.

use super::elements::HANDS_ON;
use super::palette::is_palette;
use super::sizes::{SIZES, absolute};
use super::{Draft, Report, is_provided, rewrite};
use crate::class::{self, Class, classes, is_size_prefix};
use crate::finding::{By, Fix, Level};
use crate::source::{Attr, AttrValue, Element, ICON_PACKAGES, Place, Text, is_of, is_own};
use std::collections::{BTreeMap, BTreeSet};
use trueline_tokens::css;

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

impl Report<'_> {
    /// A raw value used as a class, or a class that nothing defines.
    pub(super) fn existence(&mut self, c: &Class<'_>, at: usize) {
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

    pub(super) fn private(&mut self, found: &str, uses: &[String], at: usize) -> &mut Draft {
        let names: Vec<String> = uses.iter().take(3).map(|n| format!("`{n}`")).collect();
        let hint = if names.is_empty() { String::new() } else { format!(" These have the same value: {}.", names.join(", ")) };
        self.add("private-token", Level::Block, at, found, format!("A raw value. Components use the names that say what a colour is for.{hint}"))
    }

    pub(super) fn dynamic_class(&mut self, text: &Text, c: &Class<'_>, glued_end: bool) {
        let starts_utility = c.base.ends_with('-') || c.base.ends_with("-[");
        let prefix = c.base.trim_end_matches(['-', '[']);
        let known = class::COLOR_PREFIXES.contains(&prefix) || is_size_prefix(prefix);
        if glued_end && starts_utility && known && text.place == Place::Class {
            self.add("dynamic-class", Level::Warn, text.start + c.start, format!("{}${{…}}", c.full),
                "Built at runtime, so it cannot be checked, and Tailwind may not generate it. List the full class names instead.");
        }
    }

    pub(super) fn direction(&mut self, text: &Text, c: &Class<'_>, at: usize) {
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
    pub(super) fn leave_ties(&mut self) {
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
    pub(super) fn variable_uses(&mut self, value: &str, at: usize) {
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
}
