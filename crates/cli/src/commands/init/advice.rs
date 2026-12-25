//! What a person has to look at after `init`: other rules, old comments and lines with a theme of their own.

use super::draft::Draft;
use crate::adopt::Adopted;
use crate::app::styles::Sheet;
use crate::app::styles;
use crate::app::taken::Places;
use crate::app::{App, relative, slashes};
use crate::read_json;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use trueline_tokens::{Color, css};

/// Why a draft cannot be written.
#[derive(Default)]
pub(super) struct Trouble {
    /// Names that the app uses for something else, with the words and their places.
    pub(super) taken: BTreeMap<String, Places>,
    /// What would look different, by its name.
    pub(super) wrong: BTreeMap<String, String>,
    /// Names of tokens that the config of Tailwind 3 decides, and that no draft went around yet.
    pub(super) decided: BTreeSet<String>,
    /// There is another way to try.
    pub(super) goes_on: bool,
}

/// What stands before the name of the stylesheet in a line. It can have its folders, or only its name as in a picture of them, and
/// another app can have a file with the same name.
fn before_sheet<'l>(line: &'l str, entry: &Path) -> Option<&'l str> {
    let sheet = entry.file_name()?.to_str()?;
    let starts = |c: char| c.is_ascii_whitespace() || "`'\"()[],:".contains(c);
    let goes_on = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '/');
    line.match_indices(sheet).find_map(|(at, _)| {
        let start = line[..at].rfind(starts).map_or(0, |i| i + 1);
        let end = at + sheet.len();
        let is_whole = !line[end..].trim_start_matches('.').starts_with(goes_on);
        (is_whole && entry.ends_with(line[start..end].trim_start_matches("./"))).then_some(&line[..start])
    })
}

/// A line with the name of a variable that is a token now.
fn has_moved(line: &str, moved: &BTreeSet<String>) -> bool {
    line.split(|c: char| !c.is_alphanumeric() && !matches!(c, '-' | '_')).any(|word| moved.contains(word))
}

/// A place in a file, as `src/styles.css:12`.
pub(super) fn place(app: &App, file: &Path, text: &str, at: usize) -> String {
    format!("{}:{}", relative(&app.root, file).trim_start_matches("./"), text[..at].matches('\n').count() + 1)
}

/// The lines of a file that say something, as `README.md:5`. Each is asked about with the one before it, where its sentence can begin.
pub(super) fn lines(app: &App, file: &Path, text: &str, speaks: impl Fn(&str, &str) -> bool) -> Vec<String> {
    let file = relative(&app.root, file).trim_start_matches("./").to_string();
    let before = [""].into_iter().chain(text.lines());
    before.zip(text.lines()).enumerate().filter(|(_, (before, l))| speaks(before, l)).map(|(i, _)| format!("{file}:{}", i + 1)).collect()
}

/// Lines in the project's own rules for agents that say where colours come from, and lines in its README that add a component from
/// elsewhere. In all of them also those about the theme in the stylesheet. They may say the opposite now.
pub(super) fn other_rules(app: &App, entry: &Path, adopted: Option<&Adopted>) -> Vec<String> {
    let mut out = Vec::new();
    let none = BTreeSet::new();
    let moved = adopted.map_or(&none, |a| &a.moved);
    let shared: Vec<&Path> = adopted.iter().flat_map(|a| &a.shared).map(|s| s.path.as_path()).collect();
    let is_theme = |l: &str| ["theme", "colour", "color", "token", "palette"].iter().any(|word| l.to_lowercase().contains(word)) || has_moved(l, moved);
    for folder in app.root.ancestors() {
        for name in ["AGENTS.md", "CLAUDE.md", ".cursorrules", ".github/copilot-instructions.md", "README.md", "CONTRIBUTING.md", "DEVELOPMENT.md"] {
            let file = folder.join(name);
            let Ok(text) = fs::read_to_string(&file) else { continue };
            let names = [folder, app.root.as_path()].map(|f| entry.strip_prefix(f).map(slashes).unwrap_or_default());
            let is_place = |l: &str| names.iter().any(|n| !n.is_empty() && l.contains(n.as_str()));
            // Not `additional`, and also at the end of `npx shadcn add`.
            let adds = |l: &str| l.split(" add").skip(1).any(|rest| !rest.starts_with(char::is_alphanumeric));
            // These are for people, who read more in them than what to do.
            let is_for_people = ["README.md", "CONTRIBUTING.md", "DEVELOPMENT.md"].contains(&name);
            let speaks = |l: &str| l.contains("shadcn") && (!is_for_people || adds(l)) || !is_for_people && is_place(l);
            let names_sheet = |l: &str| [entry].iter().chain(&shared).any(|sheet| before_sheet(l, sheet).is_some());
            let goes_on = |l: &str| l.trim_end().ends_with(|c: char| c.is_alphanumeric() || c == ',');
            out.extend(lines(app, &file, &text, |before, l| speaks(l) || names_sheet(l) && (is_theme(l) || goes_on(before) && is_theme(before))));
        }
        if folder.join(".git").exists() {
            break;
        }
    }
    out
}

