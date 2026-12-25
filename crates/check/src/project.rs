//! Finds an app's files, loads its theme and runs every rule. Never writes anything.

use crate::baseline::{self, Baseline, Key};
use crate::config::{self, Config};
use crate::design;
use crate::elsewhere;
use crate::finding::{By, Contrast, Finding, Fix, Level, Status};
use crate::names::Names;
use crate::names3::Names3;
use crate::rules::{self, Context, Files};
use crate::sheets;
use crate::source;
use crate::voice::Voice;
use ignore::gitignore::Gitignore;
use ignore::{DirEntry, WalkBuilder};
use rayon::prelude::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use trueline_export::GENERATED_MARK;
use trueline_project::packages::{self, Finder, Origin, Sheet};
use trueline_project::{SETTINGS, Settings, output};
use trueline_tokens::css::{self, Declaration, Mode, Theme, declarations, has_global_focus_style};
use trueline_tokens::shadcn::{self, Import};

/// Left out wherever they are.
const SKIP: [&str; 4] = ["node_modules", ".next", ".output", ".git"];
/// Left out beside package.json, where they hold what programs write, what a browser gets as it is, or another platform.
const BESIDE: [&str; 10] = ["dist", "build", "out", "ios", "android", "coverage", "target", "public", "vendor", "storybook-static"];
/// Two of those have files that a page can load without a bundler.
const SERVED: [&str; 2] = ["public", "vendor"];
/// Deeper in an app programs write here too, and people have pages such as `src/routes/build/page.tsx`. The ending tells them apart.
const WRITTEN: [&str; 6] = ["dist", "build", "out", "coverage", "target", "storybook-static"];

#[derive(Debug)]
pub struct Report {
    pub root: PathBuf,
    pub files: usize,
    /// Every file that was looked at: code, stylesheets and the design. Also those that could not be read.
    pub read: BTreeSet<String>,
    pub unreadable: Vec<String>,
    /// Nothing in a folder with a design and no package.json, such as a shared design or a Java project.
    pub tailwind: Option<u32>,
    pub modes: Vec<String>,
    /// Modes in the stylesheet that nothing turns on.
    pub unseen: BTreeSet<String>,
    /// Colour pairs measured in the theme itself. 0 when it uses names Trueline does not know.
    pub pairs: usize,
    pub findings: Vec<Finding>,
    /// The same text of the theme on other backgrounds, where a worse one is among the findings.
    pub others: Vec<Finding>,
    pub excepted: Vec<Finding>,
    /// Pairs in the tokens that are too faint, with the colours they have.
    pub faint: Vec<design::Faint>,
    /// Entries in the baseline before and after this run.
    pub baseline: Option<(usize, Baseline)>,
    /// The project has a design folder of its own.
    pub adopted: bool,
    /// Why not every class name was looked up, in words that follow "because".
    pub gap: Option<String>,
}

/// Whether a program wrote this, by its ending and by the folders around it. No program writes TypeScript or JSX.
fn is_written(e: &DirEntry) -> bool {
    let is_kind = e.path().extension().is_some_and(|x| ["js", "mjs", "cjs", "css", "html"].iter().any(|kind| x == *kind));
    let folders = e.path().ancestors().skip(1).take(e.depth().saturating_sub(1)).filter_map(Path::file_name);
    is_kind && folders.into_iter().any(|name| WRITTEN.iter().any(|w| name == *w))
}

/// The files that people write in a folder. A nested package is a project of its own, so `has_packages` is for a folder that holds
/// several, such as a repository.
pub fn walk(root: &Path, has_packages: bool) -> impl Iterator<Item = DirEntry> {
    entries(root, has_packages, &[])
}

/// The same with what a page can load from `public`, for an app.
pub(crate) fn walk_all(root: &Path) -> impl Iterator<Item = DirEntry> {
    entries(root, false, &SERVED)
}

fn entries(root: &Path, has_packages: bool, with: &'static [&'static str]) -> impl Iterator<Item = DirEntry> {
    let is_folder = |e: &DirEntry| e.file_type().is_some_and(|t| t.is_dir());
    WalkBuilder::new(root)
        .filter_entry(move |e| {
            let name = e.file_name().to_string_lossy();
            let is_left_out = SKIP.contains(&name.as_ref()) || e.depth() == 1 && BESIDE.contains(&name.as_ref()) && !with.contains(&name.as_ref());
            e.depth() == 0 || !is_left_out && !(is_folder(e) && !has_packages && e.path().join("package.json").is_file())
        })
        .build()
        .flatten()
        .filter(move |e| !is_folder(e) && !is_written(e))
}

/// Whether git leaves a file out, so that nobody else gets it. Not every computer that checks has git, so this reads its lists as
/// git does: the nearest one decides, and nothing in a folder that is left out can come in again.
pub fn is_ignored(root: &Path, file: &str) -> bool {
    let path = root.canonicalize().unwrap_or_default().join(file);
    let Some(top) = path.ancestors().find(|folder| folder.join(".git").exists()) else { return false };
    let folders = path.ancestors().skip(1).take_while(|folder| folder.starts_with(top));
    let lists: Vec<Gitignore> = folders.map(|folder| Gitignore::new(folder.join(".gitignore")).0).collect();
    let is_left_out = |part: &Path| {
        let above = lists.iter().filter(|list| part != list.path() && part.starts_with(list.path()));
        above.map(|list| list.matched(part, part != path)).find(|m| !m.is_none()).is_some_and(|m| m.is_ignore())
    };
    path.ancestors().take_while(|part| *part != top).any(is_left_out)
}

pub(crate) fn package(dir: &Path) -> Option<Value> {
    trueline_project::plain(&fs::read_to_string(dir.join("package.json")).ok()?).ok()
}

fn dependency<'v>(p: &'v Value, name: &str) -> Option<&'v str> {
    ["dependencies", "devDependencies", "peerDependencies"].iter().find_map(|k| p[*k][name].as_str())
}

/// `catalog:react19` names a list in another file, and no version.
fn first_number(version: &str) -> Option<u32> {
    if ["catalog:", "file:", "link:", "portal:", "git", "http"].iter().any(|start| version.starts_with(start)) {
        return None;
    }
    version.trim_start_matches(|c: char| !c.is_ascii_digit()).split('.').next()?.parse().ok()
}

/// The first number of the version of a package. What package.json says is the same on every computer. With `catalog:` it
/// says none, and then the one that is installed counts.
pub fn major(root: &Path, package: &Value, name: &str) -> Option<u32> {
    let installed = || {
        let file = root.ancestors().map(|a| a.join("node_modules").join(name).join("package.json")).find(|f| f.is_file())?;
        let found = trueline_project::plain(&fs::read_to_string(file).ok()?).ok()?;
        first_number(found["version"].as_str()?)
    };
    dependency(package, name).and_then(first_number).or_else(installed)
}

/// The version of Tailwind that package.json asks for. `catalog:` does not say one, and in a workspace the root can be the
/// only one that names Tailwind. Then the settings of Trueline say it, or what is installed. Only version 3 has `@tailwind base`.
fn tailwind(root: &Path, package: &Value) -> u32 {
    let asked = || dependency(package, "tailwindcss").and_then(first_number);
    let settings = || Settings::read(trueline_project::plain(&fs::read_to_string(root.join(SETTINGS)).ok()?).ok()?).ok();
    let is_old = |e: DirEntry| e.path().extension().is_some_and(|x| x == "css") && packages::text(e.path()).is_ok_and(|css| css.contains("@tailwind base"));
    asked().or_else(|| Some(settings()?.tailwind())).or_else(|| major(root, package, "tailwindcss")).unwrap_or_else(|| if walk(root, false).any(is_old) { 3 } else { 4 })
}

