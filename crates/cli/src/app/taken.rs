//! Names that an app uses already, although its theme does not have them. `bg-success` can be in the code as a class
//! that does nothing, as one from another stylesheet or a plugin, or as a word that is no class at all. A token with
//! that name would bring it to life, and the app would look different. So a new token never gets such a name.

use crate::app::{relative, slashes};
use crate::app::styles::{self, Origin, Sheet};
use ignore::WalkBuilder;
use std::cell::LazyCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use trueline_check::class::{self, Class};
use trueline_check::names::{self, Names};
use trueline_export::GENERATED_MARK;
use trueline_project::packages::{self, normal};
use trueline_tokens::css::{Declaration, Theme, properties};

const STYLES: [&str; 6] = ["css", "pcss", "scss", "sass", "less", "styl"];
/// Texts for people, and files that a program writes.
const SKIP: [&str; 4] = ["md", "lock", "map", "svg"];
/// Data can hold classes, but no variables: `--input` is a setting of a program there.
const DATA: [&str; 6] = ["json", "yaml", "yml", "toml", "txt", "csv"];

/// The step that numbers count in, as in `p-4`. The components of Trueline need it.
pub const SPACING: &str = "--spacing";

/// Words, each with the places where it is.
pub type Places = BTreeMap<String, Vec<String>>;

/// Every word in an app that can be a class, and every variable.
#[derive(Default)]
pub struct Code {
    words: Places,
    variables: Places,
    /// What stands in front of a class, such as `md` in `md:flex`.
    variants: Places,
    /// Where the code has the class `container`, which has a width for every breakpoint of the theme.
    containers: Vec<String>,
    /// Selectors that a part of a page answers to: `.light` for its class, `[data-theme="light"]` for its attribute.
    pub parts: BTreeSet<String>,
    /// The code has classes such as `dark:hidden`.
    pub asks_dark: bool,
}

/// What an attribute of an element can have, as selectors. The page itself is no part of a page.
fn parts(text: &str) -> BTreeSet<String> {
    let in_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    let mut out = BTreeSet::new();
    for (at, _) in text.match_indices('=') {
        let name = &text[text[..at].rfind(|c| !in_name(c)).map_or(0, |i| i + text[i..].chars().next().map_or(1, char::len_utf8))..at];
        let is_class = matches!(name, "class" | "className");
        if !is_class && !name.starts_with("data-") || text[..at].rfind('<').is_some_and(|i| text[i..].starts_with("<html")) {
            continue;
        }
        let rest = text[at + 1..].trim_start();
        let end = match rest.chars().next() {
            Some(quote @ ('"' | '\'')) => rest[1..].find(quote).map(|i| i + 1),
            Some('{') => {
                let mut depth = 0;
                rest.char_indices().find(|(_, c)| {
                    depth += i32::from(*c == '{') - i32::from(*c == '}');
                    depth == 0
                }).map(|(i, _)| i)
            }
            _ => None,
        };
        // Words of code between the braces are in here too, and do no harm.
        for word in rest[..end.unwrap_or(0)].split(|c| !in_name(c) && c != ':').filter(|w| !w.is_empty()) {
            out.insert(if is_class { format!(".{word}") } else { format!("[{name}=\"{word}\"]") });
        }
    }
    out
}

/// Where `dark:hidden` is in a class list, also inside another variant as in `not-dark:hidden`. In an object, as in `dark: "#000"`,
/// it is something else.
pub fn dark_classes(text: &str) -> impl Iterator<Item = usize> {
    const AROUND: [&str; 5] = ["not-", "group-", "peer-", "in-", "has-"];
    let is_class = |i: usize| {
        let mut front = &text[..i];
        while let Some(rest) = AROUND.iter().find_map(|variant| front.strip_suffix(variant)) {
            front = rest;
        }
        let before = front.chars().next_back();
        let after = text[i + 5..].chars().next();
        before.is_none_or(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | ':'))
            && after.is_some_and(|c| c.is_ascii_lowercase() || matches!(c, '-' | '[' | '!' | '*' | '(' | '@'))
    };
    text.match_indices("dark:").map(|(i, _)| i).filter(move |i| is_class(*i))
}

