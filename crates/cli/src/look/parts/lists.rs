//! Every list of classes in the code, as a part of the app.

use super::kinds::{
    BOX, DIALOGS, OUTER, SECTIONS, fills_screen, floats, gets, has_line, has_room, is_apart, is_box_of, is_centered, is_dialog, is_edge,
    is_error, is_field, is_filled, is_in_middle, is_menu, is_page, is_sidebar, is_square, is_wide, lies_over, looks_like_a_card, sides,
    title,
};
use super::selectors::is_by_class;
use super::settle::{heights, settle, sizes, square, titles};
use super::{OTHERS, Part, SIZES};
use crate::look::paint::{INHERIT, Names, Paint, Slot, WHOLE, in_rem, paints};
use crate::look::uses::{BUTTON, Code, Home, KIND, Owner, choice, constant, has, instead, is_clickable, map, words};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use trueline_check::class::{Class, classes};
use trueline_check::source::{AttrValue, Content, Element, Facts, Place, Prop};

/// Words on a button that takes something away.
const DELETES: [&str; 6] = ["delete", "remove", "destroy", "destructive", "danger", "trash"];
/// Elements with more in them than the text of a button.
const BLOCKS: [&str; 10] = ["h1", "h2", "h3", "h4", "h5", "h6", "p", "ul", "ol", "li"];

