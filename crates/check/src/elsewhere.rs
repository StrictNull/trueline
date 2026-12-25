//! Looks for unknown names in files that no rule reads: a stylesheet in Sass, a script in `public`, a test or a package. It only
//! runs when a name is unknown, so a usual check stays fast.

use crate::class;
use crate::finding::{Finding, Level};
use crate::project::{package, walk_all};
use crate::source::{Facts, is_of};
use ignore::WalkBuilder;
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use trueline_project::packages::{self, Finder};
use trueline_tokens::css;

/// Files in which something can set a variable, or have a rule for a class.
const ENDINGS: [&str; 18] = [
    "css", "scss", "sass", "less", "styl", "pcss", "postcss", "html", "vue", "svelte", "astro", "mdx", "js", "mjs", "cjs", "jsx", "ts", "tsx",
];
const LARGEST: u64 = 2_000_000;
/// Stylesheets that many apps import, by the start of their names. They set no variable that an app would use.
const NAMELESS: [&str; 3] = ["@fontsource", "shadcn/", "tw-animate-css"];
/// Large packages with variables that are only for themselves, such as those of the error page in Next.js.
const OWN_USE: [&str; 4] = ["next", "react", "react-dom", "tailwindcss"];

/// The app around the unknown names.
pub struct App<'a> {
    pub root: &'a Path,
    pub finder: &'a Finder<'a>,
    pub sources: &'a [(String, String)],
    pub facts: &'a [Facts],
    /// Names that stylesheets import and that lead nowhere.
    pub missing: &'a [String],
}

/// The variable of a finding, or its class with the `.` of a stylesheet in front.
fn name_of(f: &Finding) -> Option<String> {
    let name = || if f.found.starts_with("--") { f.found.clone() } else { format!(".{}", class::parse(&f.found, 0).base) };
    (f.rule == "unknown-token").then(name)
}

fn in_name(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '-' | '_')
}

fn is_quote(c: char) -> bool {
    matches!(c, '"' | '\'' | '`')
}

/// `--app-`, which code puts the rest of a name behind.
fn is_start(name: &str) -> bool {
    name.len() > 3 && name.starts_with("--") && name.ends_with('-')
}

/// The name that a text starts with, and what comes behind it. Only running the code tells what `#{$size}` is, so a name such as
/// `text-#{$size}-bold` comes in pieces.
fn pieces(text: &str) -> (Vec<String>, &str) {
    let (mut out, mut at) = (vec![String::new()], 0);
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        if let Some(end) = rest.find('}').filter(|_| ["#{", "${", "@{"].iter().any(|open| rest.starts_with(open))) {
            out.push(String::new());
            at += end + 1;
            continue;
        }
        // A sign behind a backslash is part of a class, as in `w-1\/2`.
        let escaped = rest.strip_prefix('\\').and_then(|r| r.chars().next());
        let Some(own) = escaped.or(Some(c).filter(|c| in_name(*c))) else { break };
        out.last_mut().expect("it starts with one").push(own);
        at += own.len_utf8() + usize::from(escaped.is_some());
    }
    (out, &text[at..])
}

/// The names that a text sets, as in `--app-h: 1px`, `"--app-h": height`, `setProperty("--app-h", height)`, `style["--app-h"]` and
/// `const height = "--app-h"`, and those of classes with a rule. After `"--app-"` in quotes anything can come.
fn names(text: &str, is_indented: bool) -> impl Iterator<Item = Vec<String>> {
    let variables = text.match_indices("--").filter_map(|(i, _)| {
        let before = text[..i].trim_end_matches("\\n");
        let sign = before.chars().next_back();
        if sign.is_some_and(in_name) {
            return None;
        }
        let (mut name, rest) = pieces(&text[i..]);
        let closed = sign.filter(|c| is_quote(*c)).and_then(|quote| rest.strip_prefix(quote)).map(str::trim_start);
        if closed.is_some() && is_start(&name[name.len() - 1]) {
            name.push(String::new());
            return Some(name);
        }
        let is_kept = || before.trim_end_matches(is_quote).trim_end().strip_suffix('=').is_some_and(|b| !b.ends_with(['=', '!']));
        let is_set = closed.map_or_else(|| rest.trim_start().starts_with(':'), |rest| rest.starts_with([':', ',', ']']) || rest.starts_with("as ") || is_kept());
        // Svelte writes `style:--app-h={height}`.
        (is_set || ["@property", "style:"].iter().any(|word| before.trim_end().ends_with(word))).then_some(name)
    });
    // In Sass, `&-hero` inside `.bg` is `.bg-hero`.
    let classes = text.match_indices(['.', '&']).filter_map(move |(i, sign)| {
        let (mut name, rest) = pieces(&text[i + 1..]);
        let has_rule = is_indented || rest.find(['{', '}', ';']).is_some_and(|end| rest[end..].starts_with('{'));
        if !has_rule || name == [""] {
            return None;
        }
        if sign == "&" { name.insert(0, String::new()) } else { name[0].insert(0, '.') }
        Some(name)
    });
    variables.chain(classes)
}

