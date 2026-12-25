//! What an app uses its colours, fonts and corners for. A theme with names such as `--color-plum` says nothing
//! about buttons, but the code does: `.btn-primary { background: var(--color-plum) }`. Without this, a new
//! component would come in Trueline's colours, and look like it belongs to another app.

use crate::paint::{INHERIT, NONE, PILL, Slot, TITLE, TITLES, WHOLE, in_rem, pixels};
use crate::parts::{Above, FIELDS, Part, Parts};
use crate::uses::{Home, has};
use std::collections::{BTreeMap, BTreeSet};
use trueline_tokens::Color;
use trueline_tokens::contrast::ratio;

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

/// The classes that give a part its colour. One of a stylesheet has its dot, or it reads like the name of a colour.
fn colored(part: &Part) -> Option<String> {
    let is_rule = |class: &str| part.rules.iter().any(|rule| rule.strip_prefix('.') == Some(class));
    Some(part.colored.as_ref()?.split(' ').map(|class| if is_rule(class) { format!(".{class}") } else { class.into() }).collect::<Vec<_>>().join(" "))
}

/// How often each value is used for one thing, in some of the parts. A file that nothing uses only speaks when no other one does.
fn count_if<'p>(parts: impl IntoIterator<Item = &'p Part>, slot: Slot, hover: bool, dark: bool, fits: impl Fn(&str) -> bool) -> Ranked<'p> {
    let mut counts: [BTreeMap<&str, usize>; 2] = Default::default();
    for part in parts {
        if let Some(value) = part.get(slot, hover, dark).filter(|value| fits(value)) {
            *counts[usize::from(part.is_unused)].entry(value).or_default() += part.weight(slot, hover);
        }
    }
    let list = |counts: BTreeMap<&'p str, usize>| counts.into_iter().filter(|(_, n)| *n > 0).collect::<Vec<_>>();
    let [used, unused] = counts.map(list);
    let mut out = if used.is_empty() { unused } else { used };
    out.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    out
}

fn count<'p>(parts: impl IntoIterator<Item = &'p Part>, slot: Slot, hover: bool, dark: bool) -> Ranked<'p> {
    count_if(parts, slot, hover, dark, |_| true)
}

/// The first one, when it is clearly more common than the next: half as much again, or three times when there are few of them.
fn leader<'p>(list: &[(&'p str, usize)]) -> Option<(&'p str, usize)> {
    let next = list.get(1).map_or(0, |(_, n)| *n);
    list.first().copied().filter(|(_, n)| is_clear(*n, next))
}

fn is_clear(n: usize, next: usize) -> bool {
    n >= 5 && n * 2 >= next * 3 || n >= 2 && n >= next * 3
}

/// Several steps of one colour, such as `gray-100` and `gray-200`, are one choice. The step that is used most stands for it.
fn of_one_family<'p>(list: &[(&'p str, usize)]) -> Option<(&'p str, usize)> {
    let family = |name: &'p str| name.rsplit_once('-').filter(|(_, step)| step.parse::<u16>().is_ok()).map_or(name, |(family, _)| family);
    let mut sums: BTreeMap<&str, usize> = BTreeMap::new();
    list.iter().for_each(|(name, n)| *sums.entry(family(name)).or_default() += n);
    let mut sums: Vec<(&str, usize)> = sums.into_iter().collect();
    sums.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let (most, n) = leader(&sums)?;
    list.iter().find(|(name, _)| family(name) == most).map(|(name, _)| (*name, n))
}

/// Something with a name for it is not what it is there for, when something else has that place this much more often.
fn is_rare(named: usize, most: usize) -> bool {
    most >= 5 && most >= 3 * named
}

/// Those in a file that something uses, or all of them when there are none.
fn in_use<'p>(parts: impl Iterator<Item = &'p Part>) -> Vec<&'p Part> {
    let (used, unused): (Vec<_>, Vec<_>) = parts.partition(|p| !p.is_unused);
    if used.is_empty() { unused } else { used }
}

/// How often a value is in the code.
fn times<'p>(parts: impl IntoIterator<Item = &'p Part>, slot: Slot, value: &str) -> String {
    match in_use(parts.into_iter().filter(|p| p.get(slot, false, false) == Some(value))).iter().map(|p| p.shows(slot, false)).sum() {
        1 => "used once".into(),
        n => format!("used {n} times"),
    }
}

/// Of a list of fonts, only the first one says something.
pub fn first_font(list: &str) -> String {
    list.split(',').next().unwrap_or(list).trim_matches(['"', '\'']).to_string()
}

fn is_dark(color: &Color) -> bool {
    color.oklch()[0] < 0.5
}

fn is_neutral(color: &Color) -> bool {
    color.oklch()[1] < 0.08
}

/// The bluest grey of Tailwind has 0.046.
fn is_strong(color: &Color) -> bool {
    color.oklch()[1] > 0.05
}

/// How much two colours differ without their lightness.
pub fn apart(a: &Color, b: &Color) -> f64 {
    let [(ax, ay), (bx, by)] = [a, b].map(|c| c.oklch()).map(|[_, c, h]| (c * h.to_radians().cos(), c * h.to_radians().sin()));
    (ax - bx).hypot(ay - by)
}

/// How far two colours are from each other for the eye.
pub fn distance(a: &Color, b: &Color) -> f64 {
    apart(a, b).hypot(a.oklch()[0] - b.oklch()[0])
}

/// A theme, and what was found in it so far.
struct Scene<'p> {
    parts: &'p Parts,
    theme: &'p Shown<'p>,
    /// What the default theme has, when this is another one.
    before: &'p Hits<'p>,
    hits: Hits<'p>,
    page: Color,
    /// How much normal text stands out from the page.
    normal: f64,
    found: Purposes,
}

impl<'p> Scene<'p> {
    fn new(parts: &'p Parts, theme: &'p Shown<'p>, before: &'p Hits<'p>) -> Self {
        let page = (theme.color)("--background").unwrap_or(if theme.is_dark { Color::BLACK } else { Color::WHITE });
        Self { parts, theme, before, hits: Hits::new(), page, normal: 21.0, found: Purposes::default() }
    }

    fn color(&self, name: &str) -> Option<Color> {
        (self.theme.color)(name)
    }

