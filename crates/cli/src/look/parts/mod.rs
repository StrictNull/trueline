//! What the code and the stylesheets of an app say about looks, one part at a time: a rule, or a list of classes.
//! `purpose` decides what each of them is for.

mod kinds;
mod lists;
mod selectors;
mod settle;
#[cfg(test)]
mod tests;

pub use selectors::selectors;

use self::lists::{lists, whole};
use self::selectors::rules;
use self::settle::{heights, sizes_of_text, usual};
use crate::app::styles::{Origin, Sheet};
use crate::look::paint::{MIXED, Names, PILL, Paint, Slot, pixels};
use crate::look::uses::{Code, Home};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use trueline_check::source::Facts;
use trueline_tokens::css::declarations;

/// Elements that people type in or choose with.
pub const FIELDS: [&str; 6] = ["input", "textarea", "select", "Input", "Textarea", "Select"];
const SIZES: [(&str, [&str; 2]); 2] = [("sm", ["sm", "small"]), ("lg", ["lg", "large"])];
/// Stands in for a kind in the choice of a list that is there for all kinds but one.
const OTHERS: &str = "(others)";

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
    crate::look::paint::with(css, |own| Parts::read(&sheets, &code, html, own))
}
