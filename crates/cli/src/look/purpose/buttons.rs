//! The main button, and the one that competes with it.

use super::count::{colored, count_if, in_use, is_rare, times};
use super::scene::Scene;
use super::{FIELD_EDGE, HOVER, LABEL, LABEL_HOVER, MAIN, OVERLAY, SELECTED, SELECTED_TEXT, SIDE, STATUS, TEXT};
use crate::look::paint::{Slot, TITLES};
use crate::look::parts::{FIELDS, Part};
use crate::look::uses::{Home, has};
use std::collections::BTreeSet;

impl<'p> Scene<'p> {
    /// What buttons, labels and fields agree on. Trueline has one text style for the three of them.
    pub(super) fn label(&self, slot: Slot) -> Option<&'p str> {
        let is_label = |p: &&Part| has(&p.on, &["label"]) && !has(&p.on, &["menu", "select", "group", "combobox"]);
        let is_field = |p: &&Part| slot == Slot::Size && FIELDS.contains(&p.on.as_str());
        let all = || self.parts.all().filter(|p| !p.is_unused);
        let groups = [all().filter(|p| self.is_button(p) && p.size.is_none()).collect(), all().filter(is_label).collect(), all().filter(is_field).collect()];
        let said = groups.into_iter().map(|parts| self.said(parts, slot)).filter(|list| list.iter().any(|(value, _)| !value.is_empty()));
        let said: Vec<Option<&str>> = said.map(|list| self.usual(&list).map(|(value, _)| value)).collect();
        said.first().copied().flatten().filter(|first| !first.is_empty() && said.iter().all(|other| *other == Some(first)))
    }

    /// Something to press. One that is as wide as a row is one when it has a strong colour and its own colour for text.
    pub(super) fn is_button(&self, p: &Part) -> bool {
        let is_filled = || self.fill(p).is_some_and(|name| self.fits(MAIN, name)) && p.get(Slot::Text, false, self.theme.is_dark).is_some();
        p.is_button && (!p.is_wide || is_filled())
    }

    /// Buttons that can be the main one, those that say so themselves first.
    fn main_buttons(&self) -> Vec<&'p Part> {
        let fits = |p: &&Part| p.shows(Slot::Background, false) > 0 && self.fill(p).is_some_and(|name| self.fits(MAIN, name));
        let buttons = in_use(self.parts.all().filter(|p| self.is_button(p) && !p.deletes).filter(fits));
        let is_status = |p: &&&Part| self.fill(p).is_some_and(|name| has(name, &STATUS));
        let is_own = |p: &&&Part| self.fill(p) == self.parts.primary.as_deref();
        let n = |list: &[&Part]| list.iter().map(|p| p.shows(Slot::Background, false)).sum::<usize>();
        // By the name of its colour, its own name, because a component takes it when nobody chooses, or only by its colour.
        let own: Vec<&Part> = buttons.iter().filter(is_own).copied().collect();
        let named: Vec<&Part> = buttons.iter().filter(|p| p.is_main).copied().collect();
        let usual: Vec<&Part> = buttons.iter().filter(|p| p.is_default).copied().collect();
        let others: Vec<&Part> = buttons.iter().filter(|p| !is_status(p)).copied().collect();
        // An app can be red, but red is also what takes something away. It has to be there often, or on a link.
        let red: Vec<&Part> = buttons.iter().filter(|p| self.fill(p).is_some_and(|name| has(name, &["red"]))).copied().collect();
        let is_red = red.iter().any(|p| p.is_link) || n(&red) >= 3;
        // The theme has a name for the main button, and still nearly all of them can have another colour.
        let rest: Vec<&Part> = others.iter().filter(|p| !is_own(p)).copied().collect();
        let own = if self.count(rest, Slot::Background).first().is_some_and(|(_, most)| is_rare(n(&own), *most)) { Vec::new() } else { own };
        let named = if own.is_empty() { named.into_iter().filter(|p| !is_own(&p)).collect() } else { named };
        [own, named, usual, others].into_iter().find(|l| !l.is_empty()).unwrap_or(if is_red { red } else { Vec::new() })
    }

    pub(super) fn buttons(&mut self) {
        let pool = self.main_buttons();
        let list = self.ranked(MAIN, Slot::Background, false, pool.clone());
        // Two colours can be on as many buttons. The one that the app has a name for is no coincidence.
        let most = list.iter().filter(|(_, n)| Some(*n) == list.first().map(|(_, n)| *n));
        let named = most.clone().find(|(name, _)| self.parts.named.contains(*name));
        let Some(name) = named.or(list.first()).map(|(name, _)| *name) else {
            self.outlined_buttons();
            return;
        };
        let pool = self.before.get(MAIN).map_or_else(|| self.parts.all().filter(|p| self.is_button(p) && !p.deletes).collect(), |(_, parts)| parts.clone());
        let like: Vec<&Part> = pool.into_iter().filter(|p| self.fill(p) == Some(name)).collect();
        let n = self.count(like.iter().copied(), Slot::Background).first().map_or(0, |(_, n)| *n);
        let rule = self.parts.rules.iter().filter(|r| self.fill(r) == Some(name)).find(|r| like.iter().any(|p| p.rules.contains(&r.on)));
        self.add(MAIN, name, "the main button is", &rule.map_or_else(|| times(like.iter().copied(), Slot::Background, name), |r| format!("as in {}", r.on)));
        self.hit(MAIN, name, like.clone(), Slot::Background, false);
        (self.found.rival, self.found.rival_class) = self.rival(name, &like).unzip();
        self.found.fades = self.family(&like, Slot::Background, true).iter().any(|p| p.fades());
        // A name for the main button that no main button has is left from a template. One other button is not enough to say so.
        if n >= 2 || like.iter().any(|p| p.is_main) {
            self.leave(MAIN, "--primary");
        }
        // The rest is too small to tell anyone about.
        for (path, slot, hover) in [(LABEL, Slot::Text, false), (LABEL_HOVER, Slot::Text, true), (HOVER, Slot::Background, true)] {
            // Text that changes under the pointer stands beside the colour that it changes with.
            let parts = if path == LABEL_HOVER { like.clone() } else { self.family(&like, slot, hover) };
            if let Some((name, _)) = self.ranked(path, slot, hover, parts.clone()).first().copied() {
                self.found.tokens.insert(path, name.into());
                self.hit(path, name, parts, slot, hover);
            }
        }
        // Text that stays the same needs no line of its own.
        if self.found.tokens.get(LABEL_HOVER) == self.found.tokens.get(LABEL) {
            self.found.tokens.remove(LABEL_HOVER);
        }
    }

    /// The component of the main button can have another strong colour that more buttons have. The code does not say which of the two
    /// is for the main action.
    pub(super) fn rival(&self, name: &str, like: &[&'p Part]) -> Option<([(String, usize); 2], String)> {
        let homes: BTreeSet<Home> = like.iter().flat_map(|p| p.homes()).collect();
        let is_other = |p: &&Part| self.fill(p).is_some_and(|other| self.fits(MAIN, other) && !has(other, &STATUS)) && p.homes().any(|home| homes.contains(&home));
        let others: Vec<&Part> = self.parts.all().filter(|p| p.is_button && !p.deletes && !p.is_unused).filter(is_other).collect();
        let list = self.count(others.iter().copied(), Slot::Background);
        let n = list.iter().find(|(other, _)| *other == name)?.1;
        let (most, m) = list.first().copied().filter(|(other, m)| *m > n && self.color(other).map(|c| c.hex()) != self.color(name).map(|c| c.hex()))?;
        let one = others.into_iter().filter(|p| self.fill(p) == Some(most)).max_by_key(|p| p.shows(Slot::Background, false));
        let class = one.and_then(colored).filter(|class| !class.contains(' ')).unwrap_or_else(|| most.to_string());
        Some(([(name.to_string(), n), (most.to_string(), m)], class))
    }

    /// Dialogs, a sidebar, titles and selected text can have another colour than the tokens for them.
    pub(super) fn drawn(&mut self) {
        let parts = self.parts;
        let dialogs: Vec<&Part> = parts.all().filter(|p| p.is_dialog).collect();
        self.common(OVERLAY, Slot::Background, "dialogs are", vec![dialogs.clone()]);
        // A rule for the element is for new titles too. Without one, those that say nothing have the colour of the text.
        let titles = if self.rule(&TITLES, Slot::Text).is_none() { let [titles, _] = self.all_titles(); titles } else { Vec::new() };
        let quiet = self.said(titles.clone(), Slot::Text).iter().find(|(value, _)| value.is_empty()).map_or(0, |(_, n)| *n);
        let sidebars = parts.all().filter(|p| p.is_sidebar && !p.is_card).collect();
        let fields = parts.seen().filter(|p| p.is_field).collect();
        // A single title can be on a picture.
        let all = [
            (OVERLAY, Slot::Background, dialogs, 0), (SIDE, Slot::Background, sidebars, 0), (TEXT, Slot::Text, titles, quiet.max(1)),
            (FIELD_EDGE, Slot::Border, fields, 0),
        ];
        for (path, slot, list, others) in all {
            let colors = count_if(list.iter().copied(), slot, false, self.theme.is_dark, |name| self.color(name).is_some());
            let Some((name, _)) = self.usual(&colors).filter(|(_, n)| *n > others) else { continue };
            let one = list.into_iter().filter(|p| p.get(slot, false, self.theme.is_dark) == Some(name)).max_by_key(|p| p.shows(slot, false));
            if let Some(class) = one.and_then(colored) {
                self.found.drawn.insert(path, (Some(name.to_string()), class));
            }
        }
        self.see_through(OVERLAY, parts.all().filter(|p| p.is_dialog).collect());
        let Some(rule) = parts.all().filter(|r| r.on.trim_start_matches('*') == "::selection" && r.has_background()).last() else { return };
        match self.fill(rule).filter(|name| self.color(name).is_some()) {
            Some(name) => {
                let text = rule.get(Slot::Text, false, self.theme.is_dark).filter(|name| self.color(name).is_some());
                self.found.tokens.extend([(SELECTED, Some(name)), (SELECTED_TEXT, text)].into_iter().filter_map(|(path, name)| Some((path, name?.to_string()))));
            }
            None => _ = self.found.drawn.insert(SELECTED, (None, "::selection".into())),
        }
    }

    /// When every button only has a line around it, the main one gets the colour that fills them under the pointer.
    fn outlined_buttons(&mut self) {
        let parts: Vec<&Part> = self.parts.all().filter(|p| self.is_button(p) && !p.deletes).collect();
        let fill = self.ranked(MAIN, Slot::Background, true, parts.clone()).first().map(|(name, _)| *name);
        let Some(name) = fill.filter(|name| !has(name, &STATUS)) else { return };
        let dark = self.theme.is_dark;
        let like: Vec<&Part> = parts.into_iter().filter(|p| p.get(Slot::Background, true, dark) == Some(name)).collect();
        self.add(MAIN, name, "the main button is", "as in yours under the pointer");
        self.hit(MAIN, name, like.clone(), Slot::Background, true);
        if let Some((label, _)) = self.ranked(LABEL, Slot::Text, true, like.clone()).first().copied() {
            self.found.tokens.insert(LABEL, label.into());
            self.hit(LABEL, label, like, Slot::Text, true);
        }
    }
}
