//! The rules. Each works on plain facts, never on the syntax tree.

mod class_names;
mod colors;
mod context;
mod elements;
mod exceptions;
mod focus;
mod palette;
mod sizes;
#[cfg(test)]
mod tests;

pub(crate) use class_names::physical;
pub use colors::raw_color;
pub use context::{Context, Files};
pub use palette::{is_palette, palette_names, palette_of, palette_variables};

use self::colors::Shade;
use self::context::Sizes;
use self::elements::is_on;
use self::exceptions::allows;
use crate::class::{Class, classes};
use crate::component;
use crate::finding::{By, Contrast, Finding, Fix, Level, RENDERED, RULES, Status};
use crate::source::{Comment, Element, Facts, Place, Text};
use std::collections::{BTreeSet, HashMap};
use trueline_contracts::words::suggest;
use trueline_tokens::css::Mode;

pub fn unseen_note(mode: &str) -> String {
    format!(" Nothing in this app turns on {mode} mode, so this is only a warning.")
}

/// Whether `dark:` counts. On a page that starts dark it does in every theme but the light one, whatever their names.
fn is_dark(mode: &Mode) -> bool {
    mode.is_dark() || mode.name.ends_with("dark")
}

pub const BORDER_NOTE: &str = " Only required when the border is all that shows where the field is.";

/// Attributes with words that people read or hear.
fn is_for_people(attribute: &str) -> bool {
    let name = attribute.to_ascii_lowercase();
    let ends = ["label", "title", "placeholder", "description", "tooltip", "message", "hint", "caption", "heading"];
    // `classNameTitle` holds classes.
    name == "alt" || name.starts_with("aria-") || ends.iter().any(|end| name.ends_with(end)) && !name.contains("class")
}

/// Whether an expression goes on in front of a class or behind it, as in `bg-${color}-500`.
fn glued(text: &Text, c: &Class<'_>) -> (bool, bool) {
    (text.open_start && c.start == 0, text.open_end && c.start + c.full.len() == text.text.len())
}

pub(crate) struct Draft {
    pub rule: &'static str,
    pub level: Level,
    pub start: usize,
    pub found: String,
    pub message: String,
    pub wcag: Option<&'static str>,
    pub fix: Option<Fix>,
    pub ratio: Option<f64>,
}

/// Someone has to look first at whether the new text does the same there.
fn leave_to_agent(drafts: &mut [Draft]) {
    drafts.iter_mut().filter_map(|d| d.fix.as_mut()).filter(|f| f.by == By::Trueline).for_each(|f| f.by = By::Agent);
}

struct Report<'a> {
    file: &'a str,
    context: &'a Context,
    facts: &'a Facts,
    /// Those of every prefix that was needed. A theme can have a thousand names, and a file as many sizes.
    sizes: HashMap<String, Sizes>,
    /// The strong colours of the app, when something needed them.
    shades: Option<Vec<Shade>>,
    out: Vec<Draft>,
}

/// Default variables that Tailwind 4 itself provides.
pub(crate) fn is_provided(name: &str, tailwind: u32, variables: &BTreeSet<String>) -> bool {
    const RUNTIME: [&str; 16] = [
        "--radix-", "--tw-", "--reach-", "--headlessui-", "--rdp-", "--toast-", "--anchor-", "--available-",
        "--transform-origin", "--positioner-", "--popup-", "--active-tab-", "--accordion-panel-",
        "--collapsible-panel-", "--drawer-", "--cell-size",
    ];
    RUNTIME.iter().any(|p| name.starts_with(p)) || is_guess(name, tailwind, variables)
}

/// Whether a variable can be one of Tailwind 4 and nobody can tell, because Tailwind is not installed.
pub(crate) fn is_guess(name: &str, tailwind: u32, variables: &BTreeSet<String>) -> bool {
    const TAILWIND: [&str; 17] = [
        "--color-", "--spacing", "--text-", "--font-", "--radius-", "--breakpoint-", "--container-", "--ease-",
        "--shadow-", "--animate-", "--blur-", "--leading-", "--tracking-", "--perspective-", "--aspect-",
        "--default-", "--drop-shadow-",
    ];
    // With Tailwind installed its theme was read, and every name in it is known.
    tailwind >= 4 && !variables.contains("--color-red-500") && !variables.contains(name) && TAILWIND.iter().any(|p| name.starts_with(p))
}

