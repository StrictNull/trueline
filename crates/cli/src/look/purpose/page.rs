//! The page, the cards on it, and the space around both.

use super::color::{is_dark, is_neutral, is_strong};
use super::count::{clear, count, count_if, in_use, is_clear, is_rare};
use super::scene::Scene;
use super::{CARD, GUTTER, PAGE, SHADOW, TEXT};
use crate::look::paint::{NONE, Slot, WHOLE, in_rem};
use crate::look::parts::Part;
use std::collections::BTreeMap;
use trueline_tokens::Color;
use trueline_tokens::contrast::ratio;

impl<'p> Scene<'p> {
    /// Boxes to ask about cards: those that the app calls a card, and all that look like one when these say nothing or are rare. A
    /// box in a tint, with a line or text of the same colour, is a message, and what lies over the page is a dialog or a menu.
    pub(super) fn cards(&self, slot: Slot) -> Vec<&'p Part> {
        let color = |p: &Part, slot: Slot| p.get(slot, false, self.theme.is_dark).and_then(|name| self.color(name));
        let is_message = |p: &Part| {
            let is_tint = p.has_background() && color(p, Slot::Background).is_none_or(|c| c.oklch()[1] >= 0.01);
            is_tint && [Slot::Border, Slot::Text].iter().any(|slot| color(p, *slot).is_some_and(|c| is_strong(&c)))
        };
        let is_on_page = |p: &&Part| p.is_card && !(p.is_screen || p.is_over || p.is_dialog || p.is_menu);
        // A dark poster on a light page stands out on purpose, and new cards are not like it. A picture or a gradient has no colour,
        // and then the text on it tells: nobody could read white text on the page itself.
        let is_apart = |p: &Part| match color(p, Slot::Background) {
            Some(c) => c.alpha == 1.0 && is_dark(&c) != is_dark(&self.page),
            None => color(p, Slot::Text).is_some_and(|c| c.alpha > 0.5 && is_neutral(&c) && is_dark(&c) == is_dark(&self.page)),
        };
        let (apart, others): (Vec<&Part>, Vec<&Part>) = in_use(self.parts.all().filter(is_on_page).filter(|p| !is_message(p))).into_iter().partition(|p| is_apart(p));
        let all = if others.is_empty() || is_rare(others.len(), apart.len()) { [others, apart].concat() } else { others };
        let named: Vec<&Part> = all.iter().copied().filter(|p| p.is_named_card).collect();
        let fits = |name: &str| slot != Slot::Background || self.fits(CARD, name);
        let [most, own] = [&all, &named].map(|parts| self.usual(&count_if(parts.iter().copied(), slot, false, self.theme.is_dark, fits)));
        // A dark panel says nothing about light cards, and one without a shadow nothing about those that have one.
        let is_known = own.is_some_and(|(value, n)| value != NONE && most.is_none_or(|(other, most)| value == other || !is_rare(n, most)));
        if is_known { named } else { all }
    }

    /// What is set for the whole page, and on which element: in the stylesheet, or with classes. The inner element covers the
    /// outer one.
    fn of_page(&self, slot: Slot) -> Option<(&'p str, &'static str)> {
        let known = |p: &'p Part| p.get(slot, false, self.theme.is_dark).filter(|v| self.color(v).is_some());
        let on = |list: &'p [Part], on: &'static str| list.iter().filter(|p| p.on == on).filter_map(known).next_back().map(|v| (v, on));
        let set = |list: &'p [Part]| WHOLE.iter().find_map(|name| on(list, name));
        set(&self.parts.rules).or_else(|| set(&self.parts.lists))
    }

    /// The background of what fills the screen. They all have to be light or all dark, because one of them can be a page of
    /// its own, and the text in the code has to be made for it.
    fn of_screens(&self) -> Option<&'p str> {
        let found = self.count(self.parts.all().filter(|p| p.is_screen), Slot::Background);
        let page = self.color(found.first()?.0)?;
        let agree = found.iter().filter_map(|(name, _)| self.color(name)).all(|c| is_dark(&c) == is_dark(&page));
        let is_on_page = |p: &&Part| p.is_screen || !p.is_button && !p.has_background() && !p.is_covered;
        let texts = self.count(self.parts.all().filter(is_on_page), Slot::Text);
        let texts: Vec<(Color, usize)> = texts.into_iter().filter_map(|(name, n)| Some((self.color(name)?, n))).collect();
        let sum = |list: &mut dyn Iterator<Item = &(Color, usize)>| list.map(|(_, n)| n).sum::<usize>();
        let readable = sum(&mut texts.iter().filter(|(c, _)| ratio(c, &page) >= 3.0));
        (agree && readable * 2 >= sum(&mut texts.iter())).then(|| found[0].0)
    }

    /// A name that a template has for a purpose gives way to what the pages have.
    pub(super) fn leave(&mut self, path: &str, template: &'static str) {
        let named = [template.to_string(), template.replacen("--", "--color-", 1)].iter().find_map(|name| self.color(name));
        let found = self.found.tokens.get(path).and_then(|name| self.color(name));
        if self.before.is_empty() && named.zip(found).is_some_and(|(named, found)| named.hex() != found.hex()) {
            self.found.left_over.insert(template);
        }
    }

    pub(super) fn page(&mut self) {
        const SCREEN: &str = "what fills the screen";
        let screen = self.of_screens().map(|name| (name, SCREEN));
        if let Some((name, on)) = self.of_page(Slot::Background).or(screen) {
            self.page = self.color(name).unwrap_or(self.page);
            self.add(PAGE, name, "the page is", &format!("as in {on}"));
            self.found.on_page.insert(PAGE, on);
        }
        let on_screen = || {
            let parts = self.parts.all().filter(|p| p.is_screen && self.fill(p) == screen.map(|(name, _)| name));
            self.count(parts, Slot::Text).first().map(|(name, _)| (*name, SCREEN))
        };
        let readable = |(name, _): &(&str, &str)| self.color(name).is_some_and(|c| self.stands_out(&c) >= 4.5);
        let text = self.of_page(Slot::Text).or_else(|| on_screen().filter(readable));
        if let Some((name, on)) = text {
            self.add(TEXT, name, "text is", &format!("as in {on}"));
            self.found.on_page.insert(TEXT, on);
        }
        // Without a text colour for the page, headings show how strong text is.
        let heading = || self.heading(Slot::Text).filter(|name| self.color(name).is_some_and(|c| is_neutral(&c)));
        let named = text.map_or("--foreground", |(name, _)| name);
        if let Some(c) = self.color(named).or_else(|| heading().and_then(|n| self.color(n))) {
            self.normal = self.stands_out(&c);
            self.hits.insert(TEXT, (c, Vec::new()));
        }
        // What the page itself says is what people see, whatever the theme calls its background.
        for (path, slot, template) in [(PAGE, Slot::Background, "--background"), (TEXT, Slot::Text, "--foreground")] {
            if self.of_page(slot).is_some() {
                self.leave(path, template);
            }
        }
    }

    /// The shadow of cards, for the words about the token.
    pub(super) fn boxes(&mut self) {
        let cards = self.cards(Slot::Shadow);
        // A rule can give them one that no class has.
        let drawn: usize = cards.iter().filter(|p| p.is_mixed(Slot::Shadow, false)).map(|p| p.weight(Slot::Shadow, false)).sum();
        let list = count(cards, Slot::Shadow, false, false);
        match self.usual(&list).filter(|(_, n)| drawn == 0 || is_clear(*n, drawn)) {
            Some((shadow, _)) => self.found.shadow = Some((shadow.replace(NONE, ""), list.len() == 1 && drawn == 0)),
            None if !list.is_empty() || drawn > 0 => _ = self.found.mixed.insert(SHADOW),
            None => {}
        }
    }

    /// The space at both sides of a page. New pages have to begin where the header does.
    pub(super) fn edge(&mut self) {
        let (layouts, pages): (Vec<&Part>, _) = in_use(self.parts.all().filter(|p| p.edge.is_some())).into_iter().partition(|p| p.is_layout);
        // Every page has one voice, and a landing page with ten sections has no more than that.
        let voices = |parts: &[&Part]| -> Vec<([f64; 2], f64)> {
            let mut by_page: BTreeMap<usize, Vec<([f64; 2], usize)>> = BTreeMap::new();
            for (edge, part) in parts.iter().filter_map(|p| Some((p.edge?, p))) {
                part.pages.iter().for_each(|(page, n)| by_page.entry(*page).or_default().push((edge, *n)));
            }
            let shares = |list: Vec<([f64; 2], usize)>| {
                let all: usize = list.iter().map(|(_, n)| n).sum();
                list.into_iter().map(move |(edge, n)| (edge, n as f64 / all as f64))
            };
            by_page.into_values().flat_map(shares).collect()
        };
        let is = |a: f64, b: f64| (a - b).abs() < 1e-6;
        let find = |voices: &[([f64; 2], f64)]| {
            let phone = clear(voices.iter().map(|([phone, _], n)| (*phone, *n)))?;
            Some((phone, clear(voices.iter().filter(|([one, _], _)| is(*one, phone)).map(|([_, wide], n)| (*wide, *n)))))
        };
        // What a layout gives its pages is there already. The token is for pages that need an edge of their own.
        let (own, around) = (voices(&pages), find(&voices(&layouts)));
        let found = if own.is_empty() { around } else { find(&own) };
        let Some((phone, wide)) = found else {
            if self.parts.all().next().is_some() {
                self.found.mixed.insert(GUTTER);
            }
            return;
        };
        self.found.wide_edge = Some(wide).filter(|wide| wide.is_none_or(|wide| !is(wide, phone)));
        self.found.layout = around;
        self.found.tokens.insert(GUTTER, in_rem(phone));
        let px = |rem: f64| (rem * self.parts.rem).round();
        let why = match self.found.wide_edge {
            None => "as in your own".to_string(),
            Some(Some(wide)) => format!("yours is {}px on a wide screen", px(wide)),
            Some(None) => "as in your own on a phone".to_string(),
        };
        let layout = self.found.layout.map(|(other, at_most)| {
            let sizes = match at_most {
                Some(at_most) if is(other, at_most) => format!("{}px", px(other)),
                Some(at_most) => format!("{}px, and {}px on a wide screen", px(other), px(at_most)),
                None => format!("{}px on a phone, and not always the same on a wide screen", px(other)),
            };
            let is_same = is(other, phone) && at_most.zip(wide).is_some_and(|(at_most, wide)| is(at_most, wide));
            if is_same { ", and your layout gives the pages in it that already".into() } else { format!(", and your layout gives the pages in it {sizes}") }
        });
        self.found.said.insert(GUTTER, format!("the edge of a page is {}px ({why}){}", px(phone), layout.unwrap_or_default()));
    }
}