/// React and Tailwind web apps in a folder, however deep, and projects that have Trueline. In a repository with several packages
/// Tailwind can be in the root, or in the package that an app has its components from.
pub fn discover(dir: &Path) -> Vec<PathBuf> {
    let all: Vec<(PathBuf, Value)> = packages(dir, |_| true).into_iter().filter_map(|folder| Some((folder.clone(), package(&folder)?))).collect();
    let has = |p: &Value, name: &str| dependency(p, name).is_some();
    let with_tailwind: Vec<&(PathBuf, Value)> = all.iter().filter(|(_, p)| has(p, "tailwindcss")).collect();
    let is_wanted = |(folder, p): &&(PathBuf, Value)| {
        let is_styled = || with_tailwind.iter().any(|(other, o)| folder.starts_with(other) || o["name"].as_str().is_some_and(|name| has(p, name)));
        folder.join(SETTINGS).is_file() || has(p, "react") && !has(p, "react-native") && is_styled()
    };
    all.iter().filter(is_wanted).map(|(folder, _)| folder.clone()).collect()
}

/// Projects that have Trueline, however deep.
pub fn adopted(dir: &Path) -> Vec<PathBuf> {
    packages(dir, |folder| folder.join(SETTINGS).is_file())
}

fn packages(dir: &Path, is_wanted: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = WalkBuilder::new(dir)
        .filter_entry(|e| !SKIP.iter().chain(&BESIDE).any(|name| e.file_name() == *name))
        // Apps in one folder are often separate repositories, ignored by a parent.
        .git_ignore(false)
        .max_depth(Some(6))
        .build()
        .flatten()
        .filter(|e| e.file_name() == "package.json")
        .filter_map(|e| e.path().parent().map(Path::to_path_buf))
        .filter(|folder| is_wanted(folder))
        .collect();
    found.sort();
    found
}

#[derive(Default)]
struct Styles {
    /// The stylesheets of the app and of packages in the same repository.
    own: Vec<Sheet>,
    /// Those of them that the main one brings in, and itself.
    brought: BTreeSet<PathBuf>,
    theme: Theme,
    /// Where each theme variable was declared: the place of its stylesheet in `own`, and the line.
    declared: Vec<(usize, Declaration)>,
    variables: BTreeSet<String>,
    /// Those from a stylesheet that the main one does not bring in, or from one of a package.
    set_apart: BTreeSet<String>,
    reduced_motion: bool,
    global_focus: bool,
    /// Dark, and light, can follow the system setting. Then they need no code.
    system: [bool; 2],
    /// Every class name that exists. `None` when something can add names that nobody knows.
    names: Option<Names>,
    /// What that is, in words that follow "because".
    gap: Option<String>,
    /// A stylesheet is missing, such as one of a package that is not installed. With it all of this can be different.
    is_part: bool,
    /// Two pages can each have a stylesheet that brings in Tailwind, and nobody knows which one a file is on.
    has_two: bool,
    /// Stylesheets that this program may not open.
    closed: BTreeSet<PathBuf>,
    /// Names in an `@import` that lead nowhere.
    missing: Vec<String>,
}

/// With Tailwind 3 a stylesheet of the app has a generated part in it. Both parts keep their places in the file.
fn apart(sheet: &Sheet) -> Vec<Sheet> {
    let Some((from, to)) = output::place(&sheet.css, output::CSS) else { return vec![sheet.clone()] };
    let blank = |text: &str| text.bytes().map(|b| if b == b'\n' { '\n' } else { ' ' }).collect::<String>();
    let css = &sheet.css;
    let (before, part, after) = (&css[..from], &css[from..to], &css[to..]);
    let with = |css: String| Sheet { css, ..sheet.clone() };
    vec![with(blank(before) + part + &blank(after)), with(format!("{before}{}{after}", blank(part)))]
}

/// The text of every stylesheet in an app. Bundlers go on from the file behind a link, so this does too.
fn stylesheets(root: &Path, closed: &mut BTreeSet<PathBuf>) -> BTreeMap<PathBuf, String> {
    let is_own = |path: &PathBuf| path.is_file() && !path.components().any(|c| c.as_os_str() == "node_modules");
    let real = |e: DirEntry| if e.path_is_symlink() { e.path().canonicalize().ok().filter(is_own) } else { Some(e.into_path()) };
    let paths: BTreeSet<PathBuf> = walk(root, false).filter(|e| e.path().extension().is_some_and(|x| x == "css")).filter_map(real).collect();
    let mut out = BTreeMap::new();
    for path in paths {
        match packages::text(&path) {
            Ok(css) => _ = out.insert(path, css),
            Err(_) => _ = closed.insert(path),
        }
    }
    out
}

/// Stylesheets outside of an app that components.json, its code or a stylesheet of it names, as when several apps have one theme.
/// Installed ones are not in here.
pub fn sheets_of_others(root: &Path, finder: &Finder) -> BTreeSet<PathBuf> {
    let shadcn = trueline_project::plain(&fs::read_to_string(root.join("components.json")).unwrap_or_default()).unwrap_or_default();
    let of_shadcn = shadcn["tailwind"]["css"].as_str().and_then(|css| root.join(css).canonicalize().ok());
    let mut all: BTreeSet<PathBuf> = of_shadcn.into_iter().collect();
    let has_names = |p: &Path| p.extension().is_some_and(|e| ["css", "tsx", "ts", "jsx", "js", "mjs"].iter().any(|with| e == *with));
    for file in walk(root, false).map(DirEntry::into_path).filter(|p| has_names(p)) {
        let text = packages::text(&file).unwrap_or_default();
        let names = text.split(['"', '\'']).filter(|name| name.ends_with(".css"));
        all.extend(names.filter_map(|name| finder.import(&file, name)?.ok()));
    }
    all.retain(|file| !file.starts_with(root) && file.components().all(|part| part.as_os_str() != "node_modules"));
    all
}

/// Folders of other packages in the repository that use a stylesheet of this one. Their code gets its classes there.
pub fn users(root: &Path) -> Vec<PathBuf> {
    let Some(top) = root.ancestors().find(|folder| folder.join(".git").exists()).filter(|top| *top != root) else { return Vec::new() };
    let uses_one = |folder: &Path| {
        let nothing = BTreeMap::new();
        let finder = Finder::new(folder, &package(folder).unwrap_or_default(), 4, &nothing);
        !root.starts_with(folder) && sheets_of_others(folder, &finder).iter().any(|sheet| sheet.starts_with(root))
    };
    let files = walk(top, true).filter(|e| e.file_name() == "package.json");
    let mut all: Vec<PathBuf> = files.filter_map(|e| e.path().parent().map(Path::to_path_buf)).filter(|folder| uses_one(folder)).collect();
    all.sort_by_key(|folder| (folder.components().count(), folder.clone()));
    all
}

/// Files that can load a stylesheet: other ones, and code and pages.
const LOADERS: [&[&str]; 2] = [&["css", "scss", "sass", "less", "pcss", "postcss"], &["tsx", "ts", "jsx", "js", "mjs", "cjs", "mts", "mdx", "html"]];
/// Hidden folders with pages that show the components of an app.
const PREVIEWS: [&str; 3] = [".storybook", ".ladle", ".histoire"];

