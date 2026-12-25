//! What an element is, from its name and its classes: a card, a dialog, a menu, a field.

use super::{Above, FIELDS, Part};
use crate::look::paint::{Names, Slot, in_rem, is_usual_on_wide, up_to, width};
use crate::look::uses::{has, words};
use trueline_check::class::{Class, classes};
use trueline_check::source::Element;

pub(super) const BOX: [&str; 4] = ["card", "panel", "pane", "tile"];
/// In a stylesheet the last one can be a sheet of paper.
pub(super) const DIALOGS: [&str; 4] = ["dialog", "modal", "drawer", "sheet"];
/// What opens at a button, over the page.
const MENUS: [&str; 5] = ["menu", "popover", "dropdown", "select", "combobox"];
/// The last word in the name of a box: `DialogContent`, `Menu.Popup`.
const BOXES: [&str; 4] = ["content", "popup", "panel", "box"];
/// Kinds of `<input>` that nobody types in.
const NO_FIELDS: [&str; 10] = ["checkbox", "radio", "range", "file", "color", "hidden", "submit", "button", "reset", "image"];
/// Parts of a page. One that fills the screen is the first thing people see, and not the page.
pub(super) const SECTIONS: [&str; 8] = ["section", "header", "footer", "aside", "nav", "article", "form", "dialog"];
/// What a page can begin with.
pub(super) const OUTER: [&str; 6] = ["div", "main", "header", "section", "article", "form"];

/// Room inside and an edge that shows, or an edge around something that fills it, such as a table: a card, whatever it is called.
/// A colour without a corner is a band across the page. Half of it can be in a rule, as in `box p-6`.
pub(super) fn looks_like_a_card(always: &[&Class], rules: &[&Part], own: &Names) -> bool {
    let has = |starts: &[&str]| always.iter().any(|c| starts.iter().any(|s| c.base.starts_with(s)));
    let paints = |slot: Slot| rules.iter().any(|r| r.has(slot, false));
    let room = |c: &&Class| match c.arbitrary() {
        Some(("p" | "py", value)) => own.rem(&value),
        _ => ["p-", "py-"].iter().find_map(|p| c.base.strip_prefix(p)).and_then(|n| own.steps(n)),
    };
    let has_edge = always.iter().any(|c| is_edge(c)) || has(&["shadow"]) || paints(Slot::Border);
    let has_corner = has(&["rounded"]) || paints(Slot::Corner);
    let is_frame = always.iter().any(|c| c.base == "overflow-hidden") && has_corner && !has(&["rounded-full", "p-", "px-", "py-"]) && has_edge;
    let mut rooms = always.iter().filter_map(room).chain(rules.iter().filter_map(|r| own.rem(r.get(Slot::Room, false, false)?)));
    is_frame || rooms.any(|rem| (1.0..=3.0).contains(&rem)) && (has_edge || (has(&["bg-"]) || paints(Slot::Background)) && has_corner)
}

/// The height that text and the space above and below it give, in rem. Unknown without a class for each of them.
/// `line` is the height of a line in a rule of the app, which beats those of the classes.
pub(super) fn height_of_text(list: &str, line: Option<&str>, own: &Names) -> Option<f64> {
    // `text-base sm:text-sm` is larger on a phone, which zooms in on a field with small text. The other size counts, as with `h-11 md:h-9`.
    let on_wide = classes(list).filter(|c| is_usual_on_wide(c, own));
    let always: Vec<Class> = classes(list).filter(|c| c.variants.is_empty()).chain(on_wide).collect();
    let last = |start: &str| always.iter().rev().find_map(|c| c.base.strip_prefix(start));
    let sized = |c: &Class| own.rem(&format!("var(--{})", c.base)).filter(|_| c.base.starts_with("text-"));
    let (text, size) = always.iter().rev().find_map(|c| Some((c, sized(c)?)))?;
    let named = |name: &str| match name {
        "none" => Some("1".to_string()),
        n => own.steps(n).map(in_rem).or_else(|| (own.plain)(&format!("var(--leading-{n})"))),
    };
    let line = match (line, last("leading-").or(text.modifier)) {
        (Some(line), _) => line.to_string(),
        (None, Some(name)) => named(name)?,
        (None, None) => (own.plain)(&format!("var(--{}--line-height)", text.base))?,
    };
    // A number without a unit is a part of the size.
    let line = own.length(&line).or_else(|| own.length(&format!("calc(({line}) * {size}rem)")))?.rem();
    let edge = always.iter().find_map(|c| [("border", 2.0), ("border-2", 4.0)].into_iter().find(|(name, _)| *name == c.base)).map_or(0.0, |(_, px)| px / own.page);
    Some(line + 2.0 * own.steps(last("py-").or_else(|| last("p-"))?)? + edge)
}

