//! Reads the stylesheets of an app in the order the browser sees them, and takes variables out of them.

use crate::adopt::TAILWIND;
use crate::app::{App, relative, slashes};
use crate::read_json;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use trueline_check::config::{self, Config, Node};
use trueline_check::project::walk;
use trueline_project::packages::{self, Finder, has_tailwind, is_tailwind, package, stylesheet};
pub use trueline_project::packages::{Origin, Sheet};
pub use trueline_tokens::css::named;
use trueline_tokens::color::Color;
use trueline_tokens::css::{self, Declaration, Theme, declarations, find, imports};
use trueline_tokens::names::namespace;

/// Text files of an app with one of these endings, the ones near its folder first. A folder without a package.json of its own can
/// hold several packages, and then this looks in all of them.
pub fn files(root: &Path, endings: &[&str]) -> Vec<PathBuf> {
    list(root, endings, !root.join("package.json").is_file())
}

/// The same with the packages in this folder, which are projects of their own.
pub fn files_of_all(root: &Path, endings: &[&str]) -> Vec<PathBuf> {
    list(root, endings, true)
}

fn list(root: &Path, endings: &[&str], has_packages: bool) -> Vec<PathBuf> {
    let design = root.join("design");
    let mut out: Vec<PathBuf> = walk(root, has_packages).map(ignore::DirEntry::into_path).collect();
    out.retain(|p| p.extension().is_some_and(|e| endings.iter().any(|w| e == *w)) && !p.starts_with(&design) && p.is_file());
    out.sort_by_key(|p| (p.components().count(), p.clone()));
    out
}

/// A path as people write it, seen from the folder of the app.
fn place(root: &Path, file: &Path) -> String {
    relative(root, file).trim_start_matches("./").to_string()
}

fn closed(root: &Path, file: &Path) -> String {
    format!("{} cannot be opened. Give yourself the right to read it and try again", place(root, file))
}

/// Stops for a file that init cannot write again: one that is closed, or in another encoding, where nobody could put its letters back.
fn is_text(root: &Path, file: &Path) -> Result<(), String> {
    let bytes = fs::read(file).map_err(|_| closed(root, file))?;
    String::from_utf8(bytes).map(|_| ()).map_err(|_| format!("{} is not saved as UTF-8. Save it that way and try again", place(root, file)))
}

/// The stylesheets that have Tailwind in them, in the way of this version, each with the file itself. That is another one behind
/// a link, and the names in it start there.
fn entries(root: &Path, tailwind: u32) -> Vec<(PathBuf, PathBuf)> {
    let mut out: Vec<(PathBuf, PathBuf)> = Vec::new();
    for path in files(root, &["css"]) {
        let file = path.canonicalize().unwrap_or_else(|_| path.clone());
        if out.iter().all(|(_, known)| *known != file) && packages::text(&file).is_ok_and(|css| has_tailwind(&css, tailwind)) {
            out.push((path, file));
        }
    }
    out
}

/// The one that loads Tailwind and this file, itself or through another one. An app can have a second one that does, such as for
/// paper, so the one that the code of the app names goes first, and of those the one that every other one loads.
pub fn entry_with(root: &Path, file: &Path) -> Option<PathBuf> {
    let file = file.canonicalize().ok()?;
    let loaded = files(root, &["css"]).into_iter().filter_map(|entry| {
        let sheets = load(root, &entry.canonicalize().ok()?, 4, &BTreeMap::new());
        let has_both = sheets.iter().any(|s| s.path == file) && sheets.iter().any(|s| has_tailwind(&s.css, 4));
        has_both.then_some((sheets.len(), entry))
    });
    let mut loaded: Vec<(usize, PathBuf)> = loaded.collect();
    if loaded.len() > 1 {
        let code: Vec<String> = files(root, &["tsx", "ts", "jsx", "js", "mjs", "html"]).iter().filter_map(|f| packages::text(f).ok()).collect();
        let is_named = |entry: &Path| entry.file_name().is_some_and(|name| code.iter().any(|text| text.contains(&format!("/{}", name.to_string_lossy()))));
        loaded.sort_by_cached_key(|(sheets, entry)| (!is_named(entry), *sheets));
    }
    loaded.into_iter().next().map(|(_, entry)| entry)
}

/// The stylesheet that has Tailwind in it.
pub fn entry(root: &Path, tailwind: u32) -> Result<PathBuf, String> {
    match entries(root, tailwind).as_slice() {
        [(path, file)] if !file.starts_with(root) => Err(format!(
            "{} is a link to {}, which is outside this app, and init has to write in that file. Run init in the folder that has it, or put the \
file itself here",
            place(root, path), place(root, file)
        )),
        [(_, file)] => is_text(root, file).map(|()| file.clone()),
        [] => Err(nowhere(root, tailwind)),
        more => {
            let names: Vec<String> = more.iter().map(|(p, _)| place(root, p)).collect();
            Err(format!(
                "{} import Tailwind, and the tokens can only go into one. Load Tailwind in one of them only, and let that one \
import the others. If these are separate apps, run init in the folder of each",
                names.join(" and ")
            ))
        }
    }
}

