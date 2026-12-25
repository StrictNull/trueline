//! What the code and the stylesheets of an app say about looks, one part at a time: a rule, or a list of classes.
//! `purpose` decides what each of them is for.

use crate::paint::{INHERIT, MIXED, NONE, Names, PILL, Paint, Slot, WHOLE, ends, in_rem, is_usual_on_wide, painted, paints, pixels, up_to, width};
use crate::styles::{Origin, Sheet};
use crate::uses::{BUTTON, Code, File, Home, KIND, OPEN, Owner, Use, choice, constant, has, instead, is_clickable, map, words};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use trueline_check::class::{Class, classes};
use trueline_check::source::{AttrValue, Content, Element, Facts, Place, Prop};
use trueline_tokens::cascade::{by_layer, split};
use trueline_tokens::css::declarations;

const BOX: [&str; 4] = ["card", "panel", "pane", "tile"];
/// Elements that people type in or choose with.
pub const FIELDS: [&str; 6] = ["input", "textarea", "select", "Input", "Textarea", "Select"];
const SIZES: [(&str, [&str; 2]); 2] = [("sm", ["sm", "small"]), ("lg", ["lg", "large"])];
/// In a stylesheet the last one can be a sheet of paper.
const DIALOGS: [&str; 4] = ["dialog", "modal", "drawer", "sheet"];
/// What opens at a button, over the page.
const MENUS: [&str; 5] = ["menu", "popover", "dropdown", "select", "combobox"];
/// The last word in the name of a box: `DialogContent`, `Menu.Popup`.
const BOXES: [&str; 4] = ["content", "popup", "panel", "box"];
/// Kinds of `<input>` that nobody types in.
const NO_FIELDS: [&str; 10] = ["checkbox", "radio", "range", "file", "color", "hidden", "submit", "button", "reset", "image"];
/// Stands in for a kind in the choice of a list that is there for all kinds but one.
const OTHERS: &str = "(others)";
/// Words on a button that takes something away.
const DELETES: [&str; 6] = ["delete", "remove", "destroy", "destructive", "danger", "trash"];
/// Elements with more in them than the text of a button.
const BLOCKS: [&str; 10] = ["h1", "h2", "h3", "h4", "h5", "h6", "p", "ul", "ol", "li"];
/// Parts of a page. One that fills the screen is the first thing people see, and not the page.
const SECTIONS: [&str; 8] = ["section", "header", "footer", "aside", "nav", "article", "form", "dialog"];
/// What a page can begin with.
const OUTER: [&str; 6] = ["div", "main", "header", "section", "article", "form"];

/// How many uses show something else for a slot, normally or under the pointer.
type Lost = BTreeMap<(Slot, bool), usize>;

/// What a title stands above. Smaller things than a part of a page count as cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Above {
    Page,
    Dialog,
    Section,
    Card,
}

/// One rule in a stylesheet, or one list of classes in the code.
#[derive(Debug, Default)]
pub struct Part {
    /// The selector, or the element in the code. Empty for a list on its own.
    pub on: String,
    /// Selectors of the rules that an element gets by its classes, such as `.btn` and `.btn-primary`.
    pub rules: Vec<String>,
    /// A rule that also sets the shape of the letters, such as how wide they are. No text style has that.
    pub shapes_letters: bool,
    /// Something to press, with text in it.
    pub is_button: bool,
    /// It looks like a row of a menu or a list, unless its colour says more.
    pub is_wide: bool,
    /// It has the word primary in its name, or is chosen by it.
    pub is_main: bool,
    /// A button has this when nobody says which kind or size it should be.
    pub is_usual: bool,
    /// It is chosen by the word default, or by what a component takes when nothing is said.
    pub is_default: bool,
    /// Only for buttons of this size: `sm` or `lg`.
    pub size: Option<&'static str>,
    pub home: Option<Home>,
    /// The component of the app that this element is.
    pub of: Option<Home>,
    /// Every component and button that has this list.
    owners: Vec<Home>,
    /// The file and the element that has this list.
    element: Option<(usize, usize)>,
    /// The same for a list with a name, as in `<Card className={surface}>`.
    placed: Vec<(usize, usize)>,
    /// The words that choose it, and the lists that it is one of: where they begin, and their name.
    chosen: Vec<String>,
    map: Option<(Home, String)>,
    /// Its classes, with those that its rules apply.
    text: String,
    pub deletes: bool,
    pub is_link: bool,
    pub is_card: bool,
    /// Its name says that it is a card, and not only how it looks.
    pub is_named_card: bool,
    /// It lies over the page, or is in something that does.
    pub is_over: bool,
    /// What it is the title of, and whether a name says so.
    pub title: Option<(Above, bool)>,
    /// People type or choose something in it.
    pub is_field: bool,
    /// The box of a dialog, and not what covers the page behind it or what is in it.
    pub is_dialog: bool,
    /// The box of a menu, a popover or a list of options.
    pub is_menu: bool,
    /// The menu at the side of every page.
    pub is_sidebar: bool,
    /// The space at both sides of a page or of what stands in the middle of it, on a phone and on a wide screen, in rem.
    pub edge: Option<[f64; 2]>,
    /// That is the space in a layout, around pages that are not in the same file.
    pub is_layout: bool,
    /// The pages with this edge by their file, with how often they have it.
    pub pages: BTreeMap<usize, usize>,
    /// The classes that give one of these two, a card, a button or a title its colour, and a field its edge: `bg-background`, or
    /// `side-menu` with a rule for it.
    pub colored: Option<String>,
    /// It covers the screen, and nothing around it does.
    pub is_screen: bool,
    /// Something between it and the page has a colour of its own.
    pub is_covered: bool,
    /// In a file that nothing else in the app uses, such as a component that came with a template.
    pub is_unused: bool,
    pub uses: usize,
    /// In a loop, such as `items.map(…)`, so a page has several of it.
    is_repeated: bool,
    /// How many of those show something else for a slot, normally or under the pointer.
    lost: Lost,
    paint: Vec<Paint>,
}

