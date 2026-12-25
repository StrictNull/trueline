//! One theme of the app, with everything in it that has a look.

use super::color::{apart, is_neutral, is_strong};
use super::count::{count, count_if, is_clear, leader, of_one_family, times};
use super::{CARD, FIELD, FIELD_EDGE, FOCUS, HOVER, Hits, LABEL, LABEL_HOVER, LINE, MAIN, MUTED, OVERLAY, Purposes, Ranked, Shown, TEXT};
use crate::look::paint::Slot;
use crate::look::parts::{Part, Parts};
use trueline_tokens::Color;
use trueline_tokens::contrast::ratio;

/// A theme, and what was found in it so far.
pub(super) struct Scene<'p> {
    pub(super) parts: &'p Parts,
    pub(super) theme: &'p Shown<'p>,
    /// What the default theme has, when this is another one.
    pub(super) before: &'p Hits<'p>,
    pub(super) hits: Hits<'p>,
    pub(super) page: Color,
    /// How much normal text stands out from the page.
    pub(super) normal: f64,
    pub(super) found: Purposes,
}

impl<'p> Scene<'p> {
    pub(super) fn new(parts: &'p Parts, theme: &'p Shown<'p>, before: &'p Hits<'p>) -> Self {
        let page = (theme.color)("--background").unwrap_or(if theme.is_dark { Color::BLACK } else { Color::WHITE });
        Self { parts, theme, before, hits: Hits::new(), page, normal: 21.0, found: Purposes::default() }
    }

    pub(super) fn color(&self, name: &str) -> Option<Color> {
        (self.theme.color)(name)
    }