/// Whether running the code can give this name. When the start of it says nothing, the rest has to be in the file as a word.
fn fits(pieces: &[String], name: &str, text: &str) -> bool {
    let [first, .., last] = pieces else { return pieces[0] == name };
    let says = |piece: &str| piece.chars().filter(|c| c.is_alphanumeric()).count();
    let Some(inner) = name.strip_prefix(first.as_str()).and_then(|rest| rest.strip_suffix(last.as_str())) else { return false };
    let is_word = |(i, word): (usize, &str)| {
        !(word.starts_with(in_name) && text[..i].ends_with(in_name)) && !text[i + word.len()..].starts_with(in_name)
    };
    says(first) > 1 || (says(last) > 0 || name.starts_with("--")) && !inner.is_empty() && text.match_indices(inner).any(is_word)
}

/// Without what is commented out. `//` can also be a part of an address.
fn live(text: &str) -> String {
    let text = css::without_comments(text);
    let is_comment = |before: &str| before.is_empty() || before.ends_with([' ', '\t', ';', '{', '}', ',']);
    let line = |line: &'_ str| line.find("//").filter(|at| is_comment(&line[..*at])).unwrap_or(line.len());
    text.lines().flat_map(|l| [&l[..line(l)], "\n"]).collect()
}

/// Whether a text can bring one of the names. Most cannot, and this is much faster than reading them.
fn mentions(wanted: &BTreeSet<String>, text: &str) -> bool {
    // Up to the first sign that a stylesheet writes with a backslash.
    let stem = |name: &str| name.chars().skip_while(|c| *c == '.').take_while(|c| in_name(*c)).collect::<String>();
    let is_in_name = |open: &str| text.match_indices(open).any(|(i, _)| text[..i].ends_with(|c| in_name(c) || c == '.'));
    let has_pieces = || ["#{", "${", "@{"].into_iter().any(is_in_name) || ["&-", "&_"].iter().any(|nested| text.contains(nested));
    let has_start = |quote: &str| text.match_indices(quote).any(|(i, _)| is_start(text[..=i].rsplit(|c| !in_name(c)).next().unwrap_or_default()));
    wanted.iter().any(|name| text.contains(&stem(name))) || has_pieces() || ["-\"", "-'", "-`"].into_iter().any(has_start)
}

/// Those of the names that this text brings.
fn brought(wanted: &BTreeSet<String>, text: &str, ending: &str) -> Vec<String> {
    if !mentions(wanted, text) {
        return Vec::new();
    }
    let text = live(text);
    let found: Vec<Vec<String>> = names(&text, matches!(ending, "sass" | "styl")).collect();
    wanted.iter().filter(|name| found.iter().any(|pieces| fits(pieces, name, &text))).cloned().collect()
}

fn ending(path: &Path) -> &str {
    path.extension().and_then(|e| e.to_str()).unwrap_or_default()
}

/// Takes the names out that these files bring. With `in_full` only a file counts that has such a name as it is. That is much faster,
/// and in the code of many packages `--${name}` could be anything.
fn search(wanted: &mut BTreeSet<String>, files: impl Iterator<Item = PathBuf>, in_full: bool) {
    if wanted.is_empty() {
        return;
    }
    let is_small = |path: &PathBuf| ENDINGS.contains(&ending(path)) && path.metadata().is_ok_and(|m| m.is_file() && m.len() <= LARGEST);
    let files: Vec<PathBuf> = files.filter(is_small).collect();
    let has_one = |text: &String| !in_full || wanted.iter().any(|name| text.contains(name.as_str()));
    let of_file = |path: &PathBuf| packages::text(path).ok().filter(has_one).map(|text| brought(wanted, &text, ending(path))).unwrap_or_default();
    let found: Vec<String> = files.par_iter().flat_map_iter(of_file).collect();
    found.iter().for_each(|name| _ = wanted.remove(name));
}

/// How the variables of a package can start: `--swiper-` for `swiper/css`, and `--toastify-` for `react-toastify`.
fn starts(import: &str) -> Vec<String> {
    let mut parts = import.trim_start_matches('@').split('/');
    let names = parts.by_ref().take(1 + usize::from(import.starts_with('@')));
    names.map(|name| format!("--{}-", name.trim_start_matches("react-").trim_end_matches("-react"))).collect()
}

