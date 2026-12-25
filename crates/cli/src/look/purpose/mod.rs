//! What an app uses its colours, fonts and corners for. A theme with names such as `--color-plum` says nothing
//! about buttons, but the code does: `.btn-primary { background: var(--color-plum) }`. Without this, a new
//! component would come in Trueline's colours, and look like it belongs to another app.

mod buttons;
mod color;
mod colors;
mod count;
mod page;
mod scene;
mod shapes;
#[cfg(test)]
mod tests;
mod titles;

pub use color::{apart, distance};

use self::color::is_dark;
use self::scene::Scene;
use crate::look::parts::{Above, Part, Parts};
use std::collections::{BTreeMap, BTreeSet};
use trueline_tokens::Color;

/// Paths of tokens that a purpose can have.
pub const MAIN: &str = "color.action.primary.bg";
const LABEL: &str = "color.action.primary.fg";
pub const HOVER: &str = "color.action.primary.bg-hover";
const LABEL_HOVER: &str = "color.action.primary.fg-hover";
pub const PAGE: &str = "color.surface.page";
pub const TEXT: &str = "color.text.default";
pub const MUTED: &str = "color.text.muted";
pub const CARD: &str = "color.surface.raised";
const FIELD: &str = "color.surface.field";
pub const OVERLAY: &str = "color.surface.overlay";
pub const SIDE: &str = "color.sidebar.bg";
pub const SELECTED: &str = "color.selection.bg";
const SELECTED_TEXT: &str = "color.selection.fg";
pub const LINE: &str = "color.border.default";
/// The edge of a field, a checkbox or a switch.
pub const FIELD_EDGE: &str = "color.border.control";
const FOCUS: &str = "color.focus.ring";
pub const CONTROL: &str = "radius.control";
pub const BOX: &str = "radius.card";
/// The space inside cards, and in new dialogs too.
pub const ROOM: &str = "space.inset.card";
/// The space at both sides of a page.
pub const GUTTER: &str = "space.gutter";
/// The shadow of cards.
pub const SHADOW: &str = "shadow.raised";
/// The corner that new dialogs and menus share.
pub const POPUP: &str = "radius.overlay";
pub const HEADING: &str = "font.family.heading";
/// The font of normal text. It is often set on `body`, and then `font-sans` is another one.
pub const BODY: &str = "font.family.body";
/// Space between small capitals, as a part of their size.
const CAPITALS: &str = "tracking.caps";
/// Heights of buttons and fields, with what Trueline adds to the middle one for the others, in pixels.
const HEIGHTS: [(&str, f64); 3] = [("size.control.sm", -8.0), (HEIGHT, 0.0), ("size.control.lg", 4.0)];
pub const HEIGHT: &str = "size.control.md";
/// Fields have the height of buttons, and higher than this they would look broken.
const HIGHEST: f64 = 56.0;
/// With a rounder corner than this, a menu with two items looks like an egg, in pixels.
const ROUNDEST: f64 = 20.0;

/// A colour with such a name is for one message, however many buttons have it.
const STATUS: [&str; 8] = ["danger", "destructive", "error", "warning", "success", "info", "red", "delete"];

/// Titles from this size on are for landing pages, in pixels.
const LARGE: f64 = 36.0;

/// What titles stand above, with the text style that new ones get.
const KINDS: [(&str, Above, &str); 4] =
    [("title.lg", Above::Page, "pages"), ("title.md", Above::Dialog, "dialogs"), ("title.md", Above::Section, "sections"), ("heading.md", Above::Card, "cards")];

/// How the titles above one kind of thing look.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Title {
    /// On a phone and on a wide screen, in rem.
    pub size: [f64; 2],
    pub weight: Option<u16>,
    /// Between the letters, as a part of the size.
    pub spacing: Option<f64>,
    /// A variable or a list of fonts, and an empty text for the font of the page.
    pub font: Option<String>,
    /// What they stand above, such as `dialogs`, and how many there are.
    pub of: &'static str,
    pub uses: usize,
    /// They are small capitals, which no text style for titles has.
    pub capitals: bool,
    /// Large ones are in capitals too, and no text style has that either.
    pub is_upper: bool,
}