/// Stylesheets of an app that something else loads too, without the one that has Tailwind: the preview of Storybook, a page of its own, a
/// stylesheet with `@reference`, or another app in the repository. What they set has to stay in them. Each with the file that loads it.
/// `sheets` is everything that the main stylesheet brings in.
pub fn loaded_elsewhere(root: &Path, sheets: &[Sheet], tailwind: u32) -> BTreeMap<PathBuf, PathBuf> {
    let (main, others): (Vec<&Sheet>, Vec<&Sheet>) = sheets.iter().partition(|s| packages::has_tailwind(&s.css, tailwind));
    let mut out = BTreeMap::new();
    if main.is_empty() || others.iter().all(|s| s.origin != Origin::App) {
        return out;
    }
    let has_main = |found: &BTreeSet<PathBuf>| main.iter().any(|s| found.contains(&s.path));
    for folder in [root.to_path_buf()].into_iter().chain(users(root)) {
        let nothing = BTreeMap::new();
        let finder = Finder::new(&folder, &package(&folder).unwrap_or_default(), tailwind, &nothing);
        let previews = PREVIEWS.iter().map(|name| folder.join(name)).filter(|preview| preview.is_dir());
        let files = previews.chain([folder.clone()]).flat_map(|from| walk(&from, false).map(DirEntry::into_path).collect::<Vec<_>>());
        // What each file loads by itself: what it names, and everything that comes with that.
        let mut loads: Vec<(PathBuf, bool, BTreeSet<PathBuf>, BTreeSet<PathBuf>)> = Vec::new();
        for file in files.filter(|file| sheets.iter().all(|s| s.path != *file)) {
            let Some(kind) = LOADERS.iter().position(|kind| file.extension().is_some_and(|e| kind.iter().any(|with| e == *with))) else { continue };
            let text = packages::text(&file).unwrap_or_default();
            let names: Vec<&str> = if kind == 0 {
                css::imports(&text, 3).into_iter().map(|i| i.name).chain(css::named(&text, "@reference")).collect()
            } else {
                text.split(['"', '\'', '`']).filter_map(|name| name.split('?').next()).filter(|name| name.ends_with(".css")).collect()
            };
            let is_own = |sheet: &PathBuf| sheet.components().all(|part| part.as_os_str() != "node_modules");
            let named: BTreeSet<PathBuf> = names.into_iter().filter_map(|name| finder.import(&file, name)?.ok()).filter(is_own).collect();
            if !named.is_empty() {
                let all = named.iter().flat_map(|sheet| finder.load(sheet).sheets).map(|s| s.path).collect();
                loads.push((file, kind == 1, named, all));
            }
        }
        loads.sort();
        // Code that names two stylesheets has both on its page.
        let beside: BTreeSet<&PathBuf> = loads.iter().filter(|(_, is_code, _, all)| *is_code && has_main(all)).flat_map(|(.., all)| all).collect();
        let without: Vec<_> = loads.iter().filter(|(file, _, _, all)| !has_main(all) && !beside.contains(file)).collect();
        for sheet in others.iter().filter(|s| s.origin == Origin::App) {
            let names_it = without.iter().find(|(_, _, named, _)| named.contains(&sheet.path));
            if let Some((file, ..)) = names_it.or_else(|| without.iter().find(|(.., all)| all.contains(&sheet.path))) {
                out.entry(sheet.path.clone()).or_insert_with(|| file.clone());
            }
        }
    }
    out
}

fn styles(root: &Path, package: &Value, tailwind: u32) -> Styles {
    let mut closed = BTreeSet::new();
    let texts = stylesheets(root, &mut closed);
    let finder = Finder::new(root, package, tailwind, &texts);
    // Not every package.json says the version.
    let is_entry = |css: &str| [tailwind, 3].iter().any(|version| packages::has_tailwind(css, *version));
    let mut entries: Vec<PathBuf> = texts.iter().filter(|(_, css)| is_entry(css)).map(|(path, _)| path.clone()).collect();
    if entries.is_empty() {
        // The theme can be in a package beside this app. A stylesheet that takes it from there can have rules of its own.
        let others = sheets_of_others(root, &finder);
        let brings = |path: &&PathBuf| finder.load(path).sheets.iter().any(|s| s.origin == Origin::Workspace && is_entry(&s.css));
        entries.extend(texts.keys().filter(brings).cloned());
        if entries.is_empty() {
            entries.extend(others.into_iter().filter(|path| packages::text(path).is_ok_and(|css| is_entry(&css))));
        }
    }
    let mut order: Vec<Sheet> = Vec::new();
    // Installed packages only tell us which variables exist. They are not this app's theme.
    let mut installed: Vec<Sheet> = Vec::new();
    let mut missing = Vec::new();
    // Both, in the order of the imports.
    let mut brought: Vec<Sheet> = Vec::new();
    for entry in entries.iter().rev() {
        let mut loaded = finder.load(entry);
        loaded.sheets.retain(|s| order.iter().chain(&installed).all(|known| known.path != s.path));
        brought.splice(0..0, loaded.sheets.iter().cloned());
        let (others, own): (Vec<Sheet>, Vec<Sheet>) = loaded.sheets.into_iter().partition(|s| s.origin == Origin::Package);
        installed.extend(others);
        order.splice(0..0, own);
        closed.extend(loaded.closed);
        missing.extend(loaded.missing);
    }
    let of_tailwind = |s: &Sheet| -> Vec<PathBuf> {
        let own = css::imports(&s.css, tailwind).into_iter().filter(|i| packages::is_tailwind(i.name));
        own.filter_map(|i| packages::stylesheet(s.path.parent()?, i.name)).collect()
    };
    let of_tailwind: BTreeSet<PathBuf> = order.iter().chain(&installed).flat_map(of_tailwind).collect();
    installed.extend(of_tailwind.into_iter().filter_map(|path| packages::text(&path).ok().map(|css| Sheet::new(path, css, Origin::Package))));
    let is_missing = |name: &String| format!("`{name}` cannot be read{}", if finder.is_package(name) { ". Install the packages first" } else { "" });
    let gap = match closed.first() {
        Some(path) => Some(format!("`{}` cannot be opened", relative(root, path))),
        None if order.is_empty() => Some("no stylesheet brings in Tailwind".into()),
        None => missing.first().map(is_missing),
    };
    let sheets: Vec<Sheet> = texts.iter().map(|(path, css)| Sheet::new(path, css, Origin::App)).collect();
    let mut variables: BTreeSet<String> =
        sheets.iter().chain(&order).chain(&installed).flat_map(|s| declarations(&s.css)).map(|d| d.name).collect();
    variables.extend(sheets.iter().chain(&order).chain(&installed).flat_map(|s| css::registered(&s.css)).map(str::to_string));
    variables.extend(plugin_variables(root));
    // The theme of Tailwind itself is only what a class falls back to.
    let is_tailwind = |s: &&Sheet| is_of_tailwind(s);
    let others = sheets.iter().filter(|s| order.iter().all(|o| o.path != s.path)).chain(installed.iter().filter(|s| !is_tailwind(s)));
    let set_apart = others.flat_map(|s| declarations(&s.css)).map(|d| d.name).collect();
    let rules: Vec<String> = order.iter().map(Sheet::text).collect();
    let mut theme = Theme::read(&rules.iter().map(String::as_str).collect::<Vec<_>>());
    // A stylesheet that no other one imports is what Tailwind reads, with everything in it. Two with other names in their themes have
    // other classes, and so does one on top of what was read here.
    let load = |path: &PathBuf| {
        let sheets = finder.load(path).sheets;
        names_for_classes(&sheets, tailwind).map(|names| (path.clone(), sheets.into_iter().map(|s| s.path).collect::<BTreeSet<_>>(), names))
    };
    let starts: Vec<(PathBuf, BTreeSet<PathBuf>, Named)> = texts.keys().chain(entries.iter().filter(|e| !texts.contains_key(*e))).filter_map(load).collect();
    let on_top = starts.iter().filter(|(path, ..)| !starts.iter().any(|(other, all, _)| other != path && all.contains(path))).map(|(.., names)| names);
    let known = names_for_classes(&brought, tailwind);
    let has_two = on_top.chain(&known).collect::<BTreeSet<_>>().len() > 1;
    let is_part = gap.is_some();
    let reduced_motion = sheets.iter().chain(&order).any(|s| s.css.contains("prefers-reduced-motion"));
    let global_focus = sheets.iter().chain(&order).any(|s| has_global_focus_style(&s.css));
    // Settings in JavaScript can add any name, and so can most plugins.
    let named = |rule: &'static str| order.iter().chain(&installed).flat_map(move |s| css::named(&s.css, rule));
    let plugins = || named("@plugin");
    let has = |mark: &str| order.iter().chain(&installed).any(|s| s.css.contains(mark));
    let gap = gap.or_else(|| Some(match plugins().find(|p| !config::is_known_plugin(p)) {
        Some(plugin) => format!("`@plugin \"{plugin}\"` can add names"),
        None if named("@config").next().is_some() => "`@config` can add names".to_string(),
        None if has("prefix(") => "Tailwind has a prefix here".to_string(),
        None => return None,
    }));
    let names = gap.is_none().then(|| {
        // What an app takes away has to be there first, and a package that comes after that brings names again.
        let in_order = installed.iter().filter(is_tailwind).chain(brought.iter().filter(|s| !is_tailwind(s)));
        let all: Vec<Declaration> = in_order.flat_map(|s| declarations(&s.css)).collect();
        let theme = all.iter().filter(|d| d.context.iter().any(|c| c.starts_with("@theme")));
        let mut names = Names::new(theme.map(|d| (d.name.as_str(), d.value.as_str())), sheets.iter().chain(&order).chain(&installed).map(|s| s.css.as_str()));
        plugins().for_each(|p| names.add_plugins(p));
        names
    });
    let configs = config::all(root);
    let mut own: Vec<Sheet> = order.iter().filter(|s| s.is_last()).cloned().collect();
    own.extend(sheets.iter().filter(|s| order.iter().all(|o| o.path != s.path)).cloned());
    let own_variant = order.iter().any(|s| s.css.contains("@custom-variant dark"))
        || configs.iter().find_map(Config::follows_system) == Some(false);
    // Tailwind 3 has its class names there.
    if tailwind < 4 {
        for (name, value) in config::variables(&configs) {
            theme.utilities.entry(name).or_insert(value);
        }
    }
    // Unless the theme takes them away, with `--color-*: initial` or one by one.
    if tailwind >= 4 && !["--*", "--color-*"].iter().any(|all| theme.utilities.contains_key(*all)) {
        theme.defaults = rules::palette_variables().filter(|(name, _)| !theme.cascade.gone.contains(name)).collect();
    }
    // Of a file that is read in parts, the last one is in `own`, with all of its text.
    let placed = order.iter().filter_map(|s| Some((own.iter().position(|o| o.path == s.path)?, s)));
    let declared: Vec<(usize, Declaration)> = placed.flat_map(|(at, s)| s.declarations().into_iter().map(move |d| (at, d))).collect();
    let system = ["prefers-color-scheme:dark", "prefers-color-scheme:light"].map(|asks| {
        let is_asked = |(_, d): &(usize, Declaration)| d.name.starts_with("--") && d.context.iter().any(|c| c.replace(' ', "").contains(asks));
        !own_variant || declared.iter().any(is_asked)
    });
    Styles {
        brought: order.into_iter().map(|s| s.path).collect(),
        own,
        theme,
        declared,
        variables,
        set_apart,
        reduced_motion,
        global_focus,
        system,
        names,
        gap,
        is_part,
        has_two,
        closed,
        missing,
    }
}