impl Part {
    /// What it paints, normally or under the pointer: a variable, or a colour or length as text. The last one wins, and
    /// in a dark theme first of all one that is only for that.
    pub fn get(&self, slot: Slot, hover: bool, dark: bool) -> Option<&str> {
        let last = |dark: bool| self.paint.iter().rfind(|p| (p.slot, p.hover, p.dark) == (slot, hover, dark));
        last(dark).or_else(|| last(false))?.value.as_deref().filter(|value| *value != MIXED)
    }

    /// Where it starts, and where its component does.
    pub fn homes(&self) -> impl Iterator<Item = Home> + use<> {
        self.home.into_iter().chain(self.of)
    }

    /// How often people see what it says about a slot.
    pub fn shows(&self, slot: Slot, hover: bool) -> usize {
        self.uses - self.lost.get(&(slot, hover)).copied().unwrap_or(0).min(self.uses)
    }

    /// The same, with what is in a loop as often as three others. A button in a loop is a small one in a list, and says no more
    /// than the others.
    pub fn weight(&self, slot: Slot, hover: bool) -> usize {
        self.shows(slot, hover) * if self.is_repeated && !self.is_button { 3 } else { 1 }
    }

    /// It has a colour here that lets something through, or a shadow without a class for it.
    pub fn is_mixed(&self, slot: Slot, dark: bool) -> bool {
        let last = |dark: bool| self.paint.iter().rfind(|p| (p.slot, p.hover, p.dark) == (slot, false, dark));
        Some(dark).filter(|dark| *dark).and_then(last).or_else(|| last(false)).is_some_and(|p| p.value.as_deref() == Some(MIXED))
    }

    /// A colour that lets something through, only under the pointer.
    pub fn fades(&self) -> bool {
        self.paint.iter().any(|p| (p.slot, p.hover, p.dark) == (Slot::Background, true, false) && p.value.as_deref() == Some(MIXED))
    }

    /// It says something about a slot, although that can be more than one colour or length can tell.
    pub fn has(&self, slot: Slot, hover: bool) -> bool {
        self.paint.iter().any(|p| (p.slot, p.hover, p.dark) == (slot, hover, false))
    }

    /// Something else shows behind its text.
    pub fn has_background(&self) -> bool {
        self.paint.iter().any(|p| p.slot == Slot::Background && !p.hover)
    }

    /// Both are chosen by the same words.
    pub fn is_chosen_like(&self, other: &Self) -> bool {
        self.chosen == other.chosen
    }
}

/// `.dark .card` and `[data-theme="dark"] .card` are about `.card` in the dark theme.
fn in_theme(selector: &str) -> (&str, bool) {
    let (first, rest) = selector.split_once(' ').unwrap_or((selector, ""));
    let at = first.rfind(['.', '[']).filter(|at| {
        let mark = first[*at..].replace(['"', '\''], "");
        matches!(mark.as_str(), ".dark" | ".theme-dark") || mark.starts_with("[data-") && mark.ends_with("=dark]")
    });
    match at {
        Some(_) if !rest.is_empty() => (rest, true),
        Some(0) => (":root", true),
        Some(at) => (&first[..at], true),
        None => (selector, false),
    }
}

/// The themes in which a line of a stylesheet counts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum When {
    Always,
    Dark,
    Light,
}