/// Folders that a stylesheet names for Tailwind to look in: `@source "../ui"`, or `source("../ui")` behind an import.
pub fn sources(sheet: &Sheet) -> impl Iterator<Item = PathBuf> {
    let folder = sheet.path.parent().unwrap_or(&sheet.path);
    let behind_an_import = sheet.css.split(" source(").skip(1).filter_map(styles::in_quotes);
    styles::named(&sheet.css, "@source").into_iter().chain(behind_an_import).map(move |path| start(folder, path))
}

/// The folder where a pattern such as `../ui/**/*.tsx` starts.
pub fn start(folder: &Path, pattern: &str) -> PathBuf {
    let whole = pattern.split('/').take_while(|part| !part.contains(['*', '{', '[', '?'])).collect::<Vec<_>>().join("/");
    normal(&folder.join(whole))
}

/// Tailwind takes a class out of any text, so this does not look at what a word is for.
fn words(line: &str) -> impl Iterator<Item = &str> {
    let ends = |c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '<' | '>' | '{' | '}' | '(' | ')' | '[' | ']' | ',' | ';' | '=' | '|' | '\\' | '.');
    line.split(ends).map(|w| w.trim_start_matches(':'))
}

/// The class, and not a variable of the code with this name.
fn has_container(line: &str) -> bool {
    let is_end = |c: Option<char>| c.is_none_or(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | ';' | ':'));
    line.match_indices("container").any(|(i, word)| {
        let (before, after) = (&line[..i], &line[i + word.len()..]);
        is_end(before.chars().next_back()) && is_end(after.chars().next())
            && !before.trim_end().ends_with(['{', ',', '(', '=']) && !after.trim_start().starts_with(['}', ',', ')', '=', ':', '.', '?'])
    })
}

/// `--success`, and not the end of `btn--success`. `--shadow-2xl: initial` says that there is no such name, which is no use of it.
fn variables(line: &str) -> impl Iterator<Item = &str> {
    let in_name = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_');
    let is_reset = |rest: &str| rest.trim_start().strip_prefix(':').is_some_and(|value| value.trim_start().starts_with("initial"));
    line.match_indices("--").filter(move |(i, _)| !line[..*i].ends_with(in_name)).filter_map(move |(i, _)| {
        let end = line[i..].find(|c| !in_name(c)).map_or(line.len(), |n| i + n);
        (end > i + 2 && !is_reset(&line[end..])).then(|| &line[i..end])
    })
}

/// Variables that one theme has on every part of a page, and an older one did not.
fn fresh<'t>(old: &Theme, new: &'t Theme) -> BTreeSet<&'t str> {
    let known = old.everywhere();
    // Tailwind has `rounded-full` without a variable, and it looks the same.
    new.everywhere().into_iter().filter(|n| !known.contains(n) && *n != "--radius-full").collect()
}

/// Files outside of the app. A stylesheet can name the folder of another app, because its code has classes from here.
/// What that app calls its own colours, and what Trueline wrote there, stays there.
struct Neighbors<'a> {
    root: &'a Path,
    /// The packages that the app uses.
    uses: BTreeSet<String>,
    /// For a folder: whether it is a design that Trueline keeps, and whether its stylesheets can be in a page of the app.
    known: HashMap<PathBuf, (bool, bool)>,
}

impl<'a> Neighbors<'a> {
    fn of(root: &'a Path) -> Self {
        let package = crate::read_json(&root.join("package.json")).unwrap_or_default();
        let lists = ["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"];
        let uses = lists.iter().filter_map(|list| package[*list].as_object()).flat_map(|all| all.keys().cloned()).collect();
        Self { root, uses, known: HashMap::new() }
    }