/// As wide as it is high, so there is an icon or a letter in it.
pub(super) fn is_square(always: &[&Class]) -> bool {
    let size = |start: &str| always.iter().rev().find_map(|c| c.base.strip_prefix(start));
    size("size-").is_some() || size("w-").is_some_and(|w| Some(w) == size("h-") && !matches!(w, "full" | "auto" | "fit"))
}

/// Its text starts at the side, there is something at both ends, or it has as much room inside as a card.
pub(super) fn is_wide(always: &[&Class]) -> bool {
    let aside = |c: &&Class| matches!(c.base, "text-left" | "text-start" | "justify-start" | "justify-between");
    let room = |c: &&Class| ["p-", "py-"].iter().find_map(|p| c.base.strip_prefix(p)).and_then(|n| n.parse::<f64>().ok()).is_some_and(|n| n >= 5.0);
    always.iter().any(|c| aside(c) || room(c))
}

/// The whole height of the screen, or what a header leaves of it: `100dvh`, `calc(100vh - 4rem)`.
pub(super) fn is_screen_high(length: &str) -> bool {
    let whole = length.strip_prefix("calc(").unwrap_or(length);
    ["100vh", "100dvh", "100svh", "100lvh"].iter().any(|n| whole.starts_with(n))
}

/// As high as the screen, and in the page. What lies over it is a dialog or a picture.
pub(super) fn fills_screen(list: &str) -> bool {
    let always: Vec<Class> = classes(list).filter(|c| c.variants.is_empty()).collect();
    let is_whole = |n: &str| matches!(n, "screen" | "dvh" | "svh" | "lvh") || n.strip_prefix('[').is_some_and(is_screen_high);
    let fills = |c: &Class| ["min-h-", "h-"].iter().any(|p| c.base.strip_prefix(p).is_some_and(is_whole));
    always.iter().any(fills) && !always.iter().any(|c| matches!(c.base, "fixed" | "absolute"))
}

/// Whether an element with these classes gets a rule.
pub(super) fn gets(selector: &str, element: &str, list: &[&str]) -> bool {
    let mut parts = selector.split('.');
    parts.next().is_some_and(|tag| tag.is_empty() || tag == element) && parts.all(|class| list.contains(&class))
}

/// It lies over the page, and is not what covers all of it behind a dialog.
pub(super) fn floats(list: &str) -> bool {
    let always: Vec<Class> = classes(list).filter(|c| c.variants.is_empty()).collect();
    always.iter().any(|c| c.base == "fixed" || c.base.starts_with("shadow")) && always.iter().all(|c| c.base != "inset-0")
}

/// `DialogContent` and `.modal` have the name of the box of a dialog, and `DialogTrigger` has not.
pub(super) fn is_box_of(name: &str, kinds: &[&str]) -> bool {
    has(name, kinds) && words(name).last().is_some_and(|last| BOXES.iter().chain(kinds).any(|word| word == last))
}

/// The box of a dialog: `<dialog>`, `.modal-content`, or something that lies over the page in a component with such a name. A card
/// in a dialog can have a shadow too. `role="dialog"` can also be a question in the middle of a page, or what covers all of it.
pub(super) fn is_dialog(on: &str, inside: &str, list: &str, rules: &[&Part], is_outer: impl Fn() -> bool) -> bool {
    let is_named = || if has(on, &DIALOGS) { is_box_of(on, &DIALOGS) } else { has(inside, &DIALOGS) && is_outer() };
    on == "dialog" || rules.iter().any(|r| is_box_of(&r.on, &DIALOGS[..3])) || floats(list) && is_named()
}

