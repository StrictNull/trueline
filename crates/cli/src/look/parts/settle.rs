//! What only shows when all parts are known: which rule wins, and what most of them have.

use super::kinds::{BOX, has_room, height_of_text, is_edge};
use super::lists::{around_of, list_of};
use super::{Lost, OTHERS, Part, SIZES};
use crate::look::paint::{NONE, Names, Paint, Slot, WHOLE, in_rem, paints, pixels};
use crate::look::uses::{BUTTON, Code, File, Home, OPEN, Owner, Use, has, words};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use trueline_check::class::{Class, classes};

/// Lists that are there always, by the component or button that has them.
pub(super) fn usual(parts: &[Part]) -> HashMap<Home, Vec<usize>> {
    let mut out: HashMap<Home, Vec<usize>> = HashMap::new();
    for (i, part) in parts.iter().enumerate().filter(|(_, p)| p.chosen.is_empty()) {
        part.owners.iter().for_each(|home| out.entry(*home).or_default().push(i));
    }
    out
}

/// Buttons and fields often have no height of their own, but space around their text. The size of the text can be in another list of the
/// button or on what is around it, and is 16 pixels otherwise.
pub(super) fn heights(parts: &mut [Part], files: &[File], own: &Names) {
    let usual = usual(parts);
    let found: Vec<Option<f64>> = parts.iter().enumerate().map(|(i, part)| {
        let is_open = (part.home.is_some() || part.is_button || part.is_field) && !part.has(Slot::Height, false);
        let says = |c: &Class| c.variants.is_empty() && ["py-", "p-", "text-", "leading-"].iter().any(|p| c.base.starts_with(p));
        if !is_open || !classes(&part.text).any(|c| says(&c)) {
            return None;
        }
        // What an element says itself comes after what its component says.
        let homes = part.of.iter().chain(&part.home);
        let others: Vec<&Part> = homes.filter_map(|home| usual.get(home)).flatten().filter(|other| **other != i).map(|other| &parts[*other]).collect();
        if others.iter().any(|p| p.has(Slot::Height, false)) {
            return None;
        }
        let ground = part.element.into_iter().flat_map(|(file, e)| around_of(files[file].facts, e)).collect::<Vec<_>>();
        let of_text = |list: &String| list.split_whitespace().filter(|c| ["text-", "leading-"].iter().any(|p| c.starts_with(p))).collect::<Vec<_>>().join(" ");
        // What stands on its own can get the size of its text somewhere else.
        let mut list: Vec<String> = (!part.is_field || part.element.is_some()).then(|| "text-base".into()).into_iter().collect();
        list.extend(ground.iter().rev().map(of_text));
        list.extend(others.iter().map(|p| p.text.clone()).chain([part.text.clone()]));
        let line = part.paint.iter().rfind(|p| p.slot == Slot::Line && !p.hover && !p.dark).and_then(|p| p.value.as_deref());
        height_of_text(&list.join(" "), line, own)
    }).collect();
    for (part, height) in parts.iter_mut().zip(found) {
        part.paint.extend(height.map(|n| Paint { slot: Slot::Height, hover: false, dark: false, value: Some(in_rem(n)) }));
    }
}

/// A title that does not say how large it is has the size of a rule for it, or of the text around it. What says a size that nobody can
/// read, such as `18vw`, leaves it open.
pub(super) fn titles(parts: &mut [Part], rules: &[Part], files: &[File], own: &Names) {
    let size = |paint: &[Paint]| paint.iter().rfind(|p| p.slot == Slot::Size && !p.hover && !p.dark).map(|p| p.value.clone());
    let sized: HashMap<&str, &Part> = rules.iter().filter(|r| r.has(Slot::Size, false)).map(|r| (r.on.as_str(), r)).collect();
    let rule = |on: &str| size(&sized.get(on)?.paint);
    // With a rule such as `.hero h2` nobody knows which of them it is about.
    let in_place: HashSet<&str> = sized.keys().filter_map(|on| on.rsplit_once([' ', '>'])).map(|(_, last)| last).collect();
    let of_page = |name: &&str| parts.iter().filter(|p| p.on == **name).find_map(|p| size(&p.paint)).or_else(|| rule(name));
    let on_page = WHOLE.iter().find_map(of_page).unwrap_or_else(|| Some("1rem".into()));
    for part in parts.iter_mut().filter(|p| p.title.is_some() && p.of.is_none() && !p.has(Slot::Size, false) && !in_place.contains(p.on.as_str())) {
        // A component of a package has a look that nobody can see here.
        let Some((file, element)) = part.element.filter(|_| part.on.starts_with(char::is_lowercase) || !part.owners.is_empty()) else { continue };
        let around = || around_of(files[file].facts, element).find_map(|list| size(&paints(&list, own)));
        let value = rule(&part.on).or_else(around).unwrap_or_else(|| on_page.clone());
        part.paint.push(Paint { slot: Slot::Size, hover: false, dark: false, value });
    }
}