/// Stops when this folder has no stylesheet with Tailwind, and a package in it does, or one beside it whose stylesheet the app takes.
pub fn in_packages(app: &App) -> Result<(), String> {
    let root = app.root.as_path();
    let has_it = |p: &&PathBuf| packages::text(p).is_ok_and(|css| [3, 4].iter().any(|version| has_tailwind(&css, *version)));
    let own = files(root, &["css"]);
    if own.iter().any(|p| has_it(&p)) {
        return Ok(());
    }
    let all = files_of_all(root, &["css"]);
    let package = |p: &PathBuf| p.ancestors().skip(1).take_while(|f| *f != root).find(|f| f.join("package.json").is_file()).map(|f| place(root, f));
    let folders: BTreeSet<String> = all.iter().filter(|p| !own.contains(p)).filter(has_it).filter_map(package).collect();
    let names = folders.iter().map(String::as_str).collect::<Vec<_>>().join(" and ");
    let has_one = match folders.len() {
        0 => {
            let sheet = app.sheets_of_others().into_iter().find(|p| has_it(&p));
            let folder = sheet.as_ref().and_then(|file| file.ancestors().skip(1).find(|f| f.join("package.json").is_file()));
            let Some(folder) = folder.filter(|f| !root.starts_with(f)) else { return Ok(()) };
            format!("the one that this app uses is in {}. Run init there", relative(root, folder))
        }
        1 => format!("the package in {names} has one that does. Run init there"),
        _ => format!("the packages in {names} have one that does. Run init in the folder of each"),
    };
    Err(format!("no stylesheet of this folder loads Tailwind, but {has_one}"))
}

/// Why no stylesheet can have the tokens.
fn nowhere(root: &Path, tailwind: u32) -> String {
    if let Some(file) = files(root, &["css"]).iter().find(|p| packages::text(p).is_err()) {
        return closed(root, file);
    }
    // Sass has `@use` for it too.
    let has_it = |p: &PathBuf| packages::text(p).is_ok_and(|css| has_tailwind(&css.replace("@use", "@import"), tailwind));
    if let Some(other) = files(root, &["scss", "sass", "less", "styl", "pcss", "postcss"]).into_iter().find(has_it) {
        return format!(
            "{} loads Tailwind, and Trueline works with a .css file. Move the lines that load Tailwind and the variables to a .css file, let the app \
import that one, and try again",
            place(root, &other)
        );
    }
    match tailwind {
        3 => "no .css file here has `@tailwind base;` in it, and the tokens go into the one that does. If that file is in another package, run \
init there. If not, add the line to the main stylesheet of this app and try again",
        _ => "no stylesheet imports Tailwind. Add `@import \"tailwindcss\";` to the main one and try again",
    }.into()
}

/// Stops when the text of a stylesheet cannot be trusted, because then nobody can take the right piece out of it.
pub fn readable(root: &Path, sheets: &[Sheet]) -> Result<(), String> {
    let own = sheets.iter().filter(|s| s.origin != Origin::Package);
    own.filter_map(|s| Some((relative(root, &s.path), half(&s.css)?))).next().map_or(Ok(()), |(file, at)| {
        Err(format!("{} line {at} opens or closes something without its other half. Repair it and try again",
            file.trim_start_matches("./")))
    })
}

/// The line of a bracket, quote or comment without its other half.
fn half(css: &str) -> Option<usize> {
    let line = |at: usize| Some(css[..at].matches('\n').count() + 1);
    let (mut open, mut quote, mut at) = (Vec::new(), None, 0);
    while let Some(c) = css[at..].chars().next() {
        let mut step = c.len_utf8();
        match (quote, c) {
            (_, '\\') => step += css[at + 1..].chars().next().map_or(0, char::len_utf8),
            (Some((q, _)), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '/') if css[at..].starts_with("/*") => match css[at..].find("*/") {
                Some(end) => step = end + 2,
                None => return line(at),
            },
            (None, '"' | '\'') => quote = Some((c, at)),
            // A brace in brackets is text, as in `url(data:…{…)`.
            (None, '{' | '}') if open.last().is_some_and(|(o, _)| *o != '{') => {}
            (None, '{' | '(' | '[') => open.push((c, at)),
            (None, '}' | ')' | ']') => {
                let other = open.pop();
                if !matches!((other, c), (Some(('{', _)), '}') | (Some(('(', _)), ')') | (Some(('[', _)), ']')) {
                    return line(other.map_or(at, |(_, at)| at));
                }
            }
            _ => {}
        }
        at += step;
    }
    quote.or(open.pop()).and_then(|(_, at)| line(at))
}

/// The theme that stylesheets make together, on top of the text of another one.
pub fn theme(first: &str, sheets: &[Sheet]) -> Theme {
    let texts: Vec<String> = std::iter::once(first.to_string()).chain(sheets.iter().map(Sheet::text)).collect();
    Theme::read(&texts.iter().map(String::as_str).collect::<Vec<_>>())
}

