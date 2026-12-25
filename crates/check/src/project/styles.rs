//! The stylesheets of an app, and those that belong to something else.

use super::folders::{real, relative, walk};
use super::versions::{package, tailwind};
use crate::config::{self, Config};
use crate::names::Names;
use crate::rules;
use ignore::DirEntry;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use trueline_project::output;
use trueline_project::packages::{self, Finder, Origin, Sheet};
use trueline_tokens::css::{self, Declaration, Theme, declarations, has_global_focus_style};
use trueline_tokens::shadcn::{self, Import};

#[derive(Default)]
pub(super) struct Styles {
    /// The stylesheets of the app and of packages in the same repository.
    pub(super) own: Vec<Sheet>,
    /// Those of them that the main one brings in, and itself.
    pub(super) brought: BTreeSet<PathBuf>,
    pub(super) theme: Theme,
    /// Where each theme variable was declared: the place of its stylesheet in `own`, and the line.
    pub(super) declared: Vec<(usize, Declaration)>,
    pub(super) variables: BTreeSet<String>,
    /// Those from a stylesheet that the main one does not bring in, or from one of a package.
    pub(super) set_apart: BTreeSet<String>,
    pub(super) reduced_motion: bool,
    pub(super) global_focus: bool,
    /// Dark, and light, can follow the system setting. Then they need no code.
    pub(super) system: [bool; 2],
    /// Every class name that exists. `None` when something can add names that nobody knows.
    pub(super) names: Option<Names>,
    /// What that is, in words that follow "because".
    pub(super) gap: Option<String>,
    /// A stylesheet is missing, such as one of a package that is not installed. With it all of this can be different.
    pub(super) is_part: bool,
    /// Two pages can each have a stylesheet that brings in Tailwind, and nobody knows which one a file is on.
    pub(super) has_two: bool,
    /// Stylesheets that this program may not open.
    pub(super) closed: BTreeSet<PathBuf>,
    /// Names in an `@import` that lead nowhere.
    pub(super) missing: Vec<String>,
}

/// With Tailwind 3 a stylesheet of the app has a generated part in it. Both parts keep their places in the file.
pub(super) fn apart(sheet: &Sheet) -> Vec<Sheet> {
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

pub(super) fn styles(root: &Path, package: &Value, tailwind: u32) -> Styles {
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

impl Styles {
    /// File, line and column of the declaration that applies in a mode.
    pub(super) fn locate(&self, root: &Path, var: &str, mode: &str) -> (String, usize, usize) {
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