/// Every list of classes in the code.
pub(super) fn lists(code: &Code, rules: &[Part], own: &Names) -> Vec<Part> {
    let owners = code.owners();
    let fields = code.lists_on(is_field);
    let mut by_class: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, rule) in rules.iter().enumerate().filter(|(_, r)| is_by_class(&r.on)) {
        by_class.entry(rule.on.split('.').nth(1).unwrap_or_default()).or_default().push(i);
    }
    let lines: Vec<&Paint> = rules.iter().filter(|r| r.on == "*").flat_map(|r| &r.paint).filter(|p| p.slot == Slot::Border).collect();
    let sized: HashSet<&str> = rules.iter().filter(|r| r.has(Slot::Size, false)).map(|r| r.on.as_str()).collect();
    let (instances, named_on) = (code.instances(), code.named_on());
    let mut out = Vec::new();
    // Page components with an edge that was found. What comes later in one is something on the page.
    let mut begun: HashSet<Home> = HashSet::new();
    for (i, file) in code.files.iter().enumerate().filter(|(_, f)| !f.facts.is_without_stylesheet()) {
        for t in file.facts.texts.iter().filter(|t| !matches!(t.place, Place::Style(_))) {
            let element = t.element.map(|e| (e, &file.facts.elements[e]));
            let on = element.map_or("", |(_, e)| e.name.as_str());
            let list: Vec<&str> = t.text.split_whitespace().collect();
            let styled = list.iter().filter_map(|class| by_class.get(class)).flatten().filter(|i| gets(&rules[**i].on, on, &list));
            // A stylesheet decides with its own order which rule wins.
            let styled: Vec<&Part> = styled.collect::<BTreeSet<_>>().into_iter().map(|i| &rules[*i]).collect();
            let mut paint: Vec<Paint> = styled.iter().flat_map(|r| r.paint.iter().cloned()).collect();
            paint.extend(paints(&t.text, own));
            if has_line(&t.text) && !paint.iter().any(|p| (p.slot, p.hover) == (Slot::Border, false)) {
                paint.extend(lines.iter().copied().cloned());
            }
            let all: Vec<Class> = classes(&t.text).collect();
            let always: Vec<&Class> = all.iter().filter(|c| c.variants.is_empty()).collect();
            let text = styled.iter().map(|r| r.text.as_str()).chain([t.text.as_str()]).collect::<Vec<_>>().join(" ");
            let named = |wanted: &[&str]| styled.iter().any(|r| has(&r.on, wanted));

            // An element says what it is. A list on its own belongs to the button that names it, or to what it is in.
            let around @ (start, inside) = file.around(t.start);
            // `cn("mx-auto px-4", isWide ? "max-w-7xl" : "max-w-5xl")` is one element.
            let all_of_it = element.map_or_else(|| text.clone(), |(_, e)| format!("{text} {}", list_of(e).unwrap_or_default()));
            let in_middle = is_in_middle(&all_of_it);
            // Less than this is the space in a small part of a page, and a question in the middle of it is no page.
            let role = element.and_then(|(_, e)| e.text("role"));
            let is_page_like = !is_error(inside) && !matches!(role, Some("dialog" | "alertdialog"));
            let at_sides = sides(&text, own).filter(|[phone, _]| *phone >= 0.75 && is_page_like);
            let can_hold = at_sides.is_some() && matches!(on, "main" | "div") && !is_centered(&text);
            let is_layout = can_hold && element.is_some_and(|(e, _)| code.holds_pages(i, e, &instances));
            let is_page = is_page(inside) || code.is_route((i, start));
            let at_sides = at_sides.filter(|_| in_middle || is_layout || on == "main" || is_page);
            if paint.is_empty() && !has_room(&text) && at_sides.is_none() {
                continue;
            }
            // `className="…"` is there always, whatever other attributes say.
            let (before, rest) = file.text.split_at(t.start);
            let before = before.strip_suffix(['"', '\'', '`']).unwrap_or(before);
            let after = rest.strip_prefix(t.text.as_str()).unwrap_or_default();

            let mut mine = owners.get(&(i, start)).filter(|_| element.is_none()).map_or(&[][..], Vec::as_slice);
            let buttons: Vec<&Owner> = mine.iter().filter(|o| o.is_button && !file.is_button(around)).collect();
            let first = buttons.iter().rev().max_by_key(|o| o.uses).map(|o| o.home);
            // `<Card className={surface}>` says as much as `<Card className="…">`.
            let name = if element.is_none() && buttons.is_empty() { constant(before) } else { None };
            let mut placed = name.map_or_else(Vec::new, |name| if name == inside { named_on.get(&(i, start)).cloned().unwrap_or_default() } else { code.local((i, start), name) });
            let of_placed = {
                let mut all = placed.iter().map(|(file, e)| code.component(*file, &code.files[*file].facts.elements[*e]));
                all.next().flatten().filter(|of| all.all(|other| other == Some(*of)))
            };
            // What a component begins with belongs to that component, unless it is another one.
            if of_placed.is_some() { mine = &[] } else if !mine.is_empty() { placed.clear() }
            let of = element.map_or(of_placed, |(_, e)| code.component(i, e)).filter(|of| *of != (i, start));
            let home = match element {
                Some((_, e)) => file.button(e).or_else(|| (named(&BUTTON) || of.is_some_and(|of| code.is_button(of))).then_some(e.start)).map(|at| (i, at)),
                None => first.or_else(|| (has(inside, &BUTTON) || file.is_button(around)).then_some((i, start))),
            };
            let on_element = |(file, e): &(usize, usize)| code.uses(*file, code.files[*file].around(code.files[*file].facts.elements[*e].start).1);
            let uses = match (buttons.is_empty(), placed.is_empty()) {
                (false, _) => buttons.iter().map(|o| o.uses).sum(),
                (_, false) => placed.iter().map(on_element).sum(),
                _ => code.uses(i, inside),
            };
            let mut all_owners: Vec<Home> = if buttons.is_empty() { mine.iter().map(|o| o.home).collect() } else { buttons.iter().map(|o| o.home).collect() };
            let root = element.map_or_else(|| (all_owners.is_empty() && placed.is_empty()).then_some(start), |(_, e)| file.root(e));
            all_owners.extend(root.map(|at| (i, at)).into_iter().chain(home).filter(|h| !all_owners.contains(h)).collect::<BTreeSet<_>>());

            let (mut chosen, is_condition) = if element.is_some() && before.ends_with('=') { (Vec::new(), false) } else { choice(before, after) };
            let ends = |chosen: &[String], name: &str| !words(name).is_empty() && chosen.ends_with(&words(name));
            let props = || {
                let elsewhere = home.filter(|h| h.0 != i).map(|h| &code.files[h.0].facts.props);
                file.facts.props.iter().chain(elsewhere.into_iter().flatten()).filter(|p| p.default.is_some())
            };
            let is_usual_kind = |chosen: &[String]| {
                let is_middle = || !props().any(|p| p.name == "size") && (ends(chosen, "md") || ends(chosen, "medium"));
                ends(chosen, "default") || props().any(|p: &Prop| ends(chosen, p.default.as_deref().unwrap_or_default())) || is_middle()
            };
            // In `kind === "primary" ? "…" : "…"` the second one is for all other kinds.
            if let Some(first) = instead(before).filter(|_| chosen.is_empty()).map(|first| choice(first, "").0).filter(|first| is_usual_kind(first)) {
                chosen = vec![first[0].clone(), OTHERS.into()];
            }
            let by = |wanted: &[&str]| chosen.iter().any(|w| wanted.contains(&w.as_str()));
            let is_default = is_usual_kind(&chosen);

            let has_text = |(e, element): (usize, &Element)| {
                !matches!(element.content, Content::Icon | Content::Graphic)
                    && element.text("role").is_none_or(|r| r == "button")
                    && !file.facts.descendants(e).any(|inner| BLOCKS.contains(&inner.name.as_str()))
            };
            let size = SIZES.into_iter().find(|(_, names)| by(names) || named(names)).map(|(size, _)| size);
            // The colour of one tab, or of a button that waits for something, says nothing about the others.
            let can_change = is_condition && !by(&KIND) && size.is_none();
            // Names of a component and of a constant say what is in them. Those of a page do not.
            let is_root = element.is_none_or(|(_, e)| e.parent.is_none());
            let own_name = if element.is_none() || home == Some((i, start)) { inside } else { "" };
            let is_named = |wanted: &[&str]| by(wanted) || named(wanted) || has(own_name, wanted);
            let is_plain = !is_square(&always) && !is_named(&["icon"]) && !can_change;
            let is_button = is_plain && element.is_none_or(has_text) && (home.is_some() || element.is_none() && by(&["primary"]));
            // `.card` and `.panel-dark` are boxes, and `.card-title` is in one.
            let is_box_rule = |r: &&Part| {
                let named = words(&r.on);
                let has_corner = r.get(Slot::Corner, false, false).is_some() && element.is_some_and(|(_, e)| e.has_children);
                named.last().is_some_and(|w| BOX.contains(&w.as_str())) || has(&r.on, &BOX) && has_corner
            };
            let is_named_card = !is_button && (is_root && (has(inside, &BOX) || name.is_some_and(|name| has(name, &BOX))) || styled.iter().any(is_box_rule));
            let is_card = is_named_card || !is_button && element.is_none_or(|(_, e)| e.has_children || e.spread) && looks_like_a_card(&always, &styled, own);
            // Text begins at the side of a card. A component for cards often has the room above and below, and its parts have as much at
            // their sides.
            if is_card && !paint.iter().any(|p| p.slot == Slot::Room) {
                let step = |prefix: &str| always.iter().rev().find_map(|c| own.steps(c.base.strip_prefix(prefix)?));
                let is_box = always.iter().any(|c| is_edge(c)) || paint.iter().any(|p| p.slot == Slot::Corner);
                let inner = || element.filter(|_| is_box).and_then(|(e, _)| {
                    let mut parts = file.facts.descendants(e).filter(|inner| !is_clickable(&inner.name) && !is_field(inner)).filter_map(list_of);
                    parts.find_map(|list| Some(sides(&list, own).filter(|_| !is_apart(&list))?[0]))
                });
                let room = match (step("px-"), step("pl-"), step("py-")) {
                    (Some(side), _, Some(_)) => Some(side),
                    (None, None, Some(above)) if is_named_card => Some(above),
                    // One with a list or a table in it has no room of its own.
                    (None, None, None) => inner(),
                    _ => None,
                };
                paint.extend(room.map(|n| Paint { slot: Slot::Room, hover: false, dark: false, value: Some(in_rem(n)) }));
            }
            let is_field = element.map_or_else(|| !is_button && fields.contains(&(i, start)), |(_, e)| is_field(e)) && !is_square(&always);
            let is_outer = || element.is_none_or(|(e, _)| {
                !file.facts.ancestors(e).any(|outer| is_box_of(&outer.name, &DIALOGS)) && !around_of(file.facts, e).any(|list| floats(&list))
            });
            let is_dialog = !is_button && !is_field && is_dialog(on, inside, &t.text, &styled, is_outer);
            let is_menu = !is_button && !is_field && !is_dialog && is_menu(on, inside, &t.text, role, is_outer);
            let is_sidebar = !is_button && is_sidebar(on, if is_root { inside } else { "" }, &all);
            // What stands in the middle of a page, the `<main>` of a layout, or the first thing on a page with space at its sides.
            let is_open = !(is_button || is_field || is_dialog || is_menu || is_card || is_sidebar || is_clickable(on));
            let is_main = on == "main" && !is_centered(&text);
            let is_begin = || element.is_some_and(|(e, element)| {
                let is_inside = |outer: &Element| code.component(i, outer).is_some() || is_clickable(&outer.name);
                OUTER.contains(&on) && element.has_children && is_page && !is_centered(&text) && !is_apart(&text) && !file.facts.ancestors(e).any(is_inside)
            });
            let edge = at_sides.filter(|_| is_open && (in_middle || is_layout || is_main || !begun.contains(&(i, start)) && is_begin()));
            if edge.is_some() {
                begun.insert((i, start));
            }
            let mut pages: BTreeMap<usize, usize> = BTreeMap::new();
            let homes = || if placed.is_empty() { vec![(i, start)] } else { placed.iter().map(|(file, e)| (*file, code.files[*file].around(code.files[*file].facts.elements[*e].start).0)).collect() };
            for (page, n) in edge.into_iter().flat_map(|_| homes()).flat_map(|home| code.pages(home, &instances)) {
                *pages.entry(page).or_default() += n;
            }
            let title = title(on, inside, &styled, is_root);
            let colored = |slot: Slot| {
                let is_color = |c: &&Class| matches!(c.variants.as_slice(), [] | ["dark"]) && paints(c.full, own).iter().any(|p| p.slot == slot);
                let list: Vec<&str> = all.iter().filter(is_color).map(|c| c.full).collect();
                let rule = || Some(styled.iter().rfind(|r| r.has(slot, false))?.on.rsplit('.').next()?.to_string());
                if list.is_empty() { rule() } else { Some(list.join(" ")) }
            };
            let is_usual = is_default || chosen.is_empty() || !placed.is_empty();
            out.push(Part {
                on: on.into(),
                rules: styled.iter().map(|r| r.on.clone()).collect(),
                shapes_letters: false,
                is_button,
                is_wide: is_wide(&always),
                is_main: is_named(&["primary"]),
                is_usual,
                is_default,
                size: size.filter(|_| !is_default),
                home,
                of,
                owners: all_owners,
                element: element.map(|(e, _)| (i, e)),
                placed,
                map: map(before).map(|(at, name)| ((i, at), name)),
                chosen: chosen.clone(),
                text,
                deletes: is_button && (is_named(&DELETES) || element.is_some_and(|(e, _)| has(file.code(e), &DELETES))),
                is_link: matches!(on, "a" | "Link" | "NavLink"),
                is_card,
                is_named_card,
                is_over: element.is_some_and(|(e, _)| lies_over(&all_of_it) || around_of(file.facts, e).any(|list| lies_over(&list))),
                title,
                is_field,
                is_dialog,
                is_menu,
                is_sidebar,
                edge,
                is_layout: is_layout && edge.is_some(),
                pages,
                colored: match title {
                    _ if is_dialog || is_sidebar || is_card || is_button => colored(Slot::Background),
                    _ if is_field => colored(Slot::Border),
                    title => title.and_then(|_| colored(Slot::Text)),
                },
                is_screen: element.is_some_and(|(e, _)| {
                    // `min-h-full` is as high as the page when nothing is around it, and all of the app is in what `App` starts with.
                    let is_outer = is_root && (inside == "App" || always.iter().any(|c| c.base == "min-h-full"));
                    let fills = fills_screen(&t.text) || is_outer || styled.iter().any(|r| r.is_screen);
                    fills && !is_button && !SECTIONS.contains(&on) && !around_of(file.facts, e).any(|list| fills_screen(&list))
                }),
                is_covered: element.is_some_and(|(e, _)| around_of(file.facts, e).any(|list| is_filled(&list) && !fills_screen(&list))),
                is_unused: code.unused[i],
                // Nobody knows how many buttons are of another kind, but there is one at least.
                uses: if is_usual { uses } else { 1 },
                is_repeated: element.is_some_and(|(_, e)| file.is_repeated(e.start)),
                lost: BTreeMap::new(),
                paint,
            });
        }
        // Titles without a class have the look of a rule for them. Without one nobody has thought about them yet.
        let is_bare = |e: &Element| e.attr("className").is_none() && !e.spread && sized.contains(e.name.as_str());
        for (e, element) in file.facts.elements.iter().enumerate().filter(|(_, e)| is_bare(e)) {
            let (on, inside) = (element.name.clone(), file.around(element.start).1);
            if let Some(title) = title(&on, inside, &[], element.parent.is_none()) {
                let uses = code.uses(i, inside);
                out.push(Part { on, title: Some(title), element: Some((i, e)), uses, is_unused: code.unused[i], is_usual: true, ..Part::default() });
            }
        }
    }
    heights(&mut out, &code.files, own);
    titles(&mut out, rules, &code.files, own);
    sizes(&mut out);
    square(&mut out, rules);
    settle(&mut out, &instances, &owners);
    out
}

