//! Titles: their font, sizes and weight.

use super::count::{count, is_rare, leader};
use super::scene::Scene;
use super::{KINDS, LARGE, Purposes, Ranked, Title};
use crate::look::paint::{Slot, TITLE, TITLES, pixels};
use crate::look::parts::{Above, Part};
use crate::look::uses::Home;
use std::collections::{BTreeMap, BTreeSet};

impl<'p> Scene<'p> {
    /// The largest headings. One in small capitals is a label above the real title.
    fn headings(&self) -> impl Iterator<Item = &'p Part> {
        let is_small = |p: &Part| p.get(Slot::Size, false, false).and_then(pixels).is_some_and(|px| px < 16.0);
        let is_label = move |p: &Part| is_small(p) && p.get(Slot::Capitals, false, false).is_some();
        self.parts.all().filter(move |p| matches!(p.on.as_str(), "h1" | "h2") && !is_label(p))
    }

    pub(super) fn heading(&self, slot: Slot) -> Option<&'p str> {
        self.count(self.headings(), slot).first().map(|(value, _)| *value)
    }

    /// What these say, with nothing in the place of a value for those that do not say it, and whose component does not either.
    pub(super) fn said(&self, parts: Vec<&'p Part>, slot: Slot) -> Ranked<'p> {
        let homes: BTreeSet<Home> = parts.iter().filter(|p| p.has(slot, false)).flat_map(|p| p.homes()).collect();
        let is_quiet = |p: &&&Part| !p.is_unused && !p.has(slot, false) && !p.homes().any(|home| homes.contains(&home));
        let quiet = parts.iter().filter(is_quiet);
        let quiet = quiet.map(|p| p.weight(slot, false)).sum::<usize>();
        let mut list = count(parts.iter().copied(), slot, false, false);
        list.extend([("", quiet)].into_iter().filter(|(_, n)| *n > 0));
        list.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        list
    }

    /// What a rule for one of these elements says.
    pub(super) fn rule(&self, on: &[&str], slot: Slot) -> Option<&'p str> {
        self.parts.rules.iter().filter(|r| on.contains(&r.on.as_str())).find_map(|r| r.get(slot, false, false))
    }

    /// What most of these have, from a class or from a rule for all of them. Nothing in its place says that they are like other text.
    pub(super) fn most(&self, parts: Vec<&'p Part>, on: &[&str], slot: Slot) -> Option<&'p str> {
        self.said(parts, slot).first().map(|(value, _)| if value.is_empty() { self.rule(on, slot).unwrap_or("") } else { value })
    }

    /// Space between the letters of titles, as a part of their size. Without a word about it in the app there is none.
    pub(super) fn spacing(&self) -> Option<f64> {
        let value = self.rule(&[TITLE], Slot::Spacing).or_else(|| self.most(self.headings().collect(), &["h1", "h2"], Slot::Spacing))?;
        if value.is_empty() { Some(0.0) } else { value.strip_suffix("em")?.parse().ok() }
    }

    /// The font of titles, and where it is said. New components have titles in cards and dialogs, and those look like the smaller
    /// ones of the app. A large title on top of a page can have a font that nothing else has.
    pub(super) fn title_font(&self) -> Option<(&'p str, &'p str)> {
        if let Some(font) = self.rule(&[TITLE], Slot::Font) {
            return Some((font, TITLE));
        }
        let titles = |on: &'static [&str]| self.parts.all().filter(move |p| on.contains(&p.on.as_str()));
        let of = |on| self.most(titles(on).collect(), on, Slot::Font);
        let font = of(&TITLES[1..]).or_else(|| of(&TITLES[..1]))?;
        titles(&TITLES).find(|p| p.get(Slot::Font, false, false) == Some(font)).map(|p| (font, p.on.as_str()))
    }

    /// A size of these, the most common one first.
    pub(super) fn sizes(&self, parts: &[&'p Part], slot: Slot) -> Ranked<'p> {
        let mut list: Ranked = Vec::new();
        for (size, n) in parts.iter().filter_map(|p| Some((p.get(slot, false, false)?, p.shows(slot, false)))).filter(|(_, n)| *n > 0) {
            // `text-sm` and `text-[14px]` are the same.
            match list.iter_mut().find(|(other, _)| self.parts.size(other) == self.parts.size(size)) {
                Some((_, all)) => *all += n,
                None => list.push((size, n)),
            }
        }
        list.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        list
    }

    /// What these titles show, the most common first, with nothing in the place of a value for those that do not say it.
    fn shown(&self, titles: &[&'p Part], slot: Slot) -> Ranked<'p> {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        titles.iter().for_each(|p| *counts.entry(self.parts.shown(p, slot).unwrap_or_default()).or_default() += p.shows(Slot::Size, false));
        let mut list: Ranked = counts.into_iter().collect();
        list.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        list
    }

    /// Weight, space between the letters and font of these titles, each when one is chosen from its list. Tailwind takes the look of
    /// titles away, so one that says nothing is like other text.
    fn dress(&self, titles: &[&'p Part], choose: impl Fn(&Ranked<'p>) -> Option<(&'p str, usize)>) -> Title {
        let of = |slot: Slot, usual: &'static str| choose(&self.shown(titles, slot)).map(|(value, _)| if value.is_empty() { usual } else { value });
        Title {
            weight: of(Slot::Weight, "400").and_then(|n| n.parse().ok()),
            spacing: of(Slot::Spacing, "0em").and_then(|n| n.strip_suffix("em")?.parse().ok()),
            font: of(Slot::Font, "").map(str::to_string),
            is_upper: of(Slot::Capitals, "").is_some_and(|value| !value.is_empty()),
            ..Title::default()
        }
    }

    /// How most of these titles look, when one size is clearly the usual one. A single large one is the top of a landing page, and a
    /// single `<h3>` can be anything.
    fn title(&self, titles: &[&'p Part], of: &'static str) -> Option<Title> {
        let is_small_one = |p: &&Part| p.title == Some((Above::Card, false));
        let counts_alone = |size: &str| self.parts.size(size).is_some_and(|px| px < LARGE) && !titles.iter().all(is_small_one);
        let (size, uses) = self.usual(&self.sizes(titles, Slot::Size)).filter(|(size, n)| *n >= 2 || counts_alone(size))?;
        let base = self.parts.size(size)?;
        let like: Vec<&Part> = titles.iter().copied().filter(|p| p.get(Slot::Size, false, false).and_then(|size| self.parts.size(size)) == Some(base)).collect();
        let most = |list: &Ranked<'p>| list.first().copied().filter(|(_, n)| list.get(1).is_none_or(|(_, next)| next < n));
        let wide = most(&self.shown(&like, Slot::Wide)).and_then(|(size, _)| self.parts.size(size)).unwrap_or(base);
        Some(Title { size: [base.min(wide), wide].map(|px| px / 16.0), of, uses, ..self.dress(&like, most) })
    }

    /// Titles that people see, and those in small capitals. One of these is often a label above the real title.
    pub(super) fn all_titles(&self) -> [Vec<&'p Part>; 2] {
        let is_label = |p: &&Part| p.get(Slot::Capitals, false, false).is_some() && p.get(Slot::Size, false, false).and_then(pixels).is_some_and(|px| px < 16.0);
        let (labels, titles) = self.parts.seen().filter(|p| p.title.is_some()).partition(is_label);
        [titles, labels]
    }

    /// What titles look like above a page, a dialog or a part of a page, and a card or something smaller.
    pub(super) fn titles(&mut self) {
        let [mut all, labels] = self.all_titles();
        let mut shapes: [BTreeMap<Option<&str>, usize>; 2] = Default::default();
        for p in &all {
            let at = match p.title { Some((Above::Page, _)) => 0, Some((Above::Section | Above::Dialog, _)) => 1, _ => continue };
            *shapes[at].entry(self.parts.letters(p)).or_default() += p.shows(Slot::Size, false);
        }
        let uses = |class: &str| shapes.iter().filter_map(|s| s.get(&Some(class))).sum::<usize>();
        let letters = shapes.each_ref().map(|all| {
            let titles: usize = all.values().sum();
            all.iter().find_map(|(class, n)| class.filter(|class| *n * 2 > titles && uses(class) >= 2)).map(str::to_string)
        });
        // Where most parts of a page have one in small capitals, the few others are on pages that are not like the rest.
        let is_section = |p: &&Part| matches!(p.title, Some((Above::Section, _)));
        let [n, others] = [&labels, &all].map(|list| list.iter().copied().filter(is_section).map(|p| p.shows(Slot::Size, false)).sum::<usize>());
        let capitals = (n > others && n >= 3).then(|| {
            let mine: Vec<&Part> = labels.iter().copied().filter(is_section).collect();
            Title { of: "sections", capitals: true, uses: n, ..self.title(&mine, "sections").unwrap_or_default() }
        });
        if capitals.is_some() {
            all.retain(|p| !is_section(p));
        }
        let of = |above: Above, is_named: &[bool]| -> Vec<&'p Part> {
            all.iter().copied().filter(|p| p.title.is_some_and(|(what, named)| what == above && is_named.contains(&named))).collect()
        };
        // A name such as `PageHeader` says more than an element, unless nearly all of them have another size.
        let best = |above: Above, name: &'static str| {
            let [own, most] = [&[true][..], &[true, false]].map(|named| self.title(&of(above, named), name));
            own.filter(|own| most.as_ref().is_none_or(|most| own.size[0] == most.size[0] || !is_rare(own.uses, most.uses))).or(most)
        };
        let [page, dialog, section, card] = KINDS.map(|(_, above, name)| best(above, name));
        // New dialogs come as a component with this text style, and people write the title of a section themselves.
        let (middle, others) = match (dialog, section) {
            (Some(dialog), Some(section)) if is_rare(dialog.uses, section.uses) => (Some(section), Some(dialog)),
            (Some(dialog), section) => (Some(dialog), section),
            (None, section) => (section, None),
        };
        let others = others.filter(|t| t.uses >= 2 && middle.as_ref().is_some_and(|m| m.size != t.size || m.weight != t.weight)).or(capitals);
        let small = self.title(&of(Above::Card, &[false]), "smaller things").filter(|small| card.as_ref().is_none_or(|card| small.size[1] <= card.size[1]));
        let styles = [("title.lg", page), ("title.md", middle), ("heading.md", card), ("heading.sm", small)];
        let titles: BTreeMap<&str, Title> = styles.into_iter().filter_map(|(style, title)| Some((style, title?))).collect();
        // One that grows with the screen has two sizes.
        let sizes = |above: Above| {
            let titles = of(above, &[true, false]);
            let both = [Slot::Size, Slot::Wide].map(|slot| self.sizes(&titles, slot));
            let mut all: Vec<f64> = both.iter().flatten().filter_map(|(size, _)| Some(self.parts.size(size)? / 16.0)).collect();
            all.sort_by(f64::total_cmp);
            all.dedup();
            all
        };
        let open = KINDS.into_iter().filter(|(style, ..)| !titles.contains_key(style)).map(|(style, above, name)| (style, name, sizes(above)));
        let unclear = open.filter(|(.., sizes)| !sizes.is_empty()).collect();
        // Titles of sections can be large too, but not larger than those of pages.
        let least = titles.get("title.lg").map_or(LARGE, |title| LARGE.max(title.size[1] * 16.0));
        let is_large = |p: &&Part| [Slot::Size, Slot::Wide].iter().any(|slot| p.get(*slot, false, false).and_then(|size| self.parts.size(size)).is_some_and(|px| px >= least));
        let large: Vec<&Part> = all.iter().copied().filter(is_large).collect();
        // For the words about them every large one counts, also where titles of pages are larger still.
        let large_sizes = [(Above::Page, "title.lg"), (Above::Section, "title.md")].map(|(above, usual)| {
            let mine = all.iter().filter(|p| p.title.is_some_and(|(what, _)| what == above));
            let size = |p: &&&Part| [Slot::Wide, Slot::Size].iter().find_map(|slot| self.parts.size(p.get(*slot, false, false)?));
            let mut sizes: Vec<f64> = mine.filter_map(|p| size(&p)).filter(|px| *px >= LARGE).map(|px| px / 16.0).collect();
            sizes.sort_by(f64::total_cmp);
            sizes.dedup();
            // The usual title has a style of its own, and a smaller one is no title of a landing page.
            let usual = titles.get(usual).map_or(0.0, |title| title.size[1]);
            let is_larger = sizes.last().is_some_and(|size| *size > usual + 1e-6);
            sizes.retain(|size| *size > usual + 1e-6 || !is_larger && (*size - usual).abs() < 1e-6);
            sizes
        });
        let large = (!large.is_empty()).then(|| Title { of: "landing pages", ..self.dress(&large, |list| leader(list)) });
        self.found = Purposes { titles, others, unclear, large, large_sizes, letters, ..std::mem::take(&mut self.found) };
    }
}