/// The names of a theme, each with its value and with what is around it.
type Named = BTreeMap<String, (String, Vec<String>)>;

fn is_of_tailwind(sheet: &Sheet) -> bool {
    sheet.path.components().any(|c| c.as_os_str() == "tailwindcss")
}

/// The theme of a stylesheet with everything that it imports. `None` when Tailwind makes no classes for it.
fn names_for_classes(sheets: &[Sheet], tailwind: u32) -> Option<Named> {
    let own = || sheets.iter().filter(|s| !is_of_tailwind(s));
    let in_theme = own().flat_map(Sheet::declarations).filter(|d| d.context.iter().any(|c| c.starts_with("@theme")));
    own().any(|s| packages::makes_classes(&s.css, tailwind)).then(|| in_theme.map(|d| (d.name, (d.value, d.context))).collect())
}

/// Tailwind 3 plugins that publish every palette colour as `--slate-800`.
fn plugin_variables(root: &Path) -> Vec<String> {
    match config::file(root).and_then(|name| packages::text(&root.join(name)).ok()) {
        Some(c) if c.contains("flattenColorPalette") && c.contains("`--${") => rules::palette_names().map(|n| format!("--{n}")).collect(),
        _ => Vec::new(),
    }
}

/// `root` is already a full path.
pub(crate) fn relative(root: &Path, path: &Path) -> String {
    let text = |p: &Path| p.to_string_lossy().replace('\\', "/");
    if let Ok(p) = path.strip_prefix(root) {
        return text(p);
    }
    // A file in another workspace package, such as ../../packages/tokens/theme.css.
    let common = root.ancestors().find(|a| path.starts_with(a)).unwrap_or(Path::new(""));
    let up = root.strip_prefix(common).map_or(0, |p| p.components().count());
    format!("{}{}", "../".repeat(up), text(path.strip_prefix(common).unwrap_or(path)))
}

impl Styles {
    /// File, line and column of the declaration that applies in a mode.
    fn locate(&self, root: &Path, var: &str, mode: &str) -> (String, usize, usize) {
        let dark = mode.ends_with("dark");
        let is_dark = |d: &Declaration| d.context.iter().any(|c| c.contains("dark"));
        let all = || self.declared.iter().filter(|(_, d)| d.name == var && !d.context.iter().any(|c| c.starts_with("@theme inline")));
        let hit = all().rfind(|(_, d)| is_dark(d) == dark).or_else(|| all().next_back());
        hit.map_or_else(
            || ("theme".into(), 1, 1),
            |(sheet, d)| {
                let (line, column) = rules::position(&self.own[*sheet].css, d.offset);
                (relative(root, &self.own[*sheet].path), line, column)
            },
        )
    }
}

/// The theme of an app as token files.
pub fn import(root: &Path) -> Result<Import, String> {
    let root = real(root)?;
    let package = package(&root).unwrap_or_default();
    Ok(shadcn::import(&styles(&root, &package, tailwind(&root, &package)).theme))
}

/// Full path without `..` or links, so files can be compared.
fn real(root: &Path) -> Result<PathBuf, String> {
    root.canonicalize().map_err(|e| format!("{}: {e}", root.display()))
}

/// Modes that exist in the stylesheet but that no visitor gets to see. A shadcn theme always comes
/// with `.dark`, and many apps never turn it on. Others fix `dark` on `<body>` and never show light.
fn unseen_modes(root: &Path, styles: &Styles, modes: &[Mode], is_setting: &dyn Fn(&Mode) -> bool, sources: &[(String, String)], facts: &[source::Facts]) -> BTreeSet<String> {
    // More contrast and a brand are settings on top of light and dark.
    let themes: Vec<&Mode> = modes.iter().filter(|m| m.own().is_none()).collect();
    let [default, other] = themes[..] else { return BTreeSet::new() };
    if styles.system[usize::from(!other.is_dark())] {
        return BTreeSet::new();
    }
    let html = packages::text(&root.join("index.html")).unwrap_or_default();
    let written: Vec<&str> = sources.iter().filter(|(path, _)| !path.ends_with("theme-switch.tsx")).map(|(_, s)| s.as_str()).collect();
    let Some(hidden) = hidden_theme(&html, [default, other], &written, &facts.iter().collect::<Vec<_>>()) else { return BTreeSet::new() };
    // On a page that is always dark, another theme can still show light colours. More contrast and a brand keep the dark ones.
    let is_hidden = |m: &&Mode| m.is_dark() == hidden.is_dark() && (hidden.is_dark() || m.own().is_none() || is_setting(m));
    modes.iter().filter(is_hidden).map(|m| m.name.clone()).collect()
}