/// A choice that is lower than the usual one of the same kind is the small one, and a higher one the large one, whatever their names.
pub(super) fn sizes(parts: &mut [Part]) {
    let height = |p: &Part| p.get(Slot::Height, false, false).and_then(pixels);
    let named: BTreeSet<(Home, &str)> = parts.iter().filter_map(|p| Some((p.map.as_ref()?.0, p.size?))).collect();
    let usual: HashMap<Home, f64> = parts.iter().filter(|p| p.is_default).filter_map(|p| Some((p.map.as_ref()?.0, height(p)?))).collect();
    for part in parts.iter_mut().filter(|p| p.is_button && !p.is_usual && p.size.is_none()) {
        let Some((at, px)) = part.map.as_ref().map(|(at, _)| *at).zip(height(part)) else { continue };
        let size = usual.get(&at).filter(|usual| **usual != px).map(|usual| if px < *usual { "sm" } else { "lg" });
        part.size = size.filter(|size| !named.contains(&(at, *size)));
    }
}

/// Classes of Tailwind without a line in them. Another word can be a class from a package, with a look that is not in the app.
const PLAIN: [&str; 24] = [
    "flex", "grid", "block", "inline", "hidden", "border", "shadow", "ring", "outline", "underline", "uppercase", "lowercase", "capitalize", "italic", "truncate",
    "transition", "relative", "absolute", "group", "peer", "antialiased", "container", "grow", "shrink",
];

/// A button or a box with a look of its own and no corner is square on purpose, when everything in its classes is known.
pub(super) fn square(parts: &mut [Part], rules: &[Part]) {
    let usual = usual(parts);
    let round: HashSet<&str> = rules.iter().filter(|r| r.has(Slot::Corner, false)).map(|r| r.on.as_str()).collect();
    let is_round = |on: &str| round.contains(on) || round.contains("*");
    let names: HashSet<&str> = rules.iter().flat_map(|r| r.on.split('.').skip(1)).collect();
    let is_known = |p: &Part| classes(&p.text).all(|c| {
        PLAIN.contains(&c.base) || c.base.contains('-') && !has(c.base, &BUTTON) && !has(c.base, &BOX) || names.contains(c.base)
    });
    let mut on_element: HashMap<(usize, usize), Vec<&Part>> = HashMap::new();
    parts.iter().filter_map(|p| Some((p.element?, p))).for_each(|(at, p)| on_element.entry(at).or_default().push(p));
    let is_square = |part: &Part| {
        let has_edge = classes(&part.text).any(|c| c.variants.is_empty() && (is_edge(&c) || c.base.starts_with("shadow")));
        let is_box = part.is_card && !part.is_named_card && has_edge;
        if part.of.is_some() || is_round(&part.on) || !is_box && !(part.is_button && (has_edge || part.get(Slot::Background, false, false).is_some())) {
            return false;
        }
        let mine: Vec<&Part> = part.owners.iter().filter_map(|home| usual.get(home)).flatten().map(|other| &parts[*other]).chain([part]).collect();
        let is_complete = mine.iter().any(|p| has_room(&p.text) || p.has(Slot::Height, false));
        let same = part.element.iter().flat_map(|at| &on_element[at]).copied();
        is_complete && mine.into_iter().chain(same).all(|p| !p.text.contains("rounded") && !p.has(Slot::Corner, false) && is_known(p))
    };
    // A box without a word about a shadow has none. One that is a part of a card says nothing about it.
    let is_flat = |part: &Part| {
        let is_box = part.is_card && part.of.is_none() && (part.has(Slot::Corner, false) || is_square(part));
        let mine = || part.owners.iter().filter_map(|home| usual.get(home)).flatten().map(|other| &parts[*other]).chain([part]);
        let same = || part.element.iter().flat_map(|at| &on_element[at]).copied();
        is_box && !mine().chain(same()).any(|p| p.has(Slot::Shadow, false))
    };
    let found: Vec<[bool; 2]> = parts.iter().map(|part| [is_square(part), is_flat(part)]).collect();
    for (part, [is_square, is_flat]) in parts.iter_mut().zip(found) {
        let one = |slot: Slot, value: &str| Paint { slot, hover: false, dark: false, value: Some(value.into()) };
        part.paint.extend([(is_square, Slot::Corner, "0px"), (is_flat, Slot::Shadow, NONE)].into_iter().filter(|(is, ..)| *is).map(|(_, slot, value)| one(slot, value)));
    }
}

