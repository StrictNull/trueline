//! Files that Trueline writes from the tokens, and whether they are still what they should be.

use crate::settings::{REACT, REACT3, Settings, Target, formats};
use crate::explain;
use std::collections::BTreeMap;
use trueline_export::{GENERATED_MARK, fingerprint, guide, tailwind, tailwind3};
use trueline_tokens::resolver::Resolver;

/// Around the part of a stylesheet that is generated.
pub const CSS: (&str, &str) = ("/* trueline:start */", "/* trueline:end */");
/// Around the part of AGENTS.md that is generated.
pub const MARKDOWN: (&str, &str) = ("<!-- trueline:start -->", "<!-- trueline:end -->");

#[derive(Debug, Clone, PartialEq)]
pub enum Output {
    File(String),
    /// One part of a stylesheet that is otherwise the project's own.
    Section(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Fresh,
    Missing,
    /// Someone changed it by hand.
    Edited,
    /// The tokens changed after it was written.
    Stale,
}

/// Where the part between the markers starts and ends, with the markers. A start that lost its end has nothing behind it
/// that is ours.
pub fn place(text: &str, (start, end): (&str, &str)) -> Option<(usize, usize)> {
    text.match_indices(end).find_map(|(at, _)| Some((text[..at].rfind(start)?, at + end.len())))
}

/// What is wrong with the markers in a file, in words that follow its name. Nobody knows then which part is ours.
pub fn torn(text: &str, markers: (&str, &str)) -> Option<String> {
    let (start, end) = markers;
    let lost = |marker: &str, side: &str| Some(format!("has no `{marker}` {side} the part that Trueline wrote. Put that line back"));
    match (text.matches(start).count(), text.matches(end).count()) {
        (0, 0) => None,
        (1, 1) if place(text, markers).is_some() => None,
        (_, 0) => lost(end, "behind"),
        (0, _) => lost(start, "in front of"),
        _ => Some(format!("has more than one `{start}` or `{end}`, and Trueline writes one part, between these two. Take out the others")),
    }
}

/// Text with the part between the markers replaced, or added at the end. It gets the indent of the marker, which can be
/// inside a block.
pub fn with_section(text: &str, section: &str, markers: (&str, &str)) -> String {
    let block = format!("{}\n{}\n{}", markers.0, section.trim(), markers.1);
    match place(text, markers) {
        Some((from, to)) => {
            let line = text[..from].rfind('\n').map_or(0, |i| i + 1);
            let indent = Some(&text[line..from]).filter(|i| i.trim().is_empty()).unwrap_or_default();
            let block = block.replace('\n', &format!("\n{indent}")).replace(&format!("\n{indent}\n"), "\n\n");
            format!("{}{block}{}", &text[..from], &text[to..])
        }
        _ if text.trim().is_empty() => format!("{block}\n"),
        _ => format!("{}\n\n{block}\n", text.trim_end()),
    }
}

pub fn has_tabs(text: &str) -> bool {
    text.lines().any(|l| l.starts_with('\t'))
}

/// The same text with a tab for every two spaces that a line starts with.
pub fn with_tabs(text: &str) -> String {
    let line = |l: &str| {
        let rest = l.trim_start_matches("  ");
        "\t".repeat((l.len() - rest.len()) / 2) + rest
    };
    text.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

impl Output {
    /// What to call it in a message. In a stylesheet of the app, only a part is ours.
    pub fn title(&self, path: &str) -> String {
        match self {
            Self::File(_) => path.into(),
            Self::Section(_) => format!("The generated part of {path}"),
        }
    }

    /// What the whole file has to hold, given what it holds now.
    pub fn text(&self, now: Option<&str>) -> String {
        match self {
            Self::File(text) => text.clone(),
            Self::Section(section) => {
                let now = now.unwrap_or_default();
                // Like the stylesheet around it.
                with_section(now, &if has_tabs(now) { with_tabs(section) } else { section.clone() }, CSS)
            }
        }
    }

    /// Whether somebody else wrote the file that has this name now, when the lock file does not know it.
    pub fn is_theirs(&self, now: &str) -> bool {
        let Self::File(text) = self else { return false };
        if now.trim().is_empty() {
            return false;
        }
        // JSON has no place for a comment, so there the first words tell.
        let start = |text: &str| text.split_whitespace().take(5).map(str::to_string).collect::<Vec<_>>();
        if text.contains(GENERATED_MARK) { !now.contains(GENERATED_MARK) } else { start(now) != start(text) }
    }

    /// Recorded in the lock file, to tell an edit by hand from old tokens.
    pub fn fingerprint(&self) -> String {
        match self {
            Self::File(text) => fingerprint(text),
            Self::Section(section) => fingerprint(section),
        }
    }

    /// `known` is the fingerprint from the lock file.
    pub fn state(&self, now: Option<&str>, known: Option<&str>) -> State {
        let part = match self {
            Self::File(_) => now.map(str::to_string),
            Self::Section(_) => now.and_then(|t| place(t, CSS).map(|(from, to)| t[from + CSS.0.len()..to - CSS.1.len()].to_string())),
        };
        let Some(part) = part else { return State::Missing };
        let print = fingerprint(&part);
        if print == self.fingerprint() {
            State::Fresh
        } else if known.is_some_and(|k| k != print) {
            State::Edited
        } else {
            State::Stale
        }
    }
}

/// The stylesheet with what depends on the project, after the first line: parts of Tailwind's theme that it does without,
/// and files that Tailwind should not read. Those name many classes that the app may not use.
fn stylesheet(text: &str, target: &Target) -> String {
    let up = "../".repeat(target.css.matches('/').count());
    let mut more = String::new();
    for guide in ["design", ".claude", "AGENTS.md", "DESIGN.md"] {
        more += &format!("@source not \"{}{guide}\";\n", if up.is_empty() { "./" } else { &up });
    }
    if !target.clear.is_empty() {
        let lines: String = target.clear.iter().map(|c| format!("  {c}: initial;\n")).collect();
        more += &format!("\n@theme {{\n{lines}}}\n");
    }
    let (first, rest) = text.split_once("\n\n").unwrap_or(("", text));
    format!("{first}\n\n{more}\n{rest}")
}

impl Settings {
    /// Everything that is generated, by its path in the project.
    pub fn outputs(&self, resolver: &Resolver) -> Result<BTreeMap<String, Output>, String> {
        let mut out = BTreeMap::new();
        // The guide is about classes and components, which only a React app has today.
        if self.react().is_some() {
            out.insert("DESIGN.md".to_string(), Output::File(self.words(&guide::design_md(&self.name, resolver, self.tailwind()).map_err(explain)?)));
            out.insert(".claude/skills/trueline/SKILL.md".to_string(), Output::File(self.words(&guide::skill(resolver, self.tailwind()).map_err(explain)?)));
        }
        for target in &self.targets {
            match target.adapter.as_str() {
                REACT => {
                    for file in tailwind::app(resolver, &target.own(), self.merge).map_err(explain)? {
                        let is_css = file.path.ends_with(".css");
                        let (path, text) = if is_css { (&target.css, stylesheet(&file.text, target)) } else { (&target.helper, file.text) };
                        out.insert(path.clone(), Output::File(text));
                    }
                }
                REACT3 => {
                    let app = tailwind3::app(resolver, &target.own(), self.merge).map_err(explain)?;
                    out.insert(target.css.clone(), Output::Section(app.section));
                    out.insert(target.preset.clone(), Output::File(app.preset));
                    out.insert(target.helper.clone(), Output::File(app.helper));
                }
                name => {
                    let format = formats().find(|f| f.name == name).ok_or_else(|| format!("there is no format called `{name}`"))?;
                    for file in (format.run)(resolver).map_err(explain)? {
                        out.insert(format!("{}/{}", target.folder.trim_end_matches('/'), file.path), Output::File(file.text));
                    }
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trueline_export::GENERATED;

    #[test]
    fn only_the_section_changes() {
        let (start, end) = MARKDOWN;
        let first = with_section("# My app\n\nMine.\n", "one", MARKDOWN);
        assert_eq!(first, format!("# My app\n\nMine.\n\n{start}\none\n{end}\n"));
        let more = format!("{first}\nAlso mine.\n");
        assert_eq!(with_section(&more, "two", MARKDOWN), more.replace("one", "two"));
        assert_eq!(with_section("", "one", MARKDOWN), format!("{start}\none\n{end}\n"));
        let inside = "@layer base {\n\t/* trueline:start */ old /* trueline:end */\n}\n";
        let want = "@layer base {\n\t/* trueline:start */\n\ta {\n\t}\n\n\tb {\n\t}\n\t/* trueline:end */\n}\n";
        assert_eq!(with_section(inside, "a {\n}\n\nb {\n}\n", CSS), want);
        assert_eq!(with_section(want, "a {\n}\n\nb {\n}\n", CSS), want);
    }

    #[test]
    fn a_marker_without_its_other_half() {
        let (start, end) = MARKDOWN;
        let whole = format!("Mine.\n\n{start}\none\n{end}\n\nAlso mine.\n");
        assert_eq!((torn(&whole, MARKDOWN), torn("Mine.\n", MARKDOWN)), (None, None));
        let has = |text: &str, what: &str| assert!(torn(text, MARKDOWN).is_some_and(|t| t.contains(what)), "{text}: {:?}", torn(text, MARKDOWN));
        has(&whole.replace(end, ""), "no `<!-- trueline:end -->` behind");
        has(&whole.replace(start, ""), "no `<!-- trueline:start -->` in front of");
        has(&format!("{end}\n{start}\n"), "more than one");
        has(&format!("{whole}{whole}"), "more than one");
        // What the owner wrote between a lost start and the next one stays, whatever happens.
        let twice = format!("{start}\nold\n\nMine.\n\n{start}\none\n{end}\n");
        assert_eq!(with_section(&twice, "two", MARKDOWN), twice.replace("one", "two"));
    }

    #[test]
    fn knows_its_own_files_without_the_lock_file() {
        let css = Output::File(format!("/* {GENERATED} */\n\n:root {{}}\n"));
        // The editor and `export` say something else after the first sentence.
        for (now, is_theirs) in [("/* Generated by Trueline. Download it again. */\n", false), ("", false), (":root {}\n", true)] {
            assert_eq!(css.is_theirs(now), is_theirs, "{now}");
        }
        let json = Output::File("{\n  \"$schema\": \"x\",\n  \"version\": 1,\n  \"modes\": [1]\n}\n".into());
        assert!(!json.is_theirs("{\n  \"$schema\": \"x\",\n  \"version\": 1,\n  \"modes\": [2]\n}\n") && json.is_theirs("{ \"mine\": 1 }\n"));
        assert!(!Output::Section("a {}".into()).is_theirs("b {}"), "only a part of that file is ours");
    }

    #[test]
    fn what_the_stylesheet_says_about_the_project() {
        let target = |css: &str, clear: &[&str]| Target { css: css.into(), clear: clear.iter().map(|c| (*c).into()).collect(), ..Target::default() };
        let guides = |up: &str| ["design", ".claude", "AGENTS.md", "DESIGN.md"].map(|g| format!("@source not \"{up}{g}\";\n")).concat();
        assert_eq!(stylesheet("/* x */\n\n@theme {}\n", &target("a/b/t.css", &[])), format!("/* x */\n\n{}\n@theme {{}}\n", guides("../../")));
        let clear = stylesheet("/* x */\n\n@theme {}\n", &target("t.css", &["--color-*"]));
        assert_eq!(clear, format!("/* x */\n\n{}\n@theme {{\n  --color-*: initial;\n}}\n\n@theme {{}}\n", guides("./")));
    }

    #[test]
    fn tells_an_edit_from_old_tokens() {
        let (old, new) = (Output::Section("a { b: 1 }\n".into()), Output::Section("a { b: 2 }\n".into()));
        let known = old.fingerprint();
        let sheet = old.text(Some("@tailwind base;\n"));
        let state = |o: &Output, now: &str| o.state(Some(now), Some(&known));
        assert_eq!(state(&old, &sheet), State::Fresh);
        assert_eq!(state(&old, &format!("{sheet}\n.mine {{ c: 1 }}\n")), State::Fresh, "the rest of the file is the project's own");
        assert_eq!(state(&new, &sheet), State::Stale);
        assert_eq!(state(&old, &sheet.replace("b: 1", "b: 9")), State::Edited);
        assert_eq!(state(&old, "@tailwind base;\n"), State::Missing);
        let long = Output::Section("a {\n  font: \"Inter Tight\", serif;\n}\n.b { c: calc(1px + 2px) }\n".into());
        let tidied = "/* trueline:start */\na {\n\tfont:\n\t\t'Inter Tight', serif;\n}\n.b {\n\tc: calc( 1px + 2px );\n}\n/* trueline:end */";
        assert_eq!(long.state(Some(&tidied.replace(");\n", ")\n")), Some(&long.fingerprint())), State::Fresh, "a formatter ran");
        assert_eq!(long.state(Some(&tidied.replace("1px + 2px", "1px +2px")), Some(&long.fingerprint())), State::Edited);
        assert_eq!(old.state(None, None), State::Missing);
        let tabs = long.text(Some("@layer base {\n\t/* trueline:start */ /* trueline:end */\n}\n"));
        assert!(tabs.contains("\n\ta {\n\t\tfont: \"Inter Tight\", serif;\n\t}\n"), "{tabs}");
        assert_eq!(long.state(Some(&tabs), None), State::Fresh);
        let file = Output::File("x".into());
        assert_eq!((file.state(Some("x"), None), file.state(Some("y"), None)), (State::Fresh, State::Stale));
    }
}
