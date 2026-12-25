//! Whether people see where they are when they use a keyboard.

use super::sizes::absolute;
use super::{Placed, Report};
use crate::class::{Class, classes};
use crate::finding::{By, Fix, Level};
use crate::source::{AttrValue, Element, Place};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The other element that a variant asks for its state, and that state: `group`, `row` and `focus` for `group-focus/row`.
fn asked(variant: &str) -> Option<(&str, Option<&str>, &str)> {
    let (mark, state) = variant.split_once('-').filter(|(mark, _)| matches!(*mark, "group" | "peer" | "in"))?;
    let (state, name) = state.rsplit_once('/').filter(|(_, name)| !name.contains(']')).map_or((state, None), |(s, n)| (s, Some(n)));
    Some((mark, name, state))
}

fn is_focus(state: &str) -> bool {
    state.contains("focus") || state.contains("highlighted")
}

/// Whether a class gives something to see when an element has focus: this one, or another that the class asks for.
fn is_for_focus(c: &Class<'_>) -> bool {
    let is_nothing = matches!(c.base, "outline-hidden" | "outline-0" | "ring-0" | "ring-offset-0")
        || ["-none", "-transparent"].iter().any(|end| c.base.ends_with(end)) || c.base.starts_with("outline-offset-");
    c.has_variant(is_focus) && !is_nothing
        && ["ring", "border", "outline", "bg-", "shadow", "underline", "text-", "scale", "decoration", "opacity"].iter().any(|p| c.base.starts_with(p))
}

/// Whether `outline-none` on the same element keeps this outline away. It leaves one without a style in Tailwind 4, and a transparent
/// one in Tailwind 3, so there only a class for exactly that brings it back.
fn is_kept_away(c: &Class<'_>, all: &[Class<'_>], tailwind: u32) -> bool {
    let is_style = matches!(c.base, "outline-solid" | "outline-dashed" | "outline-dotted" | "outline-double");
    let is_color = || c.color_name().is_some_and(|(_, name)| !is_style && !name.starts_with(|c: char| c.is_ascii_digit()))
        || c.arbitrary().is_some_and(|(_, value)| absolute(&value).is_none());
    let is_back = if tailwind >= 4 { is_style } else { is_color() };
    let holds = |none: &Class<'_>| none.variants.iter().all(|v| c.variants.contains(v) || is_focus(v) && !v.contains("not-"));
    c.base.starts_with("outline") && !is_back && all.iter().any(|none| matches!(none.base, "outline-none" | "outline-hidden") && holds(none))
}

/// The elements whose focus another one shows, as in `<a class="group outline-none"><span class="group-focus-visible:ring-2">`.
#[derive(Default)]
pub(super) struct Shown {
    own: BTreeSet<usize>,
    /// Here also the focus of everything inside, as with `group-focus-within:`.
    within: BTreeSet<usize>,
}

/// `e => e.stopPropagation()` only shields a parent and does nothing for the user.
pub(super) fn only_stops_events(code: &str) -> bool {
    let body: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let Some((_, body)) = body.split_once("=>") else { return false };
    let body = body.trim_matches(['{', '}', ';']);
    !body.is_empty()
        && body.split(';').all(|s| s.ends_with(".stopPropagation()") || s.ends_with(".preventDefault()"))
}