/// The name in quotes that a text starts with.
pub fn in_quotes(text: &str) -> Option<&str> {
    css::quoted(text.trim_start()).map(|(name, _)| name)
}

/// What `@import "tailwindcss" prefix(tw);` puts in front of every class.
pub fn prefix(css: &str) -> Option<&str> {
    let own = imports(css, 4).into_iter().filter(|i| is_tailwind(i.name));
    own.filter_map(|i| css[i.place].split_once("prefix(")?.1.split(')').next()).map(str::trim).next()
}

/// `what` is the prefix, or words for one that is not known.
pub fn prefixed(what: &str) -> String {
    format!("this app puts {what} in front of its classes, and the components of Trueline cannot do that yet. Nothing was written")
}

/// The text size of `html` and how many pixels 1rem is by that, when it is not the 16 of every browser.
pub fn rem(sheets: &[Sheet]) -> Option<(String, f64)> {
    let is_root = |d: &Declaration| d.context.last().is_some_and(|c| c.split(',').any(|s| matches!(s.trim(), "html" | ":root")));
    let is_everywhere = |d: &Declaration| !d.context.iter().any(|c| c.starts_with("@media"));
    let sizes = sheets.iter().rev().flat_map(|s| css::properties(&s.text()).into_iter().rev());
    let size = sizes.filter(|d| d.name == "font-size" && is_root(d) && is_everywhere(d)).map(|d| d.value).next()?;
    let number = |unit: &str| size.strip_suffix(unit)?.trim().parse::<f64>().ok();
    let pixels = number("px").or_else(|| Some(number("%")? * 0.16))?;
    (pixels != 16.0).then_some((size, pixels))
}

/// The version of an installed package.
pub fn version(folder: &Path, package: &str) -> Option<String> {
    let file = folder.ancestors().map(|a| a.join("node_modules").join(package).join("package.json")).find(|f| f.is_file())?;
    read_json(&file).ok()?["version"].as_str().map(str::to_string)
}

const SCRIPTS: [&str; 8] = [".js", ".ts", ".mjs", ".cjs", ".mts", ".cts", "/index.js", "/index.ts"];

fn finder<'f>(root: &'f Path, tailwind: u32, changed: &'f BTreeMap<PathBuf, String>) -> Finder<'f> {
    Finder::new(root, &read_json(&root.join("package.json")).unwrap_or_default(), tailwind, changed)
}

/// The configs of a stylesheet, and the plugins that are files of the app, which can have a theme too.
fn scripts_of(finder: &Finder, sheet: &Sheet) -> Vec<Result<Script, String>> {
    let plugins = named(&sheet.css, "@plugin").into_iter().filter(|name| plugin(sheet, name).is_none()).map(|name| (name, false));
    let all = named(&sheet.css, "@config").into_iter().map(|name| (name, true)).chain(plugins);
    all.map(|(name, is_config)| Ok(Script { file: finder.file(&sheet.path, name, &SCRIPTS).ok_or_else(|| name.to_string())?, is_config })).collect()
}

/// The theme of the Tailwind that is installed for this folder.
pub fn tailwind(folder: &Path) -> Option<String> {
    stylesheet(folder, "tailwindcss/theme.css").and_then(|p| fs::read_to_string(p).ok())
}

/// The lists of fonts in `tailwindcss/defaultTheme`. Tailwind changed them in 4.3.3.
fn fonts(tailwind: &str) -> Value {
    let list = |d: Declaration| Some((d.name.strip_prefix("--font-")?.to_string(), d.value.split(',').map(str::trim).collect()));
    json!({ "fontFamily": declarations(tailwind).into_iter().filter_map(list).collect::<Map<_, _>>() })
}

/// Code that gives names to Tailwind 4.
struct Script {
    file: PathBuf,
    is_config: bool,
}

impl Script {
    /// What a config or one of its presets puts in front of every class, as `prefix(tw)` does in a stylesheet.
    fn prefix(&self) -> Option<String> {
        // The config wins from its presets, and a later one from an earlier one. A preset can have presets too.
        fn node(file: &Path, depth: usize) -> Option<Node> {
            let config = Config::read(&fs::read_to_string(file).ok()?).ok().filter(|_| depth < 5)?;
            let other = |name: &String| node(&config::preset(file.parent()?, name)?, depth + 1);
            let mut others = config.mixed.iter().rev().chain(config.presets.iter().rev().flatten());
            config.prefix.clone().or_else(|| others.find_map(other))
        }
        match &node(&self.file, 0).filter(|_| self.is_config)? {
            // Tailwind 4 leaves out the line at the end of `tw-`.
            Node::Plain(prefix) => prefix.as_str().map(|p| p.trim_end_matches('-')).filter(|p| !p.is_empty()).map(|p| format!("`{p}:`")),
            // Only running it tells which, and whether there is one.
            _ => Some("a prefix that only running its config tells".into()),
        }
    }