/// What a line of code says in a comment.
fn comment(line: &str) -> Option<&str> {
    if line.trim_start().starts_with('*') {
        return Some(line);
    }
    let start = line.match_indices("//").find(|(i, _)| !line[..*i].ends_with(':')).map(|(i, _)| i);
    Some(&line[line.find("/*").or(start)?..])
}

/// `the colours in ` and `The theme is in `, which stand before the name of a stylesheet. `.page-theme` is a class.
fn is_for_theme(before: &str) -> bool {
    let before = before.to_lowercase();
    let mut words = before.split(|c: char| !c.is_alphanumeric() && !matches!(c, '-' | '_' | '.')).filter(|w| !w.is_empty()).rev();
    let is_between = |w: &&str| ["is", "are", "live", "lives", "come", "comes", "set", "kept", "defined", "declared"].contains(w);
    matches!(words.next(), Some("in" | "from")) && words.find(|w| !is_between(w)).is_some_and(|w| ["theme", "tokens", "colours", "colors", "variables"].contains(&w))
}

/// The places outside of the app's own stylesheets that its theme came from, for comments that still send people there.
struct Elsewhere<'a> {
    /// Stylesheets of other packages, each with the name of its package.
    others: Vec<(&'a Path, Option<String>)>,
    moved: &'a BTreeSet<String>,
}

impl<'a> Elsewhere<'a> {
    fn new(app: &App, adopted: &'a Adopted) -> Self {
        let package = |path: &Path| path.ancestors().skip(1).take_while(|folder| *folder != app.root).find_map(|folder| read_json(&folder.join("package.json")).ok());
        let name = |path: &Path| package(path).and_then(|p| p["name"].as_str().map(str::to_string));
        Self { others: adopted.shared.iter().map(|s| (s.path.as_path(), name(&s.path))).collect(), moved: &adopted.moved }
    }

    fn is_about(&self, text: &str) -> bool {
        let is_word = |word: &str| ["theme", "token", "tokens", "colour", "colours", "color", "colors", "variables"].contains(&word);
        has_moved(text, self.moved) || text.contains("@theme") || text.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(is_word)
    }

    /// A package can be called `ui`, which is also in `build`, and in the path of an import.
    fn names_other(&self, text: &str, says: impl Fn(&str) -> bool) -> bool {
        let is_named = |name: &str| text.match_indices(name).any(|(at, _)| {
            let goes_on = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '/');
            !text[..at].ends_with(|c| goes_on(c) || c == '@' || c == '.') && !text[at + name.len()..].starts_with(goes_on)
        });
        self.others.iter().any(|(_, name)| name.as_ref().is_some_and(|name| is_named(name) && says(name)))
    }

    fn is_meant_by(&self, text: &str) -> bool {
        let names_sheet = |l: &str| self.others.iter().any(|(path, _)| before_sheet(l, path).is_some());
        self.names_other(text, |name| name.starts_with('@') || self.is_about(text)) || text.lines().any(names_sheet)
    }
}

fn has_no_theme(sheet: &str) -> bool {
    !css::without_comments(sheet).contains("@theme")
}