impl Report<'_> {
    pub(super) fn focus(&mut self, i: usize, e: &Element, own: &[Class<'_>], all: &HashMap<usize, Vec<Class<'_>>>, shown: &Shown) {
        let removes = |c: &&Class<'_>| {
            let outline = matches!(c.base, "outline-none" | "outline-hidden" | "outline-0");
            let ring = matches!(c.base, "ring-0" | "ring-transparent") && c.has_variant(is_focus);
            if e.is_native() { outline } else { ring }
        };
        if !matches!(e.name.as_str(), "button" | "a" | "input" | "textarea" | "select" | "Button" | "Input" | "Textarea" | "Link") {
            return;
        }
        if matches!(&e.attr("tabIndex").map(|a| &a.value), Some(AttrValue::Number(n)) if *n < 0.0) || matches!(e.text("type"), Some("hidden")) {
            return;
        }
        let Some(cause) = own.iter().find(removes) else { return };
        // The global style survives, unless this element removes its shadow as well.
        if self.context.global_focus && !own.iter().any(|c| c.base == "shadow-none") {
            return;
        }
        // Keyboard focus tracked in code, such as `focused ? "bg-…" : ""`.
        if matches!(&e.attr("className").map(|a| &a.value), Some(AttrValue::Code(c)) if c.contains("ocused")) {
            return;
        }
        let tailwind = self.context.tailwind;
        let shows = |all: &[Class<'_>]| all.iter().any(|c| is_for_focus(c) && !is_kept_away(c, all, tailwind));
        if shows(own) || shown.own.contains(&i) || shown.within.contains(&i) {
            return;
        }
        // A wrapper often draws the ring with `focus-within`.
        let mut at = self.facts.elements[i].parent;
        while let Some(p) = at {
            if all.get(&p).is_some_and(|all| shows(all)) || shown.within.contains(&p) {
                return;
            }
            at = self.facts.elements[p].parent;
        }
        let start = self
            .facts
            .texts
            .iter()
            .find(|t| t.element == Some(i) && t.text.contains(cause.full))
            .map_or(e.start, |t| t.start + t.text.find(cause.full).unwrap_or(0));
        // WCAG accepts the blinking caret of a text field as a focus indicator.
        let typed = matches!(e.name.as_str(), "textarea" | "Textarea" | "Input")
            || e.name == "input" && !matches!(e.text("type"), Some("checkbox" | "radio" | "range" | "file" | "color" | "submit" | "button"));
        let (level, message) = if typed {
            (Level::Warn, "Only the text cursor shows focus.")
        } else {
            (Level::Block, "Hides the focus outline and shows nothing in its place.")
        };
        let advice = match own.iter().find(|c| is_for_focus(c)) {
            Some(c) if tailwind >= 4 => format!("Next to `{}`, `{}` also needs a style: add `focus-visible:outline-solid`.", cause.full, c.full),
            Some(c) => format!("Next to `{}`, `{}` also needs a colour.", cause.full, c.full),
            None => "Add a `focus-visible:` style.".to_string(),
        };
        let d = self.add("focus-removed", level, start, cause.full, format!("{message} {advice}"));
        (d.wcag, d.fix) = (Some("2.4.7 AA"), Fix::by(By::Agent));
    }

    pub(super) fn shown_elsewhere(&self, all: &HashMap<usize, Vec<Class<'_>>>) -> Shown {
        let (elements, tailwind) = (&self.facts.elements, self.context.tailwind);
        let classes = |i: usize| all.get(&i).map_or(&[][..], Vec::as_slice);
        let marks = |i: usize, base: &'static str| classes(i).iter().filter(move |c| c.base == base && c.variants.is_empty()).map(|c| c.modifier);
        let is_within = |state: &str| state.contains("focus-within") || state.starts_with("has-");
        let mut out = Shown::default();
        // A component can know that something in it has focus.
        let mut add = |p: usize, is_within: bool| if is_within || !elements[p].is_native() { out.within.insert(p) } else { out.own.insert(p) };
        // What asks for a `peer` stands behind it, so this goes from the end to the start.
        let mut behind: HashMap<(Option<usize>, Option<&str>), bool> = HashMap::new();
        for (i, e) in elements.iter().enumerate().rev() {
            for is_within in marks(i, "peer").filter_map(|name| behind.get(&(e.parent, name))) {
                add(i, *is_within);
            }
            let around = || std::iter::successors(e.parent, |p| elements[*p].parent);
            let variants = classes(i).iter().filter(|c| is_for_focus(c) && !is_kept_away(c, classes(i), tailwind)).flat_map(|c| &c.variants);
            for (mark, name, state) in variants.filter_map(|v| asked(v)).filter(|(_, _, state)| is_focus(state)) {
                match mark {
                    "peer" => *behind.entry((e.parent, name)).or_default() |= is_within(state),
                    "group" => around().filter(|p| marks(*p, "group").any(|own| own == name)).for_each(|p| _ = add(p, is_within(state))),
                    // `in-focus-visible:` needs no mark on the element around it.
                    _ => around().for_each(|p| _ = add(p, false)),
                }
            }
        }
        out
    }

    /// What only shows when all classes of an element are known. A `cva` has no element, so each of its texts stands on its own.
    pub(super) fn combined_rules(&mut self) {
        let facts = self.facts;
        let mut groups: BTreeMap<(Option<usize>, usize), Vec<Placed<'_>>> = BTreeMap::new();
        for t in facts.texts.iter().filter(|t| t.place == Place::Class) {
            let own = if t.element.is_some() { 0 } else { t.start };
            groups.entry((t.element, own)).or_default().extend(classes(&t.text).map(|c| (t.start + c.start, c)));
        }
        for all in groups.values() {
            self.out_of_reach(all);
            self.focus_of_a_mistake(all);
        }
    }

    /// A dialog in the middle of the screen grows at both ends, and the page behind it does not scroll.
    fn out_of_reach(&mut self, all: &[Placed<'_>]) {
        let one_of = |names: &[&str]| all.iter().find(|(_, c)| names.contains(&c.full));
        let starts = |parts: &[&str]| all.iter().any(|(_, c)| parts.iter().any(|p| c.base.starts_with(p)));
        let Some((at, top)) = one_of(&["top-1/2", "top-[50%]"]) else { return };
        let centred = one_of(&["-translate-y-1/2", "translate-y-[-50%]", "-translate-y-[50%]", "-translate-1/2"]).is_some();
        // Something small, such as a sign that the page loads, has no width of its own.
        let is_wide = starts(&["w-full", "max-w-", "min-w-", "w-["]);
        let is_limited = starts(&["max-h-", "h-", "size-", "overflow-y-", "overflow-auto", "overflow-scroll"]);
        if one_of(&["fixed"]).is_none() || !centred || !is_wide || is_limited {
            return;
        }
        let message = "When this is taller than the screen, its top and bottom cannot be reached, for example at 400% zoom. Add `max-h-dvh overflow-y-auto`.";
        let d = self.add("reflow", Level::Warn, *at, format!("fixed {}", top.full), message);
        (d.wcag, d.fix) = (Some("1.4.10 AA"), Fix::by(By::Agent));
    }

    /// Tailwind puts `aria-invalid:` after `focus-visible:`, so a field with a mistake can look the same with and without focus.
    fn focus_of_a_mistake(&mut self, all: &[Placed<'_>]) {
        #[derive(PartialEq, Eq, PartialOrd, Ord)]
        enum Shows {
            RingWidth,
            RingColor,
            Border,
            Other,
        }
        let shows = |c: &Class<'_>| {
            let b = c.base;
            let is_size = |rest: &str| rest.is_empty() || rest.starts_with(|c: char| c.is_ascii_digit()) || rest.starts_with('[') && absolute(rest.trim_matches(['[', ']'])).is_some();
            match b.strip_prefix("ring") {
                _ if matches!(b, "outline-none" | "outline-hidden" | "outline-0" | "ring-inset") || b.starts_with("ring-offset") => None,
                Some(rest) if is_size(rest.trim_start_matches('-')) => Some(Shows::RingWidth),
                Some(_) => Some(Shows::RingColor),
                None if b.starts_with("border") => Some(Shows::Border),
                None => ["outline", "bg-", "shadow", "underline", "text-", "scale", "decoration", "opacity"].iter().any(|p| b.starts_with(p)).then_some(Shows::Other),
            }
        };
        let is_wrong = |c: &Class<'_>| c.has_variant(|v| matches!(v, "aria-invalid" | "aria-[invalid=true]"));
        let has_focus = |c: &Class<'_>| c.has_variant(|v| matches!(v, "focus" | "focus-visible"));
        let set: BTreeSet<Shows> = all.iter().filter(|(_, c)| is_wrong(c) && c.variants.len() == 1).filter_map(|(_, c)| shows(c)).collect();
        let Some((at, ring)) = all.iter().find(|(_, c)| is_wrong(c) && c.variants.len() == 1 && shows(c) == Some(Shows::RingWidth)) else { return };
        let focus: Vec<Shows> = all.iter().filter(|(_, c)| has_focus(c)).filter_map(|(_, c)| shows(c)).collect();
        let both = all.iter().any(|(_, c)| has_focus(c) && is_wrong(c));
        if focus.is_empty() || both || focus.iter().any(|f| !set.contains(f)) {
            return;
        }
        let message = "With a mistake in it, this looks the same with and without keyboard focus, because `aria-invalid:` wins from `focus-visible:`. Add a class for both, such as `aria-invalid:focus-visible:ring-ring`.";
        let d = self.add("focus-removed", Level::Warn, *at, ring.full, message);
        (d.wcag, d.fix) = (Some("2.4.7 AA"), Fix::by(By::Agent));
    }
}
