//! Corners, heights and room of buttons, fields, cards and dialogs.

use super::count::{count, is_clear, leader, times};
use super::scene::Scene;
use super::{BODY, BOX, CAPITALS, CONTROL, HEADING, HEIGHTS, HIGHEST, MAIN, POPUP, Purposes, ROOM, ROUNDEST, Ranked, first_font};
use crate::look::paint::{INHERIT, PILL, Slot, TITLE, WHOLE, in_rem, pixels};
use crate::look::parts::Part;
use crate::look::uses::has;

impl<'p> Scene<'p> {
    /// Corners, heights and fonts, which are the same in every theme.
    pub(super) fn shapes(&mut self) {
        let (rules, all) = (&self.parts.rules, || self.parts.all());
        let first = |list: Ranked<'p>| list.first().map(|(value, _)| *value);
        let like = self.hits.get(MAIN).map(|(_, parts)| parts.clone()).unwrap_or_default();
        // Without a main button, the others only say something when most of them agree.
        let family = |slot: Slot| {
            if like.is_empty() { all().filter(|p| self.is_button(p) && p.is_usual).collect() } else { self.family(&like, slot, false) }
        };
        let [corners, buttons] = [Slot::Corner, Slot::Height].map(family);
        let corners = count(corners, Slot::Corner, false, false);
        let round = if like.is_empty() { leader(&corners).map(|(value, _)| value) } else { first(corners) };
        if let Some(corner) = round.filter(|c| *c != PILL) {
            self.add(CONTROL, corner, "corners of buttons are", "as in your own");
        }
        self.found.pill = round == Some(PILL);

        // An old button and a new one side by side are equally high. Those inside a line of text are lower than that.
        let height = |parts: Vec<&'p Part>, fits: &dyn Fn(f64) -> bool| {
            let mut list: Vec<(f64, usize)> = count(parts, Slot::Height, false, false).into_iter().filter_map(|(value, n)| Some((pixels(value)?, n))).collect();
            list.retain(|(px, _)| fits(*px));
            let next = list.get(1).map_or(0, |(_, n)| *n);
            // Two that are as common say nothing. Without a main button, most of them have to agree.
            list.first().filter(|(_, n)| *n > next && (!like.is_empty() || is_clear(*n, next))).map(|(px, _)| *px)
        };
        // These are pixels for a page that leaves 1rem as it is, and a whole number of those that people see.
        let unit = 16.0 / self.parts.rem;
        let whole = |px: f64| (px / unit).round() * unit;
        let usual = height(buttons.into_iter().filter(|p| p.size.is_none()).collect(), &|px| px >= 28.0 * unit);
        if let Some(own) = usual.map(whole) {
            let middle = own.min(HIGHEST * unit);
            let homes: Vec<_> = like.iter().flat_map(|p| p.homes()).collect();
            let shares = |r: &String| like.iter().any(|l| l.rules.contains(r));
            let is_kin = |p: &&Part| p.home.is_some_and(|h| homes.contains(&h)) || p.rules.iter().any(shares);
            let near = |p: &&Part| p.is_button && is_kin(p);
            let shown = |size: Option<&str>| all().filter(near).filter(|p| p.size == size && p.has(Slot::Height, false)).map(|p| p.shows(Slot::Height, false)).sum::<usize>();
            // `size="icon"` can be as high as the usual ones, and then it counts too.
            let is_as_high = |p: &&Part| p.get(Slot::Height, false, false).and_then(pixels).map(whole) == Some(own);
            let usual = shown(None).max(all().filter(is_kin).filter(is_as_high).map(|p| p.shows(Slot::Height, false)).sum());
            for (path, more) in HEIGHTS {
                // Small ones stay small, and nothing gets too small to press.
                let own = height(all().filter(near).filter(|p| p.size.is_some_and(|s| path.ends_with(s))).collect(), &|px| (px - middle) * more > 0.0);
                let name = path.rsplit('.').next().unwrap_or_default();
                if let Some(px) = own.filter(|_| is_clear(shown(Some(name)), usual)) {
                    self.found.common = Some((name, px / 16.0));
                }
                let px = own.map_or(middle + more * unit, whole).max(24.0 * unit);
                self.found.tokens.insert(path, in_rem(px / 16.0));
                // Half of the highest one is round on all of them. The usual corner is only made for the usual heights.
                if self.found.pill {
                    self.found.tokens.insert(CONTROL, in_rem(px / 32.0));
                }
            }
            let [own, middle] = [own, middle].map(|px| (px / unit).round());
            let why = if own > middle { format!("yours are {own}px, too high for a field") } else { "as in your own".into() };
            self.found.said.insert("size.control.md", format!("buttons are {middle}px high ({why})"));
        }