/// The lists that a use of a component gets with what it chooses. A later one wins.
fn layers(parts: &[Part], lists: &[usize], chosen: &[&(&str, Vec<String>)]) -> Vec<usize> {
    let is_named = |p: &Part| !p.chosen.is_empty() && chosen.iter().any(|(_, words)| !words.is_empty() && p.chosen.ends_with(words));
    // A kind without a list of its own has the one for all others.
    let picks = |p: &Part| match p.chosen.as_slice() {
        [kind, others] if others == OTHERS => {
            chosen.iter().any(|(name, _)| *kind == name.to_lowercase()) && !lists.iter().any(|i| is_named(&parts[*i]) && parts[*i].chosen[0] == *kind)
        }
        _ => is_named(p),
    };
    let maps: Vec<Home> = lists.iter().map(|i| &parts[*i]).filter(|p| picks(p)).filter_map(|p| p.map.as_ref().map(|(at, _)| *at)).collect();
    // Another choice of the same kind takes the place of the usual one, also when it has no list.
    let gives_way = |p: &Part| {
        let kind = p.map.iter().flat_map(|(_, name)| words(name)).next().unwrap_or_default();
        let is_of = |name: &str| kind.starts_with(&name.to_lowercase()) || p.chosen.len() > 1 && p.chosen[0] == name.to_lowercase();
        p.map.as_ref().is_some_and(|(at, _)| maps.contains(at)) || chosen.iter().any(|(name, words)| is_of(name) && !p.chosen.ends_with(words))
    };
    let (mut always, mut on_element, mut usual, mut picked) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for i in lists {
        match &parts[*i] {
            p if p.chosen.is_empty() => if p.element.is_none() { always.push(*i) } else { on_element.push(*i) },
            p if picks(p) => picked.push(*i),
            p if p.is_default && !gives_way(p) => usual.push(*i),
            _ => {}
        }
    }
    [always, usual, picked, on_element].concat()
}