/// All classes in the code of an element, whatever chooses them.
pub(super) fn list_of(element: &Element) -> Option<String> {
    match &element.attr("className")?.value {
        AttrValue::Text(list) => Some(list.clone()),
        AttrValue::Code(code) => Some(code.replace(['"', '\'', '`'], " ")),
        _ => None,
    }
}

/// Lists of classes on the elements around one, the nearest first.
pub(super) fn around_of(facts: &Facts, element: usize) -> impl Iterator<Item = String> {
    facts.ancestors(element).filter_map(list_of)
}

/// What the page itself is: classes of `<html>` and `<body>` in a file of HTML, and a font that Next.js gives a name while
/// the app runs, as in `<body className={inter.className}>`.
pub(super) fn whole(html: &str, code: &[(String, Facts)], own: &Names) -> Vec<Part> {
    let part = |on: &str, paint: Vec<Paint>| Part { on: on.into(), uses: 1, paint, ..Part::default() };
    let in_html = ["body", "html"].into_iter().filter_map(|tag| {
        let open = html.split(&format!("<{tag}")).nth(1)?.split('>').next()?;
        let list = open.split(" class=").nth(1)?;
        let quote = list.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        Some(part(tag, paints(list[1..].split(quote).next()?, own)))
    });
    let from_next = code.iter().filter(|(text, _)| text.contains("next/font")).flat_map(|(_, f)| &f.elements).filter_map(|e| {
        let AttrValue::Code(code) = &e.attr("className")?.value else { return None };
        let font = Paint { slot: Slot::Font, hover: false, dark: false, value: Some(INHERIT.into()) };
        (WHOLE.contains(&e.name.as_str()) && code.contains(".className")).then(|| part(&e.name, vec![font]))
    });
    in_html.chain(from_next).collect()
}