/// The purposes that were found in one theme.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Purposes {
    /// Token path, and a variable, or a colour or length as text.
    pub tokens: BTreeMap<&'static str, String>,
    /// The variable with the colour the app is known for. Black buttons say nothing about links.
    pub brand: Option<String>,
    /// Weight of the largest headings.
    pub weight: Option<u16>,
    /// Space between the letters of titles, as a part of their size.
    pub spacing: Option<f64>,
    /// Weight and size of the text on buttons and beside fields.
    pub label: (Option<u16>, Option<String>),
    /// Titles by the text style that new ones like them get, such as `title.lg` for pages.
    pub titles: BTreeMap<&'static str, Title>,
    /// Dialogs and sections share a text style. These are the titles that do not decide about it and look different.
    pub others: Option<Title>,
    /// Where no size is clearly the usual one: the text style, what these titles stand above, and their sizes in rem.
    pub unclear: Vec<(&'static str, &'static str, Vec<f64>)>,
    /// What most titles on landing pages have, whatever their size.
    pub large: Option<Title>,
    /// The sizes of these on a wide screen, in rem: at the top of a page, and above its parts.
    pub large_sizes: [Vec<f64>; 2],
    /// Buttons are fully round.
    pub pill: bool,
    /// Height and corner of the app's own fields.
    pub field: [Option<String>; 2],
    /// Corner of its own dialogs, and of its menus.
    pub dialog: Option<String>,
    pub menu: Option<String>,
    /// Space inside its own dialogs.
    pub room: Option<String>,
    /// The class for the shadow of its own cards, and an empty text when they have none. And whether all of them have that.
    pub shadow: Option<(String, bool)>,
    /// The edge of its pages on a wide screen in rem, when it is another one there. Nothing inside when they do not agree about that.
    pub wide_edge: Option<Option<f64>>,
    /// The edge that a layout gives its pages in rem: on a phone, and on a wide screen when layouts agree about that.
    pub layout: Option<(f64, Option<f64>)>,
    /// Buttons are in capitals, with this space between the letters.
    pub capitals: Option<String>,
    /// The main button lets the page through under the pointer.
    pub fades: bool,
    /// The height of the app's small or large buttons in rem, when it has far more of these than of the usual ones.
    pub common: Option<(&'static str, f64)>,
    /// The size of normal text in rem, when the page says it.
    pub text: Option<f64>,
    /// The weight of normal text, when the page has another one than a browser.
    pub text_weight: Option<u16>,
    /// The class of the app that most titles of pages have, and most of dialogs and sections, and that also sets the shape of their letters.
    pub letters: [Option<String>; 2],
    /// The size in rem that most of the smaller text has, when the page says nothing and there is far more of it than of other text. Or
    /// the same of larger text.
    pub small: Option<f64>,
    /// Where the page says its own colours, by token path: `body`.
    pub on_page: BTreeMap<&'static str, &'static str>,
    /// Where fonts without a variable are written out, by token path: in `.font-heading`.
    pub in_both: BTreeMap<&'static str, String>,
    /// Tokens for something that the app has too, without one value that most of them have.
    pub mixed: BTreeSet<&'static str>,
    /// Another colour that is on more of the app's own buttons than the main one, both with how many have it. And its class.
    pub rival: Option<[(String, usize); 2]>,
    pub rival_class: Option<String>,
    /// What the app draws in its own colour, by the token for it: that colour, when it is clear, and the class or rule for it.
    pub drawn: BTreeMap<&'static str, (Option<String>, String)>,
    /// Fonts that Next.js sets while the app runs, by the variable that has them.
    pub fonts: BTreeMap<String, String>,
    /// Fonts of titles that the tokens do not see, with what sets them on `<body>`.
    pub on_body: BTreeMap<String, String>,
    /// What was found and where, by token path, for the person who has to judge it.
    pub said: BTreeMap<&'static str, String>,
    /// Names that came with a template, for a purpose that something else has on the pages.
    pub left_over: BTreeSet<&'static str>,
}

impl Purposes {
    /// Every font that text or titles have.
    pub fn fonts_in_use(&self) -> BTreeSet<String> {
        let of_titles = self.titles.values().chain(&self.large).filter_map(|title| title.font.as_ref());
        [HEADING, BODY].iter().filter_map(|path| self.tokens.get(*path)).chain(of_titles).cloned().collect()
    }
}

/// One theme of an app.
pub struct Shown<'l> {
    /// Classes with `dark:` count in it.
    pub is_dark: bool,
    /// What a variable shows, or a colour that is written out.
    pub color: &'l dyn Fn(&str) -> Option<Color>,
}

/// The colour that a purpose has, and the parts that have it.
type Hits<'p> = BTreeMap<&'static str, (Color, Vec<&'p Part>)>;

/// Values with how often each is used, the most used first.
type Ranked<'p> = Vec<(&'p str, usize)>;

/// Of a list of fonts, only the first one says something.
pub fn first_font(list: &str) -> String {
    list.split(',').next().unwrap_or(list).trim_matches(['"', '\'']).to_string()
}

/// What the parts of an app are for in each of its themes, the default first.
pub fn find(parts: &Parts, themes: &[Shown]) -> Vec<Purposes> {
    let none = Hits::new();
    let mut first = Scene::new(parts, &themes[0], &none);
    first.colors();
    first.shapes();
    let (hits, found) = (first.hits, first.found);
    let others = themes[1..].iter().map(|theme| {
        let mut other = Scene::new(parts, theme, &hits);
        other.colors();
        let shapes = found.tokens.iter().filter(|(path, _)| !path.starts_with("color."));
        other.found.tokens.extend(shapes.map(|(path, value)| (*path, value.clone())));
        other.found
    });
    let others: Vec<Purposes> = others.collect();
    [found].into_iter().chain(others).collect()
}

/// The colour of the page, when a stylesheet or a class says it.
pub fn page(parts: &Parts, color: &dyn Fn(&str) -> Option<Color>) -> Option<String> {
    let (none, theme) = (Hits::new(), Shown { is_dark: false, color });
    let mut scene = Scene::new(parts, &theme, &none);
    scene.page();
    scene.found.tokens.remove(PAGE)
}

/// Whether classes or rules for dark mode turn a light page into a dark one.
pub fn turns_dark(parts: &Parts, color: &dyn Fn(&str) -> Option<Color>) -> bool {
    let none = Hits::new();
    let [light, dark] = [false, true].map(|night| {
        let theme = Shown { is_dark: night, color };
        let mut scene = Scene::new(parts, &theme, &none);
        scene.page();
        is_dark(&scene.page) && scene.found.tokens.contains_key(PAGE)
    });
    dark && !light
}