impl Report<'_> {
    fn add(&mut self, rule: &'static str, level: Level, start: usize, found: impl Into<String>, message: impl Into<String>) -> &mut Draft {
        self.out.push(Draft { rule, level, start, found: found.into(), message: message.into(), wcag: None, fix: None, ratio: None });
        self.out.last_mut().expect("just added")
    }

    fn has_utility(&self, name: &str) -> bool {
        (self.context.has_color(name) || self.context.theme.defines(&format!("--{name}"))) && self.context.has(&format!("bg-{name}"))
    }

    fn class_rules(&mut self, text: &Text) {
        let before = self.out.len();
        for c in classes(&text.text) {
            let (glued_start, glued_end) = glued(text, &c);
            if glued_start || glued_end {
                self.dynamic_class(text, &c, glued_end);
                continue;
            }
            let at = text.start + c.start;
            self.palette(text, &c, at);
            self.arbitrary(&c, at);
            self.direction(text, &c, at);
            self.text_size(text, &c, at);
            self.thin_text(text, &c, at);
            if text.place == Place::Class {
                self.existence(&c, at);
            }
        }
        // Code can do something else with a text that only looks like a list of classes. And a part of the theme that was not
        // read can give a class another value.
        if text.place != Place::Class || self.context.is_part {
            leave_to_agent(&mut self.out[before..]);
        }
    }

    /// The element and everything around it.
    fn around(&self, i: usize) -> impl Iterator<Item = &Element> {
        std::iter::once(&self.facts.elements[i]).chain(self.facts.ancestors(i))
    }

    /// Screen readers skip it, together with everything around it that is hidden.
    fn is_hidden(&self, i: usize) -> bool {
        self.around(i).any(|e| is_on(e, "aria-hidden"))
    }

    /// A control that is always off, or something in one. WCAG asks for no contrast there.
    fn is_always_off(&self, i: usize) -> bool {
        const CONTROLS: [&str; 7] = ["button", "fieldset", "input", "optgroup", "option", "select", "textarea"];
        let is_control = |e: &Element| !e.is_native() || CONTROLS.contains(&e.name.as_str());
        self.around(i).any(|e| is_on(e, "aria-disabled") || is_control(e) && is_on(e, "disabled"))
    }

    /// Of a colour in a mask only the opacity or the lightness counts, so nobody sees it.
    fn is_in_mask(&self, text: &Text) -> bool {
        // Not `maskColor`, which is a colour that some components show.
        let is_mask = |key: &str| ["mask", "maskimage", "mask-image"].iter().any(|end| key.to_ascii_lowercase().ends_with(end));
        match &text.place {
            Place::Style(key) | Place::Property(key) if is_mask(key) => true,
            _ => text.element.is_some_and(|i| self.around(i).any(|e| matches!(e.name.as_str(), "mask" | "clipPath"))),
        }
    }
}

/// Where a class starts in the file, and the class.
type Placed<'a> = (usize, Class<'a>);

/// Another class with everything around it: `hover:!-mt-[1rem]` with `mt-4` gives `hover:!-mt-4`.
fn rewrite(c: &Class<'_>, class: &str) -> String {
    let at = c.base.as_ptr() as usize - c.full.as_ptr() as usize;
    format!("{}{class}{}", &c.full[..at], &c.full[at + c.base.len()..])
}

/// The same with the opposite sign: `mt-[-1rem]` with `mt-4` gives `-mt-4`.
fn negate(c: &Class<'_>, class: &str) -> String {
    let at = c.base.as_ptr() as usize - c.full.as_ptr() as usize;
    match c.full[..at].strip_suffix('-') {
        Some(before) => format!("{before}{class}{}", &c.full[at + c.base.len()..]),
        None => rewrite(c, &format!("-{class}")),
    }
}

struct Lines(Vec<usize>);

impl Lines {
    fn new(src: &str) -> Self {
        Self(std::iter::once(0).chain(src.match_indices('\n').map(|(i, _)| i + 1)).collect())
    }

    fn at(&self, offset: usize) -> (usize, usize) {
        let line = self.0.partition_point(|s| *s <= offset);
        (line, offset - self.0[line - 1] + 1)
    }
}