    fn look(&mut self, folder: &Path) -> (bool, bool) {
        if let Some(known) = self.known.get(folder) {
            return *known;
        }
        let above = folder.parent().map(Path::to_path_buf);
        let is_design = folder.ends_with("design") && folder.join("trueline.json").is_file();
        let package = crate::read_json(&folder.join("package.json")).ok();
        let (in_design, above) = above.map_or((false, true), |above| self.look(&above));
        let is_used = package.as_ref().and_then(|p| p["name"].as_str()).map_or(above, |name| self.uses.contains(name));
        self.known.insert(folder.to_path_buf(), (is_design || in_design, is_used));
        (is_design || in_design, is_used)
    }

    /// Whether nothing in this file has a meaning in the app.
    fn keeps(&mut self, file: &Path, is_style: bool, text: &str) -> bool {
        if file.starts_with(self.root) {
            return false;
        }
        let (in_design, is_used) = self.look(file.parent().unwrap_or(file));
        // What is installed is there because something uses it.
        let is_installed = file.components().any(|c| c.as_os_str() == "node_modules");
        in_design || text.contains(GENERATED_MARK) || is_style && !is_used && !is_installed
    }
}

impl Code {
    /// `config` is the name of the settings of Tailwind 3, in an app that uses them, and `outside` has more folders with
    /// code that gets its classes there.
    pub fn read(root: &Path, sheets: &[Sheet], config: Option<&str>, outside: &[PathBuf]) -> Self {
        let mut me = Self::default();
        let mut folders = vec![root.to_path_buf()];
        folders.extend(sheets.iter().flat_map(sources).chain(outside.iter().cloned()).filter(|f| f.exists()).chain(styles::plugins(sheets)));
        let mut files: BTreeSet<PathBuf> = sheets.iter().filter(|s| s.origin == Origin::Workspace).map(|s| s.path.clone()).collect();
        for folder in &folders {
            // A package that is named on purpose is read, although git ignores it.
            let installed = folder.components().any(|c| c.as_os_str() == "node_modules");
            let skip = move |name: &str| name == "node_modules" && !installed;
            let walk = WalkBuilder::new(folder).require_git(false).git_ignore(!installed)
                .filter_entry(move |e| e.depth() == 0 || !skip(&e.file_name().to_string_lossy())).build();
            files.extend(walk.flatten().map(ignore::DirEntry::into_path).filter(|p| p.is_file()));
        }
        let mut neighbors = Neighbors::of(root);
        for file in files {
            let name = file.file_name().unwrap_or_default().to_string_lossy().to_string();
            let ending = name.rsplit('.').next().unwrap_or_default();
            // The settings of Tailwind 3 often stay behind after an upgrade, and nothing reads them.
            let skip = SKIP.contains(&ending) || name.contains("-lock.") || name.starts_with("tailwind.config.") && config != Some(&name);
            if skip || fs::metadata(&file).is_ok_and(|m| m.len() > 2_000_000) {
                continue;
            }
            // Tailwind reads code in any encoding. A picture has a zero in it.
            let Some(text) = packages::text(&file).ok().filter(|text| !text.contains('\0')) else { continue };
            if !sheets.iter().any(|s| s.path == file) && neighbors.keeps(&file, STYLES.contains(&ending), &text) {
                continue;
            }
            let place = file.strip_prefix(root).map_or_else(|_| relative(root, &file), slashes);
            me.add(&place, ending, &text);
        }
        me
    }

    fn add(&mut self, file: &str, ending: &str, text: &str) {
        let (mut seen, mut named) = (BTreeSet::new(), BTreeSet::new());
        let is_style = STYLES.contains(&ending);
        self.asks_dark |= dark_classes(text).next().is_some() || is_style && text.contains("@variant dark");
        if !is_style && !DATA.contains(&ending) {
            self.parts.extend(parts(text));
        }
        for (i, line) in text.lines().enumerate() {
            let place = || format!("{file}:{}", i + 1);
            if !is_style || line.contains("@source inline") {
                for word in words(line).filter(|w| w.contains(['-', ':']) && seen.insert(*w)) {
                    if word.contains('-') {
                        self.words.entry(word.into()).or_default().push(place());
                    }
                    let (front, _) = word.rsplit_once(':').filter(|(_, class)| !class.is_empty()).unwrap_or_default();
                    for variant in front.split(':').filter(|v| !v.is_empty()) {
                        self.variants.entry(variant.into()).or_default().push(place());
                    }
                }
            }
            if has_container(line) && (!is_style || line.contains("@apply")) && !DATA.contains(&ending) {
                self.containers.push(place());
            }
            if !DATA.contains(&ending) {
                for name in variables(line).filter(|w| named.insert(*w)) {
                    self.variables.entry(name.into()).or_default().push(place());
                }
            }
        }
    }

