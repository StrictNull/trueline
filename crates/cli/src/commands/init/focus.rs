//! Whether the app hides the ring around what has the focus.

use super::advice::place;
use super::draft::Draft;
use crate::adopt::{Look, joined};
use crate::app::App;
use crate::app::styles::{Origin, Sheet};
use crate::look::parts::selectors;
use trueline_check::class::{Class, classes};
use trueline_tokens::cascade::split;
use trueline_tokens::css;

/// A selector without its `:not(…)`. A plain button is none of the things that stand there.
fn without_not(selector: &str) -> String {
    let Some((start, rest)) = selector.split_once(":not(") else { return selector.into() };
    let mut depth = 1;
    let end = rest.find(|c| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        depth == 0
    });
    format!("{start}{}", without_not(end.map_or("", |end| &rest[end + 1..])))
}

/// The parts of a list of selectors, without the page around them.
fn one_by_one(selector: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for one in split(&without_not(selector), |c| c == ',') {
        match [":where(", ":is("].iter().find_map(|start| one.strip_prefix(start)?.split_once(')')) {
            Some((list, end)) => all.extend(split(list, |c| c == ',').into_iter().map(|part| format!("{part}{end}"))),
            None => all.push(one.into()),
        }
    }
    // Every element is somewhere in the page.
    let inner = |part: String| ["html ", "body ", ":root "].iter().find_map(|start| part.strip_prefix(start).map(str::to_string)).unwrap_or(part);
    all.into_iter().filter(|part| !part.is_empty()).map(inner).collect()
}

/// What a selector says about a plain button, once for each part that is about it: whether that asks for the focus.
fn on_button(selector: &str) -> Vec<bool> {
    let asks = |part: &String| {
        let rest = part.strip_suffix(":focus-visible").or_else(|| part.strip_suffix(":focus"));
        matches!(rest.unwrap_or(part), "" | "*" | "button").then_some(rest.is_some())
    };
    one_by_one(selector).iter().filter_map(asks).collect()
}

/// Outside a layer a rule wins from every class, also from those of a component.
fn wins(sheet: &Sheet, d: &css::Declaration) -> bool {
    d.important || !sheet.around.iter().chain(&d.context).any(|around| around.starts_with("@layer"))
}

fn is_outline_away(d: &css::Declaration) -> bool {
    match d.name.as_str() {
        "outline" => d.value.split_whitespace().any(|word| matches!(word, "none" | "0" | "0px" | "transparent")),
        "outline-style" | "outline-width" | "outline-color" => matches!(d.value.as_str(), "none" | "0" | "0px" | "transparent"),
        _ => false,
    }
}

/// Rules of the app for every button, link or field that win from the classes of new components: what each one sets, and its place.
pub(super) fn winners(app: &App, look: &Look, draft: &Draft, is_dry: bool) -> Vec<String> {
    const PLAIN: [&str; 5] = ["*", "button", "a", "input", "textarea"];
    // An outline that is clear shows again in a high contrast theme, and keeps the ring that the app draws itself.
    let sets = |d: &css::Declaration| match d.name.as_str() {
        "background" | "background-color" | "background-image" => Some("the background"),
        "color" => Some("the colour of the text"),
        "border" | "border-color" | "border-width" | "border-style" => Some("the edge"),
        "padding" | "padding-inline" | "padding-block" => Some("the space inside"),
        _ if is_outline_away(d) && !d.value.contains("transparent") => Some("the ring around what has the focus"),
        _ => None,
    };
    let mut out: Vec<(String, String, Vec<&str>)> = Vec::new();
    for sheet in look.sheets.iter().filter(|s| s.origin != Origin::Package) {
        let text = draft.sheets.get(&sheet.path).filter(|_| !is_dry).unwrap_or(&sheet.css);
        for d in css::properties(text).iter().filter(|d| wins(sheet, d)) {
            let Some(what) = sets(d) else { continue };
            let is_plain = |part: &String| PLAIN.contains(&part.split(":focus").next().unwrap_or_default()) || part.starts_with(":focus");
            let Some(on) = selectors(&d.context).iter().flat_map(|(selector, _)| one_by_one(selector)).find(is_plain) else { continue };
            match out.iter_mut().find(|(known, ..)| *known == on) {
                Some((.., list)) if list.contains(&what) => {}
                Some((.., list)) => list.push(what),
                None => out.push((on, place(app, &sheet.path, text, d.offset), vec![what])),
            }
        }
    }
    out.into_iter().map(|(on, place, what)| format!("`{on}` sets {} ({place})", joined(&what))).collect()
}

/// A rule of the app that draws a ring around whatever has the focus, with a shadow. New components have an outline for that, and show
/// both, unless a rule takes the outline away from them too.
pub(super) fn ring(app: &App, look: &Look, draft: &Draft, is_dry: bool) -> Option<String> {
    // `@apply` has the form of a declaration then, and holds classes.
    let text = |sheet: &'_ Sheet| draft.sheets.get(&sheet.path).filter(|_| !is_dry).unwrap_or(&sheet.css).replace("@apply ", "--apply:");
    let all: Vec<(&Sheet, String)> = look.sheets.iter().map(|sheet| (sheet, text(sheet))).collect();
    let all: Vec<(&Sheet, &String, Vec<css::Declaration>)> = all.iter().map(|(sheet, text)| (*sheet, text, css::properties(text))).collect();
    // Nothing for a rule that only counts on paper or on some screens.
    let on = |d: &css::Declaration| selectors(&d.context).iter().flat_map(|(selector, _)| on_button(selector)).collect::<Vec<_>>();
    // Classes in a rule count for the focus when either of them asks for it.
    let applies = |d: &css::Declaration, is_it: &dyn Fn(&str) -> bool| {
        let in_focus = |c: &Class| matches!(c.variants.as_slice(), ["focus-visible" | "focus"]);
        d.name == "--apply" && classes(&d.value).any(|c| is_it(c.base) && (in_focus(&c) && !on(d).is_empty() || c.variants.is_empty() && on(d).contains(&true)))
    };
    let hides = |d: &css::Declaration| match d.name.as_str() {
        "--apply" => applies(d, &|base| matches!(base, "outline-none" | "outline-hidden" | "outline-0" | "outline-transparent")),
        _ => is_outline_away(d),
    };
    if all.iter().any(|(sheet, _, list)| list.iter().any(|d| hides(d) && wins(sheet, d) && !on(d).is_empty())) {
        return None;
    }
    all.iter().filter(|(sheet, ..)| sheet.origin != Origin::Package).find_map(|(sheet, text, list)| {
        let is_ring_class = |base: &str| base == "ring" || base.strip_prefix("ring-").is_some_and(|n| n != "0" && n.starts_with(|c: char| c.is_ascii_digit()) || n.starts_with('['));
        let is_ring = |d: &&css::Declaration| d.name == "box-shadow" && d.value != "none" && on(d).contains(&true) || applies(d, &is_ring_class);
        // The app wants both when its rule has an outline too.
        let is_outline_class = |base: &str| base == "outline" || base.strip_prefix("outline-").is_some_and(|n| n != "0" && n.starts_with(|c: char| c.is_ascii_digit()));
        let is_outline = |o: &css::Declaration| matches!(o.name.as_str(), "outline" | "outline-style") && !hides(o) || applies(o, &is_outline_class);
        let has_outline = |d: &css::Declaration| list.iter().any(|o| o.context == d.context && is_outline(o));
        Some(place(app, &sheet.path, text, list.iter().filter(is_ring).find(|d| !has_outline(d))?.offset))
    })
}