        // A field of several lines has the corner of the others, and not their height.
        let is_usual = |p: &&Part, slot: Slot| p.is_field && p.size.is_none() && (slot == Slot::Corner || !has(&p.on, &["textarea"]));
        let fields = |slot: Slot| self.parts.seen().filter(|p| is_usual(p, slot)).collect::<Vec<_>>();
        let high = |list: Ranked<'p>| list.into_iter().filter(|(size, _)| self.parts.size(size).is_some_and(|px| px >= 28.0 * unit)).collect::<Vec<_>>();
        // One that says nothing can be in a box that looks like the field. `<Input className="w-20"/>` looks like the others.
        let is_quiet = |p: &&&Part, slot: Slot| p.of.is_none() && !p.has(slot, false);
        let quiet = |slot: Slot| fields(slot).iter().filter(|p| is_quiet(p, slot)).map(|p| p.shows(slot, false)).sum::<usize>();
        let field = |slot: Slot, list: Ranked<'p>| self.usual(&list).filter(|(_, n)| *n > quiet(slot)).map(|(size, _)| size.to_string());
        let sizes = |slot: Slot| self.sizes(&fields(slot), slot);
        self.found.field = [field(Slot::Height, high(sizes(Slot::Height))), field(Slot::Corner, sizes(Slot::Corner))];
        let of = |is_it: fn(&Part) -> bool, slot: Slot| self.usual(&count(all().filter(|p| is_it(p)), slot, false, false)).map(|(value, _)| value.to_string());
        let [dialog, room, menu] = [of(|p| p.is_dialog, Slot::Corner), of(|p| p.is_dialog, Slot::Room), of(|p| p.is_menu, Slot::Corner)];
        // New dialogs and menus share a corner. Where the app has two, neither of them decides.
        let suits_menus = |corner: &str| self.parts.size(corner).is_some_and(|px| px <= ROUNDEST);
        let has_dialogs = || all().any(|p| p.is_dialog && p.has(Slot::Corner, false));
        let popup = match (&dialog, &menu) {
            (Some(one), Some(other)) if self.parts.size(one) == self.parts.size(other) => Some((one.clone(), "dialogs and menus")),
            (Some(one), None) if suits_menus(one) => Some((one.clone(), "dialogs")),
            (None, Some(one)) if !has_dialogs() => Some((one.clone(), "menus")),
            _ => None,
        };
        if let Some((corner, what)) = popup.filter(|(corner, _)| corner != PILL) {
            self.found.tokens.insert(POPUP, corner.clone());
            self.found.said.insert(POPUP, format!("corners of {what} are {corner} (as in your own)"));
        }
        self.found = Purposes { dialog, room, menu, ..std::mem::take(&mut self.found) };
        self.boxes();
        self.edge();