    /// The new variables whose name this app uses for something else, with the words and their places.
    pub fn taken(&self, before: &[Sheet], old: &Theme, new: &Theme) -> BTreeMap<String, Places> {
        let mut out = self.taken_classes(before, old, new);
        for (name, places) in self.taken_variables(old, new) {
            out.entry(name.clone()).or_default().insert(name, places);
        }
        out
    }

    /// New variables that code or a stylesheet uses, or sets on a part of a page, with the places.
    pub fn taken_variables(&self, old: &Theme, new: &Theme) -> BTreeMap<String, Vec<String>> {
        let unseen = new.everywhere().into_iter().filter(|name| old.is_unseen(name) && !new.is_unseen(name));
        fresh(old, new).into_iter().chain(unseen).filter_map(|name| Some((name.to_string(), self.variables.get(name)?.clone()))).collect()
    }

    /// New names in the theme whose class is somewhere in the code, with the words and their places.
    pub fn taken_classes(&self, before: &[Sheet], old: &Theme, new: &Theme) -> BTreeMap<String, Places> {
        let fresh = fresh(old, new);
        let names = Names::made(old.names(), before.iter().map(|s| s.css.as_str()));
        let mut out: BTreeMap<String, Places> = BTreeMap::new();
        // The theme can have the name for something else. With `--color-caption`, `text-caption` is a colour and no size.
        for name in &fresh {
            if names::classes_of(name).iter().any(|c| names.has_name(&class::parse(c, 0))) {
                out.entry((*name).into()).or_default();
            }
        }
        let own = LazyCell::new(|| own_rules(before));
        for (word, places) in &self.words {
            let c = class::parse(word, 0);
            // `text-field/index` is a path.
            let odd = c.modifier.is_some_and(|m| !m.is_empty() && !m.starts_with(|c: char| c.is_ascii_digit()));
            if odd || names.has(&c) {
                continue;
            }
            if let Some(name) = names::variables(c.base).find(|n| fresh.contains(n.as_str())).filter(|n| !wins(&own, &c, n)) {
                out.entry(name).or_default().entry(c.base.into()).or_default().extend(places.iter().cloned());
            }
        }
        self.add_dead(&fresh, old, &mut out);
        out
    }

    /// Classes that do nothing while the theme has no steps or no such breakpoint: `p-4` and `md:flex`.
    fn add_dead(&self, fresh: &BTreeSet<&str>, old: &Theme, out: &mut BTreeMap<String, Places>) {
        let mut add = |name: &str, word: String, places: &[String]| out.entry(name.into()).or_default().entry(word).or_default().extend(places.iter().cloned());
        for name in fresh {
            let (start, size) = if let Some(size) = name.strip_prefix("--breakpoint-") { ("", size) } else {
                let Some(size) = name.strip_prefix("--container-") else { continue };
                ("@", size)
            };
            for variant in [format!("{start}{size}"), format!("{start}max-{size}"), format!("{start}min-{size}")] {
                self.variants.get(&variant).into_iter().for_each(|places| add(name, format!("{variant}:"), places));
            }
            if start.is_empty() && !self.containers.is_empty() {
                add(name, "container".into(), &self.containers);
            }
        }
        if fresh.contains(SPACING) {
            for (word, places) in &self.words {
                let c = class::parse(word, 0);
                let is_text = |n: String| n.starts_with("--text-") && old.utilities.contains_key(&n);
                let has_height = c.modifier.is_some_and(|m| m.bytes().all(|b| b.is_ascii_digit())) && names::variables(c.base).any(is_text);
                if has_height || c.modifier.is_none() && names::counts_steps(c.base) {
                    add(SPACING, c.full.into(), places);
                }
            }
        }
    }