/// Which of two themes no visitor gets to see: the other one when nothing turns it on, or the default one when the page always has the
/// other. The code comes without the switch of Trueline itself, which only counts when something uses it.
pub fn hidden_theme<'m>(html: &str, [default, other]: [&'m Mode; 2], sources: &[&str], facts: &[&source::Facts]) -> Option<&'m Mode> {
    let switched = sources.iter().copied().chain([html]).any(|s| {
        let page = s.contains("documentElement") || s.contains("document.body") || s.contains("querySelector");
        let sets = ["classList", "setAttribute", "dataset", ".className"].iter().any(|m| s.contains(m));
        // Where a page starts light, `"light"` is more often a tone of a badge.
        let is_theme = ["dark", "theme"].iter().any(|w| s.contains(w)) || !other.is_dark() && ["\"light\"", "'light'", "`light`"].iter().any(|w| s.contains(w));
        (page && sets && is_theme) || (s.contains("next-themes") && s.contains("ThemeProvider")) || s.contains("/theme-switch\"")
    });
    let is_page = |name: &str| matches!(name, "html" | "body" | "Html" | "Body");
    // The app decides about it, as in `className={theme === "dark" ? "dark" : ""}` and `data-theme={theme}`.
    let is_chosen = |a: &source::Attr| match (&a.value, a.name.as_str()) {
        (source::AttrValue::Code(_), "data-theme" | "data-mode" | "data-color-scheme") => true,
        (source::AttrValue::Code(code), "class" | "className") => {
            let has_condition = code.replace("?.", ".").contains('?') || code.contains("&&");
            let mut words = code.split(|c: char| !c.is_alphanumeric() && !matches!(c, '-' | '_'));
            has_condition && code.contains(other.name.as_str()) || words.any(|word| word == "theme" || word.ends_with("Theme"))
        }
        _ => false,
    };
    if switched || facts.iter().flat_map(|f| &f.elements).filter(|e| is_page(&e.name)).flat_map(|e| &e.attrs).any(is_chosen) {
        return None;
    }
    let (mut on_page, mut on_part, mut is_back) = (false, false, false);
    for f in facts {
        for (text, element) in f.texts.iter().filter_map(|t| Some((t, &f.elements[t.element?]))) {
            let says = |mode: &Mode| {
                let is_named = |a: &source::Attr| matches!(a.name.as_str(), "data-theme" | "data-mode" | "data-color-scheme") && a.value == source::AttrValue::Text(mode.name.clone());
                element.attrs.iter().any(is_named) || matches!(text.place, source::Place::Class) && text.text.split_whitespace().any(|w| w == mode.name)
            };
            if says(other) {
                let whole = is_page(&element.name);
                on_page |= whole;
                on_part |= !whole;
            }
            is_back |= says(default);
        }
    }
    for tag in ["<html", "<body"] {
        let inside = html.split(tag).nth(1).and_then(|t| t.split('>').next()).unwrap_or_default();
        on_page |= inside.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'')).any(|w| w == other.name);
    }
    match (on_page, on_part) {
        // A light part on a page that is always dark.
        (true, _) if is_back => None,
        (true, _) => Some(default),
        (false, true) => None,
        (false, false) => Some(other),
    }
}

/// Names for whatever the page or the system has, and fonts that come with most computers.
const INSTALLED: [&str; 23] = [
    "inherit", "ui-", "system-ui", "-apple-system", "BlinkMacSystemFont", "sans-serif", "serif", "monospace", "Arial", "Helvetica", "Georgia", "Times",
    "Courier", "Verdana", "Tahoma", "Trebuchet", "Segoe", "Menlo", "Monaco", "Consolas", "Cambria", "SF ", "var(",
];

/// Whether this file makes the browser fetch a font: with a package, a rule of its own, Next.js or a service.
pub fn loads(text: &str, font: &str) -> bool {
    let (name, package) = fontsource(font);
    // `Inter Tight` is another font than `Inter`.
    let has = |what: &str| text.split(what).skip(1).any(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '-' | '_')));
    // `family=Inter:wght@400` or `family=Inter|Lora`, also with every sign written as `%3A`.
    let is_asked = |rest: &str| {
        let list = rest.split(['&', '"', '\'', '`', ')', ' ', '\n']).next().unwrap_or_default();
        let list = [("%20", "+"), ("%7C", "|"), ("%7c", "|"), ("%3A", ":"), ("%3a", ":")].iter().fold(list.to_string(), |l, (sign, is)| l.replace(sign, is));
        list.split('|').any(|one| one.split(':').next() == Some(name.replace(' ', "+").as_str()))
    };
    let is_quote = |c: char| matches!(c, '"' | '\'' | '`');
    // In a stylesheet, or in code that writes one. That can have a list of fonts here.
    let is_named = |rule: &str| {
        // A `${file}` inside it opens and closes too.
        let mut depth = 0;
        let is_end = |c: char| {
            depth += i32::from(matches!(c, '{' | '[')) - i32::from(matches!(c, '}' | ']'));
            matches!(c, '}' | ']') && depth <= 0
        };
        let rule = &rule[..rule.find(is_end).unwrap_or(rule.len())];
        let mut values = ["font-family", "fontFamily"].iter().flat_map(|key| rule.split(key).skip(1));
        values.any(|v| {
            let value = v.trim_start_matches(|c: char| c.is_whitespace() || c == ':' || is_quote(c)).split([';', ',', '\n', '}']).next().unwrap_or_default();
            value.trim().trim_matches(is_quote).eq_ignore_ascii_case(font)
        })
    };
    // `const geist = localFont({ ... })` gives the browser a font called `geist`, whatever the file is called.
    let is_const = || {
        let made = text.split("const ").skip(1).filter_map(|rest| rest.split_once('='));
        let mut made = made.filter(|(left, _)| left.split(':').next().unwrap_or_default().trim().eq_ignore_ascii_case(font));
        let is_call = |(_, right): (&str, &str)| right.split_once('(').is_some_and(|(call, _)| text.contains(&format!("import {} from", call.trim())));
        // Or it says the name itself: `declarations: [{ prop: "font-family", value: "Geist" }]`.
        let mut said = text.split("font-family").skip(1).filter_map(|rest| rest.split('}').next()?.split_once("value:"));
        made.any(is_call) || said.any(|(_, value)| value.trim_start().trim_start_matches(is_quote).split(is_quote).next().is_some_and(|v| v.trim().eq_ignore_ascii_case(font)))
    };
    has(&package)
        || text.split("family=").skip(1).any(is_asked)
        || text.split("@font-face").skip(1).any(is_named)
        || text.contains("next/font/local") && is_const()
        || text.contains("next/font") && has(&name.replace(' ', "_"))
        || text.contains("geist/font") && font.starts_with("Geist")
        // Only that service knows which fonts it sends.
        || text.contains("use.typekit.net")
}

/// The name of a font at Fontsource, and its package. A variable font has a name of its own there, such as `Inter Variable`.
fn fontsource(font: &str) -> (&str, String) {
    let (name, scope) = font.strip_suffix(" Variable").map_or((font, "@fontsource"), |name| (name, "@fontsource-variable"));
    (name, format!("{scope}/{}", name.replace(' ', "-").to_lowercase()))
}