        let of_cards = |slot: Slot| self.usual(&count(self.cards(slot), slot, false, false));
        let (corner, room) = (of_cards(Slot::Corner), of_cards(Slot::Room));
        if let Some((corner, _)) = corner.filter(|(c, _)| *c != PILL) {
            self.add(BOX, corner, "corners of cards are", &times(self.cards(Slot::Corner), Slot::Corner, corner));
        }
        match room {
            Some((room, _)) => _ = self.found.tokens.insert(ROOM, room.into()),
            None if self.cards(Slot::Room).iter().any(|p| p.has(Slot::Room, false)) => _ = self.found.mixed.insert(ROOM),
            None => {}
        }
        // Trueline's buttons are never in capitals.
        let label = |slot: Slot| self.most(like.clone(), &["button"], slot);
        if label(Slot::Capitals).is_some_and(|value| !value.is_empty()) {
            self.found.capitals = Some(label(Slot::Spacing).unwrap_or_default().to_string());
        }
        let on_body = |parts: &'p [Part], slot: Slot| parts.iter().filter(|p| matches!(p.on.as_str(), "body" | "Body")).filter_map(|p| p.get(slot, false, false)).next_back();
        let page = |slot: Slot| on_body(rules, slot).or_else(|| on_body(&self.parts.lists, slot));
        self.found.text = page(Slot::Size).and_then(|size| self.parts.size(size)).map(|px| px / 16.0);
        self.found.text_weight = page(Slot::Weight).and_then(|weight| weight.parse().ok()).filter(|weight| *weight != 400 && (300..=600).contains(weight));
        let size = |size: &&(String, usize)| self.parts.size(&size.0).unwrap_or(16.0);
        let all_text: usize = self.parts.text.iter().map(|(_, n)| n).sum();
        for is_other in [|px: f64| px < 16.0, |px: f64| px > 16.0] {
            let list: Vec<_> = self.parts.text.iter().filter(|text| is_other(size(text))).collect();
            let n: usize = list.iter().map(|(_, n)| n).sum();
            if self.found.text.is_none() && n >= 10 && n >= (all_text - n) * 2 {
                self.found.small = list.iter().max_by_key(|(_, n)| n).map(|text| size(text) / 16.0);
            }
        }

        let weight = self.rule(&[TITLE], Slot::Weight).or_else(|| self.heading(Slot::Weight));
        self.found.weight = weight.and_then(|w| w.parse().ok()).filter(|w| (400..=900).contains(w));
        self.found.spacing = self.spacing();
        self.found.label = (self.label(Slot::Weight).and_then(|w| w.parse().ok()), self.label(Slot::Size).map(str::to_string));
        let small = |p: &&Part| p.get(Slot::Capitals, false, false).is_some() && p.get(Slot::Size, false, false).and_then(pixels).is_none_or(|px| px <= 16.0);
        let capitals = all().filter(small).collect();
        if let Some((em, _)) = leader(&self.said(capitals, Slot::Spacing)).filter(|(em, _)| !em.is_empty()) {
            self.found.tokens.insert(CAPITALS, em.into());
        }
        // A variable moves to the tokens, or stays the only place. What is written out is in two places from now on.
        let twice = |font: &str| if font.contains("--") { "" } else { ", and it is still written out there, so change it in both places" };
        if let Some((font, on)) = self.title_font() {
            self.found.tokens.insert(HEADING, font.into());
            self.found.in_both.extend((!twice(font).is_empty()).then(|| (HEADING, format!("in `{on}`"))));
            self.found.said.insert(HEADING, format!("headings have {} (as in {on}{})", first_font(font), twice(font)));
        }
        self.titles();
        let on_page = |on: &&str| self.parts.lists.iter().chain(rules).filter(|p| p.on == **on).find_map(|p| p.get(Slot::Font, false, false));
        let on_screens = count(all().filter(|p| p.is_screen), Slot::Font, false, false);
        let of_all = || if let [(font, _)] = on_screens.as_slice() { Some(*font) } else { None };
        if let Some(font) = WHOLE.iter().find_map(on_page).or_else(of_all) {
            self.found.tokens.insert(BODY, font.into());
            self.found.in_both.extend((font != INHERIT && !twice(font).is_empty()).then(|| (BODY, "on the page".to_string())));
            let words = if font == INHERIT { "the font of the page (from Next.js)".into() } else { format!("{} (as on the page{})", first_font(font), twice(font)) };
            self.found.said.insert(BODY, format!("text has {words}"));
        }
    }
}