/// A comment that came along to a token can say that the value comes from a stylesheet, or from another package. That was true when
/// somebody wrote it, and in the guide it would send people to the wrong place.
pub(super) fn date_words(app: &App, adopted: &mut Adopted) {
    fn each(doc: &mut Value, change: &impl Fn(&str) -> Option<String>) {
        for (key, child) in doc.as_object_mut().into_iter().flatten() {
            match child.as_str().filter(|_| key == "$description").and_then(change) {
                Some(text) => *child = Value::String(text),
                None => each(child, change),
            }
        }
    }
    let mut files = std::mem::take(&mut adopted.files);
    let (is_gone, elsewhere) = (adopted.sheets.values().all(|text| has_no_theme(text)), Elsewhere::new(app, adopted));
    let change = |text: &str| (is_gone && text.contains("@theme") || elsewhere.is_meant_by(text)).then(|| {
        let end = if text.ends_with(['.', '!', '?', ':']) { "" } else { "." };
        format!("{text}{end} Written before the theme moved to design/tokens.")
    });
    files.values_mut().for_each(|doc| each(doc, &change));
    adopted.files = files;
}

/// Comments that say where the theme is, although it is in design/tokens now. In the code they name a stylesheet, often beside a copy
/// of a colour, and one about a rule that is still there says nothing wrong. In the stylesheets they speak of a `@theme` that is gone,
/// or of a file from another package that no longer decides here.
pub(super) fn old_comments(app: &App, entry: &Path, now: &[Sheet], draft: &Draft, adopted: &Adopted, is_dry: bool) -> Vec<String> {
    let elsewhere = Elsewhere::new(app, adopted);
    let is_old = |l: &str, comment: &str| elsewhere.names_other(comment, |_| elsewhere.is_about(comment)) || {
        let mut all = [entry].into_iter().chain(elsewhere.others.iter().map(|(path, _)| *path)).filter_map(|sheet| before_sheet(comment, sheet));
        let is_block = [":root", ".dark", ".light", "@theme"].iter().any(|block| l.contains(block));
        all.any(|before| is_block || has_moved(l, &adopted.moved) || is_for_theme(before))
    };
    let mut out = Vec::new();
    for (path, new) in &draft.sheets {
        // Nothing is written in a dry run, so the lines are those of the file as it is. Those that go to the tokens get their words there.
        let text = if is_dry { now.iter().find(|s| s.path == *path).map_or(new, |s| &s.css) } else { new };
        let left: BTreeSet<&str> = css::comments(new).into_iter().map(|at| &new[at]).collect();
        let is_gone = has_no_theme(new);
        let old = now.iter().find(|s| s.path == *path).map_or("", |s| s.css.as_str());
        let is_old = |comment: &str| left.contains(comment) && (is_gone && comment.contains("@theme") || elsewhere.is_meant_by(comment) || was_about_colors(old, comment, &adopted.moved));
        out.extend(css::comments(text).into_iter().filter(|at| is_old(&text[at.clone()])).map(|at| place(app, path, text, at.start)));
    }
    let files = styles::files(&app.root, &["ts", "tsx", "js", "jsx"]).into_iter();
    out.extend(files.filter_map(|file| Some(lines(app, &file, &fs::read_to_string(&file).ok()?, |_, l| comment(l).is_some_and(|c| is_old(l, c))))).flatten());
    out
}

/// `/* The palette of our mobile app. */` right above a block, when all the colours in there have moved. The block itself is still there
/// for its other lines.
fn was_about_colors(sheet: &str, comment: &str, moved: &BTreeSet<String>) -> bool {
    let is_word = |word: &str| ["palette", "colour", "colours", "color", "colors"].contains(&word);
    if !comment.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(is_word) {
        return false;
    }
    let Some(end) = sheet.find(comment).map(|at| at + comment.len()) else { return false };
    let Some(open) = css::find(sheet, end, &['{', ';', '}']).filter(|at| sheet[*at..].starts_with('{')) else { return false };
    let close = css::find(sheet, open + 1, &['}']).unwrap_or(sheet.len());
    let is_color = |d: &css::Declaration| d.name.starts_with("--color-") || Color::parse_css(&d.value).is_some();
    let colors: Vec<_> = css::declarations(sheet).into_iter().filter(|d| (open..close).contains(&d.offset) && is_color(d)).collect();
    !colors.is_empty() && colors.iter().all(|d| moved.contains(&d.name))
}