/// Fonts that the design names and nothing loads. The app looks almost right then, so nobody notices.
fn missing_fonts(root: &Path, fonts: &BTreeMap<String, design::Place>, sources: &[(String, String)]) -> Vec<Finding> {
    let wanted = fonts.iter().filter(|(name, _)| !INSTALLED.iter().any(|i| name.starts_with(i)));
    let mut wanted: Vec<_> = wanted.filter(|(name, _)| !sources.iter().any(|(_, text)| loads(text, name))).collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    let others = walk(root, false).filter(|e| e.path().extension().is_some_and(|x| ["css", "html", "scss"].iter().any(|kind| x == *kind)));
    let others: Vec<String> = others.filter_map(|e| packages::text(e.path()).ok()).collect();
    wanted.retain(|(name, _)| !others.iter().any(|text| loads(text, name)));
    let finding = |(name, (file, line, column)): (&String, &design::Place)| Finding {
        rule: "font-missing", level: Level::Warn, status: Status::New, file: file.clone(), line: *line, column: *column, found: name.clone(),
        message: format!("Nothing in this app loads {name}, so people see another font. Import it, for example from `{}`.", fontsource(name).1),
        wcag: None, fix: Fix::by(By::Agent), contrast: None,
    };
    wanted.into_iter().map(finding).collect()
}

fn theme_findings(root: &Path, styles: &Styles, modes: &[Mode], unseen: &BTreeSet<String>) -> (usize, Vec<Finding>) {
    let import = shadcn::import_in(&styles.theme, modes);
    let Ok(resolver) = import.resolver() else { return (0, Vec::new()) };
    let (mut measured, mut out) = (0, Vec::new());
    for input in resolver.inputs() {
        let Ok(tokens) = resolver.resolve(&input) else { continue };
        let mode = input.get("theme").map_or("default", String::as_str);
        let mut failing = tokens.contrast("color.surface.page").0;
        measured += failing.len();
        failing.retain(|p| !p.passes());
        // Of the backgrounds of a colour, the worst first.
        failing.sort_by(|a, b| a.foreground.cmp(&b.foreground).then(a.ratio.total_cmp(&b.ratio)));
        for pair in failing {
            let name = |path: &str| import.names.get(path).cloned().unwrap_or_else(|| path.to_string());
            let (fg, bg) = (name(&pair.foreground), name(&pair.background));
            let certain = shadcn::is_certain(&pair.foreground);
            let (file, line, column) = styles.locate(root, &fg, mode);
            let (rule, wcag) = if pair.min >= 4.5 { ("contrast-text", "1.4.3 AA") } else { ("contrast-ui", "1.4.11 AA") };
            let mut note = if certain { "" } else { rules::BORDER_NOTE }.to_string();
            if unseen.contains(mode) {
                note += &rules::unseen_note(mode);
            }
            out.push(Finding {
                rule,
                level: if certain && !unseen.contains(mode) { Level::Block } else { Level::Warn },
                status: Status::New,
                file,
                line,
                column,
                found: format!("{fg} on {bg} ({mode})"),
                message: format!("Contrast is {:.2}:1 and needs {}:1.{note}", pair.ratio, pair.min),
                wcag: Some(wcag),
                fix: Some(Fix { by: By::Person, replace: None, options: pair.options }),
                contrast: Some(Contrast { ratio: pair.ratio, group: Some(format!("{fg} ({mode})")), name: None }),
            });
        }
    }
    (measured, out)
}

/// Nobody could put the letters of another encoding back, so `--fix` may not write such a file.
fn leave_other_encodings(root: &Path, sources: &[(String, String)], findings: &mut [Finding]) {
    let is_other = |(name, text): &&(String, String)| text.contains('\u{fffd}') && fs::read_to_string(root.join(name)).is_err();
    let others: BTreeSet<&String> = sources.iter().filter(is_other).map(|(name, _)| name).collect();
    for f in findings.iter_mut().filter(|f| others.contains(&f.file)) {
        if let Some(fix) = f.fix.as_mut().filter(|fix| fix.by == By::Trueline) {
            fix.by = By::Agent;
            f.message += " This file is not saved as UTF-8, so `--fix` leaves it. Save it that way first.";
        }
    }
}

/// Tests, stories and settings are left out.
pub fn is_checked(path: &Path) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let source = [".tsx", ".jsx", ".ts", ".js"].iter().any(|e| name.ends_with(e));
    let test = [".test.", ".spec.", ".stories.", ".gen.", ".generated.", ".d.ts", ".config."].iter().any(|m| name.contains(m));
    let named = |c: Component| if let Component::Normal(name) = c { name.to_str().map(str::to_string) } else { None };
    let folders: Vec<String> = path.parent().into_iter().flat_map(Path::components).filter_map(named).collect();
    let folders: Vec<&str> = folders.iter().map(String::as_str).collect();
    // Below the folder with the pages, `tests` can be the name of one, and `test` can be one anywhere deeper in an app.
    let folder = folders.iter().any(|c| matches!(*c, "__tests__" | "__mocks__" | "__generated__"))
        || folders.iter().take_while(|c| !matches!(**c, "app" | "pages" | "routes")).any(|c| matches!(*c, "e2e" | "tests"))
        || matches!(folders.strip_prefix(&["src"]).unwrap_or(&folders), ["test", ..]);
    source && !test && !folder
}

pub fn check(app: &Path, baseline: Option<&Baseline>) -> Result<Report, String> {
    check_draft(app, baseline, None)
}