pub fn position(src: &str, offset: usize) -> (usize, usize) {
    Lines::new(src).at(offset)
}

#[derive(Debug, Default)]
pub struct FileResult {
    pub findings: Vec<Finding>,
    /// Findings covered by a written exception.
    pub excepted: Vec<Finding>,
}

pub fn check_file(file: &str, src: &str, facts: &Facts, context: &Context) -> FileResult {
    check_with(file, src, facts, context, Vec::new())
}

/// `extra` holds what other rules found in this file. Exceptions in the code apply to it too.
pub(crate) fn check_with(file: &str, src: &str, facts: &Facts, context: &Context, extra: Vec<Draft>) -> FileResult {
    let mut r = Report { file, context, facts, sizes: HashMap::new(), shades: None, out: Vec::new() };
    let illustrations = r.illustrations();
    // What stands on the page is no list of classes, however much it looks like one.
    let is_shown = |attribute: &Option<String>| attribute.as_deref().is_none_or(is_for_people);
    let shown: BTreeSet<usize> = facts.wording.iter().filter(|w| is_shown(&w.attribute)).map(|w| w.start).collect();
    for text in &facts.texts {
        if !shown.contains(&text.start) && context.is_class_list(text) {
            r.class_rules(text);
            r.class_contrast(text);
        }
        r.raw_values(text, &illustrations);
    }
    r.leave_ties();
    r.element_rules();
    r.combined_rules();
    let mut drafts = r.out;
    drafts.extend(extra);
    if let Some(design) = &context.design
        && let Some(component) = design.components.get(file)
    {
        drafts.extend(component::compare(component, design, facts));
    }
    if facts.is_without_stylesheet() {
        // Its classes come from another theme, such as the one in `<Tailwind config={…}>` of an email.
        let is_name = |d: &Draft| matches!(d.rule, "unknown-token" | "private-token") && !d.found.starts_with("--");
        // `ms-4` does nothing in a picture and in some mail programs, and `ml-4` does.
        let is_value = |d: &Draft| d.rule.starts_with("raw-") || matches!(d.rule, "palette-class" | "small-text" | "text-size" | "physical-direction");
        drafts.retain(|d| !is_value(d) && !is_name(d));
    }
    if facts.is_drawing() {
        drafts.retain(|d| d.rule != "image-alt");
    }

    settle(file, src, &facts.comments, drafts)
}

/// Gives every finding its place, and sets those with a written exception apart.
pub(crate) fn settle(file: &str, src: &str, comments: &[Comment], mut drafts: Vec<Draft>) -> FileResult {
    let lines = Lines::new(src);
    let allows = allows(src, comments, &lines);
    let mut out = FileResult::default();
    let known: Vec<&str> = RULES.into_iter().chain(RENDERED).collect();
    for a in &allows {
        let wrong = a.rules.iter().find(|r| !known.contains(&r.as_str()));
        let message = match wrong {
            _ if !a.reason || a.rules.is_empty() => "An exception needs a rule and a reason: `trueline-allow raw-size: matches the printed ticket`.".into(),
            Some(wrong) => format!("There is no rule called `{wrong}`, so this exception does nothing. {}", suggest(wrong, &known)),
            None => continue,
        };
        drafts.push(Draft {
            rule: "exception-reason",
            level: Level::Block,
            start: a.start,
            found: "trueline-allow".into(),
            message,
            wcag: None,
            fix: Fix::by(By::Agent),
            ratio: None,
        });
    }
    for d in drafts {
        let (line, column) = lines.at(d.start);
        let finding = Finding {
            rule: d.rule,
            level: d.level,
            status: Status::New,
            file: file.to_string(),
            line,
            column,
            found: d.found,
            message: d.message,
            wcag: d.wcag,
            fix: d.fix,
            contrast: d.ratio.and_then(Contrast::of),
        };
        let allowed = allows.iter().any(|a| {
            a.reason && (a.line == line || a.applies_to == line) && a.rules.iter().any(|r| r == d.rule)
        });
        if allowed { out.excepted.push(finding) } else { out.findings.push(finding) }
    }
    out.findings.sort_by(|a, b| (a.line, a.column, a.rule).cmp(&(b.line, b.column, b.rule)));
    out
}
