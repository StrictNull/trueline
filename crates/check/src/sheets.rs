//! What is wrong in a stylesheet itself: lines that do something else than they say.

use crate::finding::{By, Fix, Level};
use crate::rules::{Draft, FileResult, settle};
use crate::source::Comment;
use std::collections::BTreeSet;
use std::ops::Range;
use trueline_tokens::Color;
use trueline_tokens::cascade::{Case, Fact};
use trueline_tokens::css::{self, Declaration, Mode, Theme, declarations, properties};

/// The end of what is said about a line that a token wins from.
pub const IDLE: &str = "does nothing. Take it out, or change the token.";

/// Written in another way, but the same to a browser.
fn same(a: &str, b: &str) -> bool {
    let plain = |v: &str| v.split_whitespace().collect::<String>().replace(['"', '\''], "").to_lowercase();
    let color = |v: &str| Color::parse_css(v).map(|c| (c.hex(), (c.alpha * 1000.0).round()));
    plain(a) == plain(b) || color(a).is_some_and(|c| color(b) == Some(c))
}

fn comments(css: &str) -> Vec<Comment> {
    let text = |place: &Range<usize>| css[place.start + 2..place.end].trim_end_matches("*/").to_string();
    css::comments(css).into_iter().map(|place| Comment { text: text(&place), start: place.start, end: place.end }).collect()
}

/// What Trueline wrote, next to everything that the browser gets.
pub struct Ours<'t> {
    tokens: Theme,
    modes: Vec<Mode>,
    all: &'t Theme,
    /// Variables that the app goes on setting itself.
    keep: &'t BTreeSet<String>,
}

impl<'t> Ours<'t> {
    pub fn new<'c>(generated: impl Iterator<Item = &'c str>, all: &'t Theme, keep: &'t BTreeSet<String>) -> Self {
        let tokens = Theme::read(&generated.collect::<Vec<_>>());
        Self { modes: tokens.modes(|_| true), tokens, all, keep }
    }

    /// Lines that give a token another value. The tokens, their contrast and `DESIGN.md` then describe something
    /// that nobody sees. A block for a part of the page, such as `.guest`, may set anything.
    fn replaced(&self, name: &str, css: &str) -> Vec<Draft> {
        let is_package = name.contains("node_modules/");
        let mut out = Vec::new();
        for d in declarations(css).into_iter().filter(|d| self.tokens.defines(&d.name)) {
            // `:root` also applies in the dark theme, but there the tokens can have another value.
            let Some(mode) = self.all.applies(&self.modes, &d.context).first().map(|i| &self.modes[*i]) else { continue };
            let token = self.tokens.raw(mode, &d.name).and_then(|v| self.tokens.expand(mode, v));
            // A font from `next/font` has its value in a variable that only exists while the app runs. No token can hold that.
            let Some((mine, token)) = self.all.expand(mode, &d.value).zip(token) else { continue };
            let wins = self.all.raw(mode, &d.name) == Some(d.value.as_str());
            if same(&mine, &token) || (!wins && is_package) {
                continue;
            }
            let (level, message) = if self.keep.contains(&d.name) {
                if !wins {
                    continue;
                }
                let differs = format!("stays in this stylesheet (`keep` in design/trueline.json), and design/tokens has another value for it: {token}. Give both the same one, because agents and other platforms read the token.");
                (Level::Warn, differs)
            } else if wins {
                (Level::Block, "comes from design/tokens, and this line replaces it. Change the token and run `trueline sync`, or use another name here.".into())
            } else if self.is_alone(mode, &d) {
                (Level::Warn, "comes from design/tokens, but in a part of a page with this theme the line still replaces it. Give the token a value for this theme in design/tokens/modes.".into())
            } else if name.starts_with("../") {
                (Level::Warn, "comes from design/tokens, so this line does nothing in this app. Take it out when no other app needs it, or change the token.".into())
            } else {
                (Level::Warn, format!("comes from design/tokens, so this line {IDLE}"))
            };
            let message = format!("`{}` {message}", d.name);
            out.push(Draft { rule: "token-override", level, start: d.offset, found: d.name, message, wcag: None, fix: Fix::by(By::Agent), ratio: None });
        }
        out
    }

    /// The tokens win on the page from its `:root`. A part of a page, such as `<div class="dark">`, only has the line itself when they set
    /// nothing for that theme.
    fn is_alone(&self, mode: &Mode, d: &Declaration) -> bool {
        let is_part = |case: &Case| case.facts.get(&Fact::Root) != Some(&true) && case.facts.iter().any(|(fact, wanted)| *wanted && matches!(fact, Fact::Own(_)));
        !self.tokens.overrides(mode).contains_key(d.name.as_str()) && self.all.cascade.cases(&d.context).iter().any(is_part)
    }
}

/// Variables that a stylesheet reads and nothing sets. What stands behind a comma is used instead, if there is anything.
fn unknown(css: &str, is_known: &dyn Fn(&str) -> bool) -> Vec<Draft> {
    let mut out = Vec::new();
    for d in properties(css) {
        let value = css::without_strings(&d.value);
        for (i, _) in value.match_indices("var(--") {
            let rest = &value[i + 4..];
            let end = rest.find(|c: char| matches!(c, ',' | ')') || c.is_whitespace()).unwrap_or(rest.len());
            // The second one in `var(--a, var(--b))` only counts when the first is missing.
            let is_spare = value[..i].match_indices("var(").any(|(o, _)| {
                let between = &value[o..i];
                between.matches('(').count() > between.matches(')').count()
            });
            if is_spare || rest[end..].trim_start().starts_with(',') || is_known(&rest[..end]) {
                continue;
            }
            let message = "No stylesheet or component sets this variable, so a browser skips the whole line.".to_string();
            out.push(Draft { rule: "unknown-token", level: Level::Block, start: d.offset, found: rest[..end].into(), message, wcag: None, fix: Fix::by(By::Agent), ratio: None });
        }
    }
    out
}