    /// What it gives, as a stylesheet.
    fn css(&self) -> Result<String, String> {
        let usual = fonts(self.file.parent().and_then(tailwind).as_deref().unwrap_or(TAILWIND));
        let read = |path: &Path| fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|text| Config::read_with(&text, &usual));
        let config = match read(&self.file) {
            // A plugin without settings has no theme. What it writes is in its code, and that is read for names.
            Err(_) if !self.is_config => return Ok(String::new()),
            config => config.map_err(|_| "only running it tells which")?,
        };
        let presets = config.presets.iter().rev().map(|name| {
            let file = name.as_deref().zip(self.file.parent()).and_then(|(name, folder)| config::preset(folder, name));
            file.and_then(|file| read(&file).ok()).ok_or("the names in its presets are not known")
        }).collect::<Result<Vec<_>, _>>()?;
        let all: Vec<Config> = std::iter::once(config).chain(presets).collect();
        config::stylesheet(&all).map_err(|part| format!("only running it tells what is in `{part}`"))
    }
}

/// The folder or the file of a plugin that comes from a package.
fn plugin(sheet: &Sheet, name: &str) -> Option<PathBuf> {
    let (dir, inner) = package(sheet.path.parent()?, name)?;
    let inside = dir.join(inner.trim_start_matches('/'));
    [""].iter().chain(&SCRIPTS).map(|e| PathBuf::from(format!("{}{e}", inside.display()))).find(|p| p.exists())
}

/// Plugins from packages, which can bring any variable and any class.
pub fn plugins(sheets: &[Sheet]) -> impl Iterator<Item = PathBuf> {
    let own = sheets.iter().filter(|s| s.origin != Origin::Package);
    own.flat_map(|s| named(&s.css, "@plugin").into_iter().filter_map(|name| plugin(s, name)))
}

/// A plugin such as daisyUI brings components with a look of their own.
pub fn has_components(sheets: &[Sheet]) -> bool {
    sheets.iter().filter(|s| s.origin != Origin::Package).any(|s| named(&s.css, "@plugin").into_iter().any(|name| !config::is_known_plugin(name)))
}

/// Stops when something that these stylesheets name is not here or cannot be read. Nobody would know its names, and the
/// tokens could take their place unseen.
pub fn complete(root: &Path, sheets: &[Sheet], tailwind: u32) -> Result<(), String> {
    let none = BTreeMap::new();
    let finder = finder(root, tailwind, &none);
    let (mut missing, mut scripts) = (BTreeSet::new(), Vec::new());
    for found in sheets.iter().flat_map(|s| imports(&s.css, tailwind).into_iter().filter_map(|i| finder.import(&s.path, i.name))) {
        found.map_or_else(|name| Ok(_ = missing.insert(name)), |file| is_text(root, &file))?;
    }
    for found in sheets.iter().filter(|s| s.origin != Origin::Package && tailwind > 3).flat_map(|s| scripts_of(&finder, s)) {
        found.map_or_else(|name| _ = missing.insert(name), |script| scripts.push(script));
    }
    if !missing.is_empty() {
        let list = missing.into_iter().collect::<Vec<_>>().join(", ");
        return Err(format!("your stylesheets name files that are not here: {list}. Install the packages and try again. Nothing was written"));
    }
    if let Some((file, line, name)) = sheets.iter().filter(|s| s.origin != Origin::Package && tailwind > 3).find_map(|s| loose(&finder, s)) {
        return Err(format!(
            "{} line {line} loads `{name}` with `url()`. Tailwind does not read such a file, and only some bundlers load it there. Write \
`@import \"{name}\";` if the app needs it, or take the line out, and try again. Nothing was written",
            place(root, &file)
        ));
    }
    if let Some(prefix) = scripts.iter().find_map(Script::prefix) {
        return Err(prefixed(&prefix));
    }
    scripts.iter().try_for_each(|script| {
        let name = slashes(script.file.strip_prefix(root).unwrap_or(&script.file));
        script.css().map(|_| ()).map_err(|why| {
            format!("{name} gives names to Tailwind, and {why}. Move its theme to `@theme` in your stylesheet, and try again. Nothing was written")
        })
    })
}

/// The line and the name of an import that nobody can say the effect of. Tailwind 4 leaves a `url()` as it is, so a `@theme` in that
/// file is none. Behind other rules webpack loads the file, and Vite does not.
fn loose(finder: &Finder<'_>, sheet: &Sheet) -> Option<(PathBuf, usize, String)> {
    let mut is_behind = false;
    // Tailwind 3 tells about all of them.
    imports(&sheet.css, 3).into_iter().find_map(|import| {
        is_behind |= import.is_late || !import.is_url;
        let file = import.is_url.then(|| finder.import(&sheet.path, import.name))??.ok()?;
        let own = finder.load(&file).sheets.into_iter().filter(|s| s.origin != Origin::Package);
        let is_loose = own.flat_map(|s| s.declarations()).any(|d| is_behind || d.context.iter().any(|c| c.starts_with("@theme")));
        is_loose.then(|| (sheet.path.clone(), sheet.css[..import.place.start].matches('\n').count() + 1, import.name.to_string()))
    })
}