/// The selectors of a line with what is around them filled in, and when it counts. None for a line that depends on something
/// else, such as the width of the screen.
pub fn selectors(context: &[String]) -> Vec<(String, When)> {
    let (mut all, mut when) = (vec![String::new()], When::Always);
    for part in context {
        let (name, rest) = part.split_once(' ').unwrap_or((part, ""));
        let own = match (name, rest.replace(' ', "").as_str()) {
            // What an older browser gets instead says nothing about the others.
            ("@supports", rest) if rest.starts_with("not") => return Vec::new(),
            ("@layer" | "@supports", _) => continue,
            ("@media", "(prefers-color-scheme:dark)") | ("@variant", "dark") => {
                when = When::Dark;
                continue;
            }
            ("@media", "(prefers-color-scheme:light)") => {
                when = When::Light;
                continue;
            }
            ("@utility", _) => format!(".{rest}"),
            _ if name.starts_with('@') => return Vec::new(),
            _ => part.clone(),
        };
        let inside = |outer: &String| -> Vec<String> {
            split(&own, |c| c == ',').into_iter().map(str::trim).map(|s| match (outer.is_empty(), s.contains('&')) {
                (_, true) => s.replace('&', outer),
                (true, _) => s.to_string(),
                _ => format!("{outer} {s}"),
            }).collect()
        };
        all = all.iter().flat_map(inside).collect();
    }
    all.retain(|s| !s.is_empty());
    all.iter().map(|s| in_theme(s)).map(|(s, night)| (s.to_string(), if night { When::Dark } else { when })).collect()
}