/// Everything these rules find in one stylesheet. `ours` is there when this sheet and the tokens reach the same page.
pub fn check(name: &str, css: &str, ours: Option<&Ours>, is_known: &dyn Fn(&str) -> bool) -> FileResult {
    let mut drafts = unknown(css, is_known);
    drafts.extend(ours.into_iter().flat_map(|o| o.replaced(name, css)));
    settle(name, css, &comments(css), drafts)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OURS: &str = "@theme inline { --color-primary: var(--primary); } @theme static { --radius-card: 1rem; --font-sans: \"Inter\", serif; }
:root { --primary: #1d4ed8; --quiet: rgb(0 0 0 / 50%); } .light { --primary: #1d4ed8; } .dark { --primary: #93c5fd; }
:root { --kept: 1rem; }";

    fn run(before: &str, after: &str) -> (Vec<String>, usize) {
        let all = Theme::read(&[before, OURS, after]);
        let keep = BTreeSet::from(["--kept".to_string()]);
        let ours = Ours::new([OURS].into_iter(), &all, &keep);
        let known = |name: &str| all.defines(name) || name == "--set-in-code";
        let results = [("a.css", before), ("b.css", after)].map(|(name, css)| check(name, css, Some(&ours), &known));
        let excepted = results.iter().map(|r| r.excepted.len()).sum();
        let word = |l: Level| if l == Level::Block { "block" } else { "warn" };
        (results.iter().flat_map(|r| &r.findings).map(|f| format!("{} {}:{} {} {}", word(f.level), f.file, f.line, f.rule, f.found)).collect(), excepted)
    }

    #[test]
    fn lines_that_replace_a_token() {
        let css = ":root { --primary: red; }\n.dark { --primary: #93C5FD; --quiet: rgba(0,0,0,.4); }\n@theme { --radius-card: 0; }";
        assert_eq!(run("", css).0, ["--primary", "--quiet", "--radius-card"].iter().enumerate().map(|(i, n)| format!("block b.css:{} token-override {n}", i + 1)).collect::<Vec<_>>());
    }

    #[test]
    fn lines_that_do_nothing() {
        // A package that several apps share still sets the old value.
        assert_eq!(run(":root { --primary: #0f766e; --quiet: rgba(0, 0, 0, 0.5); }", "").0, ["warn a.css:1 token-override --primary"]);
    }

    #[test]
    fn a_part_of_a_page_has_the_line_when_the_tokens_say_nothing_for_its_theme() {
        let says = |before: &str| {
            let (all, keep) = (Theme::read(&[before, OURS]), BTreeSet::new());
            check("a.css", before, Some(&Ours::new([OURS].into_iter(), &all, &keep)), &|_| true).findings.into_iter().map(|f| f.message).collect::<Vec<_>>()
        };
        let part = says(".dark { --quiet: red; }");
        assert!(part.len() == 1 && part[0].contains("in a part of a page with this theme the line still replaces it"), "{part:?}");
        // The tokens have a value of their own for the first one, and the others only stand on the page.
        for css in [".dark { --primary: red; }", ":root { --quiet: red; }", ":root.dark { --quiet: red; }"] {
            let idle = says(css);
            assert!(css.contains(":root.dark") || idle.len() == 1 && idle[0].ends_with(IDLE), "{css}: {idle:?}");
            assert!(!idle.iter().any(|m| m.contains("part of a page")), "{css}: {idle:?}");
        }
    }

    #[test]
    fn a_line_that_stays_has_the_value_of_its_token() {
        assert_eq!(run("", ":root { --kept: 1rem; } @media (width > 40rem) { :root { --kept: 2rem; } }").0, [""; 0]);
        assert_eq!(run("", ":root { --kept: 2rem; }").0, ["warn b.css:1 token-override --kept"]);
    }

    #[test]
    fn lines_that_are_fine() {
        let css = ":root { --own: 1px; --primary: #1D4ED8; --font-sans: Inter,serif } .guest { --primary: #0f766e; } .dark .guest { --primary: #5eead4; }
.card { --quiet: red; } @media print { :root { --primary: black; } } @theme inline { --color-primary: var(--primary); }
.a { top: var(--own); left: var(--nope, 1px); right: calc(1px + var(--own, var(--nope))); width: var(--set-in-code) } /* var(--nope) */";
        assert_eq!(run("", css), (vec![], 0));
    }

    #[test]
    fn variables_that_nothing_sets() {
        let css = "@theme inline {\n  --font-sans: var(--font-geist-sans);\n}\nbody {\n  font-family: 'Rubik', var( --x), var(--font-geist-sans), serif;\n}";
        assert_eq!(run("", css).0, ["block b.css:2 unknown-token --font-geist-sans", "block b.css:5 unknown-token --font-geist-sans"]);
    }

    #[test]
    fn a_written_exception() {
        let css = "/* trueline-allow token-override: the ticket printer needs pure red */\n:root { --primary: red; }\n:root {\n  /* trueline-allow unknown-token: the widget\n   * sets it. */\n  color: var(--widget);\n  /* trueline-allow unknown-token */\n  top: var(--b);\n}";
        assert_eq!(run("", css), (vec!["block b.css:7 exception-reason trueline-allow".into(), "block b.css:8 unknown-token --b".into()], 2));
    }
}