/// The box of a menu: `SelectContent`, `Menu.Popup`, `role="menu"`, or what a component with such a name starts with. `Select` is a
/// field, and `DropdownMenu` only holds the button and the box.
pub(super) fn is_menu(on: &str, inside: &str, list: &str, role: Option<&str>, is_outer: impl Fn() -> bool) -> bool {
    let is_box = |name: &str| has(name, &MENUS) && words(name).last().is_some_and(|last| BOXES.contains(&last.as_str()));
    let is_over = floats(list) || classes(list).any(|c| c.variants.is_empty() && c.base == "absolute");
    is_over && (matches!(role, Some("menu" | "listbox")) || is_box(on) || is_box(inside) && is_outer())
}

/// It stands in the middle of a page, such as `mx-auto max-w-5xl px-4`. A label in the middle of a line has `mx-auto` too.
pub(super) fn is_in_middle(list: &str) -> bool {
    let is_wide = |c: Class| matches!(c.base, "container" | "w-full") || c.base.starts_with("max-w-") || c.base.starts_with("w-[");
    classes(list).any(|c| c.variants.is_empty() && c.base == "mx-auto") && classes(list).any(is_wide) && !is_apart(list)
}

/// It is a box on a page, or it lies over the page or beside its edge.
pub(super) fn is_apart(list: &str) -> bool {
    let is_own = |c: &Class| ["rounded", "shadow"].iter().any(|start| c.base.starts_with(start)) || c.base == "sticky" || c.full.starts_with("-mx-");
    lies_over(list) || classes(list).any(|c| c.variants.is_empty() && is_own(&c))
}

pub(super) fn lies_over(list: &str) -> bool {
    classes(list).any(|c| c.variants.is_empty() && matches!(c.base, "fixed" | "absolute"))
}

/// What is in it stands in the middle of the screen, as on a page to sign in.
pub(super) fn is_centered(list: &str) -> bool {
    let has = |class: &str| classes(list).any(|c| c.variants.is_empty() && c.base == class);
    has("place-items-center") || has("place-content-center") || has("items-center") && has("justify-center")
}

/// `ErrorBoundary` and `NotFound` are pages that nobody wants to see, and often the only ones that a template made.
pub(super) fn is_error(name: &str) -> bool {
    let words = words(name);
    ["error", "errors", "fallback", "boundary"].iter().any(|word| words.iter().any(|w| w == word)) || words.concat().contains("notfound")
}

/// `PageHeader` and `SettingsPage` begin where a page does. `PageTitle` and `PageLink` are something in it.
pub(super) fn is_page(name: &str) -> bool {
    const PARTS: [&str; 10] = ["page", "header", "body", "content", "container", "shell", "layout", "wrapper", "section", "main"];
    let words = words(name);
    let [first, last] = [words.first(), words.last()].map(|word| word.map_or("", String::as_str));
    name.starts_with(char::is_uppercase) && (last == "page" || first == "page" && PARTS.contains(&last))
}

/// The space at both sides, such as `px-4 sm:px-8`, on a phone and on a wide screen.
pub(super) fn sides(list: &str, own: &Names) -> Option<[f64; 2]> {
    let all: Vec<Class> = classes(list).collect();
    let size = |c: &Class, prefix: &str| match c.arbitrary() {
        Some((start, value)) => own.rem(&value).filter(|_| start == prefix),
        None => own.steps(c.base.strip_prefix(prefix)?.strip_prefix('-')?),
    };
    // `px-4` wins from `p-8`, wherever it stands, and `lg:px-8` from `sm:px-6`.
    let side = |place: &dyn Fn(&Class) -> Option<f64>| {
        ["px", "p"].iter().find_map(|prefix| all.iter().filter_map(|c| Some((place(c)?, size(c, prefix)?))).max_by(|(a, _), (b, _)| a.total_cmp(b)).map(|(_, size)| size))
    };
    let usual = side(&|c| c.variants.is_empty().then_some(0.0));
    let phone = side(&|c| up_to(c, own).map(|width| -width)).or(usual).filter(|rem| *rem > 0.0)?;
    let wide = side(&|c| Some(width(c, own)).filter(|width| *width > 0.0)).or(usual);
    Some([phone, wide.unwrap_or(phone)])
}