/// The main stylesheet and everything it imports, in the order in which later rules win. A config behind `@config` is one of
/// them in Tailwind 4. `changed` holds files that are not written yet.
pub fn load(root: &Path, entry: &Path, tailwind: u32, changed: &BTreeMap<PathBuf, String>) -> Vec<Sheet> {
    let finder = finder(root, tailwind, changed);
    let mut out: Vec<Sheet> = Vec::new();
    for sheet in finder.load(entry).sheets {
        if tailwind > 3 && sheet.origin != Origin::Package && out.iter().all(|s| s.path != sheet.path) {
            // Nothing is taken out of a script, so its names are here like those of another package in the repository.
            let given = scripts_of(&finder, &sheet).into_iter().flatten().filter_map(|s| Some((s.css().ok().filter(|css| !css.is_empty())?, s.file)));
            out.extend(given.map(|(css, path)| Sheet::new(path, css, Origin::Workspace)));
        }
        out.push(sheet);
    }
    out
}

/// In a `@layer`, where Tailwind 3 drops a class that no file mentions.
pub fn in_layer(context: &[String]) -> bool {
    context.iter().any(|c| c.starts_with("@layer"))
}

/// Puts lines in front of the block with this declaration: inside its `@layer`, or outside every block.
pub fn insert(css: &str, lines: &str, place: &Declaration) -> String {
    let level = usize::from(place.context[0].starts_with("@layer"));
    let (mut depth, mut start, mut at) = (0, 0, 0);
    while let Some(next) = find(css, at, &[';', '{', '}']).filter(|n| *n < place.offset) {
        match css.as_bytes()[next] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        at = next + 1;
        if depth == level {
            start = at;
        }
    }
    // Below the comment that belongs to it.
    let at = loop {
        start += css[start..].len() - css[start..].trim_start().len();
        match css[start..].find("*/").filter(|_| css[start..].starts_with("/*")) {
            Some(end) => start += end + 2,
            None => break start,
        }
    };
    let line = css[..at].rfind('\n').map_or(0, |i| i + 1);
    let indent = Some(&css[line..at]).filter(|i| i.trim().is_empty()).unwrap_or_default();
    format!("{}{}\n\n{indent}{}", &css[..at], lines.replace('\n', &format!("\n{indent}")), &css[at..])
}

/// Puts lines below Tailwind itself.
pub fn insert_first(css: &str, lines: &str) -> String {
    let last = css.match_indices("@tailwind").last().map(|(i, _)| i);
    let last = last.or_else(|| imports(css, 3).into_iter().rfind(|i| !i.is_late).map(|i| i.place.start));
    let end = last.map_or(0, |i| css[i..].find('\n').map_or(css.len(), |e| i + e + 1));
    format!("{}\n{lines}\n{}", &css[..end], &css[end..])
}

/// Adds an import after the ones that the stylesheet starts with, and always after Tailwind itself.
pub fn add_import(css: &str, name: &str) -> String {
    let all = imports(css, 4);
    let end = all.iter().rfind(|i| !i.is_late || is_tailwind(i.name)).map_or(0, |i| i.place.end);
    let (before, after) = css.split_at(end);
    // With the quotes that the app uses.
    let quote = if before.rfind('\'') > before.rfind('"') { '\'' } else { '"' };
    let close = if end > 0 && !before.ends_with(';') { ";" } else { "" };
    format!("{before}{close}\n@import {quote}{name}{quote};{after}")
}

/// With the `;` that the last line of a stylesheet may leave out, and needs when something follows.
pub fn finished(css: &str) -> String {
    let mut end = css.trim_end().len();
    while css[..end].ends_with("*/") && let Some(open) = css[..end].rfind("/*") {
        end = css[..open].trim_end().len();
    }
    let mark = if css[..end].ends_with(|c| c != ';' && c != '}') { ";" } else { "" };
    format!("{}{mark}{}", &css[..end], css[end..].trim_end())
}