    /// How many different classes of Tailwind the app uses.
    pub fn known(&self, theme: &Theme) -> usize {
        let names = Names::made(theme.names(), []);
        self.words.keys().filter(|w| names.has(&class::parse(w, 0))).count()
    }

    /// Classes that the generated helper merges in another way than plain tailwind-merge: the app's own names for sizes.
    /// Next to a colour the plain one drops `text-title`, and the generated one keeps it.
    pub fn merged_differently(&self, own: &BTreeSet<String>) -> Vec<String> {
        let own: BTreeSet<&String> = own.iter().filter(|n| !names::merges(n)).collect();
        let hit = |(word, places): (&String, &Vec<String>)| {
            let c = class::parse(word, 0);
            names::variables(c.base).any(|n| own.contains(&n)).then(|| format!("`{}` ({})", c.base, places[0]))
        };
        self.words.iter().filter_map(hit).collect()
    }
}

/// What the app's own rules set: a selector, and a property that a class of Tailwind can set too. Those in a layer or a media
/// query are not in here.
fn own_rules(sheets: &[Sheet]) -> BTreeSet<(String, String)> {
    let is_wanted = |d: &Declaration| d.context.len() == 1 && matches!(d.name.as_str(), "font-family" | "color" | "background-color" | "background");
    let own = sheets.iter().filter(|s| s.origin != Origin::Package).flat_map(|s| properties(&s.text())).filter(is_wanted);
    own.flat_map(|d| d.context[0].split(',').map(|s| (s.trim().to_string(), d.name.clone())).collect::<Vec<_>>()).collect()
}