/// A package and those that it is made of. The code of Shiki, for example, is in `@shikijs/core`.
fn with_parts(folder: PathBuf) -> Vec<PathBuf> {
    // Some package managers put a package elsewhere, next to the ones it needs, and only a link here.
    let real = folder.canonicalize().unwrap_or_else(|_| folder.clone());
    let needs = package(&real).and_then(|p| Some(p["dependencies"].as_object()?.keys().cloned().collect::<Vec<_>>())).unwrap_or_default();
    std::iter::once(folder).chain(needs.iter().filter_map(|name| Some(packages::package(&real, name)?.0))).collect()
}

/// Every file of these packages.
fn files_of(folders: BTreeSet<PathBuf>) -> impl Iterator<Item = PathBuf> {
    let walk = |folder| WalkBuilder::new(folder).standard_filters(false).filter_entry(|e| e.depth() == 0 || e.file_name() != "node_modules").build();
    folders.into_iter().flat_map(walk).flatten().map(ignore::DirEntry::into_path)
}

impl App<'_> {
    /// Leaves out the findings about names that another file brings. A name of a package that is not installed only warns, and so
    /// does every variable when a stylesheet is missing that the main one imports.
    pub fn settle(&self, findings: &mut Vec<Finding>) {
        let mut wanted: BTreeSet<String> = findings.iter().filter_map(name_of).collect();
        if wanted.is_empty() {
            return;
        }
        let of_code: Vec<String> = self.sources.par_iter().flat_map_iter(|(name, text)| brought(&wanted, text, ending(Path::new(name)))).collect();
        of_code.iter().for_each(|name| _ = wanted.remove(name));
        // As they are now, and not as they were saved.
        let known: BTreeSet<PathBuf> = self.sources.iter().map(|(name, _)| self.root.join(name)).collect();
        search(&mut wanted, walk_all(self.root).map(ignore::DirEntry::into_path).filter(|path| !known.contains(path)), false);
        let gone = if wanted.is_empty() { BTreeSet::new() } else { self.search_packages(&mut wanted) };
        findings.retain(|f| name_of(f).is_none_or(|name| wanted.contains(&name)));
        let missing = self.missing.iter().find(|import| !NAMELESS.iter().any(|name| packages::without_tilde(import).starts_with(name)));
        for f in findings.iter_mut().filter(|f| f.rule == "unknown-token") {
            let named = gone.iter().find(|import| starts(import).iter().any(|start| f.found.starts_with(start)));
            if let Some(import) = named.or(missing.filter(|_| f.found.starts_with("--"))) {
                let why = if self.finder.is_package(import) { "is not installed" } else { "cannot be read" };
                f.level = Level::Warn;
                f.message = format!("Nothing in this app sets this variable. It can come from `{import}`, which {why} here.");
            }
        }
    }

    /// What code and stylesheets import, each with the file that does.
    fn imports(&self) -> Vec<(PathBuf, String)> {
        let missing = self.missing.iter().map(|import| (self.root.join("package.json"), packages::without_tilde(import).to_string()));
        let mut out: Vec<(PathBuf, String)> = missing.collect();
        for ((name, _), facts) in self.sources.iter().zip(self.facts) {
            out.extend(facts.imports.iter().map(|import| (self.root.join(name), import.clone())));
        }
        let is_sass = |path: &PathBuf| matches!(ending(path), "scss" | "sass" | "less" | "styl" | "pcss" | "postcss");
        for path in walk_all(self.root).map(ignore::DirEntry::into_path).filter(is_sass) {
            let text = live(&packages::text(&path).unwrap_or_default());
            let names = ["@import", "@use", "@forward"].into_iter().flat_map(|rule| css::named(&text, rule));
            out.extend(names.map(|name| (path.clone(), packages::without_tilde(name).to_string())));
        }
        out
    }

    /// Looks in the stylesheets and the packages that the code imports. Gives the packages that a name starts with and that are not here.
    fn search_packages(&self, wanted: &mut BTreeSet<String>) -> BTreeSet<String> {
        let (mut sheets, mut gone, mut done) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let (mut likely, mut others) = (BTreeSet::new(), BTreeSet::new());
        for (path, import) in &self.imports() {
            let is_package = self.finder.is_package(import);
            if !is_package && !import.ends_with(".css") || is_package && !done.insert(import) {
                continue;
            }
            if let Some(Ok(sheet)) = self.finder.import(path, import) {
                sheets.insert(sheet);
            }
            if !is_package {
                continue;
            }
            let is_likely = wanted.iter().any(|name| starts(import).iter().any(|start| name.starts_with(start)));
            match packages::package(self.root, import) {
                Some((folder, _)) if is_likely => likely.extend(with_parts(folder)),
                Some((folder, _)) if !OWN_USE.iter().any(|package| is_of(import, package)) => _ = others.insert(folder),
                None if is_likely => _ = gone.insert(import.clone()),
                _ => {}
            }
        }
        search(wanted, sheets.into_iter(), false);
        // A package can also set its variables from code, and call them what it wants. Classes come from stylesheets.
        search(wanted, files_of(likely), false);
        let classes = wanted.split_off(".");
        search(wanted, files_of(others), true);
        wanted.extend(classes);
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Those of `--app-h`, `--b` and `.bg-hero` that a file brings.
    fn found(ending: &str, text: &str) -> String {
        let wanted = ["--app-h", "--b", ".bg-hero"].map(str::to_string).into();
        super::brought(&wanted, text, ending).join(" ")
    }

    #[test]
    fn places_that_bring_a_name() {
        for (ending, text, want) in [
            ("scss", ":root { --app-h: 100vh; // --b: 1px;\n}", "--app-h"),
            ("scss", ".card { .bg-hero:hover, .x { color: red } } /* --b: 1px */", ".bg-hero"),
            ("scss", ".bg { &-hero { color: red } }", ".bg-hero"),
            ("scss", "$all: (app-h: 1px, c: 2px);\n@each $k, $v in $all { --#{$k}: #{$v}; }", "--app-h"),
            ("scss", "@each $n in $list { .bg-#{$n} { color: red } }", ".bg-hero"),
            ("less", ".bg-@{name} { --app-@{name}: 1px }", "--app-h .bg-hero"),
            ("sass", ".bg-hero\n  --app-h: 1px\n", "--app-h .bg-hero"),
            ("css", "@property --app-h { syntax: '*'; }", "--app-h"),
            ("html", "<div style=\"--app-h: 1px; --b:2px\">", "--app-h --b"),
            ("vue", "<div :style=\"{ '--app-h': h }\">\n<style>.bg-hero{color:red}</style>", "--app-h .bg-hero"),
            ("js", "el.style.setProperty(\"--app-h\", h); el.style['--b'] = 1", "--app-h --b"),
            ("tsx", "const G = createGlobalStyle`:root { --app-h: ${h}px; } .bg-hero { color: ${red}; }`", "--app-h .bg-hero"),
            ("ts", "const s = { [\"--app-h\" as string]: h, [`--b`]: 1 }", "--app-h --b"),
            ("ts", "all.forEach((i) => root.setProperty(`--app-${i}`, v))", "--app-h"),
            ("js", "var a=\":root{\\n--app-h:1px}\\n.bg-hero{top:0}\"", "--app-h .bg-hero"),
            ("js", "Vars.height = \"--app-h\"; const prefix = '--app-';", "--app-h"),
            ("js", "const { cssVariablePrefix: a = \"--app-\" } = options; style[a + key] = color", "--app-h"),
        ] {
            assert_eq!(found(ending, text), want, "{text}");
        }
    }

    #[test]
    fn places_that_only_read_a_name() {
        for (ending, text) in [
            ("scss", ".a { top: var(--app-h); left: var(--b, 1px); .bg-heroes { color: red } .bg-hero-lg { color: red } }"),
            ("scss", "/* :root { --app-h: 1px } .bg-hero { } */\n// .bg-hero { }\n.x--b { top: 0 }"),
            ("scss", ".bg-hero-#{$n} { top: 0 } .text { &-hero { top: 0 } } @each $k, $v in $theme { --#{$k}: #{$v}; }"),
            ("ts", "getComputedStyle(el).getPropertyValue(\"--app-h\"); i = --b; document.querySelector('.bg-hero');"),
            ("ts", "if (name === \"--app-h\" || name != '--app-h' || name.startsWith(\"--\")) return;"),
            ("tsx", "const A = () => <p className=\"bg-hero h-[var(--app-h)]\"><style>{`.${id} { --${key}: 1px }`}</style></p>"),
        ] {
            assert_eq!(found(ending, text), "", "{text}");
        }
    }

    #[test]
    fn the_variables_of_a_package() {
        assert_eq!(starts("swiper/css"), ["--swiper-"]);
        assert_eq!(starts("react-toastify/dist/ReactToastify.css"), ["--toastify-"]);
        assert_eq!(starts("@acme/player"), ["--acme-", "--player-"]);
    }
}