/// The words of a comment on one line.
fn words(comment: &str) -> String {
    let inner = comment.trim_start_matches("/*").trim_end_matches("*/");
    inner.lines().map(|l| l.trim().trim_start_matches('*').trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Whether a comment is a mark for a tool, such as `biome-ignore`, and then whether it is only about what it stands at.
fn mark(words: &str) -> Option<bool> {
    let first = words.split(' ').next().filter(|word| ["biome-", "eslint-", "prettier-", "stylelint-"].iter().any(|tool| word.starts_with(tool)))?;
    Some(first.ends_with("-ignore") || first.ends_with("-line"))
}

/// Where the comments start that stand right above a place on lines of their own, and what they say. A mark for a tool says nothing to
/// people, and one that is about more than this place stays.
fn above(css: &str, at: usize) -> (usize, String) {
    let (mut start, mut said) = (at, Vec::new());
    loop {
        let before = css[..start].trim_end();
        if !before.ends_with("*/") || css[before.len()..start].matches('\n').count() > 1 {
            break;
        }
        let Some(open) = before.rfind("/*") else { break };
        let line = css[..open].rfind('\n').map_or(0, |i| i + 1);
        let text = words(&before[open..]);
        if !css[line..open].trim().is_empty() || mark(&text) == Some(false) {
            break;
        }
        said.extend(mark(&text).is_none().then(|| text.trim_matches(['-', '=', '*', ' ']).to_string()));
        start = line;
    }
    said.reverse();
    (start, said.join(" ").trim().to_string())
}

/// The last of the declarations of the same kind that follow the first one without an empty line, a comment or a brace between them,
/// when there are two or more of those.
fn last_below(css: &str, list: &[Declaration]) -> Option<String> {
    let kind = |d: &Declaration| (namespace(&d.name).map(|(space, _)| space), Color::parse_css(&d.value).is_some());
    let goes_on = |pair: &[Declaration]| {
        let end = find(css, pair[0].offset, &[';', '}']).filter(|end| css[*end..].starts_with(';'));
        let between = end.and_then(|end| css.get(end + 1..pair[1].offset));
        between.is_some_and(|gap| gap.trim().is_empty() && gap.matches('\n').count() < 2) && kind(&pair[0]) == kind(&pair[1])
    };
    let n = list.windows(2).take_while(|pair| goes_on(pair)).count();
    (n >= 2).then(|| list[n].name.clone())
}

/// What `take` leaves of a stylesheet, and what it took.
pub struct Taken {
    pub css: String,
    /// Declarations, each with the comment that belongs to it.
    pub lines: Vec<(Declaration, Option<String>)>,
    /// What stood right above the blocks that are gone, by their selector.
    pub notes: Vec<(String, String)>,
}

/// Takes declarations out of a stylesheet, with the blocks that have nothing else in them.
pub fn take(css: &str, wanted: impl Fn(&Declaration) -> bool) -> Taken {
    if css.contains("\r\n") {
        // So that blank lines are found. The file gets its own line ends back when it is written.
        let taken = take(&css.replace("\r\n", "\n"), wanted);
        return if taken.lines.is_empty() { Taken { css: css.into(), ..taken } } else { taken };
    }
    let (mut taken, mut cuts, mut done) = (Vec::new(), Vec::<Range<usize>>::new(), 0);
    let all = declarations(css);
    for (i, d) in all.iter().enumerate() {
        let mut end = find(css, d.offset, &[';', '}']).map_or(css.len(), |e| e + usize::from(css[e..].starts_with(';')));
        let line_end = |from: usize| css[from..].find('\n').map_or(css.len(), |i| from + i);
        // A comment behind it, on the same line.
        let rest = &css[end..line_end(end)];
        let mut comment = None;
        if rest.trim_start().starts_with("/*")
            && let Some(close) = rest.find("*/")
        {
            comment = Some(words(rest[..close + 2].trim())).filter(|text| mark(text).is_none());
            end += close + 2;
        }
        let from = std::mem::replace(&mut done, end);
        if !wanted(d) {
            continue;
        }
        // Or one in front of it, on lines of its own.
        let mut start = d.offset;
        // A brace inside brackets can put one declaration in another.
        let Some(before) = css.get(from..start).map(str::trim_end) else { continue };
        let above = before.rfind("/*").filter(|_| before.ends_with("*/")).map(|open| (open, words(&before[open..])));
        if let Some((open, text)) = above.filter(|(_, text)| mark(text) != Some(false)) {
            let text = Some(text).filter(|text| mark(text).is_none());
            // Words about a whole group would say something wrong about its first name alone.
            let text = text.map(|text| match last_below(css, &all[i..]) {
                Some(last) => {
                    let end = if text.ends_with(['.', '!', '?', ':', ';', ',']) { "" } else { "." };
                    format!("{text}{end} This stood above `{}` to `{last}`.", d.name)
                }
                None => text,
            });
            comment = text.into_iter().chain(comment).reduce(|above, behind| format!("{above} {behind}"));
            start = from + open;
        }
        start = css[..start].trim_end_matches([' ', '\t']).len();
        if css[end..line_end(end)].trim().is_empty() && css[..start].ends_with('\n') {
            end = (line_end(end) + 1).min(css.len());
        }
        cuts.push(start..end);
        taken.push((d.clone(), comment));
    }
    let (mut out, mut from) = (String::with_capacity(css.len()), 0);
    for cut in cuts {
        out += &css[from..cut.start];
        from = cut.end;
    }
    out += &css[from..];
    let (blocks, mut from): (BTreeSet<&String>, _) = (taken.iter().flat_map(|(d, _)| &d.context).collect(), 0);
    let mut notes = Vec::new();
    while let Some(range) = empty_block(&out, from, &blocks) {
        let (start, note) = above(&out, range.start);
        let name = out[range.clone()].split('{').next().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
        notes.push((name, note));
        // Of what comes before it, only the block around it can be empty now.
        from = out[..start].rfind('{').unwrap_or(start);
        out.replace_range(start..range.end, "");
    }
    notes.retain(|(_, note)| !note.is_empty());
    for (gap, without) in [("\n\n\n", "\n\n"), ("\n\n}", "\n}"), ("{\n\n", "{\n")] {
        while !css.contains(gap) && out.contains(gap) {
            out = out.replace(gap, without);
        }
    }
    Taken { css: out, lines: taken, notes }
}

/// The next block that has nothing left in it.
fn empty_block(css: &str, from: usize, names: &BTreeSet<&String>) -> Option<Range<usize>> {
    css[from..].match_indices('{').map(|(i, _)| from + i).find_map(|open| {
        let close = open + 1 + css[open + 1..].find(|c: char| !c.is_whitespace())?;
        let start = css[..open].rfind([';', '{', '}', '/']).map_or(0, |i| i + 1);
        let name = css[start..open].split_whitespace().collect::<Vec<_>>().join(" ");
        if !css[close..].starts_with('}') || !names.contains(&name) {
            return None;
        }
        let first = start + css[start..open].find(|c: char| !c.is_whitespace()).unwrap_or(0);
        let line = css[..first].trim_end_matches([' ', '\t']).len();
        // Whole lines, when nothing else is on them.
        let ends_line = css[close + 1..].starts_with('\n');
        let start = if ends_line && (line == 0 || css[..line].ends_with('\n')) { line } else { first };
        Some(start..close + 1 + usize::from(ends_line))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSS: &str = "@import url('https://x.com/a:wght@400;500&b');
@import \"tailwindcss\";
/* it's here; */
@import './more.css' layer(base);
@plugin \"x\";

/* The night. */
:root {
  --a: #fff; /* brand */
  /*
   * First light,
   * never as text.
   */
  --b: #000;
  --icon: url(\"data:a;b}c\");

  --a: #fff;
}

@media (prefers-color-scheme: dark) {
  :root {
    --a: #111;
  }
}

.card { --a: 4px; color: red }
";

    #[test]
    fn adds_an_import() {
        for (css, want) in [
            ("@import \"tailwindcss\";\n", "@import \"tailwindcss\";\n@import \"./t.css\";\n"),
            // The last line of a file needs no `;`.
            ("@import 'tailwindcss'", "@import 'tailwindcss';\n@import './t.css';"),
            ("@import \"tailwindcss\";\n.a {}\n@import \"./b.css\";", "@import \"tailwindcss\";\n@import \"./t.css\";\n.a {}\n@import \"./b.css\";"),
            (".a {}\n@import \"tailwindcss\";\n@import \"./b.css\";", ".a {}\n@import \"tailwindcss\";\n@import \"./t.css\";\n@import \"./b.css\";"),
        ] {
            assert_eq!(add_import(css, "./t.css"), want);
        }
        assert!(add_import(CSS, "./t.css").contains("layer(base);\n@import './t.css';\n@plugin"));
        for (css, want) in [
            ("@import 'a'\n", "@import 'a';"), ("@import 'a';\n", "@import 'a';"), ("a { b: c }\n\n", "a { b: c }"), ("", ""),
            ("@tailwind utilities /* last */ /* one */\n", "@tailwind utilities; /* last */ /* one */"), ("/* none */", "/* none */"),
        ] {
            assert_eq!(finished(css), want);
        }
    }

    #[test]
    fn lines_go_where_the_variables_are() {
        let put = |css: &str, name: &str| insert(css, "ONE\nTWO", &declarations(css).into_iter().rfind(|d| d.name == name).unwrap());
        let css = "@tailwind base;\n@tailwind utilities;\n\n.a { color: red }\n\n@layer base {\n  /* Our colours. */\n  :root { --a: 1 }\n  @media (x) {\n    :root { --b: 1 }\n  }\n}\n";
        assert_eq!(put(css, "--a"), css.replace("  :root { --a", "  ONE\n  TWO\n\n  :root { --a"));
        assert_eq!(put(css, "--b"), css.replace("  @media", "  ONE\n  TWO\n\n  @media"));
        assert_eq!(put(CSS, "--b"), CSS.replace("/* The night. */\n", "/* The night. */\nONE\nTWO\n\n"));
        assert_eq!(insert_first(css, "ONE"), css.replace("utilities;\n", "utilities;\n\nONE\n"));
    }

    #[test]
    fn takes_variables_and_leaves_the_rest() {
        let Taken { css, lines, .. } = take(CSS, |d| matches!(d.name.as_str(), "--a" | "--b") && d.context != [".card"]);
        let notes: Vec<_> = lines.iter().map(|(d, c)| (d.name.as_str(), c.as_deref())).collect();
        assert_eq!(notes, [("--a", Some("brand")), ("--b", Some("First light, never as text.")), ("--a", None), ("--a", None)]);
        let want = "@plugin \"x\";

/* The night. */
:root {
  --icon: url(\"data:a;b}c\");
}

.card { --a: 4px; color: red }
";
        assert!(css.ends_with(want), "{css}");
        // No blank line stays behind where a group was, unless the app writes them like that.
        let take_a = |css: &str| take(css, |d| d.name == "--a").css;
        assert_eq!(take_a("@theme {\n  --a: 1px;\n\n  /* Motion. */\n  --b: 2px;\n}\n"), "@theme {\n  /* Motion. */\n  --b: 2px;\n}\n");
        assert_eq!(take_a(".x {\n\n  top: 0;\n}\n:root {\n  --a: 1px;\n\n  --b: 2px;\n}\n"), ".x {\n\n  top: 0;\n}\n:root {\n\n  --b: 2px;\n}\n");
    }

    /// Each variable becomes a token of its own, and then nobody sees which ones the words were about.
    #[test]
    fn a_comment_above_a_group_says_so() {
        let first = |css: &str| take(css, |d| d.name.starts_with("--")).lines[0].1.clone().unwrap();
        for (css, want) in [
            ("/* The harbour */\n  --water: #0b3954;\n  --foam: #fff;\n  --buoy: #fde68a;\n", "The harbour. This stood above `--water` to `--buoy`."),
            ("/* Three greens. */ --a: #001100; --b: #002200; --c: #003300;", "Three greens. This stood above `--a` to `--c`."),
            // The next group starts after an empty line or another comment, or with something else than a colour.
            ("/* Paper. */\n  --a: #fff;\n  --b: #eee;\n\n  --c: #ddd;\n", "Paper."), ("/* Paper. */\n  --a: #fff;\n  --b: #eee;\n  /* Ink. */\n  --c: #111;\n", "Paper."),
            ("/* Paper. */\n  --a: #fff;\n  --b: #eee; /* pale */\n  --c: #ddd;\n", "Paper."), ("/* For titles. */\n  --font-x: Lora;\n  --radius-a: 1px;\n  --radius-b: 2px;\n", "For titles."),
            ("/* Paper. */\n  --a: #fff;\n  --gap: 1px;\n  --room: 2px;\n", "Paper."),
        ] {
            assert_eq!(first(&format!(":root {{\n  {css}}}\n")), want, "{css}");
        }
    }

    /// Without its block it would be about whatever comes next.
    #[test]
    fn a_comment_above_an_empty_block_goes_with_it() {
        let all = |css: &str| {
            let Taken { css, notes, .. } = take(css, |d| d.name.starts_with("--"));
            (css, notes.into_iter().map(|(name, note)| format!("{name}: {note}")).collect::<Vec<_>>())
        };
        let nested = "@layer base {\n  :root {\n    --a: 1;\n  }\n\n  /* ---- */\n  /* Stone greys\n   * at night. */\n  .dark {\n    --a: 2;\n  }\n}\n.b { c: d }\n";
        assert_eq!(all(nested), (".b { c: d }\n".into(), vec![".dark: Stone greys at night.".into()]));
        let outer = "/* The system decides. */\n@media (prefers-color-scheme: dark) {\n  :root { --a: 2 }\n}\n.b { c: d }\n";
        assert_eq!(all(outer), (".b { c: d }\n".into(), vec!["@media (prefers-color-scheme: dark): The system decides.".into()]));
        let windows = "/* At night. */\r\n.dark {\r\n  --a: 2;\r\n}\r\n.b { c: d }\r\n";
        assert_eq!(all(windows), (".b { c: d }\n".into(), vec![".dark: At night.".into()]));
        // A block that stays keeps its comment, and so does what stands apart or behind something else.
        for css in ["/* At night. */\n.dark {\n  color: red;\n}\n", "/* Our colours. */\n\n", "a { color: red } /* Links. */\n"] {
            assert_eq!(all(&format!("{css}:root {{ --a: 1 }}\n")), (css.to_string(), Vec::new()), "{css}");
        }
    }

    #[test]
    fn a_mark_for_a_tool_says_nothing_about_a_token() {
        let all = |css: &str| {
            let Taken { css, lines, notes } = take(css, |d| d.name.starts_with("--"));
            (css, lines.into_iter().filter_map(|(_, note)| note).chain(notes.into_iter().map(|(_, note)| note)).collect::<Vec<_>>().join("|"))
        };
        let ignore = "/* biome-ignore lint/style: three numbers */";
        for (css, left, said) in [
            // One for a single place goes away with it.
            (format!("/* At night. */\n{ignore}\n.dark {{ --a: 2 }}\n"), "", "At night."), (format!(".b {{\n  {ignore}\n  --a: 2;\n  c: d;\n}}\n"), ".b {\n  c: d;\n}\n", ""),
            (".b {\n  --a: 2; /* stylelint-disable-line */\n  c: d;\n}\n".into(), ".b {\n  c: d;\n}\n", ""),
            // One for all that follows stays.
            ("/* stylelint-disable */\n:root { --a: 2 }\n".into(), "/* stylelint-disable */\n", ""),
            (".b {\n  /* prettier-ignore-start */\n  --a: 2; /* Sold. */\n  c: d;\n}\n".into(), ".b {\n  /* prettier-ignore-start */\n  c: d;\n}\n", "Sold."),
        ] {
            assert_eq!(all(&css), (left.to_string(), said.to_string()), "{css}");
        }
    }
}