/// People type or choose something in it.
pub(super) fn is_field(e: &Element) -> bool {
    FIELDS.contains(&e.name.as_str()) && e.text("type").is_none_or(|kind| !NO_FIELDS.contains(&kind))
}

/// The menu at the side of every page has a name that says so, or it is an `<aside>` as high as the screen.
pub(super) fn is_sidebar(on: &str, component: &str, all: &[Class]) -> bool {
    let is_named = |name: &str| words(name).concat().ends_with("sidebar") || words(name).ends_with(&["side".into(), "nav".into()]);
    let is_high = |c: &Class| matches!(c.base, "h-full" | "inset-y-0") || fills_screen(c.base);
    is_named(on) || is_named(component) || on == "aside" && all.iter().any(is_high)
}

/// What an element is the title of, and whether a name says so, as in `PageHeader` and `.dialog-title`. An element without such a
/// name only says how important it is.
pub(super) fn title(on: &str, inside: &str, rules: &[&Part], is_root: bool) -> Option<(Above, bool)> {
    let of = |name: &str| {
        let all = [(Above::Page, &["page"][..]), (Above::Dialog, &DIALOGS), (Above::Card, &BOX), (Above::Section, &["section"])];
        all.into_iter().find(|(_, wanted)| has(name, wanted)).map(|(above, _)| above)
    };
    let is_title = |name: &&str| words(name).last().is_some_and(|w| matches!(w.as_str(), "title" | "heading"));
    // `<DialogTitle>` is one wherever it is. In the component itself that is what it starts with.
    let names = rules.iter().map(|r| r.on.as_str()).chain([on]).chain(is_root.then_some(inside));
    if let Some(above) = names.filter(is_title).find_map(of) {
        return Some((above, true));
    }
    Some(match (["h1", "h2", "h3", "h4"].iter().position(|h| *h == on)?, of(inside)) {
        (0 | 1, Some(Above::Page)) if has(inside, &["header", "title", "heading"]) => (Above::Page, true),
        (_, Some(Above::Dialog)) => (Above::Dialog, false),
        (1.., Some(Above::Card)) => (Above::Card, true),
        (0, _) => (Above::Page, false),
        (1, _) => (Above::Section, false),
        _ => (Above::Card, false),
    })
}

/// A line at one side or around it: `border`, `border-t`, `border-2`, `divide-y`.
pub(super) fn has_line(list: &str) -> bool {
    let is_width = |c: &Class| c.base.strip_prefix("border").or(c.base.strip_prefix("divide")).is_some_and(|rest| {
        rest.split('-').skip(1).all(|word| matches!(word, "t" | "b" | "l" | "r" | "x" | "y" | "s" | "e") || word.parse::<u8>().is_ok_and(|n| n > 0))
    });
    classes(list).any(|c| c.variants.is_empty() && is_width(&c))
}

/// A line all around: `border`, `border-2` or `ring-1`.
pub(super) fn is_edge(class: &Class) -> bool {
    let is_width = |rest: &str| rest.is_empty() || rest.strip_prefix('-').is_some_and(|n| n.parse::<u8>().is_ok_and(|n| n > 0));
    ["border", "ring"].iter().any(|start| class.base.strip_prefix(start).is_some_and(is_width))
}

/// It has a colour of its own behind it.
pub(super) fn is_filled(list: &str) -> bool {
    classes(list).any(|c| c.variants.is_empty() && c.base.starts_with("bg-") && !matches!(c.base, "bg-transparent" | "bg-cover" | "bg-center" | "bg-clip-text"))
}

pub(super) fn has_room(list: &str) -> bool {
    classes(list).any(|c| c.variants.is_empty() && ["py-", "p-"].iter().any(|p| c.base.starts_with(p)))
}