/// The app has a rule with the name of this class, and it decides everything that the class would. Outside of layers it
/// beats all of Tailwind, so nothing changes.
fn wins(own: &BTreeSet<(String, String)>, c: &Class<'_>, variable: &str) -> bool {
    let wanted = match c.base.split_once('-') {
        Some(("font", _)) if !variable.starts_with("--font-weight-") => "font-family",
        Some(("text", _)) if variable.starts_with("--color-") => "color",
        Some(("bg", _)) if variable.starts_with("--color-") => "background-color",
        _ => return false,
    };
    let has = |property: &str| own.contains(&(format!(".{}", c.full), property.to_string()));
    has(wanted) || wanted == "background-color" && has("background")
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "@import \"tailwindcss\";\n@theme { --color-paper: #fff; --color-ink: #111; --color-caption: #777; --text-huge: 9rem; }\n";
    const NEW: &str = "@theme inline { --color-success: var(--success); }
@theme static { --radius-card: 1rem; --font-heading: serif; --text-title: 2rem; --text-title--line-height: 1; --text-caption: 1rem; --spacing-gutter: 1rem; }
:root { --success: #0a0; --shadow-raised: 0 1px #000; --transition-control: 1s; }\n";

    fn taken(own_css: &str, files: &[(&str, &str)]) -> BTreeMap<String, Places> {
        let mut code = Code::default();
        files.iter().for_each(|(name, text)| code.add(name, name.rsplit('.').next().unwrap(), text));
        let sheet = Sheet::new("app.css", format!("{OLD}{own_css}"), Origin::App);
        let (old, new) = (Theme::parse(&sheet.css), Theme::parse(&format!("{}{NEW}", sheet.css)));
        let mut out = code.taken(&[sheet], &old, &new);
        assert_eq!(out.remove("--text-caption"), Some(Places::new()), "the theme has a colour with this name");
        out
    }

    fn names(files: &[(&str, &str)]) -> Vec<String> {
        taken("", files).into_keys().collect()
    }

    #[test]
    fn classes_and_words_in_any_file() {
        let code = "const v = cva(\"p-4\", { bad: \"hover:text-success/80 shadow-raised\" });\nconst w = `${x} rounded-t-card ${on ? 'transition-control' : ''}`;\n";
        assert_eq!(names(&[("a.tsx", code)]), ["--color-success", "--radius-card", "--shadow-raised", "--transition-control"]);
        assert_eq!(names(&[("a.mdx", "<p className=\"-mt-gutter\">")]), ["--spacing-gutter"]);
        assert_eq!(names(&[("a.ts", "const kind = \"text-title\";")]), ["--text-title"], "it may be a class somewhere else");
        let out = taken("", &[("a.json", "{ \"class\":\n\"bg-success\" }"), ("b.tsx", "\"bg-success\"")]);
        assert_eq!(out["--color-success"]["bg-success"], ["a.json:2", "b.tsx:1"]);
    }

    #[test]
    fn variables_without_a_value() {
        assert_eq!(names(&[("a.css", ".x { color: var(--success, #0f0); --radius-card: 2px }")]), ["--radius-card", "--success"]);
        assert_eq!(names(&[("a.tsx", "<i style={{ \"--success\": 1 }} className=\"bg-(--color-success)\" />")]), ["--color-success", "--success"]);
        assert!(names(&[("a.json", "{ \"build\": \"tool --success\" }"), ("a.css", ".btn--success { top: 0 }")]).is_empty());
    }

    #[test]
    fn everything_else_is_free() {
        let code = "import x from \"./text-title\";\nimport y from \"@/ui/text-title\";\nconst a = <p id=\"title\" className={`text-${tone} bg-ink bg-nope ${x}-title font-bold text-huge`} />;\n";
        assert!(names(&[("a.tsx", code)]).is_empty(), "{:?}", names(&[("a.tsx", code)]));
    }

    #[test]
    fn a_rule_of_the_app_that_wins() {
        let code = [("a.tsx", "<p className=\"font-heading\" />")];
        assert!(taken(".font-heading { font-family: Lora; }", &code).is_empty());
        assert_eq!(taken("@layer components { .font-heading { font-family: Lora; } }", &code).len(), 1, "Tailwind beats a layer");
        assert_eq!(taken(".font-heading { font-weight: 500; }", &code).len(), 1);
        assert_eq!(taken(".font-heading { font-family: Lora; }", &[("a.tsx", "\"hover:font-heading\"")]).len(), 1);
    }

    #[test]
    fn folders_that_the_stylesheet_names() {
        let sheet = |css: &str| Sheet::new("/r/app/src/app.css", css, Origin::App);
        let of = |css: &str| sources(&sheet(css)).collect::<Vec<_>>();
        assert_eq!(of("@source \"../../ui/src/**/*.{ts,tsx}\";\n@source '../node_modules/@acme/ui';"), [Path::new("/r/ui/src"), Path::new("/r/app/node_modules/@acme/ui")]);
        assert!(of("@source not \"../x\";\n@source inline(\"bg-success\");\n@import \"tailwindcss\" source(none);").is_empty());
        assert_eq!(of("@import \"tailwindcss\" source(\"../../\");"), [Path::new("/r")]);
    }

    #[test]
    fn dark_can_stand_in_another_variant() {
        let has = |text: &str| dark_classes(text).next().is_some();
        for class in ["dark:hidden", "hover:dark:bg-ink", "not-dark:hidden", "md:not-dark:hidden", "group-dark:flex", "group-not-dark:flex", "in-dark:bg-ink", "peer-dark:[&_a]:underline"] {
            assert!(has(&format!("<p className=\"p-4 {class}\">")), "{class}");
        }
        for text in ["{ dark: \"#000\" }", "\"extra-dark:hidden\"", "\"if-not-dark\"", "\"not-darker:hidden\""] {
            assert!(!has(text), "{text}");
        }
    }

    #[test]
    fn names_that_another_helper_merges_differently() {
        let mut code = Code::default();
        code.add("a.tsx", "tsx", "cn(\"text-huge text-ink rounded-md font-brand\")\n\"rounded-b-soft rounded-4xl\"");
        let own = ["--text-huge", "--color-ink", "--radius-soft", "--radius-md", "--radius-4xl", "--font-brand"].map(String::from).into();
        assert_eq!(code.merged_differently(&own), ["`rounded-b-soft` (a.tsx:2)", "`text-huge` (a.tsx:1)"]);
    }
}
