//! Colours: of the brand, of quiet text and of what lies over the page.

use super::color::is_strong;
use super::count::{is_clear, is_rare, leader, times};
use super::scene::Scene;
use super::{CARD, FIELD, FIELD_EDGE, FOCUS, LINE, MAIN, MUTED, Ranked, STATUS};
use crate::look::paint::{PILL, Slot, TITLES};
use crate::look::parts::{FIELDS, Part};
use crate::look::uses::has;
use std::collections::BTreeMap;

impl<'p> Scene<'p> {
    /// These buttons, and where else something is said about them that they do not say themselves. Corners often sit in the first
    /// line of `cva`, beside the colours of each kind, and what is said where a button is used comes on top. Another kind of button
    /// says nothing about the colours of this one, but all kinds of one component have the same shape.
    pub(super) fn family(&self, like: &[&'p Part], slot: Slot, hover: bool) -> Vec<&'p Part> {
        let is_shape = matches!(slot, Slot::Corner | Slot::Height);
        let quiet: Vec<&&Part> = like.iter().filter(|p| p.shows(Slot::Background, false) > 0 && !(p.has(slot, hover) && p.shows(slot, hover) > 0)).collect();
        let is_shared = |p: &&Part| {
            let is_near = |q: &Part| p.homes().any(|h| q.homes().any(|other| other == h));
            let is_same = |q: &Part| is_shape || !p.has_background() && (p.is_usual || p.is_chosen_like(q));
            p.is_button && !like.iter().any(|l| std::ptr::eq(*l, *p)) && quiet.iter().any(|q| is_near(q) && is_same(q))
        };
        like.iter().copied().chain(self.parts.all().filter(is_shared)).collect()
    }

    pub(super) fn colors(&mut self) {
        self.page();
        self.buttons();
        let parts = self.parts;
        self.common(CARD, Slot::Background, "cards are", vec![self.cards(Slot::Background)]);
        self.see_through(CARD, self.cards(Slot::Background));
        self.common(FIELD, Slot::Background, "fields are", vec![parts.all().filter(|p| FIELDS.contains(&p.on.as_str())).collect()]);
        // The line around a field or a button says where it is, and those between things are quieter.
        let is_control = |p: &&Part| p.home.is_some() || p.is_button || FIELDS.contains(&p.on.as_str());
        self.common(LINE, Slot::Border, "lines are", vec![parts.all().filter(|p| !is_control(p)).collect(), parts.all().collect()]);
        self.common(FIELD_EDGE, Slot::Border, "edges of fields are", vec![parts.all().filter(|p| FIELDS.contains(&p.on.as_str())).collect()]);
        self.muted();
        self.drawn();
        for (path, slot, template) in [(CARD, Slot::Background, "--card"), (LINE, Slot::Border, "--border"), (MUTED, Slot::Text, "--muted-foreground")] {
            let uses = |name: &str| parts.all().filter(|p| !p.is_unused && p.get(slot, false, false) == Some(name)).map(|p| p.uses).sum::<usize>();
            let named = uses(template) + uses(&template.replacen("--", "--color-", 1));
            if self.found.tokens.get(path).is_some_and(|found| named == 0 || is_rare(named, uses(found))) {
                self.leave(path, template);
            }
        }
        let is_focus = |p: &&Part| p.on.trim_start_matches('*') == ":focus-visible";
        let focus: Vec<&Part> = parts.rules.iter().filter(is_focus).collect();
        if let Some((name, _)) = self.ranked(FOCUS, Slot::Outline, false, focus.clone()).first().copied() {
            self.add(FOCUS, name, "focus is", "as in :focus-visible");
            self.hit(FOCUS, name, focus, Slot::Outline, false);
        }
        self.found.brand = self.brand();
    }

    /// Most cards or dialogs can let the page through, and then no colour is theirs. The class for it says what they look like.
    pub(super) fn see_through(&mut self, path: &'static str, list: Vec<&'p Part>) {
        if self.found.tokens.contains_key(path) || self.found.drawn.contains_key(path) {
            return;
        }
        let (clear, others): (Vec<_>, Vec<_>) = list.into_iter().filter(|p| p.has_background()).partition(|p| self.fill(p).is_none());
        let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
        clear.iter().filter_map(|p| Some((p.colored.as_deref()?, p))).for_each(|(class, p)| *classes.entry(class).or_default() += p.weight(Slot::Background, false));
        let mut classes: Ranked = classes.into_iter().collect();
        classes.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let others = others.iter().map(|p| p.weight(Slot::Background, false)).sum();
        if let Some((class, _)) = leader(&classes).filter(|(_, n)| is_clear(*n, others)) {
            self.found.drawn.insert(path, (None, class.to_string()));
        }
    }

    /// The colour the app is known for: that of its main button, or else of other buttons, links and titles. One that is only on a
    /// label or a star says nothing about the rest.
    pub(super) fn brand(&self) -> Option<String> {
        let strong = |name: &&str| self.color(name).is_some_and(|c| is_strong(&c));
        let main = self.found.tokens.get(MAIN).map(String::as_str).filter(|n| strong(n));
        let all = || self.parts.all().filter(|p| !p.deletes);
        let others = || {
            let lists = [
                self.count(all().filter(|p| self.is_button(p)), Slot::Background), self.count(all().filter(|p| p.is_link), Slot::Text),
                self.count(all().filter(|p| TITLES.contains(&p.on.as_str())), Slot::Text),
            ];
            lists.into_iter().flatten().map(|(name, _)| name).find(|n| strong(n) && !has(n, &STATUS))
        };
        main.or_else(others).map(str::to_string)
    }

    /// Text that supports other text. A colour that headings have is the normal one.
    fn muted(&mut self) {
        let heading = self.heading(Slot::Text);
        // What is written on a button of its own colour belongs to that, and so does the word in a badge.
        let is_badge = |p: &Part| ["span", "small", "strong", "b", "em", "code", "kbd"].contains(&p.on.as_str()) || p.get(Slot::Corner, false, false) == Some(PILL);
        let has_own = |p: &Part| [Slot::Background, Slot::Border].iter().any(|slot| p.get(*slot, false, self.theme.is_dark).is_some());
        let is_filled = |p: &Part| (p.home.is_some() || is_badge(p)) && has_own(p);
        let parts: Vec<&Part> = self.parts.all().filter(|p| !is_filled(p)).collect();
        let mut list = self.ranked(MUTED, Slot::Text, false, parts.clone());
        if !self.before.contains_key(MUTED) {
            list.retain(|(name, n)| *n >= 2 && Some(*name) != heading);
            // Of two that are about as common, the stronger one is for long texts.
            let most = list.first().map_or(0, |(_, n)| *n);
            let strength = |name: &str| self.color(name).map_or(21.0, |c| self.stands_out(&c));
            list.retain(|(_, n)| n * 2 >= most);
            list.sort_by(|(a, _), (b, _)| strength(a).total_cmp(&strength(b)));
        }
        if let Some((name, _)) = list.first().copied() {
            self.add(MUTED, name, "supporting text is", &times(parts.iter().copied(), Slot::Text, name));
            self.hit(MUTED, name, parts, Slot::Text, false);
        }
    }
}