/// Nothing but classes, with or without an element in front: `.btn`, `a.btn.large`.
fn is_by_class(selector: &str) -> bool {
    selector.contains('.') && selector.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Every rule of the app's own stylesheets. Rules for a class count where the class is used, and others once.
fn rules(sheets: &[Sheet], own: &Names) -> Vec<Part> {
    let (mut found, mut over_page): (Vec<Part>, BTreeSet<usize>) = (Vec::new(), BTreeSet::new());
    let mut known: HashMap<String, usize> = HashMap::new();
    // `@apply` has the form of a declaration then, and holds classes. Inside a layer, `text-sm` decides about lines.
    let texts: Vec<String> = sheets.iter().filter(|s| s.origin != Origin::Package).map(|s| s.text().replace("@apply ", "--apply:")).collect();
    let all = by_layer(&texts.iter().map(String::as_str).collect::<Vec<_>>()).into_iter();
    for d in all.filter(|d| d.name != "line-height" || d.context.iter().all(|c| !c.starts_with('@'))) {
        for (selector, when) in selectors(&d.context) {
            let still = selector.replace(":not(:disabled)", "").replace(":enabled", "");
            let (one, over) = still.strip_suffix(":hover").map_or((still.as_str(), false), |s| (s, true));
            let paint = if d.name == "--apply" {
                paints(&d.value, own)
            } else if let Some(both) = ends(&d.value, own).filter(|_| d.name == "font-size") {
                both.into()
            } else {
                let one = painted(one, &d.name, &d.value, own);
                one.map(|(slot, value)| Paint { slot, hover: false, dark: false, value }).into_iter().collect()
            };
            let at = known.get(one).copied().unwrap_or_else(|| {
                let is_button = one == "button";
                known.insert(one.into(), found.len());
                found.push(Part { on: one.into(), is_button, is_usual: is_button, uses: usize::from(!is_by_class(one)), ..Part::default() });
                found.len() - 1
            });
            let part = &mut found[at];
            if d.name == "--apply" && !over && when == When::Always {
                part.text = format!("{} {}", part.text, d.value).trim().to_string();
            }
            match (d.name.as_str(), d.value.as_str()) {
                ("height" | "min-height", value) if is_screen_high(value) => part.is_screen = is_by_class(one) || one.starts_with('#') || one == "main",
                ("position", "fixed" | "absolute") => _ = over_page.insert(at),
                ("font-variation-settings" | "font-feature-settings" | "font-stretch" | "font-width", value) if value != "normal" && !over => part.shapes_letters = true,
                _ => {}
            }
            let paint: Vec<Paint> = paint.into_iter().map(|p| Paint { hover: p.hover || over, dark: p.dark || when == When::Dark, ..p }).collect();
            // A line for the light theme alone leaves what was there to the dark one.
            for new in paint.iter().filter(|_| when == When::Light) {
                let was = part.paint.iter().rfind(|p| !p.dark && (p.slot, p.hover) == (new.slot, new.hover)).and_then(|p| p.value.clone());
                part.paint.insert(0, Paint { dark: true, value: was, ..new.clone() });
            }
            // A gradient can lie over a plain colour, and then that is the one people chose.
            let end = if d.name == "background-image" { 0 } else { part.paint.len() };
            part.paint.splice(end..end, paint);
        }
    }
    over_page.into_iter().for_each(|at| found[at].is_screen = false);
    found
}

/// Room inside and an edge that shows, or an edge around something that fills it, such as a table: a card, whatever it is called.
/// A colour without a corner is a band across the page. Half of it can be in a rule, as in `box p-6`.
fn looks_like_a_card(always: &[&Class], rules: &[&Part], own: &Names) -> bool {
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
fn height_of_text(list: &str, line: Option<&str>, own: &Names) -> Option<f64> {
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
fn is_square(always: &[&Class]) -> bool {
    let size = |start: &str| always.iter().rev().find_map(|c| c.base.strip_prefix(start));
    size("size-").is_some() || size("w-").is_some_and(|w| Some(w) == size("h-") && !matches!(w, "full" | "auto" | "fit"))
}

/// Its text starts at the side, there is something at both ends, or it has as much room inside as a card.
fn is_wide(always: &[&Class]) -> bool {
    let aside = |c: &&Class| matches!(c.base, "text-left" | "text-start" | "justify-start" | "justify-between");
    let room = |c: &&Class| ["p-", "py-"].iter().find_map(|p| c.base.strip_prefix(p)).and_then(|n| n.parse::<f64>().ok()).is_some_and(|n| n >= 5.0);
    always.iter().any(|c| aside(c) || room(c))
}

/// The whole height of the screen, or what a header leaves of it: `100dvh`, `calc(100vh - 4rem)`.
fn is_screen_high(length: &str) -> bool {
    let whole = length.strip_prefix("calc(").unwrap_or(length);
    ["100vh", "100dvh", "100svh", "100lvh"].iter().any(|n| whole.starts_with(n))
}

/// As high as the screen, and in the page. What lies over it is a dialog or a picture.
fn fills_screen(list: &str) -> bool {
    let always: Vec<Class> = classes(list).filter(|c| c.variants.is_empty()).collect();
    let is_whole = |n: &str| matches!(n, "screen" | "dvh" | "svh" | "lvh") || n.strip_prefix('[').is_some_and(is_screen_high);
    let fills = |c: &Class| ["min-h-", "h-"].iter().any(|p| c.base.strip_prefix(p).is_some_and(is_whole));
    always.iter().any(fills) && !always.iter().any(|c| matches!(c.base, "fixed" | "absolute"))
}

/// Whether an element with these classes gets a rule.
fn gets(selector: &str, element: &str, list: &[&str]) -> bool {
    let mut parts = selector.split('.');
    parts.next().is_some_and(|tag| tag.is_empty() || tag == element) && parts.all(|class| list.contains(&class))
}

/// It lies over the page, and is not what covers all of it behind a dialog.
fn floats(list: &str) -> bool {
    let always: Vec<Class> = classes(list).filter(|c| c.variants.is_empty()).collect();
    always.iter().any(|c| c.base == "fixed" || c.base.starts_with("shadow")) && always.iter().all(|c| c.base != "inset-0")
}

/// `DialogContent` and `.modal` have the name of the box of a dialog, and `DialogTrigger` has not.
fn is_box_of(name: &str, kinds: &[&str]) -> bool {
    has(name, kinds) && words(name).last().is_some_and(|last| BOXES.iter().chain(kinds).any(|word| word == last))
}

/// The box of a dialog: `<dialog>`, `.modal-content`, or something that lies over the page in a component with such a name. A card
/// in a dialog can have a shadow too. `role="dialog"` can also be a question in the middle of a page, or what covers all of it.
fn is_dialog(on: &str, inside: &str, list: &str, rules: &[&Part], is_outer: impl Fn() -> bool) -> bool {
    let is_named = || if has(on, &DIALOGS) { is_box_of(on, &DIALOGS) } else { has(inside, &DIALOGS) && is_outer() };
    on == "dialog" || rules.iter().any(|r| is_box_of(&r.on, &DIALOGS[..3])) || floats(list) && is_named()
}

/// The box of a menu: `SelectContent`, `Menu.Popup`, `role="menu"`, or what a component with such a name starts with. `Select` is a
/// field, and `DropdownMenu` only holds the button and the box.
fn is_menu(on: &str, inside: &str, list: &str, role: Option<&str>, is_outer: impl Fn() -> bool) -> bool {
    let is_box = |name: &str| has(name, &MENUS) && words(name).last().is_some_and(|last| BOXES.contains(&last.as_str()));
    let is_over = floats(list) || classes(list).any(|c| c.variants.is_empty() && c.base == "absolute");
    is_over && (matches!(role, Some("menu" | "listbox")) || is_box(on) || is_box(inside) && is_outer())
}

/// It stands in the middle of a page, such as `mx-auto max-w-5xl px-4`. A label in the middle of a line has `mx-auto` too.
fn is_in_middle(list: &str) -> bool {
    let is_wide = |c: Class| matches!(c.base, "container" | "w-full") || c.base.starts_with("max-w-") || c.base.starts_with("w-[");
    classes(list).any(|c| c.variants.is_empty() && c.base == "mx-auto") && classes(list).any(is_wide) && !is_apart(list)
}

/// It is a box on a page, or it lies over the page or beside its edge.
fn is_apart(list: &str) -> bool {
    let is_own = |c: &Class| ["rounded", "shadow"].iter().any(|start| c.base.starts_with(start)) || c.base == "sticky" || c.full.starts_with("-mx-");
    lies_over(list) || classes(list).any(|c| c.variants.is_empty() && is_own(&c))
}

fn lies_over(list: &str) -> bool {
    classes(list).any(|c| c.variants.is_empty() && matches!(c.base, "fixed" | "absolute"))
}

/// What is in it stands in the middle of the screen, as on a page to sign in.
fn is_centered(list: &str) -> bool {
    let has = |class: &str| classes(list).any(|c| c.variants.is_empty() && c.base == class);
    has("place-items-center") || has("place-content-center") || has("items-center") && has("justify-center")
}

/// `ErrorBoundary` and `NotFound` are pages that nobody wants to see, and often the only ones that a template made.
fn is_error(name: &str) -> bool {
    let words = words(name);
    ["error", "errors", "fallback", "boundary"].iter().any(|word| words.iter().any(|w| w == word)) || words.concat().contains("notfound")
}

/// `PageHeader` and `SettingsPage` begin where a page does. `PageTitle` and `PageLink` are something in it.
fn is_page(name: &str) -> bool {
    const PARTS: [&str; 10] = ["page", "header", "body", "content", "container", "shell", "layout", "wrapper", "section", "main"];
    let words = words(name);
    let [first, last] = [words.first(), words.last()].map(|word| word.map_or("", String::as_str));
    name.starts_with(char::is_uppercase) && (last == "page" || first == "page" && PARTS.contains(&last))
}

/// The space at both sides, such as `px-4 sm:px-8`, on a phone and on a wide screen.
fn sides(list: &str, own: &Names) -> Option<[f64; 2]> {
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
fn is_field(e: &Element) -> bool {
    FIELDS.contains(&e.name.as_str()) && e.text("type").is_none_or(|kind| !NO_FIELDS.contains(&kind))
}

/// The menu at the side of every page has a name that says so, or it is an `<aside>` as high as the screen.
fn is_sidebar(on: &str, component: &str, all: &[Class]) -> bool {
    let is_named = |name: &str| words(name).concat().ends_with("sidebar") || words(name).ends_with(&["side".into(), "nav".into()]);
    let is_high = |c: &Class| matches!(c.base, "h-full" | "inset-y-0") || fills_screen(c.base);
    is_named(on) || is_named(component) || on == "aside" && all.iter().any(is_high)
}

/// What an element is the title of, and whether a name says so, as in `PageHeader` and `.dialog-title`. An element without such a
/// name only says how important it is.
fn title(on: &str, inside: &str, rules: &[&Part], is_root: bool) -> Option<(Above, bool)> {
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

/// Every list of classes in the code.
fn lists(code: &Code, rules: &[Part], own: &Names) -> Vec<Part> {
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
fn list_of(element: &Element) -> Option<String> {
    match &element.attr("className")?.value {
        AttrValue::Text(list) => Some(list.clone()),
        AttrValue::Code(code) => Some(code.replace(['"', '\'', '`'], " ")),
        _ => None,
    }
}

/// Lists of classes on the elements around one, the nearest first.
fn around_of(facts: &Facts, element: usize) -> impl Iterator<Item = String> {
    facts.ancestors(element).filter_map(list_of)
}

/// A line at one side or around it: `border`, `border-t`, `border-2`, `divide-y`.
fn has_line(list: &str) -> bool {
    let is_width = |c: &Class| c.base.strip_prefix("border").or(c.base.strip_prefix("divide")).is_some_and(|rest| {
        rest.split('-').skip(1).all(|word| matches!(word, "t" | "b" | "l" | "r" | "x" | "y" | "s" | "e") || word.parse::<u8>().is_ok_and(|n| n > 0))
    });
    classes(list).any(|c| c.variants.is_empty() && is_width(&c))
}

/// A line all around: `border`, `border-2` or `ring-1`.
fn is_edge(class: &Class) -> bool {
    let is_width = |rest: &str| rest.is_empty() || rest.strip_prefix('-').is_some_and(|n| n.parse::<u8>().is_ok_and(|n| n > 0));
    ["border", "ring"].iter().any(|start| class.base.strip_prefix(start).is_some_and(is_width))
}

/// It has a colour of its own behind it.
fn is_filled(list: &str) -> bool {
    classes(list).any(|c| c.variants.is_empty() && c.base.starts_with("bg-") && !matches!(c.base, "bg-transparent" | "bg-cover" | "bg-center" | "bg-clip-text"))
}

fn has_room(list: &str) -> bool {
    classes(list).any(|c| c.variants.is_empty() && ["py-", "p-"].iter().any(|p| c.base.starts_with(p)))
}

/// Lists that are there always, by the component or button that has them.
fn usual(parts: &[Part]) -> HashMap<Home, Vec<usize>> {
    let mut out: HashMap<Home, Vec<usize>> = HashMap::new();
    for (i, part) in parts.iter().enumerate().filter(|(_, p)| p.chosen.is_empty()) {
        part.owners.iter().for_each(|home| out.entry(*home).or_default().push(i));
    }
    out
}

/// Buttons and fields often have no height of their own, but space around their text. The size of the text can be in another list of the
/// button or on what is around it, and is 16 pixels otherwise.
fn heights(parts: &mut [Part], files: &[File], own: &Names) {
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
fn titles(parts: &mut [Part], rules: &[Part], files: &[File], own: &Names) {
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
fn sizes(parts: &mut [Part]) {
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
fn square(parts: &mut [Part], rules: &[Part]) {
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
fn settle(parts: &mut [Part], instances: &HashMap<Home, Vec<Use>>, owners: &HashMap<Home, Vec<Owner>>) {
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
fn sizes_of_text(code: &Code, own: &Names) -> Vec<(String, usize)> {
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

/// What the page itself is: classes of `<html>` and `<body>` in a file of HTML, and a font that Next.js gives a name while
/// the app runs, as in `<body className={inter.className}>`.
fn whole(html: &str, code: &[(String, Facts)], own: &Names) -> Vec<Part> {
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

pub struct Parts {
    pub rules: Vec<Part>,
    pub lists: Vec<Part>,
    /// The variable that the app itself calls primary.
    pub primary: Option<String>,
    /// Variables that the app has in a stylesheet of its own.
    pub named: BTreeSet<String>,
    /// How many pixels 1rem is, which the page can change.
    pub rem: f64,
    /// Sizes of paragraphs and items of lists, with how many have each. An empty text stands for the size of the page.
    pub text: Vec<(String, usize)>,
    /// How many pixels each corner is that has a variable.
    corners: HashMap<String, f64>,
    /// Where each rule is, by its selector.
    by_name: HashMap<String, usize>,
    /// Which lists every use of a component has.
    usual: HashMap<Home, Vec<usize>>,
}

impl Parts {
    /// `html` is the page that an app without a server starts with.
    pub fn read(sheets: &[Sheet], code: &[(String, Facts)], html: &str, own: &Names) -> Self {
        let mut rules = rules(sheets, own);
        heights(&mut rules, &[], own);
        let files = Code::new(code);
        let (mut lists, text) = (lists(&files, &rules, own), sizes_of_text(&files, own));
        lists.extend(whole(html, code, own));
        let ours = sheets.iter().filter(|s| s.origin != Origin::Package);
        let named = ours.flat_map(|s| declarations(&s.css)).map(|d| d.name).collect();
        let corners = rules.iter().chain(&lists).flat_map(|p| &p.paint).filter(|p| p.slot == Slot::Corner).filter_map(|p| p.value.as_ref());
        let corners = corners.filter_map(|name| Some((name.clone(), own.rem(&format!("var({name})"))? * 16.0))).collect();
        let by_name = rules.iter().enumerate().map(|(i, r)| (r.on.clone(), i)).collect();
        let (usual, rem) = (usual(&lists), own.page);
        Self { rules, lists, primary: own.get("primary").cloned(), named, rem, text, corners, by_name, usual }
    }

    /// The class of the app on this element that sets the shape of its letters.
    pub fn letters<'p>(&self, part: &'p Part) -> Option<&'p str> {
        part.rules.iter().find(|on| self.by_name.get(*on).is_some_and(|at| self.rules[*at].shapes_letters)).map(String::as_str)
    }

    /// What people see of a slot on something: what it says itself, or else a rule for all of these or its component.
    pub fn shown<'p>(&'p self, part: &'p Part, slot: Slot) -> Option<&'p str> {
        let says = |p: &'p Part| {
            let rule = || self.rules[*self.by_name.get(&p.on)?].get(slot, false, false);
            p.get(slot, false, false).or_else(rule)
        };
        let of = || part.of.and_then(|of| self.usual.get(&of)).into_iter().flatten();
        says(part).or_else(|| of().find_map(|i| says(&self.lists[*i])))
    }

    /// A corner or a length in pixels, as if the page left 1rem at 16 of these.
    pub fn size(&self, value: &str) -> Option<f64> {
        let written = || pixels(value).map(|px| if value.ends_with("rem") { px } else { px * 16.0 / self.rem });
        self.corners.get(value).copied().or_else(|| if value == PILL { Some(f64::INFINITY) } else { written() })
    }

    pub fn all(&self) -> impl Iterator<Item = &Part> {
        self.rules.iter().chain(&self.lists).filter(|p| p.uses > 0)
    }

    /// What people see. All of it counts when nothing uses any of these files, because a page can be in a language that is not read.
    pub fn seen(&self) -> impl Iterator<Item = &Part> {
        let is_known = self.lists.iter().any(|p| !p.is_unused);
        self.all().filter(move |p| !p.is_unused || !is_known)
    }

    /// The stylesheets have rules for how something looks. `* { box-sizing: border-box }` is not one of them.
    pub fn have_looks(&self) -> bool {
        self.rules.iter().any(|r| !r.paint.is_empty())
    }
}

/// The parts of a small app, for tests: its stylesheet, its files of code with their names, and its page in HTML.
#[cfg(test)]
pub fn parts_of(css: &str, code: &[(&str, &str)], html: &str) -> Parts {
    let sheets = [Sheet::new("app.css", css, Origin::App)];
    let read = |(name, text): &(&str, &str)| (text.to_string(), trueline_check::source::read(std::path::Path::new(name), text));
    let code: Vec<_> = code.iter().map(read).collect();
    assert!(code.iter().all(|(_, facts)| !facts.failed), "the test has a mistake in its code");
    crate::paint::with(css, |own| Parts::read(&sheets, &code, html, own))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::with;

    #[test]
    fn text_and_the_space_around_it_give_a_height() {
        let theme = |css: &str| format!(":root {{ --leading-tight: 1.25; {css} }}");
        let high = |css: &str, list: &str, line: Option<&str>| with(&theme(css), |own| height_of_text(list, line, own));
        for (list, want) in [
            ("px-4 py-2 text-sm", Some(2.25)), ("border px-4 py-2 text-sm", Some(2.375)), ("p-3 text-base", Some(3.0)),
            ("py-2 text-sm/6", Some(2.5)), ("py-2 text-base leading-tight", Some(2.25)), ("py-2 text-base leading-5", Some(2.25)),
            ("py-2 text-sm leading-none", Some(1.875)), ("px-4 text-sm", None), ("py-2 font-medium", None), ("py-2 hover:text-sm", None),
            ("py-2 text-base md:text-sm", Some(2.25)), ("py-2 md:text-sm", Some(2.25)), ("py-2 sm:py-1.5 text-base sm:text-sm/6", Some(2.25)),
        ] {
            assert_eq!(high("", list, None), want, "{list}");
        }
        assert_eq!(high("", "py-3 text-sm", Some("1")), Some(2.375), "a rule for the lines wins from the class");
        assert_eq!(high("--text-sm: 1rem; --text-sm--line-height: 1.5;", "py-2 text-sm", None), Some(2.5), "an app can have sizes of its own");
    }

    #[test]
    fn a_line_of_a_stylesheet_is_about_an_element_in_a_theme() {
        let of = |context: &[&str]| selectors(&context.iter().map(|c| c.to_string()).collect::<Vec<_>>());
        let one = |name: &str, when: When| vec![(name.to_string(), when)];
        assert_eq!(of(&["@layer base", "html, body"]), [one("html", When::Always), one("body", When::Always)].concat());
        // An older browser gets something else, and nobody looks at that one.
        assert_eq!(of(&["@supports not (backdrop-filter: blur(1px))", ".card"]), []);
        assert_eq!(of(&["@supports (backdrop-filter: blur(1px))", ".card"]), one(".card", When::Always));
        for dark in [".dark .card", "[data-theme=\"dark\"] .card", "html.dark .card"] {
            assert_eq!(of(&[dark]), one(".card", When::Dark), "{dark}");
        }
        for (inside, when) in [
            ("@media (prefers-color-scheme: dark)", When::Dark), ("@variant dark", When::Dark), ("@media (prefers-color-scheme:light)", When::Light),
        ] {
            assert_eq!(of(&[".card", inside]), one(".card", when), "{inside}");
        }
        assert_eq!((of(&[".dark"]), of(&["html[data-theme='dark']"])), (one(":root", When::Dark), one("html", When::Dark)));
        assert_eq!((of(&["@utility btn", "&:hover"]), of(&[".btn", "&.big"])), (one(".btn:hover", When::Always), one(".btn.big", When::Always)));
        assert_eq!(of(&["@media (width >= 40rem)", ".card"]), [], "it depends on the screen");
    }

    #[test]
    fn lists_belong_to_the_button_that_names_them() {
        let looks = "export const kinds = { primary: \"bg-fern\", quiet: \"border\" };\nexport const sizes = { sm: \"h-8\", md: \"h-11\", lg: \"h-14\" };\n";
        let button = "import { kinds, sizes } from './looks';\nexport function Button({ kind = 'primary', size = 'md' }) {\n  const base = 'rounded-full';
  return <button className={`${base} ${kinds[kind]} ${sizes[size]}`}>Save</button>;\n}\n";
        let avatar = "const sizes = { sm: 'size-8', md: 'size-12' };\nexport const Avatar = ({ size }) => <img className={sizes[size]} />;
const Page = () => <><Button/><Button/><Avatar/></>;\n";
        let parts = parts_of("@theme { --color-fern: #0f766e; }", &[("looks.ts", looks), ("button.tsx", button), ("page.tsx", avatar)], "");
        let mine: Vec<&Part> = parts.lists.iter().filter(|p| p.home.is_some()).collect();
        assert!(mine.iter().all(|p| p.home == mine[0].home && p.is_button), "all of one button: {mine:#?}");
        let of = |size| mine.iter().filter(|p| p.size == size).filter_map(|p| Some((p.get(Slot::Height, false, false)?, p.is_usual))).collect::<Vec<_>>();
        assert_eq!((of(Some("sm")), of(None), of(Some("lg"))), (vec![("2rem", false)], vec![("2.75rem", true)], vec![("3.5rem", false)]));
        assert!(mine.iter().any(|p| p.is_usual && p.uses == 2 && p.get(Slot::Corner, false, false) == Some(PILL)), "what is in `base` is there always");
    }

    #[test]
    fn two_boxes_side_by_side_do_not_hide_each_other() {
        let code = "const Pair = () => <><div className=\"rounded-lg border p-4\"><p/></div><div className=\"rounded-3xl border p-8\"><p/></div></>;
const Page = () => <><Pair/><Pair/><Pair/></>;";
        let parts = parts_of("", &[("app.tsx", code)], "");
        let shown = |class| parts.lists.iter().find(|p| p.text.contains(class)).map(|p| p.shows(Slot::Corner, false));
        assert_eq!((shown("rounded-lg"), shown("rounded-3xl")), (Some(3), Some(3)));
    }

    #[test]
    fn what_fills_the_screen_and_is_no_dialog() {
        for (list, want) in [
            ("min-h-screen bg-white", true), ("flex h-dvh", true), ("min-h-[100vh]", true), ("min-h-[calc(100dvh-4rem)]", true), ("lg:min-h-screen", false),
            ("h-full", false), ("h-[80vh]", false), ("fixed inset-0 h-screen bg-black", false), ("absolute min-h-screen", false),
        ] {
            assert_eq!(fills_screen(list), want, "{list}");
        }
        // The stylesheet can say the same.
        let css = "#root { min-height: 100dvh; } .app { min-height: calc(100vh - 4rem); color: red; } .hero h1 { height: 100vh; }
.veil { position: fixed; height: 100vh; color: red; }";
        let code = "const A = () => <main className=\"app flex\"><i className=\"veil flex\"/></main>;";
        let parts = parts_of(css, &[("app.tsx", code)], "");
        let of = |list: &[Part]| list.iter().filter(|p| p.is_screen).map(|p| p.on.clone()).collect::<Vec<_>>();
        assert_eq!((of(&parts.rules), of(&parts.lists)), (vec!["#root".into(), ".app".into()], vec!["main".into()]));
    }

    #[test]
    fn classes_on_the_page_in_html_and_a_font_from_next() {
        let layout = "import { Inter } from 'next/font/google';\nconst inter = Inter({ subsets: ['latin'] });
export default () => <html><body className={`${inter.className} antialiased`}/></html>;";
        let css = "@theme { --color-coal: #0b0b0d; }";
        let html = "<!doctype html><html lang=\"en\"><body id=\"a\" class=\"bg-coal text-white\"><div id=\"root\"></div>";
        let parts = parts_of(css, &[("app/layout.tsx", layout)], html);
        let of = |slot| parts.lists.iter().filter(|p| WHOLE.contains(&p.on.as_str())).find_map(|p| p.get(slot, false, false));
        assert_eq!((of(Slot::Background), of(Slot::Text), of(Slot::Font)), (Some("--color-coal"), Some("white"), Some(INHERIT)));
        let own = layout.replace("next/font/google", "./fonts");
        assert_eq!(parts_of(css, &[("app/layout.tsx", &own)], "").lists.iter().find_map(|p| p.get(Slot::Font, false, false)), None);
    }

    #[test]
    fn a_line_for_the_light_theme_leaves_the_others_to_the_dark_one() {
        let css = ":root { background: #242424; color: #fff; } @media (prefers-color-scheme: light) { :root { background: #fafafa; } a { color: #14532d; } }";
        let parts = parts_of(css, &[], "");
        let of = |on: &str, slot| [false, true].map(|dark| parts.rules.iter().find(|p| p.on == on).unwrap().get(slot, false, dark));
        assert_eq!((of(":root", Slot::Background), of(":root", Slot::Text)), ([Some("#fafafa"), Some("#242424")], [Some("white"); 2]));
        assert_eq!(of("a", Slot::Text), [Some("#14532d"), None], "nobody says what it is in dark");
    }

    #[test]
    fn a_plain_colour_wins_from_a_picture_over_it() {
        let css = ".btn { background-color: #0f766e; background-image: linear-gradient(#fff, #000); }
.cta { background-image: linear-gradient(#7c3aed, #2563eb); }";
        let parts = parts_of(css, &[], "");
        let of = |on: &str| parts.rules.iter().find(|p| p.on == on).and_then(|p| p.get(Slot::Background, false, false));
        assert_eq!((of(".btn"), of(".cta")), (Some("#0f766e"), Some("#7c3aed")));
        assert!(parts.have_looks());
        assert!(!parts_of("* { box-sizing: border-box; margin: 0; }", &[], "").have_looks(), "a reset says nothing about looks");
    }
}