/// Counts what people see of the lists that a component has: once for every use, unless that says something else itself or chooses
/// another list. So a round button counts as round, whatever its component says.
pub(super) fn settle(parts: &mut [Part], instances: &HashMap<Home, Vec<Use>>, owners: &HashMap<Home, Vec<Owner>>) {
    let calls: HashMap<Home, &Owner> = owners.values().flatten().map(|o| (o.home, o)).collect();
    let mut members: BTreeMap<Home, Vec<usize>> = BTreeMap::new();
    let mut own: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (i, part) in parts.iter().enumerate() {
        part.owners.iter().for_each(|home| members.entry(*home).or_default().push(i));
        let at = part.element.filter(|_| part.of.is_some() && part.chosen.is_empty());
        at.iter().chain(&part.placed).for_each(|at| own.entry(*at).or_default().push(i));
    }
    let mut seen: BTreeMap<usize, (usize, Lost)> = BTreeMap::new();
    let mut kinds: BTreeMap<usize, (bool, Option<&'static str>)> = BTreeMap::new();
    for (home, lists) in &members {
        let call = calls.get(home);
        let once: Vec<Use> = call.map(|o| Use { at: (usize::MAX, 0), uses: o.uses, is_repeated: false, chosen: Vec::new() }).into_iter().collect();
        let uses = instances.get(home).unwrap_or(&once);
        if !uses.is_empty() {
            lists.iter().for_each(|i| _ = seen.entry(*i).or_default());
        }
        for one in uses {
            let chosen: Vec<_> = call.into_iter().flat_map(|o| &o.chosen).chain(&one.chosen).collect();
            let mine = own.get(&one.at).map_or(&[][..], Vec::as_slice);
            let layers = [&layers(parts, lists, &chosen), mine].concat();
            for (at, i) in layers[..layers.len() - mine.len()].iter().enumerate() {
                let (total, lost) = seen.entry(*i).or_default();
                *total += one.uses;
                parts[*i].is_repeated |= one.is_repeated;
                let slots: BTreeSet<(Slot, bool)> = parts[*i].paint.iter().filter(|p| !p.dark).map(|p| (p.slot, p.hover)).collect();
                // Two elements side by side in a component each show what they say.
                let is_apart = |later: usize| later < layers.len() - mine.len() && parts[*i].element.zip(parts[layers[later]].element).is_some_and(|(a, b)| a != b);
                let hides = |later: usize, (slot, hover): (Slot, bool)| parts[layers[later]].has(slot, hover) && !is_apart(later);
                for slot in slots.into_iter().filter(|slot| (at + 1..layers.len()).any(|later| hides(later, *slot))) {
                    *lost.entry(slot).or_default() += one.uses;
                }
            }
            let is_open = chosen.iter().any(|(name, words)| *name != "size" && words == &[OPEN]);
            let is_other = is_open || layers.iter().map(|i| &parts[*i]).any(|p| !p.is_usual && p.size.is_none());
            let size = SIZES.into_iter().find(|(_, names)| chosen.iter().any(|(_, words)| matches!(words.as_slice(), [one] if names.contains(&one.as_str())))).map(|(size, _)| size);
            // An element in another component can choose something else each time.
            for i in mine {
                kinds.entry(*i).and_modify(|(was, _)| *was &= is_other).or_insert((is_other, size));
            }
        }
    }
    for (i, (total, lost)) in seen {
        // Nobody knows who has a list that no use chooses, but it is there for someone.
        parts[i].uses = if parts[i].is_usual { total } else { total.max(1) };
        parts[i].lost = lost;
    }
    for (i, (is_other, size)) in kinds {
        (parts[i].is_usual, parts[i].is_default) = (!is_other, !is_other);
        parts[i].size = parts[i].size.or(size);
    }
    let cards: HashMap<Home, bool> = members.iter().filter_map(|(home, lists)| Some((*home, parts[*lists.iter().find(|i| parts[**i].is_card)?].is_named_card))).collect();
    for part in parts.iter_mut().filter(|p| !p.is_button) {
        if let Some(is_named) = part.of.and_then(|of| cards.get(&of)) {
            (part.is_card, part.is_named_card) = (true, *is_named);
        }
    }
}

/// The sizes of paragraphs and items of lists in files that something uses. One that says nothing has that of what is around it.
pub(super) fn sizes_of_text(code: &Code, own: &Names) -> Vec<(String, usize)> {
    let mut out: BTreeMap<String, usize> = BTreeMap::new();
    let used = code.files.iter().zip(&code.unused).filter(|(file, unused)| !**unused && !file.facts.is_without_stylesheet());
    for (file, _) in used {
        let mut sizes: Vec<Option<String>> = Vec::with_capacity(file.facts.elements.len());
        for e in &file.facts.elements {
            let size = paints(&list_of(e).unwrap_or_default(), own).into_iter().rfind(|p| p.slot == Slot::Size && !p.hover && !p.dark).and_then(|p| p.value);
            let size = size.or_else(|| sizes[e.parent?].clone());
            if matches!(e.name.as_str(), "p" | "li") {
                *out.entry(size.clone().unwrap_or_default()).or_default() += 1;
            }
            sizes.push(size);
        }
    }
    out.into_iter().collect()
}