    pub(super) fn count(&self, parts: impl IntoIterator<Item = &'p Part>, slot: Slot) -> Ranked<'p> {
        count(parts, slot, false, self.theme.is_dark)
    }

    pub(super) fn fill(&self, part: &'p Part) -> Option<&'p str> {
        part.get(Slot::Background, false, self.theme.is_dark)
    }

    /// Contrast with the page.
    pub(super) fn stands_out(&self, color: &Color) -> f64 {
        ratio(&color.over(&self.page), &self.page)
    }

    /// Whether a colour can have a purpose in this theme. What changes with the theme was chosen for it, and that only has
    /// to be readable. What stays the same has to look right too: a white card does not belong on a dark page.
    pub(super) fn fits(&self, path: &str, name: &str) -> bool {
        let Some(c) = self.color(name) else { return false };
        let was = self.before.get(path).map(|(was, _)| *was);
        let is_chosen = was.is_some_and(|was| was.hex() != c.hex());
        let on = |path: &str, least: f64| self.hits.get(path).is_none_or(|(other, _)| ratio(&c, other) >= least);
        let contrast = self.stands_out(&c);
        match path {
            // It stands out from the page, and a pale one by its colour. Rows and cards that can be clicked do not.
            MAIN => c.alpha == 1.0 && (is_chosen || contrast >= 2.0 || apart(&c, &self.page) >= 0.1),
            // A button that is hard to read already may stay so.
            LABEL => was.zip(self.before.get(MAIN)).is_none_or(|(was, (bg, _))| on(MAIN, ratio(&was, bg).min(4.5))),
            // The app has this pair too, with the colour that its text gets there.
            HOVER => {
                let label = self.hits.get(LABEL_HOVER).or(self.hits.get(LABEL));
                let least = self.hits.get(LABEL).zip(self.hits.get(MAIN)).map(|((label, _), (bg, _))| ratio(label, bg).min(3.0));
                c.alpha == 1.0 && label.zip(least).is_some_and(|((label, _), least)| ratio(label, &c) >= least)
            }
            // A card is a little lighter or darker than the page, unless the page is a strong colour. Anything else is there to
            // draw attention.
            CARD => c.alpha == 1.0 && (contrast < 1.5 || is_strong(&self.page) && is_neutral(&c) || is_chosen && on(TEXT, 4.5)),
            LINE => contrast >= 1.05 && was.is_none_or(|was| is_chosen || contrast <= 3.0_f64.max(ratio(&was, &c))),
            // Supporting text is weaker than normal text, and still readable. A strong colour says something else.
            MUTED => contrast >= 4.5 && on(CARD, 4.5) && (is_chosen || is_neutral(&c) && contrast < self.normal * 0.8),
            FOCUS => contrast >= 3.0,
            FIELD | OVERLAY => c.alpha == 1.0 && on(TEXT, 4.5),
            // Many apps have a paler one, but this is all that says where a field is.
            FIELD_EDGE => contrast >= 3.0 && [CARD, FIELD].iter().all(|path| on(path, 3.0)),
            _ => true,
        }
    }

    pub(super) fn add(&mut self, path: &'static str, name: &str, words: &str, why: &str) {
        self.found.tokens.insert(path, name.to_string());
        let why = if self.before.is_empty() { format!(" ({why})") } else { String::new() };
        self.found.said.insert(path, format!("{words} {name}{why}"));
    }

    /// Remembers which parts have a colour, for the other themes.
    pub(super) fn hit(&mut self, path: &'static str, name: &str, parts: impl IntoIterator<Item = &'p Part>, slot: Slot, hover: bool) {
        let dark = self.theme.is_dark;
        if let Some(color) = self.color(name) {
            let mine = parts.into_iter().filter(|p| p.get(slot, hover, dark) == Some(name)).collect();
            self.hits.insert(path, (color, mine));
        }
    }

    /// The colours that suit a purpose. In another theme the parts that have it speak again: a button is the main one in
    /// all of them.
    pub(super) fn ranked(&self, path: &str, slot: Slot, hover: bool, parts: Vec<&'p Part>) -> Ranked<'p> {
        let parts = self.before.get(path).map_or(parts, |(_, before)| before.clone());
        count_if(parts, slot, hover, self.theme.is_dark, |name| self.fits(path, name))
    }

    /// One colour that is clearly the most common for something, in the first of these groups that has one.
    pub(super) fn common(&mut self, path: &'static str, slot: Slot, words: &str, groups: Vec<Vec<&'p Part>>) {
        for parts in groups {
            let list = self.ranked(path, slot, false, parts.clone());
            // On a page that is not white, one white box says what cards are.
            let is_white = |name: &str| path == CARD && self.color(name).is_some_and(|c| c.oklch()[0] > 0.995) && self.page.oklch()[0] < 0.995;
            let alone = || list.first().copied().filter(|(name, _)| list.len() == 1 && is_white(name));
            // Colours that let the page through are not in the list, and can be on most of them.
            let is_seen = |p: &&&Part| !p.is_unused && p.is_mixed(slot, self.theme.is_dark);
            let asked = self.before.get(path).map_or(&parts, |(_, before)| before);
            let mixed: usize = asked.iter().filter(is_seen).map(|p| p.weight(slot, false)).sum();
            // Lines are often in two steps of one grey, and of two that are as common the quieter one is between things.
            let greys = || {
                let strength = |name: &str| self.color(name).filter(is_neutral).map_or(21.0, |c| self.stands_out(&c));
                let mut quiet: Ranked = list.iter().copied().filter(|(name, _)| path == LINE && strength(name) < 3.0).collect();
                quiet.sort_by(|(a, n), (b, m)| m.cmp(n).then(strength(a).total_cmp(&strength(b))));
                of_one_family(&quiet)
            };
            let best = || leader(&list).or_else(alone).or_else(greys).filter(|(_, n)| is_clear((*n).max(2), mixed));
            let best = if self.before.contains_key(path) { list.first().copied().filter(|(_, n)| *n > mixed) } else { best() };
            if let Some((name, _)) = best {
                self.add(path, name, words, &times(parts.iter().copied(), slot, name));
                return self.hit(path, name, parts, slot, false);
            }
        }
    }

    /// The value that is clearly the most common. Of lengths also the most common one when it is in the middle: as many are
    /// smaller as are larger.
    pub(super) fn usual(&self, list: &[(&'p str, usize)]) -> Option<(&'p str, usize)> {
        let middle = || {
            let mut sizes = list.iter().map(|(value, n)| Some((self.parts.size(value)?, *n))).collect::<Option<Vec<_>>>()?;
            sizes.sort_by(|(a, _), (b, _)| a.total_cmp(b));
            let (half, mut sum) = (sizes.iter().map(|(_, n)| n).sum::<usize>().div_ceil(2), 0);
            sizes.into_iter().find(|(_, n)| {
                sum += n;
                sum >= half
            }).map(|(px, _)| px)
        };
        let first = list.first().copied().filter(|(_, n)| *n >= 5);
        let alone = || list.first().copied().filter(|_| list.len() == 1);
        leader(list).or_else(alone).or_else(|| first.filter(|(value, _)| middle().is_some_and(|px| Some(px) == self.parts.size(value))))
    }
}