    fn count(&self, parts: impl IntoIterator<Item = &'p Part>, slot: Slot) -> Ranked<'p> {
        count(parts, slot, false, self.theme.is_dark)
    }

    fn fill(&self, part: &'p Part) -> Option<&'p str> {
        part.get(Slot::Background, false, self.theme.is_dark)
    }

    /// Contrast with the page.
    fn stands_out(&self, color: &Color) -> f64 {
        ratio(&color.over(&self.page), &self.page)
    }

    /// Whether a colour can have a purpose in this theme. What changes with the theme was chosen for it, and that only has
    /// to be readable. What stays the same has to look right too: a white card does not belong on a dark page.
    fn fits(&self, path: &str, name: &str) -> bool {
        let Some(c) = self.color(name) else { return false };
        let was = self.before.get(path).map(|(was, _)| *was);
        let is_chosen = was.is_some_and(|was| was.hex() != c.hex());
        let on = |path: &str, least: f64| self.hits.get(path).is_none_or(|(other, _)| ratio(&c, other) >= least);
        let contrast = self.stands_out(&c);
        match path {
            // It stands out from the page, and a pale one by its colour. Rows and cards that can be clicked do not.
            MAIN => c.alpha == 1.0 && (is_chosen || contrast >= 2.0 || apart(&c, &self.page) >= 0.1),
            // A button that is hard to read already may stay so.
            LABEL => was.zip(self.before.get(MAIN)).is_none_or(|(was, (bg, _))| on(MAIN, ratio(&was, bg).min(4.5))),
            // The app has this pair too, with the colour that its text gets there.
            HOVER => {
                let label = self.hits.get(LABEL_HOVER).or(self.hits.get(LABEL));
                let least = self.hits.get(LABEL).zip(self.hits.get(MAIN)).map(|((label, _), (bg, _))| ratio(label, bg).min(3.0));
                c.alpha == 1.0 && label.zip(least).is_some_and(|((label, _), least)| ratio(label, &c) >= least)
            }
            // A card is a little lighter or darker than the page, unless the page is a strong colour. Anything else is there to
            // draw attention.
            CARD => c.alpha == 1.0 && (contrast < 1.5 || is_strong(&self.page) && is_neutral(&c) || is_chosen && on(TEXT, 4.5)),
            LINE => contrast >= 1.05 && was.is_none_or(|was| is_chosen || contrast <= 3.0_f64.max(ratio(&was, &c))),
            // Supporting text is weaker than normal text, and still readable. A strong colour says something else.
            MUTED => contrast >= 4.5 && on(CARD, 4.5) && (is_chosen || is_neutral(&c) && contrast < self.normal * 0.8),
            FOCUS => contrast >= 3.0,
            FIELD | OVERLAY => c.alpha == 1.0 && on(TEXT, 4.5),
            // Many apps have a paler one, but this is all that says where a field is.
            FIELD_EDGE => contrast >= 3.0 && [CARD, FIELD].iter().all(|path| on(path, 3.0)),
            _ => true,
        }
    }

    fn add(&mut self, path: &'static str, name: &str, words: &str, why: &str) {
        self.found.tokens.insert(path, name.to_string());
        let why = if self.before.is_empty() { format!(" ({why})") } else { String::new() };
        self.found.said.insert(path, format!("{words} {name}{why}"));
    }

    /// Remembers which parts have a colour, for the other themes.
    fn hit(&mut self, path: &'static str, name: &str, parts: impl IntoIterator<Item = &'p Part>, slot: Slot, hover: bool) {
        let dark = self.theme.is_dark;
        if let Some(color) = self.color(name) {
            let mine = parts.into_iter().filter(|p| p.get(slot, hover, dark) == Some(name)).collect();
            self.hits.insert(path, (color, mine));
        }
    }

    /// The colours that suit a purpose. In another theme the parts that have it speak again: a button is the main one in
    /// all of them.
    fn ranked(&self, path: &str, slot: Slot, hover: bool, parts: Vec<&'p Part>) -> Ranked<'p> {
        let parts = self.before.get(path).map_or(parts, |(_, before)| before.clone());
        count_if(parts, slot, hover, self.theme.is_dark, |name| self.fits(path, name))
    }

    /// One colour that is clearly the most common for something, in the first of these groups that has one.
    fn common(&mut self, path: &'static str, slot: Slot, words: &str, groups: Vec<Vec<&'p Part>>) {
        for parts in groups {
            let list = self.ranked(path, slot, false, parts.clone());
            // On a page that is not white, one white box says what cards are.
            let is_white = |name: &str| path == CARD && self.color(name).is_some_and(|c| c.oklch()[0] > 0.995) && self.page.oklch()[0] < 0.995;
            let alone = || list.first().copied().filter(|(name, _)| list.len() == 1 && is_white(name));
            // Colours that let the page through are not in the list, and can be on most of them.
            let is_seen = |p: &&&Part| !p.is_unused && p.is_mixed(slot, self.theme.is_dark);
            let asked = self.before.get(path).map_or(&parts, |(_, before)| before);
            let mixed: usize = asked.iter().filter(is_seen).map(|p| p.weight(slot, false)).sum();
            // Lines are often in two steps of one grey, and of two that are as common the quieter one is between things.
            let greys = || {
                let strength = |name: &str| self.color(name).filter(is_neutral).map_or(21.0, |c| self.stands_out(&c));
                let mut quiet: Ranked = list.iter().copied().filter(|(name, _)| path == LINE && strength(name) < 3.0).collect();
                quiet.sort_by(|(a, n), (b, m)| m.cmp(n).then(strength(a).total_cmp(&strength(b))));
                of_one_family(&quiet)
            };
            let best = || leader(&list).or_else(alone).or_else(greys).filter(|(_, n)| is_clear((*n).max(2), mixed));
            let best = if self.before.contains_key(path) { list.first().copied().filter(|(_, n)| *n > mixed) } else { best() };
            if let Some((name, _)) = best {
                self.add(path, name, words, &times(parts.iter().copied(), slot, name));
                return self.hit(path, name, parts, slot, false);
            }
        }
    }

    /// Boxes to ask about cards: those that the app calls a card, and all that look like one when these say nothing or are rare. A
    /// box in a tint, with a line or text of the same colour, is a message, and what lies over the page is a dialog or a menu.
    fn cards(&self, slot: Slot) -> Vec<&'p Part> {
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

    /// The value that is clearly the most common. Of lengths also the most common one when it is in the middle: as many are
    /// smaller as are larger.
    fn usual(&self, list: &[(&'p str, usize)]) -> Option<(&'p str, usize)> {
        let middle = || {
            let mut sizes = list.iter().map(|(value, n)| Some((self.parts.size(value)?, *n))).collect::<Option<Vec<_>>>()?;
            sizes.sort_by(|(a, _), (b, _)| a.total_cmp(b));
            let (half, mut sum) = (sizes.iter().map(|(_, n)| n).sum::<usize>().div_ceil(2), 0);
            sizes.into_iter().find(|(_, n)| {
                sum += n;
                sum >= half
            }).map(|(px, _)| px)
        };
        let first = list.first().copied().filter(|(_, n)| *n >= 5);
        let alone = || list.first().copied().filter(|_| list.len() == 1);
        leader(list).or_else(alone).or_else(|| first.filter(|(value, _)| middle().is_some_and(|px| Some(px) == self.parts.size(value))))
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
    fn leave(&mut self, path: &str, template: &'static str) {
        let named = [template.to_string(), template.replacen("--", "--color-", 1)].iter().find_map(|name| self.color(name));
        let found = self.found.tokens.get(path).and_then(|name| self.color(name));
        if self.before.is_empty() && named.zip(found).is_some_and(|(named, found)| named.hex() != found.hex()) {
            self.found.left_over.insert(template);
        }
    }

    fn page(&mut self) {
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

    /// The largest headings. One in small capitals is a label above the real title.
    fn headings(&self) -> impl Iterator<Item = &'p Part> {
        let is_small = |p: &Part| p.get(Slot::Size, false, false).and_then(pixels).is_some_and(|px| px < 16.0);
        let is_label = move |p: &Part| is_small(p) && p.get(Slot::Capitals, false, false).is_some();
        self.parts.all().filter(move |p| matches!(p.on.as_str(), "h1" | "h2") && !is_label(p))
    }

    fn heading(&self, slot: Slot) -> Option<&'p str> {
        self.count(self.headings(), slot).first().map(|(value, _)| *value)
    }

    /// What these say, with nothing in the place of a value for those that do not say it, and whose component does not either.
    fn said(&self, parts: Vec<&'p Part>, slot: Slot) -> Ranked<'p> {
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
    fn rule(&self, on: &[&str], slot: Slot) -> Option<&'p str> {
        self.parts.rules.iter().filter(|r| on.contains(&r.on.as_str())).find_map(|r| r.get(slot, false, false))
    }

    /// What most of these have, from a class or from a rule for all of them. Nothing in its place says that they are like other text.
    fn most(&self, parts: Vec<&'p Part>, on: &[&str], slot: Slot) -> Option<&'p str> {
        self.said(parts, slot).first().map(|(value, _)| if value.is_empty() { self.rule(on, slot).unwrap_or("") } else { value })
    }

    /// Space between the letters of titles, as a part of their size. Without a word about it in the app there is none.
    fn spacing(&self) -> Option<f64> {
        let value = self.rule(&[TITLE], Slot::Spacing).or_else(|| self.most(self.headings().collect(), &["h1", "h2"], Slot::Spacing))?;
        if value.is_empty() { Some(0.0) } else { value.strip_suffix("em")?.parse().ok() }
    }

    /// The font of titles, and where it is said. New components have titles in cards and dialogs, and those look like the smaller
    /// ones of the app. A large title on top of a page can have a font that nothing else has.
    fn title_font(&self) -> Option<(&'p str, &'p str)> {
        if let Some(font) = self.rule(&[TITLE], Slot::Font) {
            return Some((font, TITLE));
        }
        let titles = |on: &'static [&str]| self.parts.all().filter(move |p| on.contains(&p.on.as_str()));
        let of = |on| self.most(titles(on).collect(), on, Slot::Font);
        let font = of(&TITLES[1..]).or_else(|| of(&TITLES[..1]))?;
        titles(&TITLES).find(|p| p.get(Slot::Font, false, false) == Some(font)).map(|p| (font, p.on.as_str()))
    }

    /// A size of these, the most common one first.
    fn sizes(&self, parts: &[&'p Part], slot: Slot) -> Ranked<'p> {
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
    fn all_titles(&self) -> [Vec<&'p Part>; 2] {
        let is_label = |p: &&Part| p.get(Slot::Capitals, false, false).is_some() && p.get(Slot::Size, false, false).and_then(pixels).is_some_and(|px| px < 16.0);
        let (labels, titles) = self.parts.seen().filter(|p| p.title.is_some()).partition(is_label);
        [titles, labels]
    }

    /// What titles look like above a page, a dialog or a part of a page, and a card or something smaller.
    fn titles(&mut self) {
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

    /// The shadow of cards, for the words about the token.
    fn boxes(&mut self) {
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
    fn edge(&mut self) {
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

    /// What buttons, labels and fields agree on. Trueline has one text style for the three of them.
    fn label(&self, slot: Slot) -> Option<&'p str> {
        let is_label = |p: &&Part| has(&p.on, &["label"]) && !has(&p.on, &["menu", "select", "group", "combobox"]);
        let is_field = |p: &&Part| slot == Slot::Size && FIELDS.contains(&p.on.as_str());
        let all = || self.parts.all().filter(|p| !p.is_unused);
        let groups = [all().filter(|p| self.is_button(p) && p.size.is_none()).collect(), all().filter(is_label).collect(), all().filter(is_field).collect()];
        let said = groups.into_iter().map(|parts| self.said(parts, slot)).filter(|list| list.iter().any(|(value, _)| !value.is_empty()));
        let said: Vec<Option<&str>> = said.map(|list| self.usual(&list).map(|(value, _)| value)).collect();
        said.first().copied().flatten().filter(|first| !first.is_empty() && said.iter().all(|other| *other == Some(first)))
    }

    /// Something to press. One that is as wide as a row is one when it has a strong colour and its own colour for text.
    fn is_button(&self, p: &Part) -> bool {
        let is_filled = || self.fill(p).is_some_and(|name| self.fits(MAIN, name)) && p.get(Slot::Text, false, self.theme.is_dark).is_some();
        p.is_button && (!p.is_wide || is_filled())
    }

    /// Buttons that can be the main one, those that say so themselves first.
    fn main_buttons(&self) -> Vec<&'p Part> {
        let fits = |p: &&Part| p.shows(Slot::Background, false) > 0 && self.fill(p).is_some_and(|name| self.fits(MAIN, name));
        let buttons = in_use(self.parts.all().filter(|p| self.is_button(p) && !p.deletes).filter(fits));
        let is_status = |p: &&&Part| self.fill(p).is_some_and(|name| has(name, &STATUS));
        let is_own = |p: &&&Part| self.fill(p) == self.parts.primary.as_deref();
        let n = |list: &[&Part]| list.iter().map(|p| p.shows(Slot::Background, false)).sum::<usize>();
        // By the name of its colour, its own name, because a component takes it when nobody chooses, or only by its colour.
        let own: Vec<&Part> = buttons.iter().filter(is_own).copied().collect();
        let named: Vec<&Part> = buttons.iter().filter(|p| p.is_main).copied().collect();
        let usual: Vec<&Part> = buttons.iter().filter(|p| p.is_default).copied().collect();
        let others: Vec<&Part> = buttons.iter().filter(|p| !is_status(p)).copied().collect();
        // An app can be red, but red is also what takes something away. It has to be there often, or on a link.
        let red: Vec<&Part> = buttons.iter().filter(|p| self.fill(p).is_some_and(|name| has(name, &["red"]))).copied().collect();
        let is_red = red.iter().any(|p| p.is_link) || n(&red) >= 3;
        // The theme has a name for the main button, and still nearly all of them can have another colour.
        let rest: Vec<&Part> = others.iter().filter(|p| !is_own(p)).copied().collect();
        let own = if self.count(rest, Slot::Background).first().is_some_and(|(_, most)| is_rare(n(&own), *most)) { Vec::new() } else { own };
        let named = if own.is_empty() { named.into_iter().filter(|p| !is_own(&p)).collect() } else { named };
        [own, named, usual, others].into_iter().find(|l| !l.is_empty()).unwrap_or(if is_red { red } else { Vec::new() })
    }

    fn buttons(&mut self) {
        let pool = self.main_buttons();
        let list = self.ranked(MAIN, Slot::Background, false, pool.clone());
        // Two colours can be on as many buttons. The one that the app has a name for is no coincidence.
        let most = list.iter().filter(|(_, n)| Some(*n) == list.first().map(|(_, n)| *n));
        let named = most.clone().find(|(name, _)| self.parts.named.contains(*name));
        let Some(name) = named.or(list.first()).map(|(name, _)| *name) else {
            self.outlined_buttons();
            return;
        };
        let pool = self.before.get(MAIN).map_or_else(|| self.parts.all().filter(|p| self.is_button(p) && !p.deletes).collect(), |(_, parts)| parts.clone());
        let like: Vec<&Part> = pool.into_iter().filter(|p| self.fill(p) == Some(name)).collect();
        let n = self.count(like.iter().copied(), Slot::Background).first().map_or(0, |(_, n)| *n);
        let rule = self.parts.rules.iter().filter(|r| self.fill(r) == Some(name)).find(|r| like.iter().any(|p| p.rules.contains(&r.on)));
        self.add(MAIN, name, "the main button is", &rule.map_or_else(|| times(like.iter().copied(), Slot::Background, name), |r| format!("as in {}", r.on)));
        self.hit(MAIN, name, like.clone(), Slot::Background, false);
        (self.found.rival, self.found.rival_class) = self.rival(name, &like).unzip();
        self.found.fades = self.family(&like, Slot::Background, true).iter().any(|p| p.fades());
        // A name for the main button that no main button has is left from a template. One other button is not enough to say so.
        if n >= 2 || like.iter().any(|p| p.is_main) {
            self.leave(MAIN, "--primary");
        }
        // The rest is too small to tell anyone about.
        for (path, slot, hover) in [(LABEL, Slot::Text, false), (LABEL_HOVER, Slot::Text, true), (HOVER, Slot::Background, true)] {
            // Text that changes under the pointer stands beside the colour that it changes with.
            let parts = if path == LABEL_HOVER { like.clone() } else { self.family(&like, slot, hover) };
            if let Some((name, _)) = self.ranked(path, slot, hover, parts.clone()).first().copied() {
                self.found.tokens.insert(path, name.into());
                self.hit(path, name, parts, slot, hover);
            }
        }
        // Text that stays the same needs no line of its own.
        if self.found.tokens.get(LABEL_HOVER) == self.found.tokens.get(LABEL) {
            self.found.tokens.remove(LABEL_HOVER);
        }
    }

    /// The component of the main button can have another strong colour that more buttons have. The code does not say which of the two
    /// is for the main action.
    fn rival(&self, name: &str, like: &[&'p Part]) -> Option<([(String, usize); 2], String)> {
        let homes: BTreeSet<Home> = like.iter().flat_map(|p| p.homes()).collect();
        let is_other = |p: &&Part| self.fill(p).is_some_and(|other| self.fits(MAIN, other) && !has(other, &STATUS)) && p.homes().any(|home| homes.contains(&home));
        let others: Vec<&Part> = self.parts.all().filter(|p| p.is_button && !p.deletes && !p.is_unused).filter(is_other).collect();
        let list = self.count(others.iter().copied(), Slot::Background);
        let n = list.iter().find(|(other, _)| *other == name)?.1;
        let (most, m) = list.first().copied().filter(|(other, m)| *m > n && self.color(other).map(|c| c.hex()) != self.color(name).map(|c| c.hex()))?;
        let one = others.into_iter().filter(|p| self.fill(p) == Some(most)).max_by_key(|p| p.shows(Slot::Background, false));
        let class = one.and_then(colored).filter(|class| !class.contains(' ')).unwrap_or_else(|| most.to_string());
        Some(([(name.to_string(), n), (most.to_string(), m)], class))
    }

    /// Dialogs, a sidebar, titles and selected text can have another colour than the tokens for them.
    fn drawn(&mut self) {
        let parts = self.parts;
        let dialogs: Vec<&Part> = parts.all().filter(|p| p.is_dialog).collect();
        self.common(OVERLAY, Slot::Background, "dialogs are", vec![dialogs.clone()]);
        // A rule for the element is for new titles too. Without one, those that say nothing have the colour of the text.
        let titles = if self.rule(&TITLES, Slot::Text).is_none() { let [titles, _] = self.all_titles(); titles } else { Vec::new() };
        let quiet = self.said(titles.clone(), Slot::Text).iter().find(|(value, _)| value.is_empty()).map_or(0, |(_, n)| *n);
        let sidebars = parts.all().filter(|p| p.is_sidebar && !p.is_card).collect();
        let fields = parts.seen().filter(|p| p.is_field).collect();
        // A single title can be on a picture.
        let all = [
            (OVERLAY, Slot::Background, dialogs, 0), (SIDE, Slot::Background, sidebars, 0), (TEXT, Slot::Text, titles, quiet.max(1)),
            (FIELD_EDGE, Slot::Border, fields, 0),
        ];
        for (path, slot, list, others) in all {
            let colors = count_if(list.iter().copied(), slot, false, self.theme.is_dark, |name| self.color(name).is_some());
            let Some((name, _)) = self.usual(&colors).filter(|(_, n)| *n > others) else { continue };
            let one = list.into_iter().filter(|p| p.get(slot, false, self.theme.is_dark) == Some(name)).max_by_key(|p| p.shows(slot, false));
            if let Some(class) = one.and_then(colored) {
                self.found.drawn.insert(path, (Some(name.to_string()), class));
            }
        }
        self.see_through(OVERLAY, parts.all().filter(|p| p.is_dialog).collect());
        let Some(rule) = parts.all().filter(|r| r.on.trim_start_matches('*') == "::selection" && r.has_background()).last() else { return };
        match self.fill(rule).filter(|name| self.color(name).is_some()) {
            Some(name) => {
                let text = rule.get(Slot::Text, false, self.theme.is_dark).filter(|name| self.color(name).is_some());
                self.found.tokens.extend([(SELECTED, Some(name)), (SELECTED_TEXT, text)].into_iter().filter_map(|(path, name)| Some((path, name?.to_string()))));
            }
            None => _ = self.found.drawn.insert(SELECTED, (None, "::selection".into())),
        }
    }

    /// When every button only has a line around it, the main one gets the colour that fills them under the pointer.
    fn outlined_buttons(&mut self) {
        let parts: Vec<&Part> = self.parts.all().filter(|p| self.is_button(p) && !p.deletes).collect();
        let fill = self.ranked(MAIN, Slot::Background, true, parts.clone()).first().map(|(name, _)| *name);
        let Some(name) = fill.filter(|name| !has(name, &STATUS)) else { return };
        let dark = self.theme.is_dark;
        let like: Vec<&Part> = parts.into_iter().filter(|p| p.get(Slot::Background, true, dark) == Some(name)).collect();
        self.add(MAIN, name, "the main button is", "as in yours under the pointer");
        self.hit(MAIN, name, like.clone(), Slot::Background, true);
        if let Some((label, _)) = self.ranked(LABEL, Slot::Text, true, like.clone()).first().copied() {
            self.found.tokens.insert(LABEL, label.into());
            self.hit(LABEL, label, like, Slot::Text, true);
        }
    }

    /// These buttons, and where else something is said about them that they do not say themselves. Corners often sit in the first
    /// line of `cva`, beside the colours of each kind, and what is said where a button is used comes on top. Another kind of button
    /// says nothing about the colours of this one, but all kinds of one component have the same shape.
    fn family(&self, like: &[&'p Part], slot: Slot, hover: bool) -> Vec<&'p Part> {
        let is_shape = matches!(slot, Slot::Corner | Slot::Height);
        let quiet: Vec<&&Part> = like.iter().filter(|p| p.shows(Slot::Background, false) > 0 && !(p.has(slot, hover) && p.shows(slot, hover) > 0)).collect();
        let is_shared = |p: &&Part| {
            let is_near = |q: &Part| p.homes().any(|h| q.homes().any(|other| other == h));
            let is_same = |q: &Part| is_shape || !p.has_background() && (p.is_usual || p.is_chosen_like(q));
            p.is_button && !like.iter().any(|l| std::ptr::eq(*l, *p)) && quiet.iter().any(|q| is_near(q) && is_same(q))
        };
        like.iter().copied().chain(self.parts.all().filter(is_shared)).collect()
    }

    fn colors(&mut self) {
        self.page();
        self.buttons();
        let parts = self.parts;
        self.common(CARD, Slot::Background, "cards are", vec![self.cards(Slot::Background)]);
        self.see_through(CARD, self.cards(Slot::Background));
        self.common(FIELD, Slot::Background, "fields are", vec![parts.all().filter(|p| FIELDS.contains(&p.on.as_str())).collect()]);
        // The line around a field or a button says where it is, and those between things are quieter.
        let is_control = |p: &&Part| p.home.is_some() || p.is_button || FIELDS.contains(&p.on.as_str());
        self.common(LINE, Slot::Border, "lines are", vec![parts.all().filter(|p| !is_control(p)).collect(), parts.all().collect()]);
        self.common(FIELD_EDGE, Slot::Border, "edges of fields are", vec![parts.all().filter(|p| FIELDS.contains(&p.on.as_str())).collect()]);
        self.muted();
        self.drawn();
        for (path, slot, template) in [(CARD, Slot::Background, "--card"), (LINE, Slot::Border, "--border"), (MUTED, Slot::Text, "--muted-foreground")] {
            let uses = |name: &str| parts.all().filter(|p| !p.is_unused && p.get(slot, false, false) == Some(name)).map(|p| p.uses).sum::<usize>();
            let named = uses(template) + uses(&template.replacen("--", "--color-", 1));
            if self.found.tokens.get(path).is_some_and(|found| named == 0 || is_rare(named, uses(found))) {
                self.leave(path, template);
            }
        }
        let is_focus = |p: &&Part| p.on.trim_start_matches('*') == ":focus-visible";
        let focus: Vec<&Part> = parts.rules.iter().filter(is_focus).collect();
        if let Some((name, _)) = self.ranked(FOCUS, Slot::Outline, false, focus.clone()).first().copied() {
            self.add(FOCUS, name, "focus is", "as in :focus-visible");
            self.hit(FOCUS, name, focus, Slot::Outline, false);
        }
        self.found.brand = self.brand();
    }

    /// Most cards or dialogs can let the page through, and then no colour is theirs. The class for it says what they look like.
    fn see_through(&mut self, path: &'static str, list: Vec<&'p Part>) {
        if self.found.tokens.contains_key(path) || self.found.drawn.contains_key(path) {
            return;
        }
        let (clear, others): (Vec<_>, Vec<_>) = list.into_iter().filter(|p| p.has_background()).partition(|p| self.fill(p).is_none());
        let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
        clear.iter().filter_map(|p| Some((p.colored.as_deref()?, p))).for_each(|(class, p)| *classes.entry(class).or_default() += p.weight(Slot::Background, false));
        let mut classes: Ranked = classes.into_iter().collect();
        classes.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let others = others.iter().map(|p| p.weight(Slot::Background, false)).sum();
        if let Some((class, _)) = leader(&classes).filter(|(_, n)| is_clear(*n, others)) {
            self.found.drawn.insert(path, (None, class.to_string()));
        }
    }

    /// The colour the app is known for: that of its main button, or else of other buttons, links and titles. One that is only on a
    /// label or a star says nothing about the rest.
    fn brand(&self) -> Option<String> {
        let strong = |name: &&str| self.color(name).is_some_and(|c| is_strong(&c));
        let main = self.found.tokens.get(MAIN).map(String::as_str).filter(|n| strong(n));
        let all = || self.parts.all().filter(|p| !p.deletes);
        let others = || {
            let lists = [
                self.count(all().filter(|p| self.is_button(p)), Slot::Background), self.count(all().filter(|p| p.is_link), Slot::Text),
                self.count(all().filter(|p| TITLES.contains(&p.on.as_str())), Slot::Text),
            ];
            lists.into_iter().flatten().map(|(name, _)| name).find(|n| strong(n) && !has(n, &STATUS))
        };
        main.or_else(others).map(str::to_string)
    }

    /// Text that supports other text. A colour that headings have is the normal one.
    fn muted(&mut self) {
        let heading = self.heading(Slot::Text);
        // What is written on a button of its own colour belongs to that, and so does the word in a badge.
        let is_badge = |p: &Part| ["span", "small", "strong", "b", "em", "code", "kbd"].contains(&p.on.as_str()) || p.get(Slot::Corner, false, false) == Some(PILL);
        let has_own = |p: &Part| [Slot::Background, Slot::Border].iter().any(|slot| p.get(*slot, false, self.theme.is_dark).is_some());
        let is_filled = |p: &Part| (p.home.is_some() || is_badge(p)) && has_own(p);
        let parts: Vec<&Part> = self.parts.all().filter(|p| !is_filled(p)).collect();
        let mut list = self.ranked(MUTED, Slot::Text, false, parts.clone());
        if !self.before.contains_key(MUTED) {
            list.retain(|(name, n)| *n >= 2 && Some(*name) != heading);
            // Of two that are about as common, the stronger one is for long texts.
            let most = list.first().map_or(0, |(_, n)| *n);
            let strength = |name: &str| self.color(name).map_or(21.0, |c| self.stands_out(&c));
            list.retain(|(_, n)| n * 2 >= most);
            list.sort_by(|(a, _), (b, _)| strength(a).total_cmp(&strength(b)));
        }
        if let Some((name, _)) = list.first().copied() {
            self.add(MUTED, name, "supporting text is", &times(parts.iter().copied(), Slot::Text, name));
            self.hit(MUTED, name, parts, Slot::Text, false);
        }
    }

    /// Corners, heights and fonts, which are the same in every theme.
    fn shapes(&mut self) {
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

/// The most common of these lengths, when it is clearly that. Pages can share their voice, so these are parts of one.
fn clear(lengths: impl Iterator<Item = (f64, f64)>) -> Option<f64> {
    let mut list: Vec<(f64, f64)> = Vec::new();
    for (length, voice) in lengths {
        match list.iter_mut().find(|(other, _)| (other - length).abs() < 1e-6) {
            Some((_, n)) => *n += voice,
            None => list.push((length, voice)),
        }
    }
    list.sort_by(|(_, a), (_, b)| b.total_cmp(a));
    let next = list.get(1).map_or(0.0, |(_, n)| *n);
    // Nine ninths are a little more or less than one.
    let is_least = |n: f64, least: f64| n > least - 1e-6;
    list.first().filter(|(_, n)| is_least(*n, next * 3.0) || is_least(*n, 5.0) && is_least(*n * 2.0, next * 3.0)).map(|(length, _)| *length)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parts::parts_of;
    use trueline_tokens::css::Theme;

    /// What is found in the light theme, and in the dark one.
    fn both(css: &str, code: &str) -> (Purposes, Purposes) {
        in_files(css, &[("app.tsx", code)])
    }

    fn in_files(css: &str, code: &[(&str, &str)]) -> (Purposes, Purposes) {
        let mut theme = Theme::parse(css);
        theme.add_dark();
        let modes = theme.modes(|_| true);
        let color = |mode: usize, name: &str| theme.color(&modes[mode], theme.raw(&modes[mode], name).unwrap_or(name));
        let (light, dark) = (|name: &str| color(0, name), |name: &str| color(1, name));
        let themes = [Shown { is_dark: false, color: &light }, Shown { is_dark: true, color: &dark }];
        let mut found = find(&parts_of(css, code, ""), &themes).into_iter();
        (found.next().unwrap(), found.next().unwrap())
    }

    fn look(css: &str, code: &str) -> Purposes {
        both(css, code).0
    }

    const THEME: &str = "@theme { --font-display: Young, serif; --color-lime: #f1f5ee; --color-plum: #ad589d; --color-plum-deep: #7b2f63;
--color-fern: #22573a; --color-ink: #1e2620; --color-moss: #586556; --color-line: #cdd8c8; --color-red-600: #dc2626; }
html { background: var(--color-lime); color: var(--color-ink); }
";

    /// Without the page and its text, which are the same in every test with this theme.
    fn tokens(p: &Purposes) -> Vec<(&str, &str)> {
        p.tokens.iter().map(|(k, v)| (*k, v.as_str())).filter(|(k, _)| ![PAGE, TEXT].contains(k)).collect()
    }

    #[test]
    fn the_page_and_its_text() {
        let p = look(THEME, "");
        assert_eq!((p.tokens[PAGE].as_str(), p.tokens[TEXT].as_str()), ("--color-lime", "--color-ink"));
        assert_eq!(p.said[PAGE], "the page is --color-lime (as in html)");
        let p = look("body { background: #101012; color: rgb(250 250 250); }", "");
        assert_eq!((p.tokens[PAGE].as_str(), p.tokens[TEXT].as_str()), ("#101012", "#fafafa"));
        assert_eq!(look("main { background: #101012; }\nbody { background: url(a.png); }", "").tokens.get(PAGE), None);
    }

    #[test]
    fn a_class_for_titles_decides_how_they_look() {
        let p = look(&format!("{THEME}h1 {{ font-family: var(--font-display); }}\n.font-heading {{ font-family: \"Crimson Pro\", serif; font-weight: 500; }}"), "");
        assert_eq!((p.tokens[HEADING].as_str(), p.weight), ("\"Crimson Pro\", serif", Some(500)));
        assert!(p.said[HEADING].starts_with("headings have Crimson Pro (as in .font-heading, "), "{}", p.said[HEADING]);
    }

    #[test]
    fn titles_in_boxes_look_like_the_smaller_ones_of_the_app() {
        let font = |code: &str| look(THEME, &format!("const A = () => <><h1 className=\"font-display\">Hi</h1>{code}</>;")).tokens.get(HEADING).cloned();
        assert_eq!(font("").as_deref(), Some("--font-display"), "there is no other");
        assert_eq!(font("<h2 className=\"font-display\">A</h2><h3>B</h3>").as_deref(), Some("--font-display"));
        assert_eq!(font("<h2 className=\"font-bold\">A</h2><h3 className=\"font-bold\">B</h3>"), None, "only the one on top of the page has it");
    }

    #[test]
    fn a_menu_says_nothing_about_buttons() {
        let code = format!("const buttonVariants = cva(\"rounded-md\", {{ variants: {{
  variant: {{ default: \"bg-plum text-white\" }}, size: {{ default: \"h-9\", sm: \"h-8\", lg: \"h-10\" }} }} }});
const menuButtonVariants = cva(\"rounded-xl\", {{ variants: {{ size: {{ default: \"h-8\", sm: \"h-7\", lg: \"h-12\" }} }} }});
const Button = () => <button className={{buttonVariants()}}/>;
const MenuButton = () => <button className={{menuButtonVariants()}}/>;
const page = <nav><Button/>{}</nav>;", "<MenuButton/>".repeat(9));
        let p = look(THEME, &code);
        let sizes = HEIGHTS.map(|(path, _)| p.tokens[path].as_str());
        assert_eq!((sizes, p.tokens[CONTROL].as_str()), (["2rem", "2.25rem", "2.5rem"], "--radius-md"));
    }

    #[test]
    fn the_font_of_the_page() {
        let font = |css: &str, code: &str| look(&format!("{THEME}{css}"), code).tokens.get(BODY).cloned();
        // The last line of the innermost element counts, and the code comes after the stylesheet.
        let css = "html { font-family: Lora; }\nhtml, body { font-family: Arial; font-family: 'Nunito', sans-serif; }\n@media print { body { font-family: serif; } }";
        assert_eq!(font(css, "").as_deref(), Some("'Nunito', sans-serif"));
        assert_eq!(font(css, "const a = <body className=\"font-display antialiased\"/>;").as_deref(), Some("--font-display"));
        assert_eq!(font("body { @apply font-display; }", "").as_deref(), Some("--font-display"));
        assert_eq!(font("p { font-family: Lora; }", ""), None);
        let layout = "import { Inter } from 'next/font/google';\nconst inter = Inter({ subsets: ['latin'] });
const Root = () => <html><body className={inter.className}/></html>;";
        assert_eq!(font("", layout).as_deref(), Some(INHERIT));
        assert_eq!(look("", layout).said[BODY], "text has the font of the page (from Next.js)");
    }

    #[test]
    fn a_stylesheet_with_classes_for_buttons() {
        let css = format!("{THEME}
h1, h2 {{ font-family: var(--font-display); font-weight: 400; }}
:focus-visible {{ outline: 2px solid var(--color-fern); }}
.btn {{ border-radius: 999px; }}
.btn-primary {{ background: var(--color-plum-deep); color: var(--color-lime); }}
.btn-primary:hover {{ background: var(--color-fern); }}
.btn-ghost {{ @apply bg-plum text-white hover:bg-ink; }}
@media print {{ .btn-primary {{ background: var(--color-line); }} }}");
        let code = "const A = () => <p className=\"text-moss border-line\"><a className=\"btn btn-primary\">Book</a><a className=\"btn btn-ghost\">x</a>
<a className=\"btn btn-ghost\">y</a><i className=\"text-moss border-line\"/><i className=\"text-moss border-line\"/><i className=\"text-moss border-line\"/><i className=\"text-moss border-line\"/></p>;";
        let p = look(&css, code);
        let want = [
            ("color.action.primary.bg", "--color-plum-deep"), ("color.action.primary.bg-hover", "--color-fern"), ("color.action.primary.fg", "--color-lime"),
            ("color.border.default", "--color-line"), ("color.focus.ring", "--color-fern"), ("color.text.muted", "--color-moss"),
            ("font.family.heading", "--font-display"),
        ];
        assert_eq!(tokens(&p), want, "a name with primary in it wins from a more common one");
        assert_eq!((p.brand.as_deref(), p.weight, p.pill), (Some("--color-plum-deep"), Some(400), true));
        assert_eq!(p.said[MAIN], "the main button is --color-plum-deep (as in .btn-primary)");
        assert_eq!(p.said["color.text.muted"], "supporting text is --color-moss (used 5 times)");
    }

    #[test]
    fn classes_in_the_code() {
        // The page itself, and rows that can be clicked, are no buttons, however many there are.
        let code = "const A = () => <ul><button className=\"bg-lime text-ink\"/><button className=\"bg-lime\"/><button className=\"bg-lime\"/>
<button className=\"bg-fern text-white rounded-full hover:bg-ink\"/><Link className=\"bg-fern text-white rounded-full\"/><div className=\"bg-plum\"/><div className=\"bg-plum\"/><div className=\"bg-plum\"/>
<button className=\"bg-red-600\"/><button className=\"bg-red-600\"/><button className=\"bg-red-600\"/><h1 className=\"font-display font-black\"/></ul>;";
        let p = look(THEME, code);
        assert_eq!(p.tokens[MAIN], "--color-fern");
        assert_eq!((p.tokens["color.action.primary.fg"].as_str(), p.tokens["color.action.primary.bg-hover"].as_str()), ("white", "--color-ink"));
        assert_eq!((p.tokens[HEADING].as_str(), p.weight, p.pill), ("--font-display", Some(900), true));
    }

    #[test]
    fn a_button_with_variants() {
        // The shared line has the corner, and the word primary or default says which one is the main button.
        let choice = "const buttonClass = ({ variant = 'primary' }) => cx('inline-flex rounded-full', variant === 'primary' && 'bg-plum-deep text-white', variant === 'quiet' && 'bg-fern');
const B = () => <button className=\"bg-fern rounded-md\"/>;";
        let p = look(THEME, choice);
        assert_eq!((p.tokens[MAIN].as_str(), p.pill), ("--color-plum-deep", true));
        let map = "export const buttonVariants = cva(\"inline-flex rounded-lg\", { variants: { variant: { quiet: \"bg-plum\", default: \"bg-fern text-white\" },
size: { xs: \"rounded-sm h-6\", sm: \"rounded-sm h-7\", default: \"px-4 h-9\", \"icon-sm\": \"h-8\", \"icon-lg\": \"h-11\" } } });
export function Button(p) { return <button className={buttonVariants(p)}/>; }
function Page() { return <><Button/><Button/><Button/><a className=\"bg-fern rounded-xl\"/><a className=\"bg-fern rounded-xl\"/></>; }";
        let p = look(THEME, map);
        assert_eq!((p.tokens[MAIN].as_str(), p.tokens[CONTROL].as_str(), p.pill), ("--color-fern", "--radius-lg", false));
        assert_eq!(HEIGHTS.map(|(path, _)| p.tokens[path].as_str()), ["1.75rem", "2.25rem", "2.5rem"], "one more step where the app has none");
        // Next to a button is not a button, and the other side of a choice is not the main one.
        let beside = "const primaryLook = 'text-ink'; const C = () => <div><Button/><div className=\"bg-plum\"/><i className={x === 'primary' ? 'text-white' : 'bg-plum'}/></div>;";
        assert_eq!(tokens(&look(THEME, beside)), []);
    }

    #[test]
    fn a_class_on_links_is_a_button_whatever_its_name() {
        let css = format!("{THEME}.pill {{ border-radius: 999px; }} .pill-fern {{ background: var(--color-fern); color: #fff; }} .box {{ background: var(--color-plum); }}");
        let p = look(&css, "const A = () => <p><a className=\"pill pill-fern\"/><Link className=\"pill pill-fern\"/><i className=\"box\"/><i className=\"box\"/><i className=\"box\"/></p>;");
        assert_eq!((p.tokens[MAIN].as_str(), p.tokens["color.action.primary.fg"].as_str(), p.pill), ("--color-fern", "white", true));
    }

    #[test]
    fn corners_of_cards_count_as_often_as_the_card_is_used() {
        let card = "function Card(p) { return <div className=\"rounded-2xl border p-6\"/>; }\n";
        let page = "function Page() { return <><Card/><Card/><Card/><Card/><Card/><div className=\"rounded-md bg-lime p-4\"/><div className=\"rounded-md p-4\"/></>; }";
        assert_eq!(tokens(&look(THEME, &format!("{card}{page}"))), [(BOX, "--radius-2xl"), (ROOM, "1.5rem")]);
        // A box of another kind says what it is with its name. Its colour can be written out.
        let pane = "const Pane = (p) => <section className={cx('glass rounded-3xl bg-[#FFFDF9]', p.className)}/>;\n";
        let p = look(THEME, &format!("{pane}{}", page.replace("Card", "Pane")));
        assert_eq!(tokens(&p), [(CARD, "#fffdf9"), (BOX, "--radius-3xl")]);
        let one = look(THEME, &format!("{card}{}", page.replacen("<Card/>", "", 4)));
        assert_eq!(tokens(&one), [(BOX, "--radius-2xl"), (ROOM, "1.5rem")], "one card is all there is to go by");
        // A rule can have the edge, and the classes beside it the room.
        let css = format!("{THEME}.sheet {{ border: 1px solid var(--color-line); border-radius: 14px; background: #fff; }}");
        let p = look(&css, "const A = () => <><section className=\"sheet p-6\"><p/></section><section className=\"sheet p-6\"><p/></section></>;");
        assert_eq!([CARD, BOX, ROOM].map(|path| p.tokens[path].as_str()), ["white", "14px", "1.5rem"]);
    }

    #[test]
    fn titles_have_the_letter_spacing_of_the_app() {
        let spacing = |css: &str, code: &str| look(css, &format!("const A = () => <>{code}</>;")).spacing;
        let (plain, tight) = ("<h1 className=\"text-4xl\">A</h1>", "<h2 className=\"tracking-tight\">B</h2>");
        assert_eq!(spacing("", plain), Some(0.0), "none of them has any");
        assert_eq!(spacing("", &format!("{plain}{}", tight.repeat(2))), Some(-0.025));
        assert_eq!(spacing("h1, h2 { letter-spacing: -0.01em; }", &plain.repeat(3)), Some(-0.01), "one rule for all of them");
        assert_eq!(spacing("", "<h1 className=\"tracking-[-1px]\">A</h1>"), None, "that depends on the size");
        assert_eq!(spacing("", "<p/>"), None, "there are no titles");
    }

    #[test]
    fn space_between_small_capitals() {
        let caps = |code: &[(&str, usize)]| {
            let code: String = code.iter().map(|(class, n)| format!("<p className=\"{class}\">A</p>").repeat(*n)).collect();
            look("", &format!("const A = () => <>{code}</>;")).tokens.get(CAPITALS).cloned().unwrap_or_default()
        };
        assert_eq!(caps(&[("text-xs uppercase tracking-[0.12em]", 5), ("text-xs uppercase tracking-wider", 2)]), "0.12em");
        assert_eq!(caps(&[("text-xs uppercase tracking-wider", 3), ("text-4xl uppercase", 9)]), "0.05em", "a title in capitals is something else");
        assert_eq!(caps(&[("text-xs uppercase tracking-wider", 2), ("text-xs uppercase", 3)]), "", "most have none");
    }

    #[test]
    fn buttons_labels_and_fields_have_one_text_style() {
        let label = |code: &str| look(THEME, &format!("const A = () => <>{code}</>;")).label;
        let button = "<button className=\"bg-fern text-sm font-bold\">Save</button>";
        let field = "<label className=\"text-sm font-bold\">Name</label><input className=\"text-sm\"/>";
        assert_eq!(label(&format!("{button}{field}")), (Some(700), Some("0.875rem".into())));
        assert_eq!(label(&format!("{button}{}", field.replace("sm font-bold", "xs font-medium"))), (None, None), "they do not agree");
        assert_eq!(label(&format!("{button}{}", "<button className=\"bg-fern\">Save</button>".repeat(2))), (None, None), "most say nothing");
    }

    #[test]
    fn the_edge_of_a_field_has_to_be_seen() {
        let edge = |class: &str| {
            let p = look(THEME, &format!("const A = () => <>{}</>;", format!("<input className=\"border {class}\"/>").repeat(3)));
            p.tokens.get(FIELD_EDGE).cloned()
        };
        assert_eq!((edge("border-ink").as_deref(), edge("border-line")), (Some("--color-ink"), None));
    }

    #[test]
    fn lines_in_several_steps_of_one_grey() {
        let line = |classes: &[(&str, usize)]| {
            let theme = "@theme { --color-ash-100: #f1f5f9; --color-ash-200: #e2e8f0; --color-ash-900: #0f172a; --color-plum-200: #e9c3e2; }";
            let code: String = classes.iter().map(|(class, n)| format!("<hr className=\"border-t {class}\"/>").repeat(*n)).collect();
            look(theme, &format!("const A = () => <>{code}</>;")).tokens.get(LINE).cloned().unwrap_or_default()
        };
        assert_eq!(line(&[("border-ash-100", 3), ("border-ash-200", 4)]), "--color-ash-200", "the step that is used most");
        assert_eq!(line(&[("border-ash-100", 3), ("border-ash-200", 3)]), "--color-ash-100", "the quieter one of two");
        assert_eq!(line(&[("border-ash-900", 4), ("border-ash-200", 3)]), "--color-ash-200", "a strong one is no line between things");
        assert_eq!(line(&[("border-ash-200", 4), ("border-plum-200", 4)]), "", "two colours");
        assert_eq!(line(&[("border-white/10", 5), ("border-ash-900", 1)]), "", "nobody sees white on white");
        let night = "const A = () => <main className=\"min-h-screen bg-[#0b0b0d] text-white\"><hr className=\"border-t border-white/10\"/><hr className=\"border-t border-white/10\"/></main>;";
        assert_eq!(look("", night).tokens[LINE], "rgb(255 255 255 / 10%)");
    }

    #[test]
    fn components_without_an_element_of_their_own() {
        let page = "const App = () => <main><Tile/><Tile/><PlumButton>Go</PlumButton></main>;";
        let code = format!("const Tile = tw.section`rounded-2xl border bg-white p-6`;
const base = 'rounded-lg px-4';\nconst PlumButton = styled('button', `${{base}} bg-plum text-white`);\n{page}");
        let p = look(THEME, &code);
        assert_eq!([MAIN, CONTROL, CARD, BOX].map(|path| p.tokens[path].as_str()), ["--color-plum", "--radius-lg", "white", "--radius-2xl"]);
    }

    #[test]
    fn what_the_whole_app_is_in_is_the_page() {
        for code in ["function App() { return <div className=\"bg-fern font-display text-white\"><p>Hi</p></div>; }", "const Shell = () => <div className=\"min-h-full bg-fern font-display text-white\"><p>Hi</p></div>;"] {
            let p = look("@theme { --color-fern: #22573a; --font-display: Young, serif; }", code);
            assert_eq!([PAGE, TEXT, BODY].map(|path| p.tokens.get(path).map(String::as_str)), [Some("--color-fern"), Some("white"), Some("--font-display")], "{code}");
        }
    }

    #[test]
    fn square_buttons_with_only_a_line_around_them() {
        let p = look(THEME, &format!("const A = () => <>{}</>;", "<button className=\"border-2 border-ink px-4 py-2 hover:bg-ink hover:text-white\">Go</button>".repeat(3)));
        assert_eq!([MAIN, CONTROL].map(|path| p.tokens[path].as_str()), ["--color-ink", "0px"]);
    }

    #[test]
    fn the_page_wherever_it_is_set() {
        let night = "@theme { --color-coal: #0b0b0d; --color-ink: #1e2620; }\n";
        let page = |css: &str, code: &str| {
            let p = look(&format!("{night}{css}"), code);
            (p.tokens.get(PAGE).cloned(), p.tokens.get(TEXT).cloned())
        };
        for (css, code) in [
            ("body { background: var(--color-coal); color: #fff; }", ""),
            (":root { background-color: var(--color-coal); color: white; }", ""),
            ("@layer base { body { @apply bg-coal text-white; } }", ""),
            // A template adds the second one, and a browser takes the first, because that is in no layer.
            ("body { background: var(--color-coal); color: #fff; }\n@layer base { body { @apply bg-ink text-coal; } }", ""),
            ("", "const Root = () => <html><body className=\"bg-coal text-white\"/></html>;"),
            ("", "const Root = () => <html className=\"bg-coal text-white\"><body className=\"antialiased\"/></html>;"),
            ("", "const App = () => <div className=\"min-h-dvh bg-coal text-white\"><p>Hi</p></div>;"),
            ("", "const App = () => <main className=\"flex h-screen bg-coal text-white\"/>;"),
            ("", "const App = () => <main className=\"min-h-[calc(100vh-4rem)] bg-coal text-white\"/>;"),
            ("#root { min-height: 100vh; background: var(--color-coal); color: #fff; }", ""),
            (".app { min-height: 100dvh; background: var(--color-coal); color: #fff; }", "const App = () => <div className=\"app\"><p>Hi</p></div>;"),
        ] {
            assert_eq!(page(css, code), (Some("--color-coal".into()), Some("white".into())), "{css}{code}");
        }
        for not in [
            "const A = () => <main><section className=\"min-h-screen bg-coal text-white\"/><p/></main>;",
            "const A = () => <div className=\"fixed inset-0 h-screen bg-coal text-white\"/>;",
            "const A = () => <div className=\"min-h-screen bg-coal text-white\"/>;\nconst B = () => <div className=\"min-h-screen bg-white\"/>;",
            "const A = () => <><div className=\"min-h-screen bg-coal\"/><p className=\"text-ink\"/></>;",
        ] {
            assert_eq!(page("", not).0, None, "a first section, a dialog, two pages, or a page that nothing can be read on: {not}");
        }
    }

    #[test]
    fn each_theme_has_the_colour_of_its_own_class() {
        let css = "@theme { --color-ink: #1c1917; --color-coal: #0b0b0d; --color-slate: #1a1b20; --color-ash: #6b6b70; --color-haze: #a1a1aa;
--color-line: #e4e4e7; --color-edge: #2e2e35; --color-fern: #0f766e; --color-foam: #5eead4; }";
        let card = "<div className=\"rounded-xl border border-line bg-white p-6 dark:border-edge dark:bg-slate\">
<p className=\"text-ash dark:text-haze\">x</p></div>";
        let button = "<button className=\"bg-fern text-white dark:bg-foam dark:text-ink\">Save</button>";
        let page = "const App = () => <div className=\"min-h-screen bg-white text-ink dark:bg-coal dark:text-white\">";
        let code = format!("{page}{}{button}</div>;", card.repeat(5));
        let of = |p: &Purposes| [PAGE, TEXT, CARD, LINE, MUTED, MAIN, LABEL].map(|path| p.tokens.get(path).cloned().unwrap_or_default());
        let (light, dark) = both(css, &code);
        assert_eq!(of(&light), ["white", "--color-ink", "white", "--color-line", "--color-ash", "--color-fern", "white"]);
        assert_eq!(of(&dark), ["--color-coal", "white", "--color-slate", "--color-edge", "--color-haze", "--color-foam", "--color-ink"]);
        assert_eq!(dark.said[CARD], "cards are --color-slate", "it was counted for the first theme");

        // Without a class for the dark theme, a colour stays only where it can be seen and belongs.
        let classes = ["dark:border-edge ", " dark:bg-slate", " dark:text-haze", " dark:bg-foam dark:text-ink"];
        let code = classes.iter().fold(code, |code, class| code.replace(class, ""));
        let kept = |code: &str| [CARD, LINE, MUTED, MAIN, LABEL].map(|path| both(css, code).1.tokens.get(path).cloned().unwrap_or_default());
        assert_eq!(kept(&code), ["", "", "", "--color-fern", "white"], "a white card and a grey for paper do not belong on black");
        assert_eq!(kept(&code.replace("bg-fern", "bg-ink")), ["", "", "", "", ""], "nobody sees this button");
    }

    #[test]
    fn a_page_can_turn_dark_with_classes() {
        let turns = |css: &str, code: &str| {
            let theme = Theme::parse(css);
            turns_dark(&parts_of(css, &[("app.tsx", code)], ""), &|name| theme.color(&theme.modes(|_| true)[0], name))
        };
        assert!(turns("", "const App = () => <body className=\"bg-white dark:bg-[#0b0b0d]\"/>;"));
        assert!(turns("body { background: #fff; }\n@media (prefers-color-scheme: dark) { body { background: #111; } }", ""));
        assert!(turns(":root { background: #242424; }\n@media (prefers-color-scheme: light) { :root { background: #fff; } }", ""));
        assert!(!turns("", "const App = () => <body className=\"bg-white\"><p className=\"dark:bg-black\"/></body>;"), "one part of a page is not enough");
        assert!(!turns("body { background: #111; }", ""), "it is dark already");
    }

    #[test]
    fn not_all_that_can_be_pressed_is_a_button() {
        for other in [
            "<button className=\"size-12 rounded-full bg-plum\"><svg/></button>",
            "<button className=\"h-14 w-14 rounded-full bg-plum\">?</button>",
            "<button className=\"w-full bg-plum px-3 text-left\">A line in a menu</button>",
            "<button className=\"bg-plum\"><h3>A card</h3><p>With text</p></button>",
            "<button role=\"tab\" className=\"bg-plum\">One</button>",
            "<button role=\"switch\" className=\"bg-plum\">On</button>",
            "<button className={cx('px-4', isActive && 'bg-plum')}>One</button>",
            "<button className={isActive ? 'bg-plum' : 'border'}>One</button>", "<button className={cx('px-4', { 'bg-plum': isActive })}>One</button>",
        ] {
            let p = look(THEME, &format!("const A = () => <><button className=\"bg-fern h-9 text-white\">Save</button>{}</>;", other.repeat(6)));
            assert_eq!((p.tokens[MAIN].as_str(), p.tokens["size.control.md"].as_str()), ("--color-fern", "2.25rem"), "{other}");
        }
    }

    #[test]
    fn red_can_be_the_colour_of_an_app() {
        let main = |code: String| {
            let p = look(THEME, &format!("const A = () => <>{code}</>;"));
            p.tokens.get(MAIN).cloned()
        };
        let red = "<button className=\"bg-red-600 text-white\">Book</button>";
        let is_red = Some("--color-red-600".to_string());
        assert_eq!(main(red.repeat(3)), is_red);
        assert_eq!(main(red.replace("button", "a")), is_red, "a link takes nothing away");
        assert_eq!(main(red.repeat(2)), None, "two can be for two bad things");
        assert_eq!(main(red.replace("Book", "Delete").repeat(9)), None);
        assert_eq!(main(red.replace("<button", "<button onClick={removeRow}").repeat(9)), None);
        assert_eq!(main(format!("{}<button className=\"bg-fern\">Save</button>", red.repeat(9))).as_deref(), Some("--color-fern"));
    }

    #[test]
    fn the_main_button_can_be_a_gradient_or_a_written_out_colour() {
        for (classes, want) in [
            ("bg-linear-to-r from-plum to-fern", Some("--color-plum")), ("bg-gradient-to-br from-plum via-fern to-ink", Some("--color-plum")),
            ("bg-fern bg-linear-to-t from-ink to-transparent", Some("--color-fern")), ("bg-linear-to-t from-plum to-transparent", None),
            ("bg-linear-to-r from-plum to-fern bg-clip-text text-transparent", None), ("bg-[#FF5A1F] text-white", Some("#ff5a1f")),
            ("bg-plum/50", None), ("border border-line", None),
        ] {
            let p = look(THEME, &format!("const A = () => <button className=\"{classes}\">Go</button>;"));
            assert_eq!(p.tokens.get(MAIN).map(String::as_str), want, "{classes}");
            assert!(want.is_none() || p.brand.as_deref() == want, "links and focus have the same colour: {classes}");
        }
        let css = ".btn { background: linear-gradient(90deg, #7c3aed, #2563eb); }";
        assert_eq!(look(css, "const A = () => <a className=\"btn\">Go</a>;").tokens[MAIN], "#7c3aed");
    }

    #[test]
    fn a_label_stays_readable_under_the_pointer() {
        let under = |class: &str| {
            let p = look(THEME, &format!("const A = () => <a className=\"bg-fern text-white {class}\">Go</a>;"));
            [HOVER, LABEL_HOVER].map(|path| p.tokens.get(path).cloned().unwrap_or_default())
        };
        assert_eq!(under("hover:bg-ink"), ["--color-ink", ""]);
        assert_eq!(under("hover:bg-lime hover:text-ink"), ["--color-lime", "--color-ink"], "the text changes with it");
        assert_eq!(under("hover:bg-lime"), ["", ""], "white on nearly white");
        assert_eq!(under("hover:bg-ink hover:text-white"), ["--color-ink", ""], "text that stays the same needs no token of its own");
    }

    #[test]
    fn a_button_has_its_height_and_corner_however_it_is_written() {
        let (kinds, sizes) = ("{ primary: 'bg-fern text-white', quiet: 'border' }", "{ sm: 'h-9', md: 'h-12', lg: 'h-14' }");
        let maps = format!("const kinds = {kinds};\nconst sizes = {sizes};\n");
        let variants = format!("variants: {{ kind: {kinds}, size: {sizes} }}, defaultVariants: {{ size: 'md' }}");
        let start = "export function Button({ kind = 'primary', size = 'md' }) {\n";
        let component = |list: &str| format!("{start}  return <button className={{{list}}}>Save</button>;\n}}\n");
        let inside = format!("{start}  const base = 'rounded-full';\n  {}", maps.replace('\n', "\n  "));
        for code in [
            format!("{maps}{}", component("cn('rounded-full', kinds[kind], sizes[size])")),
            format!("{maps}const base = 'rounded-full';\n{}", component("`${base} ${kinds[kind]} ${sizes[size]}`")),
            component("[base, kinds[kind], sizes[size]].join(' ')").replace(start, &inside),
            format!("const button = cva('rounded-full', {{ {variants} }});\n{}", component("button({ kind, size })")),
            format!("const button = tv({{ base: 'rounded-full', {variants} }});\n{}", component("button({ kind, size })")),
        ] {
            let p = look(THEME, &code);
            let heights = HEIGHTS.map(|(path, _)| p.tokens.get(path).map(String::as_str).unwrap_or_default());
            assert_eq!(heights, ["2.25rem", "3rem", "3.5rem"], "{code}");
            let corner = p.tokens[CONTROL].as_str();
            assert_eq!((p.tokens[MAIN].as_str(), p.pill, corner), ("--color-fern", true, "1.75rem"), "round is half of the highest: {code}");
            assert_eq!(p.said["size.control.md"], "buttons are 48px high (as in your own)");
        }
        let one = |classes: &str| look(THEME, &format!("const A = () => <button className=\"bg-fern {classes}\">Save</button>;")).tokens;
        for (classes, height, corner) in [
            ("h-[42px] rounded-[10px]", "2.625rem", "10px"), ("px-4 py-2 text-sm rounded-md", "2.25rem", "--radius-md"),
            ("h-11 md:h-9 rounded-none", "2.25rem", "0px"), ("h-9 max-md:h-11 rounded-none", "2.25rem", "0px"), ("h-11 min-[700px]:h-9 rounded-none", "2.25rem", "0px"),
        ] {
            assert_eq!((one(classes)["size.control.md"].as_str(), one(classes)[CONTROL].as_str()), (height, corner), "{classes}");
        }
        // Where 1rem is 10px, something that is written in pixels is more of these.
        for (classes, height, corner) in [
            ("h-[48px] rounded-[10px]", "4.8rem", "10px"), ("h-[4.8rem] rounded-[1rem]", "4.8rem", "1rem"), ("border border-solid py-[1.2rem] h-12 rounded-none", "3rem", "0px"),
        ] {
            let p = look(&format!("{THEME}html {{ font-size: 62.5%; }}"), &format!("const A = () => <button className=\"bg-fern {classes}\">Save</button>;"));
            assert_eq!((p.tokens["size.control.md"].as_str(), p.tokens[CONTROL].as_str()), (height, corner), "{classes}");
        }
        assert_eq!(one("h-5").get("size.control.md"), None, "that one is inside a line of text");
    }

    #[test]
    fn what_a_button_says_itself_comes_before_what_it_shares() {
        let (main, quiet) = ("bg-fern text-white rounded-xl h-11", "border text-moss rounded-md h-9");
        for code in [
            format!("const Button = ({{ primary }}) => <button className={{cx('px-4', primary ? '{main}' : '{quiet}')}}>Go</button>;"),
            format!("const Button = ({{ primary }}) => <button className={{cx('px-4', {{ '{main}': primary, '{quiet}': !primary }})}}>Go</button>;"),
            format!("const Links = () => <><Link className=\"{quiet}\">Log in</Link><Link className=\"{main}\">Sign up</Link></>;"),
            format!("const look = cva('{quiet}', {{ variants: {{ kind: {{ primary: '{main}' }} }} }});\nconst Button = (p) => <button className={{look(p)}}>Go</button>;"),
            format!("const Button = ({{ kind = 'primary' }}) => <button className={{`px-4 ${{kind === 'primary' ? '{main}' : '{quiet}'}}`}}>Go</button>;
const Page = () => <><Button/><Button/><Button kind=\"quiet\"/><Button kind=\"quiet\"/><Button kind=\"quiet\"/></>;"),
        ] {
            let p = look(THEME, &code);
            let found = [MAIN, LABEL, CONTROL, "size.control.md"].map(|path| p.tokens.get(path).map(String::as_str).unwrap_or_default());
            assert_eq!(found, ["--color-fern", "white", "--radius-xl", "2.75rem"], "{code}");
        }
    }

    #[test]
    fn corners_that_no_token_can_hold_are_left_out() {
        let corner = |value: &str| {
            let css = format!("{THEME}.btn {{ background: var(--color-fern); border-radius: {value}; }}");
            look(&css, "const A = () => <a className=\"btn\">Go</a>;").tokens.get(CONTROL).cloned()
        };
        assert_eq!(["0", "0.5em", "50%", "calc(1rem - 6px)"].map(|v| corner(v).unwrap_or_default()), ["0px", "", "", "0.625rem"]);
    }

    #[test]
    fn supporting_text_is_weaker_than_the_rest() {
        let muted = |code: &[(&str, usize)]| {
            let code: String = code.iter().map(|(element, n)| format!("<{element}\"/>").repeat(*n)).collect();
            look(&format!("{THEME}@theme {{ --color-bark: #50463c; }}"), &format!("const A = () => <>{code}</>;")).tokens.get(MUTED).cloned()
        };
        let (strong, weak) = ("p className=\"text-bark", "p className=\"text-moss");
        assert_eq!(muted(&[(strong, 9), (weak, 6)]).as_deref(), Some("--color-moss"), "the stronger one is for long texts");
        assert_eq!(muted(&[(strong, 13), (weak, 6)]).as_deref(), Some("--color-bark"), "the other one is rare");
        assert_eq!(muted(&[("h2 className=\"text-bark", 7), (strong, 9)]), None, "that is the colour of headings");
        assert_eq!((muted(&[(weak, 1)]), muted(&[(weak, 2)]).as_deref()), (None, Some("--color-moss")), "once can be anything");
        let badge = ("span className=\"rounded-full bg-fern px-2 text-bark", 20);
        assert_eq!(muted(&[badge, (weak, 6)]).as_deref(), Some("--color-moss"), "the word in a badge goes with its colour");
        assert_eq!(muted(&[badge]), None);
    }

    #[test]
    fn a_utility_is_a_rule_for_its_class() {
        let rule = "@utility btn-primary { background: var(--color-fern); color: #fff; border-radius: 10px; &:hover { background: var(--color-ink); } }";
        let p = look(&format!("{THEME}{rule}"), "const A = () => <a className=\"btn-primary\">Go</a>;");
        assert_eq!([MAIN, LABEL, HOVER, CONTROL].map(|path| p.tokens[path].as_str()), ["--color-fern", "white", "--color-ink", "10px"]);
        assert_eq!(p.said[MAIN], "the main button is --color-fern (as in .btn-primary)");
    }

    #[test]
    fn what_the_app_calls_a_card_comes_first() {
        let with = |card: &str, n: usize| format!("const Page = () => <>{}{}</>;", card.repeat(5), "<li className=\"rounded-3xl border bg-lime p-8\">x</li>".repeat(n));
        let page = |card: &str| with(card, 12);
        let card = "const Card = () => <div className=\"rounded-lg border border-line bg-white p-4\"/>;\n";
        let want = [(LINE, "--color-line"), (CARD, "white"), (BOX, "--radius-lg"), (ROOM, "1rem")];
        assert_eq!(tokens(&look(THEME, &format!("{card}{}", page("<Card/>")))), want);
        let css = format!("{THEME}.card {{ background: #fff; border: 1px solid var(--color-line); border-radius: 10px; padding: 1.25rem; }}");
        let want = [(LINE, "--color-line"), (CARD, "white"), (BOX, "10px"), (ROOM, "1.25rem")];
        assert_eq!(tokens(&look(&css, &page("<div className=\"card\"/>"))), want);
        let others = [(CARD, "--color-lime"), (BOX, "--radius-3xl"), (ROOM, "2rem")];
        assert_eq!(tokens(&look(THEME, &page("<i/>"))), others, "without one, what looks like a card");
        let p = look(THEME, &format!("{card}{}", with("<Card/>", 20)));
        assert_eq!([CARD, BOX, ROOM].map(|path| p.tokens[path].as_str()), others.map(|(_, value)| value), "nearly every box is another one");
    }

    /// A small app with a component for each kind of title, as shadcn has them.
    const PARTS: &str = "function PageHeader({ title }) { return <header><h1 className=\"text-xl font-semibold\">{title}</h1></header>; }
function DialogTitle(props) { return <Base.Title className=\"text-lg font-medium\" {...props} />; }
function CardTitle(props) { return <h3 className=\"text-sm font-semibold tracking-tight\" {...props} />; }
const A = () => <><PageHeader/><PageHeader/><DialogTitle/><DialogTitle/><CardTitle/><CardTitle/></>;\n";

    /// Text styles with the size of titles on a phone and on a wide screen in pixels, and their weight.
    fn sizes(p: &Purposes) -> Vec<(&str, f64, f64, u16)> {
        let mut all: Vec<_> = p.titles.iter().map(|(style, t)| (*style, t.size[0] * 16.0, t.size[1] * 16.0, t.weight.unwrap_or_default())).collect();
        all.sort_by_key(|(style, ..)| std::cmp::Reverse(*style));
        all
    }

    #[test]
    fn titles_have_the_size_that_most_of_them_have() {
        let page = |code: &str| format!("const Page = () => <main>{code}</main>;");
        let (h1, h2, h3) = ("<h1 className=\"text-2xl font-semibold\">A</h1>", "<h2 className=\"text-lg font-bold\">B</h2>", "<h3 className=\"text-sm\">C</h3>");
        let plain = format!("{}{}{}", h1.repeat(3), h2.repeat(3), h3.repeat(3));
        let bare = "<h1>A</h1><h1>B</h1><h2>C</h2><h2>D</h2>";
        for (css, code, want) in [
            ("", PARTS.to_string(), vec![("title.md", 18.0, 18.0, 500), ("title.lg", 20.0, 20.0, 600), ("heading.md", 14.0, 14.0, 600)]),
            ("", page(&plain), vec![("title.md", 18.0, 18.0, 700), ("title.lg", 24.0, 24.0, 600), ("heading.sm", 14.0, 14.0, 400), ("heading.md", 14.0, 14.0, 400)]),
            // A rule for the element, and the text around it.
            ("h1 { font-size: 2rem; font-weight: 800; } h2 { font-size: 1.25rem; }", page(bare), vec![("title.md", 20.0, 20.0, 400), ("title.lg", 32.0, 32.0, 800)]),
            ("", page(&"<div className=\"text-xl\"><h1 className=\"font-bold\">A</h1></div>".repeat(2)), vec![("title.lg", 20.0, 20.0, 700)]),
            // One that grows with the screen, with a class or in one sum.
            ("", page(&"<h1 className=\"text-3xl md:text-4xl\">A</h1>".repeat(2)), vec![("title.lg", 30.0, 36.0, 400)]),
            ("", page(&"<h1 className=\"text-[clamp(2rem,6vw,3rem)]\">A</h1>".repeat(2)), vec![("title.lg", 32.0, 48.0, 400)]),
            ("h1 { font-size: clamp(1.5rem, 4vw, 2rem); }", page("<h1>A</h1><h1>B</h1>"), vec![("title.lg", 24.0, 32.0, 400)]),
            // The other way around, and with widths that Tailwind does not have by itself.
            ("", page(&"<h1 className=\"text-4xl max-md:text-2xl\">A</h1>".repeat(2)), vec![("title.lg", 24.0, 36.0, 400)]),
            ("", page(&"<h1 className=\"max-sm:text-xl max-lg:text-2xl text-3xl 2xl:text-4xl\">A</h1>".repeat(2)), vec![("title.lg", 20.0, 36.0, 400)]),
            ("", page(&"<h1 className=\"text-2xl min-md:text-3xl min-[900px]:text-4xl\">A</h1>".repeat(2)), vec![("title.lg", 24.0, 36.0, 400)]),
            ("@theme { --breakpoint-tablet: 40rem; }", page(&"<h1 className=\"text-2xl tablet:text-4xl\">A</h1>".repeat(2)), vec![("title.lg", 24.0, 36.0, 400)]),
            ("", page(&"<h1 className=\"text-3xl max-[300px]:text-sm\">A</h1>".repeat(2)), vec![("title.lg", 30.0, 30.0, 400)]),
            // A word that says that it is a size, and pixels where 1rem is 10 of them.
            (":root { --title: 2.125rem; }", page(&"<h1 className=\"text-[length:var(--title)]\">A</h1>".repeat(2)), vec![("title.lg", 34.0, 34.0, 400)]),
            ("", page(&"<h1 className=\"text-[length:2.125rem]\">A</h1>".repeat(2)), vec![("title.lg", 34.0, 34.0, 400)]),
            ("html { font-size: 62.5%; }", page(&"<h1 className=\"text-[28px]\">A</h1>".repeat(2)), vec![("title.lg", 2.8 * 16.0, 2.8 * 16.0, 400)]),
            // A size that nobody can read, a label in small capitals, one large title, and one small one.
            ("", page(&"<h1 className=\"text-[18vw]\">A</h1>".repeat(3)), vec![]),
            ("", page(&"<h2 className=\"text-xs uppercase\">A</h2>".repeat(3)), vec![]),
            ("", page("<h1 className=\"text-5xl\">A</h1>"), vec![]),
            ("", page("<h3 className=\"text-lg\">A</h3>"), vec![]),
            ("", page("<h1 className=\"text-2xl\">A</h1>"), vec![("title.lg", 24.0, 24.0, 400)]),
            // Without any word about them nobody has thought about their look yet.
            ("", page(bare), vec![]),
        ] {
            assert_eq!(sizes(&look(css, &code)), want, "{css}\n{code}");
        }
    }

    #[test]
    fn titles_without_a_usual_size_say_which_they_have() {
        let title = |class: &str, n: usize| format!("<section><h2 className=\"{class}\">A</h2></section>").repeat(n);
        let of = |code: String| look("", &format!("const Page = () => <main>{code}</main>;"));
        let p = of([title("text-base", 2), title("text-xl", 2), title("text-3xl", 2)].concat());
        assert_eq!((p.titles.get("title.md"), &p.unclear), (None, &vec![("title.md", "sections", vec![1.0, 1.25, 1.875])]));
        let p = of([title("text-base", 2), title("text-xl", 2), title("text-xl md:text-4xl", 1), title("text-3xl", 2)].concat());
        assert_eq!(p.unclear, [("title.md", "sections", vec![1.0, 1.25, 1.875, 2.25])], "with those on a wide screen");
        // The one in the middle is a good answer when most of them have it.
        let p = of([title("text-base", 3), title("text-xl", 5), title("text-3xl", 4)].concat());
        assert_eq!((sizes(&p), p.unclear.len()), (vec![("title.md", 20.0, 20.0, 400)], 0));
    }

    #[test]
    fn dialogs_and_sections_share_a_text_style() {
        let section = |n: usize| format!("const Home = () => <main>{}</main>;", "<section><h2 className=\"text-2xl font-bold\">A</h2></section>".repeat(n));
        let p = look("", &format!("{PARTS}{}", section(3)));
        let others = p.others.unwrap();
        assert_eq!((p.titles["title.md"].of, others.of, others.size, others.weight), ("dialogs", "sections", [1.5; 2], Some(700)));
        let p = look("", &format!("{PARTS}{}", section(8)));
        assert_eq!((p.titles["title.md"].of, p.others.unwrap().of), ("sections", "dialogs"), "nearly all of them are sections");
        assert_eq!(look("", &format!("{PARTS}{}", section(1))).others, None, "one can be anything");
        assert_eq!(look("", &format!("{PARTS}{}", section(3).replace("text-2xl font-bold", "text-lg font-medium"))).others, None, "they look the same");
    }

    #[test]
    fn titles_can_have_a_font_and_a_weight_of_their_own() {
        let large = "<h2 className=\"font-display text-3xl font-semibold tracking-tight md:text-5xl\">A</h2>";
        let page = |code: &str| look(THEME, &format!("{PARTS}const Landing = () => <main>{code}</main>;"));
        let p = page(&large.repeat(3));
        let of = |t: &Title| (t.font.clone().unwrap_or("?".into()), t.weight, t.spacing);
        assert_eq!(p.large.as_ref().map(of), Some(("--font-display".into(), Some(600), Some(-0.025))));
        assert_eq!(of(&p.titles["title.lg"]), (String::new(), Some(600), Some(0.0)), "the pages of the app have the font of the text");
        // They do not agree about all of it, and nothing that large says nothing.
        let p = page(&[large, &large.replace("font-semibold", "font-bold"), &large.replace("font-display", ""), large].concat().repeat(2));
        assert_eq!(p.large.as_ref().map(of), Some(("--font-display".into(), Some(600), Some(-0.025))));
        let p = page(&[large, &large.replace("font-semibold", "font-bold").replace("font-display", "")].concat().repeat(2));
        assert_eq!(p.large.as_ref().map(of), Some(("?".into(), None, Some(-0.025))));
        assert_eq!(page(&large.replace("md:text-5xl", "").repeat(3)).large, None);
        // Where the titles of pages are larger than that, those of sections say nothing about the largest text.
        let with = |size: &str| {
            let parts = PARTS.replace("text-xl font-semibold", &format!("{size} font-black"));
            look(THEME, &format!("{parts}const Landing = () => <main>{}</main>;", large.repeat(9))).large.map(|t| t.weight)
        };
        assert_eq!([with("text-6xl"), with("text-4xl")], [Some(Some(900)), Some(Some(600))]);
    }

    #[test]
    fn pages_have_the_same_edge_as_the_others() {
        let edge = |css: &str, code: &str| {
            let p = look(css, &format!("const A = () => <main>{code}</main>;"));
            (p.tokens.get(GUTTER).cloned().unwrap_or_default(), p.said.get(GUTTER).cloned().unwrap_or_default(), p.mixed.contains(GUTTER))
        };
        let page = |room: &str| format!("<div className=\"mx-auto max-w-5xl {room}\"><p>Hi</p></div>");
        let is = |size: &str, words: &str| (size.to_string(), format!("the edge of a page is {words})"), false);
        assert_eq!(edge("", &page("px-4 py-8").repeat(3)), is("1rem", "16px (as in your own"));
        assert_eq!(edge("", &page("p-8 px-5 sm:px-8").repeat(3)), is("1.25rem", "20px (yours is 32px on a wide screen"));
        assert_eq!(edge("", &page("px-[18px] md:px-[18px]").repeat(2)), is("1.125rem", "18px (as in your own"));
        // The order of the classes says nothing, and `max-sm` is for a phone.
        for room in ["lg:px-8 px-4 sm:px-6", "xl:px-8 px-4", "px-8 max-sm:px-4", "max-sm:px-4 max-lg:px-6 px-8"] {
            assert_eq!(edge("", &page(room).repeat(3)), is("1rem", "16px (yours is 32px on a wide screen"), "{room}");
        }
        assert_eq!(edge("", &"<div role=\"dialog\" className=\"mx-auto max-w-md px-3\"><p>Hi</p></div>".repeat(3)).0, "");
        for room in ["px-8 max-[600px]:px-4", "px-4 min-md:px-8", "px-4 min-[900px]:px-8", "px-8 max-[300px]:px-2 max-md:px-4"] {
            assert_eq!(edge("", &page(room).repeat(3)), is("1rem", "16px (yours is 32px on a wide screen"), "{room}");
        }
        let own = "@theme { --breakpoint-desktop: 70rem; --breakpoint-tablet: 40rem; }";
        assert_eq!(edge(own, &page("px-4 desktop:px-10 tablet:px-6").repeat(3)), is("1rem", "16px (yours is 40px on a wide screen"));
        assert_eq!(edge("html { font-size: 20px; }", &page("px-4").repeat(2)), is("1rem", "20px (as in your own"));
        assert_eq!(edge("html { font-size: 62.5%; }", &page("px-[24px]").repeat(2)), is("2.4rem", "24px (as in your own"));
        // Most pages say it, and some have more room on a wide screen.
        assert_eq!(edge("", &(page("px-6").repeat(5) + &page("px-6 md:px-10").repeat(5))), is("1.5rem", "24px (as in your own on a phone"));
        assert_eq!(edge("", &(page("px-6").repeat(9) + &page("px-6 md:px-10"))), is("1.5rem", "24px (as in your own"));
        assert_eq!(edge("", &(page("px-6").repeat(3) + &page("px-4").repeat(3))), (String::new(), String::new(), true));
        // A card in the middle of a page, a label in the middle of a line, a button, and a page without any room.
        for other in ["mx-auto max-w-md rounded-xl border bg-white p-3\" role=\"alertdialog", "mx-auto max-w-md rounded-xl border bg-white p-3", "mx-auto block w-fit px-2", "mx-auto max-w-md", "max-w-5xl px-4"] {
            assert_eq!(edge("", &format!("<div className=\"{other}\"><p>Hi</p></div>").repeat(3)).0, "", "{other}");
        }
        assert_eq!(edge("", &"<button className=\"mx-auto w-full px-2\">Go</button>".repeat(3)).0, "");
    }

    #[test]
    fn boxes_have_corners_room_and_a_shadow_of_their_own() {
        let menu = |code: &str| look("", &format!("{code}\nconst Page = () => <><Pick/><Pick/></>;")).menu;
        for code in [
            "const Pick = () => <Menu.Popup className=\"absolute rounded-md border p-1\"/>;", "const Pick = () => <PopoverContent className=\"z-50 rounded-md border p-4 shadow-md\"/>;",
            "import * as S from \"x\";\nconst SelectContent = () => <S.Box className=\"fixed rounded-md border\"/>;\nconst Pick = () => <SelectContent/>;",
        ] {
            assert_eq!(menu(code).as_deref(), Some("--radius-md"), "{code}");
        }
        assert_eq!(menu("const Pick = () => <ul role=\"menu\" className=\"absolute rounded-md border p-1\"/>;").as_deref(), Some("--radius-md"), "by its role");
        // The field that opens it, what holds the two, and a list that is always there.
        for code in [
            "const Pick = () => <SelectTrigger className=\"absolute rounded-md border\"/>;", "const Pick = () => <DropdownMenu className=\"relative rounded-md border\"/>;",
            "const Pick = () => <MenuContent className=\"rounded-md border p-1\"/>;",
        ] {
            assert_eq!(menu(code), None, "{code}");
        }
        assert_eq!(look("", "const A = () => <><dialog className=\"rounded-xl p-6\"/><dialog className=\"rounded-xl p-6\"/></>;").room.as_deref(), Some("1.5rem"));

        let shadow = |css: &str, cards: &[(&str, usize)]| {
            let code: String = cards.iter().map(|(class, n)| format!("<div className=\"rounded-lg border bg-white p-4 {class}\"><p>Hi</p></div>").repeat(*n)).collect();
            let p = look(&format!("{THEME}@theme {{ --shadow-soft: 0 1px 2px #0002; }}\n{css}"), &format!("const A = () => <main>{code}</main>;"));
            (p.shadow, p.mixed.contains(SHADOW))
        };
        let is = |class: &str| (Some((class.to_string(), true)), false);
        let most = |class: &str| (Some((class.to_string(), false)), false);
        assert_eq!((shadow("", &[("", 3)]), shadow("", &[("shadow-soft", 3)])), (is(""), is("shadow-soft")));
        assert_eq!((shadow("", &[("shadow-lg", 9), ("", 2)]), shadow("", &[("shadow-lg shadow-black/5 hover:shadow-soft", 3)])), (most("shadow-lg"), is("shadow-lg")));
        assert_eq!((shadow("", &[("shadow-soft", 3), ("", 3)]), shadow("", &[("shadow-soft shadow-none", 2)])), ((None, true), is("")));
        assert_eq!(shadow(".tile { box-shadow: 0 0 9px red; }", &[("tile", 3)]), (None, true), "no class says that");
        // Lists for the parts of a card, and dialogs, say nothing about it.
        let parts = "const Card = (props) => <div className=\"rounded-xl border bg-white shadow-md\" {...props}/>;
const CardHeader = (props) => <div className=\"border-b p-6\" {...props}/>;\nconst CardContent = (props) => <div className=\"p-6\" {...props}/>;
const Modal = () => <div className=\"fixed inset-0\"><div className=\"rounded-xl border bg-white p-6 shadow-2xl\"><p>Hi</p></div></div>;\n";
        let page = |card: &str, n: usize| look("", &format!("{parts}const A = () => <>{}<Modal/><Modal/><Modal/><Modal/></>;", card.repeat(n)));
        assert_eq!(page("<Card><CardHeader/><CardContent/></Card>", 3).shadow, Some(("shadow-md".into(), true)));
        assert_eq!(page("<Card className=\"shadow-xl\"><CardHeader/></Card>", 3).shadow, Some(("shadow-xl".into(), true)), "what a use says itself wins");
    }

    #[test]
    fn a_dark_poster_is_no_card() {
        let theme = "@theme { --color-paper: #fdfdf8; --color-ink: #1c2a1c; --color-line: #e3efe3; }\nbody { background: var(--color-paper); color: var(--color-ink); }\n";
        let card = |classes: &str| format!("<div className=\"rounded-lg border p-5 {classes}\"><p>Hi</p></div>");
        let of = |css: &str, code: String| {
            let p = look(&format!("{theme}{css}"), &format!("const A = () => <main>{code}</main>;"));
            (p.tokens.get(CARD).cloned(), p.shadow)
        };
        let light = card("bg-line shadow-md").repeat(3);
        let want = (Some("--color-line".to_string()), Some(("shadow-md".to_string(), true)));
        assert_eq!(of("", light.clone()), want);
        // Five posters with a colour, a gradient or a picture, and white text on them.
        for poster in ["bg-ink text-white", "bg-gradient-to-br from-ink to-black text-white", "bg-[url(/night.jpg)] text-white", "poster"] {
            let css = ".poster { background: linear-gradient(#1c2a1c, #000); color: #fff; }\n";
            assert_eq!(of(css, card(poster).repeat(5) + &light), want, "{poster}");
        }
        // A pale gradient is a card like the others, and where nearly all are dark, new ones are too.
        assert_ne!(of("", card("bg-gradient-to-br from-line to-white").repeat(9) + &card("bg-line shadow-md")).1, want.1);
        assert_eq!(of("", card("bg-ink text-white shadow-xl").repeat(30) + &card("bg-line")).1, Some(("shadow-xl".to_string(), false)));
    }

    #[test]
    fn the_sizes_of_large_titles() {
        let of = |code: &str| {
            let p = look("", &format!("const A = () => <main>{code}</main>;"));
            (p.titles.get("title.lg").map(|title| title.size), p.large_sizes)
        };
        let title = |size: &str| format!("<h1 className=\"{size}\">Order</h1>");
        // Most are 60px on a wide screen, and that one has a style. The words are about the larger ones.
        let usual = title("text-4xl sm:text-6xl").repeat(4);
        assert_eq!(of(&usual), (Some([2.25, 3.75]), [vec![3.75], vec![]]));
        assert_eq!(of(&(usual.clone() + &title("text-4xl"))), (Some([2.25, 3.75]), [vec![3.75], vec![]]), "a smaller one is no top of a landing page");
        assert_eq!(of(&(usual.clone() + &title("text-7xl") + &title("text-5xl sm:text-8xl"))), (Some([2.25, 3.75]), [vec![4.5, 6.0], vec![]]));
        // Titles of sections can be large too, and small ones never are.
        let part = "<section><h2 className=\"text-5xl\">Late</h2></section>";
        assert_eq!(of(&(usual + part)).1, [vec![3.75], vec![3.0]]);
        assert_eq!(of(&title("text-2xl").repeat(3)), (Some([1.5, 1.5]), [vec![], vec![]]));
    }

    #[test]
    fn a_font_can_be_written_out_in_two_places() {
        let of = |css: &str, code: &str| look(css, &format!("const A = () => <main>{code}</main>;")).in_both;
        let css = "body { font-family: \"Nunito\", sans-serif; }\n.font-heading { font-family: \"Lora\", serif; }\n";
        let titles = "<h1 className=\"font-heading text-3xl\">Order</h1>".repeat(3);
        assert_eq!(of(css, &titles), [(BODY, "on the page".to_string()), (HEADING, "in `.font-heading`".to_string())].into());
        let named = "@theme { --font-body: \"Nunito\", sans-serif; --font-title: \"Lora\", serif; }\nbody { font-family: var(--font-body); }\nh1 { font-family: var(--font-title); }\n";
        assert_eq!(of(named, "<h1 className=\"text-3xl\">Order</h1>"), BTreeMap::new(), "a new value of the variable reaches both");
    }

    #[test]
    fn the_other_main_button_has_a_class() {
        let css = "@theme { --color-moss: #0f766e; --color-plum: #6b2140; }\n.solid { background: var(--color-plum); color: #fff; }\n";
        let page = format!("const A = () => <main>{}{}</main>;", "<Button>Go</Button>".repeat(2), "<Button variant=\"order\">Order</Button>".repeat(5));
        for (class, shown) in [("bg-plum", "bg-plum"), ("solid", ".solid"), ("bg-[var(--color-plum)]", "bg-[var(--color-plum)]")] {
            let own = format!("const button = cva(\"h-10 rounded-md px-4\", {{ variants: {{ variant: {{ default: \"bg-moss text-white\", order: \"{class} text-white\" }} }}, defaultVariants: {{ variant: \"default\" }} }});
const Button = ({{ variant, ...props }}) => <button className={{button({{ variant }})}} {{...props}} />;\n");
            let p = look(css, &format!("{own}{page}"));
            assert_eq!(p.rival, Some([("--color-moss".to_string(), 2), ("--color-plum".to_string(), 5)]), "{class}");
            assert_eq!(p.rival_class.as_deref(), Some(shown));
        }
    }

    #[test]
    fn a_page_is_known_by_its_place() {
        let edge = |files: &[(&str, &str)]| in_files("", files).0.tokens.get(GUTTER).cloned();
        let of = |name: &str, start: &str| format!("{start}function {name}() {{ return <div className=\"p-8\"><h1>A</h1><div className=\"px-3\"><p>Hi</p></div></div>; }}");
        let route = format!("export const Route = createFileRoute(\"/orders\")({{ component: RouteComponent }});\n{}", of("RouteComponent", ""));
        let inline = "export const Route = createFileRoute(\"/\")({ component: () => <div className=\"p-8\"><p>Hi</p></div> });";
        let next = of("Orders", "export default ");
        for (path, code) in [
            ("src/routes/orders.tsx", &route), ("src/routes/index.tsx", &inline.to_string()), ("app/orders/page.tsx", &next), ("src/pages/orders.tsx", &next), ("app/routes/orders.tsx", &next),
        ] {
            assert_eq!(edge(&[(path, code)]).as_deref(), Some("2rem"), "{path}");
        }
        for path in ["app/orders/orders.tsx", "src/pages/components/orders.tsx", "src/pages/_app.tsx", "src/orders.tsx"] {
            assert_eq!(edge(&[(path, &next)]), None, "{path}");
        }
        let layout = format!("export const Route = createFileRoute(\"/_app\")({{ component: Shell }});\n{}", "function Shell() { return <div><header className=\"px-3\"><p>A</p></header><Outlet /></div>; }");
        assert_eq!(edge(&[("src/routes/_app.tsx", &layout)]), None, "the header of a layout is no page");
    }

    #[test]
    fn every_page_has_one_voice_about_its_edge() {
        let edge = |files: &[(&str, &str)]| {
            let p = in_files("", files).0;
            (p.tokens.get(GUTTER).cloned().unwrap_or_default(), p.wide_edge, p.layout)
        };
        let is = |size: &str, wide: Option<f64>, layout: Option<[f64; 2]>| (size.to_string(), wide.map(Some), layout.map(|[phone, wide]| (phone, Some(wide))));
        let page = |name: &str, room: &str| format!("export default function {name}Page() {{ return <div className=\"flex\"><header className=\"border-b {room}\"><h1>A</h1></header></div>; }}");
        let [a, b, c] = ["Home", "Team", "Bill"].map(|name| page(name, "px-4"));
        let landing = format!("export default function StartPage() {{ return <>{}</>; }}", "<section className=\"mx-auto max-w-5xl px-8\"><p>Hi</p></section>".repeat(9));
        assert_eq!(edge(&[("a.tsx", &a), ("b.tsx", &b), ("c.tsx", &c), ("start.tsx", &landing)]), is("1rem", None, None));
        // A frame is on all pages that use it, also with another component between them. The page for errors says nothing.
        let shell = "function Frame({ children }) { return <main className=\"mx-auto max-w-5xl px-5 md:px-8\">{children}</main>; }
export function Shell(props) { return <Frame>{props.children}</Frame>; }";
        let inside = "import { Shell } from \"./shell\";\nexport default () => <Shell><p>Hi</p></Shell>;";
        for error in [
            "export function ErrorBoundary() { return <main className=\"container mx-auto p-8 pt-16\"><h1>Oops</h1></main>; }",
            "export class ErrorBoundary extends Component {\n  render() { return this.state.error ? <main className=\"container mx-auto p-8 pt-16\"><h1>Oops</h1></main> : this.props.children; }\n}",
        ] {
            let files = [("shell.tsx", shell), ("a.tsx", inside), ("b.tsx", inside), ("c.tsx", inside), ("d.tsx", &a), ("root.tsx", error)];
            assert_eq!((edge(&files), edge(&files[1..])), (is("1.25rem", Some(2.0), None), is("1rem", None, None)), "{error}");
        }
        // What an address fills has a word of its own.
        for layout in [
            "export default () => <main className=\"px-5 md:px-14\"><Outlet /></main>;", "export default function Layout({ children }) { return <main className=\"px-5 md:px-14\">{children}</main>; }",
            "const Scroll = ({ children }) => <div className=\"flex-1 px-5 md:px-14\">{children}</div>;\nexport default () => <Scroll><Outlet /></Scroll>;",
        ] {
            assert_eq!(edge(&[("layout.tsx", layout), ("a.tsx", &a), ("b.tsx", &b)]), is("1rem", None, Some([1.25, 3.5])), "{layout}");
            assert_eq!(edge(&[("layout.tsx", layout)]), is("1.25rem", Some(3.5), Some([1.25, 3.5])), "there is no other one: {layout}");
        }
        // One in the middle of the screen gives its pages an edge too, and an old one that nothing uses gives none.
        let middle = "export default () => <main className=\"mx-auto max-w-5xl px-4\"><Outlet /></main>;";
        assert_eq!(edge(&[("layout.tsx", middle), ("a.tsx", &a)]), is("1rem", None, Some([1.0; 2])));
        let main = "import Shell from \"@/shell\";\nrender(<Shell/>);";
        let old = middle.replace("px-4", "px-10");
        assert_eq!(edge(&[("main.tsx", main), ("shell/index.tsx", middle), ("old/shell-v1.tsx", &old), ("a.tsx", &a.replace("export default", "export"))]).2, Some((1.0, Some(1.0))));
        // They can agree on a phone, and not on a wide screen.
        let [d, e] = [("Shop", "px-4 md:px-6"), ("Cart", "px-4 md:px-10")].map(|(name, room)| page(name, room));
        assert_eq!(edge(&[("d.tsx", &d), ("e.tsx", &e)]), ("1rem".into(), Some(None), None));
        assert_eq!(edge(&[("a.tsx", &a), ("d.tsx", &d)]), ("1rem".into(), Some(None), None));
        assert_eq!(edge(&[("d.tsx", &d), ("f.tsx", &d.replace("Shop", "Till"))]), is("1rem", Some(1.5), None));
        let other = middle.replace("max-w-5xl px-4", "max-w-5xl px-4 md:px-12");
        assert_eq!(edge(&[("one/layout.tsx", middle), ("two/layout.tsx", &other), ("a.tsx", &a)]), ("1rem".into(), None, Some((1.0, None))));
        // Small space is that of something on the page, and so is what comes after the first part of it.
        let small = page("Home", "px-2").replace("</div>", "<div className=\"px-6\"><p>Hi</p></div></div>");
        assert_eq!((edge(&[("a.tsx", &small)]), edge(&[("a.tsx", &small.replace("px-2", "px-4"))])), (is("1.5rem", None, None), is("1rem", None, None)));
    }

    #[test]
    fn a_list_with_a_name_counts_on_the_elements_that_have_it() {
        let card = "const Card = ({ className }) => <div className={cn(\"rounded-md border bg-white p-4 shadow-sm\", className)}><p>Hi</p></div>;\n";
        for list in ["const surface = \"rounded-3xl p-8 shadow-xl\";\nconst Page = () => {", "const Page = () => {\n  const surface = cn(\"rounded-3xl p-8 shadow-xl\");"] {
            let p = look("", &format!("{card}{list}\n  return <>{}<Card/></>;\n}};", "<Card className={surface}/>".repeat(4)));
            assert_eq!((p.tokens[BOX].as_str(), p.tokens[ROOM].as_str(), p.shadow.as_ref().map(|(class, _)| class.as_str())), ("--radius-3xl", "2rem", Some("shadow-xl")), "{list}");
        }
        // One in the middle of a page with its width in another text, and one that nothing has.
        let p = look("", "const wrap = \"mx-auto max-w-5xl px-5\";\nconst A = () => <><div className={wrap}/><div className={wrap}/></>;");
        assert_eq!(p.tokens.get(GUTTER).map(String::as_str), Some("1.25rem"));
    }

    #[test]
    fn dialogs_and_menus_share_a_corner() {
        let corner = |dialog: &str, menu: &str| {
            let code = format!("const Modal = () => <div className=\"fixed {dialog} border p-6 shadow-lg\"/>;\nconst MenuContent = () => <ul className=\"absolute {menu} border p-1\"/>;");
            let p = look("", &format!("{code}\nconst Page = () => <><Modal/><Modal/><MenuContent/><MenuContent/></>;"));
            (p.tokens.get(POPUP).cloned().unwrap_or_default(), p.said.get(POPUP).cloned().unwrap_or_default())
        };
        let is = |name: &str, what: &str| (name.to_string(), format!("corners of {what} are {name} (as in your own)"));
        assert_eq!(corner("rounded-xl", "rounded-xl"), is("--radius-xl", "dialogs and menus"));
        assert_eq!((corner("rounded-xl", ""), corner("", "rounded-md")), (is("--radius-xl", "dialogs"), is("--radius-md", "menus")));
        // On a phone it fills the screen.
        assert_eq!(corner("sm:rounded-lg", ""), is("--radius-lg", "dialogs"));
        assert_eq!((corner("rounded-xl", "rounded-md"), corner("rounded-[2rem]", "")), Default::default(), "they do not agree, and a menu would look like an egg");
    }

    #[test]
    fn a_card_can_have_its_room_inside() {
        let room = |card: &str| {
            let p = look("", &format!("const A = () => <main>{}</main>;", card.repeat(3)));
            p.tokens.get(ROOM).cloned().unwrap_or_default()
        };
        assert_eq!(room("<div className=\"rounded-lg border px-5 py-4\"><p>Hi</p></div>"), "1.25rem", "text begins at the side");
        let list = "<section className=\"overflow-hidden rounded-lg border\"><button className=\"px-6\">Go</button><header className=\"border-b px-3 py-2\"/><div className=\"p-4\"/></section>";
        assert_eq!(room(list), "0.75rem", "that of the first thing in it that nobody presses");
        assert_eq!(room("<div className=\"overflow-hidden rounded-lg border\"><div className=\"rounded-md bg-white p-4\"/></div>"), "", "a box in a box");
    }

    #[test]
    fn a_component_between_passes_on_what_a_button_is() {
        let button = "const buttonVariants = cva(\"rounded-lg\", { variants: { variant: { default: \"bg-fern text-white\", outline: \"border\", plum: \"bg-plum text-white\" } } });
const Button = ({ variant = 'default', ...props }) => <button className={buttonVariants({ variant })} {...props}/>;
const Action = ({ variant = 'outline', ...props }) => <Button variant={variant} {...props}/>;\n";
        let of = |page: &str| {
            let plain = if page.contains("<Plain") { "const Plain = (props) => <Button {...props}/>;\n" } else { "" };
            let p = look(THEME, &format!("{button}{plain}const Page = () => <><Button/><Button/>{page}</>;"));
            (p.said[MAIN].clone(), p.rival.map(|both| both.map(|(name, n)| format!("{name} {n}"))))
        };
        let is = |n: usize, rival: Option<[&str; 2]>| (format!("the main button is --color-fern (used {n} times)"), rival.map(|both| both.map(str::to_string)));
        assert_eq!(of(&"<Action/>".repeat(6)), is(2, None), "its own default counts");
        assert_eq!(of(&"<Action variant=\"plum\"/>".repeat(3)), is(2, Some(["--color-fern 2", "--color-plum 3"])));
        assert_eq!(of(&"<Plain/>".repeat(3)), is(5, None));
        assert_eq!(of(&"<Plain variant=\"plum\"/>".repeat(3)), is(2, Some(["--color-fern 2", "--color-plum 3"])), "it takes what it gets");
        assert_eq!(of(&"<Button variant={isOpen ? \"plum\" : \"outline\"}/>".repeat(5)), is(2, None), "nobody knows which one it is");
    }

    #[test]
    fn sections_can_have_small_capitals_above_them() {
        let page = |labels: usize, titles: usize| {
            let [label, title] = ["text-xs font-semibold uppercase", "text-2xl font-bold"].map(|class| format!("<section><h2 className=\"{class}\">A</h2></section>"));
            look("", &format!("const Page = () => <main>{}{}</main>;", label.repeat(labels), title.repeat(titles)))
        };
        let p = page(5, 2);
        let others = p.others.unwrap();
        assert_eq!((others.capitals, others.of, others.size, others.weight, others.uses), (true, "sections", [0.75; 2], Some(600), 5));
        assert_eq!(p.titles.get("title.md"), None, "the two others are not how sections look here");
        let p = page(3, 4);
        assert_eq!((p.others, p.titles["title.md"].size), (None, [1.5; 2]));
    }

    #[test]
    fn most_text_can_be_smaller_than_the_page_says() {
        let small = |css: &str, small: usize, plain: usize| {
            let code = format!("{}{}", "<ul className=\"text-sm\"><li>A</li></ul>".repeat(small), "<p>Hi</p>".repeat(plain));
            look(css, &format!("const A = () => <main>{code}</main>;")).small
        };
        assert_eq!((small("", 12, 3), small("", 12, 8), small("", 6, 0)), (Some(0.875), None, None));
        assert_eq!(small("body { font-size: 15px; }", 12, 3), None, "the page says it");
    }

    #[test]
    fn a_field_in_the_dark_can_let_something_through() {
        let css = ":root { --page: #fff; --ink: #111; --night: #222; } .dark { --page: #111; --ink: #eee; }\n@theme inline { --color-page: var(--page); --color-ink: var(--ink); --color-night: var(--night); }
body { background: var(--page); color: var(--ink); }";
        let field = |clear: usize, solid: usize| {
            let code = [("dark:bg-night/30", clear), ("dark:bg-night", solid)].map(|(dark, n)| format!("<input className=\"h-9 border bg-white {dark}\"/>").repeat(n)).concat();
            both(css, &format!("const A = () => <>{code}</>;")).1.tokens.get(FIELD).cloned()
        };
        assert_eq!((field(1, 4).as_deref(), field(4, 2)), (Some("--color-night"), None), "most of them have no colour of their own");
    }

    #[test]
    fn buttons_in_capitals_and_the_size_of_text_are_noticed() {
        let capitals = |css: &str, class: &str| look(&format!("{THEME}{css}"), &format!("const A = () => <>{}</>;", format!("<button className=\"bg-fern px-4 text-white {class}\">Go</button>").repeat(3))).capitals;
        assert_eq!((capitals("", ""), capitals("", "uppercase").as_deref()), (None, Some("")));
        assert_eq!(capitals("", "uppercase tracking-[0.12em]").as_deref(), Some("0.12em"));
        assert_eq!(capitals("button { text-transform: uppercase; letter-spacing: 0.1em; }", "").as_deref(), Some("0.1em"));
        let text = |css: &str, code: &str| look(css, code).text;
        assert_eq!((text("body { font-size: 13px; }", ""), text("body { color: red; }", "")), (Some(0.8125), None));
        assert_eq!(text("", "const App = () => <body className=\"text-[17px]\"><main/></body>;"), Some(1.0625));
        assert_eq!(text("", "const App = () => <p className=\"text-[17px]\">Hi</p>;"), None, "that is one text");
    }

    #[test]
    fn fields_have_a_height_and_a_corner_of_their_own() {
        let field = |code: &str| look("", &format!("const A = () => <>{code}</>;")).field.map(Option::unwrap_or_default);
        let one = "<input className=\"h-12 rounded-xl border px-3\"/>";
        for (code, want) in [
            (one.repeat(3), ["3rem", "--radius-xl"]), (format!("{}<select className=\"h-12 rounded-xl\"/>", one.repeat(2)), ["3rem", "--radius-xl"]),
            // One of several lines is higher, and what has a box or a dot to press is something else.
            (format!("{}{}", one.repeat(2), "<textarea className=\"h-32 rounded-xl\"/>".repeat(9)), ["3rem", "--radius-xl"]),
            ("<input type=\"checkbox\" className=\"h-12 rounded-xl\"/><input type=\"radio\" className=\"h-12 rounded-xl\"/>".repeat(3), ["", ""]),
            // Space around the text gives a height as well, and one inside a line of text says nothing.
            ("<input className=\"border px-3 py-2 text-base\"/>".repeat(3), ["2.625rem", ""]), ("<input className=\"h-5\"/>".repeat(3), ["", ""]),
            ([one, "<input className=\"h-9\"/>"].concat().repeat(3), ["", ""]),
            // Larger text on a phone, so that it does not zoom in.
            ("<input className=\"border py-2 text-base sm:text-sm\"/>".repeat(3), ["2.375rem", ""]), ("<input className=\"h-11 md:h-9\"/>".repeat(3), ["2.25rem", ""]),
        ] {
            assert_eq!(field(&code), want, "{code}");
        }
        // Nobody says anything about most of these. A component says it for all of its uses, whatever those add.
        assert_eq!(field(&(one.repeat(2) + &"<input className=\"bg-white\"/>".repeat(3))), ["", ""]);
        let input = "const Input = ({ className }) => <input className={cn(\"h-12 rounded-xl border\", className)}/>;";
        let uses = "<Input className=\"bg-white\"/>".repeat(3);
        assert_eq!(look("", &format!("{input}\nconst A = () => <>{uses}</>;")).field, [Some("3rem".into()), Some("--radius-xl".into())]);
        // The classes can be somewhere else.
        let shared = |on: &str| look("", &format!("const control = \"h-10 rounded-lg border\";\nconst A = () => <><{on} className={{control}}/><{on} className={{control}}/></>;")).field;
        assert_eq!((shared("input"), shared("div")), ([Some("2.5rem".into()), Some("--radius-lg".into())], [None, None]));
    }

    #[test]
    fn two_filled_buttons_are_both_named_when_the_other_one_is_used_more() {
        let button = "const buttonVariants = cva(\"rounded-lg\", { variants: { variant: { default: \"bg-fern text-white\", plum: \"bg-plum text-white\", destructive: \"bg-red-600 text-white\" } } });
const Button = ({ variant = 'default' }) => <button className={buttonVariants({ variant })}/>;\n";
        let rival = |usual: usize, kind: &str, n: usize| {
            let page = format!("const Page = () => <>{}{}</>;", "<Button/>".repeat(usual), format!("<Button variant=\"{kind}\"/>").repeat(n));
            let p = look(THEME, &format!("{button}{page}"));
            assert_eq!(p.tokens[MAIN], "--color-fern");
            p.rival.map(|both| both.map(|(name, n)| format!("{name} {n}")))
        };
        assert_eq!(rival(2, "plum", 3), Some(["--color-fern 2".into(), "--color-plum 3".into()]));
        assert_eq!((rival(3, "plum", 3), rival(2, "destructive", 5)), (None, None), "one that takes something away is no main action");
        let elsewhere = format!("{button}const Page = () => <><Button/><Button/>{}</>;", "<button className=\"bg-plum text-white\">x</button>".repeat(3));
        assert_eq!(look(THEME, &elsewhere).rival, None, "that is not a button of the same component");
    }

    #[test]
    fn a_card_that_nothing_uses_says_nothing_about_the_others() {
        let page = "export default function App() { return <main><div className=\"rounded-3xl border p-6\"><h3>A</h3></div></main>; }";
        let card = "export function Card(props) { return <div className=\"rounded-sm border p-6\" {...props}/>; }";
        let corner = |code: &[(&str, &str)]| {
            let theme = Shown { is_dark: false, color: &|_: &str| None };
            find(&parts_of("", code, ""), &[theme])[0].tokens.get(BOX).cloned()
        };
        assert_eq!(corner(&[("app.tsx", page), ("card.tsx", card)]).as_deref(), Some("--radius-3xl"));
        assert_eq!(corner(&[("card.tsx", card)]).as_deref(), Some("--radius-sm"), "there is no other one");
        let uses = page.replace("<main>", "<main><Card/>");
        assert_eq!(corner(&[("app.tsx", &format!("import {{ Card }} from \"./card\";\n{uses}")), ("card.tsx", card)]).as_deref(), Some("--radius-sm"));
    }

    #[test]
    fn dialogs_a_sidebar_titles_and_selected_text_can_have_their_own_colour() {
        let drawn = |css: &str, code: &str| look(&format!("{THEME}{css}"), code).drawn;
        let own = |name: &str, class: &str| Some((Some(name.to_string()), class.to_string()));
        let twice = |name: &str| format!("const Page = () => <><{name}/><{name}/></>;");
        for (code, name) in [
            ("const DialogContent = () => <Popup className=\"fixed rounded-xl bg-line p-6\"/>;", "DialogContent"), ("const A = () => <dialog className=\"bg-line p-6\"/>;", "A"),
            ("const Modal = () => <div className=\"fixed inset-0\"><div className=\"bg-line p-6 shadow-xl\"><p className=\"bg-moss shadow\"/></div></div>;", "Modal"),
        ] {
            let p = look(THEME, &format!("{code}\n{}", twice(name)));
            assert_eq!((p.drawn.get(OVERLAY).cloned(), p.tokens[OVERLAY].as_str()), (own("--color-line", "bg-line"), "--color-line"), "{code}");
            // New ones have the text of the page, and nobody could read it here.
            let p = look(THEME, &format!("{}\n{}", code.replace("bg-line", "bg-ink text-white"), twice(name)));
            assert_eq!((p.drawn.get(OVERLAY).cloned(), p.tokens.get(OVERLAY)), (own("--color-ink", "bg-ink"), None), "{code}");
        }
        // What covers the page behind it, and a button that opens it, are no dialogs.
        for (code, name) in [
            ("const DialogOverlay = () => <div className=\"fixed inset-0 bg-moss\"/>;", "DialogOverlay"),
            ("const DialogTrigger = () => <button className=\"bg-moss shadow\"/>;", "DialogTrigger"),
        ] {
            assert_eq!(drawn("", &format!("{code}\n{}", twice(name))).get(OVERLAY), None, "{code}");
        }
        let rule = "nav.night { background: var(--color-ink); }\n.night { background: var(--color-ink); }";
        for (css, code, class) in [
            ("", "const AppSidebar = () => <div className=\"w-60 bg-ink text-white dark:bg-fern\"/>;", "bg-ink dark:bg-fern"),
            ("", "const Shell = () => <aside className=\"h-screen bg-ink\"/>;", "bg-ink"), (rule, "const SideNav = () => <div className=\"night w-60\"/>;", ".night"),
        ] {
            assert_eq!(drawn(css, code).get(SIDE).cloned(), own("--color-ink", class), "{code}");
        }
        assert_eq!(drawn("", "const Shell = () => <aside className=\"bg-ink p-4\"/>;").get(SIDE), None, "a box beside a text");
        let titles = |css: &str, plum: usize, plain: usize| {
            let code = format!("{}{}", "<h2 className=\"text-lg text-plum\">A</h2>".repeat(plum), "<h2 className=\"text-lg\">B</h2>".repeat(plain));
            drawn(css, &format!("const Page = () => <main>{code}</main>;")).get(TEXT).cloned()
        };
        assert_eq!((titles("", 3, 2), titles("", 2, 2)), (own("--color-plum", "text-plum"), None), "the others have the colour of the text");
        assert_eq!(titles("", 1, 0), None, "one can be on a picture");
        assert_eq!(titles("h2 { color: var(--color-moss); }", 3, 2), None, "new ones get that colour too");
        // One colour goes into the token, and a sum of several has no name.
        let p = look(&format!("{THEME}::selection {{ background: var(--color-plum); color: #fff; }}"), "");
        assert_eq!([SELECTED, SELECTED_TEXT].map(|path| p.tokens[path].as_str()), ["--color-plum", "white"]);
        let mixed = "::selection { background: color-mix(in oklch, var(--color-plum) 30%, transparent); }";
        assert_eq!(drawn(mixed, "").get(SELECTED).cloned(), Some((None, "::selection".to_string())));
    }

    #[test]
    fn a_font_that_is_written_out_is_in_two_places_from_now_on() {
        let said = |css: &str, path: &str| look(&format!("{THEME}{css}"), "").said[path].clone();
        let twice = "and it is still written out there, so change it in both places)";
        assert_eq!(said(".font-heading { font-family: \"Crimson Pro\", serif; }", HEADING), format!("headings have Crimson Pro (as in .font-heading, {twice}"));
        assert_eq!(said("h1, h2, h3 { font-family: \"Crimson Pro\", serif; }", HEADING), format!("headings have Crimson Pro (as in h1, {twice}"));
        assert_eq!(look("h1 { font-family: inherit; }", "").tokens.get(HEADING), None, "that is the font of the text");
        assert_eq!(said("body { font-family: Nunito, serif; }", BODY), format!("text has Nunito (as on the page, {twice}"));
        assert_eq!(said(".font-heading { font-family: var(--font-display); }", HEADING), "headings have --font-display (as in .font-heading)");
        assert_eq!(said("body { font-family: var(--font-display); }", BODY), "text has --font-display (as on the page)");
        assert_eq!(said("body { font-family: Nunito, var(--font-geist); }", BODY), "text has Nunito (as on the page)", "new text has the font of the page");
    }

    #[test]
    fn nothing_is_made_up() {
        let p = look(THEME, "const A = () => <p className=\"text-plum border-line bg-lime\">x</p>;");
        assert_eq!((tokens(&p), p.brand.as_deref(), p.weight, p.pill), (vec![], None, None, false), "a colour on one label is not that of the app");
        assert_eq!(look("", ""), Purposes::default());
    }
}