/// The same, as if one file was already saved: its path from the app folder, and its text.
pub fn check_draft(app: &Path, baseline: Option<&Baseline>, draft: Option<(&str, &str)>) -> Result<Report, String> {
    let root = &real(app)?;
    let package = package(root);
    let mut settings = design::settings(root)?;
    if let Some(s) = &mut settings {
        s.merge = package.as_ref().and_then(|p| major(root, p, "tailwind-merge"));
    }
    if package.is_none() && (settings.is_none() || root.join("package.json").exists()) {
        return Err(format!("{} has no readable package.json", root.display()));
    }
    let tailwind = package.as_ref().map(|p| tailwind(root, p));
    let voice = Voice::load(root, settings.as_ref().map_or(&[], |s| &s.extends))?;
    let mut styles = package.as_ref().zip(tailwind).map(|(p, v)| styles(root, p, v)).unwrap_or_default();

    let mut unreadable: Vec<String> = styles.closed.iter().map(|p| relative(root, p)).collect();
    let mut sources: Vec<(String, String)> = walk(root, false)
        .filter(|e| package.is_some() && !e.path_is_symlink() && is_checked(e.path().strip_prefix(root).unwrap_or(e.path())))
        .filter_map(|e| {
            let name = relative(root, e.path());
            packages::text(e.path()).map_err(|_| unreadable.push(name.clone())).ok().map(|text| (name, text))
        })
        .filter(|(_, text)| !text.lines().next().is_some_and(|l| l.contains(GENERATED_MARK)))
        .collect();
    if let Some((file, text)) = draft {
        sources.retain(|(name, _)| name != file);
        sources.push((file.into(), text.into()));
    }
    let facts: Vec<source::Facts> =
        sources.par_iter().map(|(name, src)| source::read(Path::new(name), src)).collect();

    let (mut variables, mut set_apart) = (std::mem::take(&mut styles.variables), std::mem::take(&mut styles.set_apart));
    for f in &facts {
        set_apart.extend(f.variables.iter().cloned());
        // Arbitrary properties such as `[--gap:1rem]` define variables too.
        for t in f.texts.iter().filter(|t| t.text.contains("[--")) {
            set_apart.extend(t.text.split("[--").skip(1).filter_map(|s| s.split_once(':')).map(|(n, _)| format!("--{n}")));
        }
    }
    variables.extend(set_apart.iter().cloned());
    let variable_prefixes = facts
        .iter()
        .flat_map(|f| &f.texts)
        .filter(|t| t.open_end)
        .filter_map(|t| t.text.rsplit(char::is_whitespace).next())
        .filter(|w| w.starts_with("--") && w.len() > 3)
        .map(str::to_string)
        .collect();
    let mut modes = styles.theme.modes(shadcn::is_theme_color);
    if let Some(settings) = &settings {
        // `data-theme="party"` on a dark page would be two themes of the design at once.
        let themes: Vec<String> = design::themes(root, settings).iter().map(|name| format!("theme-{name}")).collect();
        modes.retain(|m| m.own().is_none_or(|own| own == m.name || !themes.iter().any(|t| t == own)));
    }
    // The design says what goes on top of a theme, whatever switches it on.
    let choices = settings.as_ref().map(|s| design::choices(root, s)).unwrap_or_default();
    let is_setting = |m: &Mode| {
        let is_choice = |own: &str| choices.iter().any(|c| own.strip_suffix(c.as_str()).is_some_and(|start| start.is_empty() || start.ends_with('-')));
        m.is_setting() || m.own().is_some_and(is_choice)
    };
    // Where a page starts dark, `contrast-more` is the same as `contrast-more-dark`. Then it is the light one that is left.
    if let Some(light) = modes.iter().find(|m| modes[0].is_dark() && m.own().is_none() && !m.is_dark()).cloned() {
        let both: BTreeSet<String> = modes.iter().filter_map(|m| m.name.strip_suffix("-dark").map(str::to_string)).collect();
        modes.iter_mut().filter(|m| is_setting(m) && both.contains(&m.name)).for_each(|m| *m = m.over(&light));
    }
    let unseen = unseen_modes(root, &styles, &modes, &is_setting, &sources, &facts);
    let mut themes: Vec<String> = modes.iter().map(|m| m.name.clone()).collect();
    let (mut keep, mut kept) = (BTreeSet::new(), String::new());
    let (mut faint, mut first) = (Vec::new(), None);
    let (pairs, mut findings, design) = if let Some(settings) = &settings {
        let named: Vec<design::Source> = sources.iter().map(|(n, _)| n.as_str()).zip(&facts).collect();
        let mut loaded = design::load(root, settings, &named, &unseen)?;
        if package.is_some() {
            loaded.findings.extend(missing_fonts(root, &loaded.fonts, &sources));
        } else {
            themes = loaded.themes;
        }
        // The stylesheet says so too when the setting changes a colour that shadcn has as well.
        themes.extend(loaded.settings.into_iter().filter(|name| !themes.iter().any(|t| t.starts_with(name.as_str()))).collect::<Vec<_>>());
        (keep, kept, faint, first) = (loaded.keep, loaded.kept, loaded.faint, loaded.first);
        design::say_where_from(settings, &mut loaded.findings);
        (loaded.pairs, loaded.findings, Some(loaded.design))
    } else {
        let (pairs, findings) = theme_findings(root, &styles, &modes, &unseen);
        (pairs, findings, None)
    };
    let version = tailwind.unwrap_or(4);
    let mut names3 = (version == 3).then(|| Names3::new(&config::all(root), styles.own.iter().map(|s| s.css.as_str())));
    // Classes can be in a stylesheet that nobody could look in.
    if let Some(names) = names3.as_mut().filter(|n| !styles.closed.is_empty() && n.gap.is_none()) {
        names.gap.clone_from(&styles.gap);
    }
    let gap = match tailwind {
        Some(3) => names3.as_ref().and_then(|n| n.gap.clone()),
        Some(_) => styles.gap,
        None => None,
    };
    let mut names = styles.names.filter(|_| version >= 4);
    for (_, text) in &sources {
        names.iter_mut().for_each(|n| n.add_selectors(text));
        names3.iter_mut().for_each(|n| n.add_selectors(text));
    }
    let files = Files::new(sources.iter().map(|(name, _)| name.as_str()).zip(&facts));
    let looked_up = facts.iter().flat_map(|f| f.looked_up.iter().cloned()).collect();
    let context = Context {
        unseen, theme: styles.theme, modes, variables, set_apart, looked_up, is_part: gap.is_some() || styles.has_two, variable_prefixes, files, tailwind: version,
        global_focus: styles.global_focus, names, names3, design,
    };
    let is_known = |name: &str| {
        context.variables.contains(name) || context.variable_prefixes.iter().any(|p| name.starts_with(p.as_str()))
            || rules::is_provided(name, version, &context.variables)
    };
    let (generated, own): (Vec<Sheet>, Vec<Sheet>) = styles.own.iter().flat_map(apart).partition(|s| s.css.contains(GENERATED_MARK));
    let tokens = std::iter::once(kept.as_str()).chain(generated.iter().map(|s| s.css.as_str()));
    let ours = settings.is_some().then(|| sheets::Ours::new(tokens, &context.theme, &keep));
    // A stylesheet that the main one does not import can come before or after it, so nobody knows which value wins.
    let reached: BTreeSet<&PathBuf> = styles.declared.iter().map(|(sheet, _)| &styles.own[*sheet].path).collect();
    let ours = |s: &Sheet| ours.as_ref().filter(|_| reached.contains(&s.path));
    let mut results: Vec<rules::FileResult> = own.iter().map(|s| sheets::check(&relative(root, &s.path), &s.css, ours(s), &is_known)).collect();
    results.par_extend(sources
        .par_iter()
        .zip(&facts)
        .map(|((name, src), f)| rules::check_with(name, src, f, &context, voice.as_ref().map(|v| v.check(f)).unwrap_or_default())));

    let animated = facts.iter().flat_map(|f| &f.texts).filter(|t| {
        crate::class::classes(&t.text).any(|c| c.base.starts_with("animate-") && !matches!(c.base, "animate-none" | "animate-spin"))
    }).count();
    let respects = styles.reduced_motion
        || facts.iter().any(|f| {
            f.texts.iter().any(|t| t.text.contains("motion-reduce:") || t.text.contains("motion-safe:") || t.text.contains("prefers-reduced-motion"))
        });
    if animated > 0 && !respects {
        findings.push(Finding {
            rule: "reduced-motion", level: Level::Warn, status: Status::New, file: "package.json".into(), line: 1, column: 1,
            found: format!("{animated} animated class lists"),
            message: "Nothing in this app reacts to the reduced motion setting.".into(),
            wcag: Some("2.3.3 AAA"), fix: Fix::by(By::Agent), contrast: None,
        });
    }
    let mut excepted = Vec::new();
    for r in results {
        findings.extend(r.findings);
        excepted.extend(r.excepted);
    }
    // Another page can need a line that does nothing on the ones with the tokens.
    let is_idle = |f: &&mut Finding| f.rule == "token-override" && f.message.ends_with(sheets::IDLE);
    if findings.iter_mut().any(|f| is_idle(&f)) {
        let brought: Vec<Sheet> = styles.own.iter().filter(|s| styles.brought.contains(&s.path)).cloned().collect();
        let main = brought.iter().find(|s| packages::has_tailwind(&s.css, version)).map(|s| relative(root, &s.path)).unwrap_or_default();
        for (sheet, by) in loaded_elsewhere(root, &brought, version) {
            let words = format!("does nothing on a page with the tokens. {} loads this file without {main}, so leave the line there, or load {main} instead.", relative(root, &by));
            for f in findings.iter_mut().filter(is_idle).filter(|f| f.file == relative(root, &sheet)) {
                f.message = f.message.replace(sheets::IDLE, &words);
            }
        }
    }
    // A file that nobody could look in can set any variable.
    let is_closed = !unreadable.is_empty();
    if is_closed {
        findings.retain(|f| f.rule != "unknown-token" || !f.found.starts_with("--"));
    }
    if let Some(package) = package.as_ref().filter(|_| findings.iter().any(|f| f.rule == "unknown-token")) {
        let none = BTreeMap::new();
        let finder = Finder::new(root, package, version, &none);
        elsewhere::App { root, finder: &finder, sources: &sources, facts: &facts, missing: &styles.missing }.settle(&mut findings);
    }
    leave_other_encodings(root, &sources, &mut findings);
    // The project says why it does this another way.
    if let Some(allow) = settings.as_ref().map(|s| &s.allow).filter(|a| !a.is_empty()) {
        excepted.extend(findings.extract_if(.., |f| allow.contains_key(f.rule)));
    }
    let design = root.join("design");
    unreadable.extend(sources.iter().zip(&facts).filter(|(_, f)| f.failed).map(|((n, _), _)| n.clone()));
    let read = styles.own.iter().map(|s| s.path.clone()).chain(walk(&design, false).map(DirEntry::into_path));
    let of_code = sources.iter().map(|(name, _)| name).chain(&unreadable).cloned();
    let files: BTreeSet<String> = read.map(|p| relative(root, &p)).chain(of_code).collect();
    let is_unmeasured = findings.iter().any(|f| f.rule == "token-invalid" || f.rule == "generated-stale" && f.file.starts_with("design/shared/"));
    // Of a package that is not installed here nobody knows the variables.
    let unsure: BTreeSet<Key> = findings.iter().filter(|f| f.rule == "unknown-token" && f.level == Level::Warn).map(baseline::key).collect();
    let has_names = context.names.is_some() || context.names3.as_ref().is_some_and(|n| n.gap.is_none());
    let is_unseen = |entry: &Key| {
        let (file, rule, found) = entry;
        let (is_contrast, is_unknown) = (rule.starts_with("contrast-"), rule == "unknown-token");
        let is_variable = is_unknown && found.starts_with("--");
        let is_guess = is_variable && rules::is_guess(found, version, &context.variables);
        unreadable.contains(file) || is_closed && is_variable || unsure.contains(entry) || is_unmeasured && is_contrast && file.starts_with("design/")
            || files.contains(file) && (is_guess || styles.is_part && is_contrast || !has_names && is_unknown && !is_variable)
    };
    let baseline = baseline.map(|b| {
        let mut b = b.clone();
        first.iter().for_each(|theme| b.first_theme(theme));
        (b.len(), b.apply(&mut findings, &files, &is_unseen))
    });
    // A text that fails on several backgrounds is one thing to repair, or two when only some of them are known.
    let mut told = BTreeSet::new();
    let mut is_worst = |f: &Finding| {
        let group = f.contrast.as_ref().and_then(|c| c.group.clone());
        group.is_none_or(|group| told.insert((f.level, f.status == Status::New, group)))
    };
    let (findings, others) = findings.into_iter().partition(|f| is_worst(f));
    Ok(Report {
        root: app.to_path_buf(),
        files: sources.len(),
        read: files,
        unreadable,
        tailwind,
        modes: themes,
        unseen: context.unseen,
        pairs,
        findings,
        others,
        excepted,
        faint,
        baseline,
        adopted: settings.is_some(),
        gap,
    })
}

impl Report {
    /// Everything that a baseline has to know, also what people see in the place of something worse.
    pub fn all(&self) -> impl Iterator<Item = &Finding> {
        self.findings.iter().chain(&self.others)
    }

    /// Faint pairs that nobody has to correct today, because the baseline knows them or because they only warn, such as the edge of
    /// a field. A component that shows one of them is not a new problem.
    pub fn known_pairs(&self) -> Vec<design::Faint> {
        let is_known = |p: &&design::Faint| {
            let of = self.all().find(|f| f.contrast.as_ref().is_some_and(|c| c.name.as_ref() == Some(&p.name)));
            of.is_some_and(|f| !f.blocks())
        };
        self.faint.iter().filter(is_known).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_git_ignores() {
        let root = std::env::temp_dir().join(format!("trueline-ignored-{}", std::process::id()));
        let skill = ".claude/skills/trueline/SKILL.md";
        for (above, own, file, want) in [
            ("", "", skill, false),
            (".claude/\n", "", skill, true),
            ("/.claude\n", "", skill, false),
            ("", "/.claude\n", skill, true),
            ("apps/web/.claude\n", "", skill, true),
            ("*.md\n", "", "DESIGN.md", true),
            ("*.md\n", "!DESIGN.md\n", "DESIGN.md", false),
            (".claude/*\n!.claude/skills/\n", "", skill, false),
            // The folder is left out, so git never sees the line about the file.
            (".claude/\n!.claude/skills/trueline/SKILL.md\n", "", skill, true),
            ("", ".claude/\n!SKILL.md\n", skill, true),
            ("DESIGN.md/\n", "", "DESIGN.md", false),
        ] {
            let _ = fs::remove_dir_all(&root);
            let app = root.join("apps/web");
            fs::create_dir_all(root.join(".git")).unwrap();
            fs::create_dir_all(&app).unwrap();
            fs::write(root.join(".gitignore"), above).unwrap();
            fs::write(app.join(".gitignore"), own).unwrap();
            assert_eq!(is_ignored(&app, file), want, "{above:?} {own:?} {file}");
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_font_is_loaded_by_its_own_name() {
        for text in [
            "import \"@fontsource/inter/400.css\";",
            "@import '@fontsource/inter';",
            "<link href=\"https://fonts.googleapis.com/css2?family=Inter:wght@400;700&display=swap\">",
            "@font-face { font-family: \"Inter\"; src: url(inter.woff2) }",
            "@font-face{src:url(a.woff2);font-family:inter}",
            "'@font-face': { fontFamily: 'Inter', src: 'url(a.woff2)' }",
            "\"@font-face\": [{ fontFamily: \"Lora\", src: [\"a.woff2\"] }, { fontFamily: \"Inter\", src: \"b.woff2\" }]",
            "'@font-face': { 'font-family': 'Inter', src: 'url(a.woff2)' }",
            "`@font-face { src: url(${file}); font-family: Inter; }`",
            "import localFont from \"next/font/local\"; export const inter = localFont({ src: \"./fonts/a.woff2\", variable: \"--font-sans\" })",
            "import local from 'next/font/local'; const Inter: NextFont = local({ src: './a.woff2' })",
            "import localFont from \"next/font/local\"; const sans = localFont({ src: \"a.woff2\", declarations: [{ prop: \"font-family\", value: \"Inter\" }] })",
            "https://fonts.googleapis.com/css2?family=Inter%3Awght%40400%3B700",
            "https://fonts.googleapis.com/css?family=Inter%7CLora",
            "import { Inter, Lora } from \"next/font/google\";",
            "<link rel=\"stylesheet\" href=\"https://use.typekit.net/abc1def.css\">",
        ] {
            assert!(loads(text, "Inter"), "{text}");
        }
        for text in [
            "import \"@fontsource/inter-tight/400.css\";",
            "import \"@fontsource-variable/inter\";",
            "https://fonts.googleapis.com/css2?family=Inter+Tight:wght@400",
            "https://fonts.googleapis.com/css2?family=Inter%20Tight",
            "\"@font-face\": [{ fontFamily: \"Lora\" }], body: { fontFamily: \"Inter\" }",
            "import localFont from \"next/font/local\"; const interSans = localFont({ src: \"./fonts/InterVariable.woff2\" })",
            "import localFont from \"next/font/local\"; const inter = pick(\"Lora\"); const lora = localFont({ src: \"./Lora.woff2\" })",
            "import { Inter_Tight } from \"next/font/google\";",
            "@font-face { font-family: \"Lora\" } .a { font-family: Inter } /* Interactive */",
            "p { font-family: Inter, sans-serif }",
        ] {
            assert!(!loads(text, "Inter"), "{text}");
        }
        assert!(loads("import \"@fontsource-variable/open-sans\";", "Open Sans Variable") && !loads("import \"@fontsource/open-sans\";", "Open Sans Variable"));
        assert!(loads("import { Open_Sans } from \"next/font/google\";", "Open Sans") && loads("?family=Open+Sans&family=Lora", "Open Sans"));
    }
}
