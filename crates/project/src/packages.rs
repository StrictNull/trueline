//! The files that an app names in its stylesheets, found the way bundlers do: beside the file that names them, behind the
//! app's own names for its folders, and in packages.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::{Component, Path, PathBuf};
use std::{fs, io};
use trueline_tokens::css::{self, Declaration};

/// What a file says. In another encoding than UTF-8 some letters come out wrong, the same as in a browser.
pub fn text(path: &Path) -> io::Result<String> {
    fs::read(path).map(|bytes| String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
}

/// Settings files may hold comments and a comma after the last item, which JSON does not allow.
pub fn settings(path: &Path) -> Value {
    let text = fs::read_to_string(path).unwrap_or_default();
    let (mut out, mut rest, mut quoted) = (String::new(), text.as_str(), false);
    while let Some(c) = rest.chars().next() {
        let mut step = c.len_utf8();
        if quoted {
            step += if c == '\\' { rest[1..].chars().next().map_or(0, char::len_utf8) } else { 0 };
            quoted = c != '"';
        } else if rest.starts_with("//") {
            rest = rest.find('\n').map_or("", |i| &rest[i..]);
            continue;
        } else if rest.starts_with("/*") {
            rest = rest.find("*/").map_or("", |i| &rest[i + 2..]);
            continue;
        } else if matches!(c, '}' | ']') && out.trim_end().ends_with(',') {
            out.truncate(out.trim_end().len() - 1);
        } else {
            quoted = c == '"';
        }
        out.push_str(&rest[..step]);
        rest = &rest[step..];
    }
    crate::plain(&out).unwrap_or_default()
}

/// A path without `.` and `..`, so two paths can be compared.
pub fn normal(path: &Path) -> PathBuf {
    path.components().fold(PathBuf::new(), |mut p, c| {
        match c {
            Component::ParentDir => _ = p.pop(),
            Component::CurDir => {}
            c => p.push(c),
        }
        p
    })
}

/// Whether a path is part of an app, and not of a package in its folder.
pub fn is_in(root: &Path, path: &Path) -> bool {
    path.starts_with(root) && path.ancestors().take_while(|folder| *folder != root).all(|folder| !folder.join("package.json").is_file())
}

/// The names that an app has for its own folders and files, such as `@/*` and `#theme.css`, with what they stand for. They
/// are in the settings of TypeScript and in package.json.
pub fn aliases(root: &Path, package: &Value) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let mut add = |base: &Path, from: &String, to: Option<&str>| {
        if let Some(to) = to.filter(|to| from.ends_with('*') == to.ends_with('*')) {
            out.push((from.clone(), normal(&base.join(to.trim_end_matches('*')))));
        }
    };
    for name in ["tsconfig.json", "tsconfig.app.json", "jsconfig.json"] {
        let options = &settings(&root.join(name))["compilerOptions"];
        let base = root.join(options["baseUrl"].as_str().unwrap_or("."));
        options["paths"].as_object().into_iter().flatten().for_each(|(from, to)| add(&base, from, to[0].as_str()));
    }
    package["imports"].as_object().into_iter().flatten().for_each(|(from, to)| add(root, from, to.as_str()));
    out
}

/// `tailwindcss` itself, or a part of it such as `tailwindcss/theme.css`.
pub fn is_tailwind(import: &str) -> bool {
    without_tilde(import).strip_prefix("tailwindcss").is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Whether Tailwind makes classes for this stylesheet. Its theme or its reset alone makes none, and neither does all of it as a `reference`.
pub fn makes_classes(css: &str, tailwind: u32) -> bool {
    let is_part = |name: &str| ["theme", "preflight", "base", "components", "variants", "screens"].iter().any(|part| name.trim_end_matches(".css").ends_with(&format!("/{part}")));
    let is_reference = |i: &css::Import| css[i.place.clone()].trim_end_matches(';').split_whitespace().any(|word| word == "reference");
    let place = "@tailwind utilities";
    css::imports(css, tailwind).iter().any(|i| is_tailwind(i.name) && !is_part(i.name) && !is_reference(i)) || css.contains(place) && css::without_comments(css).contains(place)
}

/// Whether a stylesheet brings in Tailwind, in the way of this version.
pub fn has_tailwind(css: &str, tailwind: u32) -> bool {
    let base = "@tailwind base";
    css::imports(css, tailwind).iter().any(|i| is_tailwind(i.name)) || tailwind < 4 && css.contains(base) && css::without_comments(css).contains(base)
}

/// The name of a package as webpack reads `~swiper/css`. `~/` is a name that an app has for one of its folders.
pub fn without_tilde(name: &str) -> &str {
    name.strip_prefix('~').filter(|rest| !rest.starts_with('/')).unwrap_or(name)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    App,
    /// Another package in the same repository, or a file in `public`. Pages of others can need what is in it.
    Workspace,
    /// Installed. Its variables only matter when Trueline uses the same names.
    Package,
}

#[derive(Debug, Clone)]
pub struct Sheet {
    pub path: PathBuf,
    /// The whole file.
    pub css: String,
    pub origin: Origin,
    /// What the imports that lead to this file ask, such as `@media print` or `@layer base`.
    pub around: Vec<String>,
    /// The rules that stand here, when that is not the whole file. An import between two rules cuts the file around it.
    pub part: Option<Range<usize>>,
}

impl Sheet {
    pub fn new(path: impl Into<PathBuf>, css: impl Into<String>, origin: Origin) -> Self {
        Self { path: path.into(), css: css.into(), origin, around: Vec::new(), part: None }
    }

    /// Its variables, with what the imports ask around each of them.
    pub fn declarations(&self) -> Vec<Declaration> {
        let mut all = css::declarations_inside(&self.around, &self.css);
        all.retain(|d| self.part.as_ref().is_none_or(|part| part.contains(&d.offset)));
        all
    }

    /// Its rules as if they stood in the file that imports it.
    pub fn text(&self) -> String {
        css::inside(&self.around, self.part.as_ref().map_or(&self.css, |part| &self.css[part.clone()]))
    }

    /// The last part of its file, or all of it. Every file has one of these.
    pub fn is_last(&self) -> bool {
        self.part.as_ref().is_none_or(|part| part.end == self.css.len())
    }
}

/// What a stylesheet brings in.
#[derive(Debug, Default)]
pub struct Loaded {
    /// In the order in which later rules win.
    pub sheets: Vec<Sheet>,
    /// Names that lead to no file.
    pub missing: Vec<String>,
    /// Files that are there, and that this program may not open.
    pub closed: Vec<PathBuf>,
}

/// Finds the files that the stylesheets of an app name.
pub struct Finder<'f> {
    pub root: &'f Path,
    pub tailwind: u32,
    aliases: Vec<(String, PathBuf)>,
    /// Files that are not written yet.
    changed: &'f BTreeMap<PathBuf, String>,
}

impl<'f> Finder<'f> {
    pub fn new(root: &'f Path, package: &Value, tailwind: u32, changed: &'f BTreeMap<PathBuf, String>) -> Self {
        Self { root, tailwind, aliases: aliases(root, package), changed }
    }

    /// What a server gives out as it is.
    fn public(&self) -> PathBuf {
        self.root.join("public")
    }

    /// The folder or the file that the app calls by this name.
    fn named(&self, name: &str) -> impl Iterator<Item = PathBuf> {
        self.aliases.iter().filter(move |_| !name.starts_with('.')).filter_map(move |(from, to)| match from.strip_suffix('*') {
            Some(start) => Some(to.join(name.strip_prefix(start)?)),
            None => (from == name).then(|| to.clone()),
        })
    }

    /// Behind a name that the app has for a folder, in the app itself or in `public` for `/src/a.css`, or beside the stylesheet. The
    /// ending can be left out. Of a link it gives the file behind it, because that is where the names in it start.
    pub fn file(&self, sheet: &Path, name: &str, endings: &[&str]) -> Option<PathBuf> {
        let in_app = name.strip_prefix('/').into_iter().flat_map(|rest| [self.public().join(rest), self.root.join(rest)]);
        let places = self.named(name).chain(in_app).chain(sheet.parent().map(|folder| folder.join(name))).map(|p| normal(&p));
        let mut files = places.flat_map(|p| [""].iter().chain(endings).map(|e| PathBuf::from(format!("{}{e}", p.display()))).collect::<Vec<_>>());
        files.find_map(|p| if self.changed.contains_key(&p) { Some(p) } else { p.canonicalize().ok().filter(|p| p.is_file()) })
    }

    /// The file behind an `@import`, or its name when there is none. Tailwind's own values are known, also when nothing is
    /// installed yet, and what comes from another server is no file.
    pub fn import(&self, sheet: &Path, name: &str) -> Option<Result<PathBuf, String>> {
        if is_tailwind(name) || name.contains("://") || name.starts_with("//") || name.starts_with("data:") {
            return None;
        }
        let in_package = || stylesheet(sheet.parent()?, without_tilde(name));
        Some(self.file(sheet, name, &[".css", "/index.css"]).or_else(in_package).ok_or_else(|| name.to_string()))
    }

    /// Whether a name can be that of a package, and not of a file in the app. The scope in `@acme/ui` always has a name.
    pub fn is_package(&self, name: &str) -> bool {
        let is_file = without_tilde(name).starts_with(['.', '/', '#', '~']) || name.starts_with("@/");
        !is_file && self.aliases.iter().all(|(from, _)| from == "*" || !name.starts_with(from.trim_end_matches('*')))
    }

    /// A stylesheet and everything it imports.
    pub fn load(&self, entry: &Path) -> Loaded {
        let mut out = Loaded::default();
        self.add(entry, Vec::new(), &mut BTreeSet::new(), &mut out);
        if self.keeps_places() {
            out.sheets.reverse();
        }
        out
    }

    /// Tailwind 4 puts a file in the place of its import. Of a file that is there twice the last place counts, so this starts at
    /// the end. With Tailwind 3 all files come to the top, and the first place counts.
    fn keeps_places(&self) -> bool {
        self.tailwind > 3
    }

    fn add(&self, path: &Path, around: Vec<String>, seen: &mut BTreeSet<PathBuf>, out: &mut Loaded) {
        if !seen.insert(path.to_path_buf()) {
            return;
        }
        let Ok(css) = self.changed.get(path).cloned().map_or_else(|| text(path), Ok) else { return out.closed.push(path.to_path_buf()) };
        let origin = match path.components().any(|c| c.as_os_str() == "node_modules") {
            true => Origin::Package,
            false if is_in(self.root, path) && !path.starts_with(self.public()) => Origin::App,
            false => Origin::Workspace,
        };
        /// What stands in a file, one after the other.
        enum Piece {
            File(PathBuf, Vec<String>),
            Rules(usize, usize),
        }
        let (mut pieces, mut from) = (Vec::new(), 0);
        for import in css::imports(&css, self.tailwind) {
            let file = match self.import(path, import.name) {
                Some(Ok(file)) => file,
                Some(Err(name)) => {
                    out.missing.push(name);
                    continue;
                }
                None => continue,
            };
            if import.is_late && self.keeps_places() && !css[from..import.place.start].trim().is_empty() {
                pieces.push(Piece::Rules(from, import.place.start));
                from = import.place.end;
            }
            pieces.push(Piece::File(file, [around.clone(), import.around].concat()));
        }
        pieces.push(Piece::Rules(from, css.len()));
        if self.keeps_places() {
            pieces.reverse();
        }
        for piece in pieces {
            match piece {
                Piece::File(file, around) => self.add(&file, around, seen, out),
                Piece::Rules(start, end) => {
                    let part = (from > 0).then_some(start..end);
                    out.sheets.push(Sheet { path: path.to_path_buf(), css: css.clone(), origin, around: around.clone(), part });
                }
            }
        }
    }
}

/// The folder of the package behind `@acme/tokens/theme.css`, and what comes after its name.
pub fn package<'i>(folder: &Path, import: &'i str) -> Option<(PathBuf, &'i str)> {
    let depth = usize::from(import.starts_with('@'));
    let split = import.match_indices('/').nth(depth).map_or(import.len(), |(i, _)| i);
    let (name, inner) = import.split_at(split);
    let dir = folder.ancestors().map(|a| a.join("node_modules").join(name)).find(|d| d.is_dir())?;
    Some((dir, inner))
}

/// The file behind a path in the `exports` of a package: a name, a list of conditions, or a pattern with a `*`.
fn exported(exports: &Value, inner: &str) -> Option<String> {
    fn pick(way: &Value) -> Option<&str> {
        way.as_str().or_else(|| ["style", "default", "import"].iter().find_map(|condition| pick(way.get(condition)?)))
    }
    let path = format!(".{inner}");
    // A package with one file can leave out the `.` in front of it.
    if let Some(file) = exports.get(&path).or(inner.is_empty().then_some(exports)).and_then(pick) {
        return Some(file.to_string());
    }
    // Of several that fit, the one that says most counts: `./*.css` before `./*`.
    let patterns = exports.as_object()?.iter().filter_map(|(name, way)| {
        let (start, end) = name.split_once('*')?;
        Some((start.len(), name.len(), pick(way)?.replace('*', path.strip_prefix(start)?.strip_suffix(end)?)))
    });
    patterns.max().map(|(_, _, file)| file)
}

/// Finds a stylesheet in a package, the way bundlers do for `@import "@acme/tokens/theme.css"`.
pub fn stylesheet(folder: &Path, import: &str) -> Option<PathBuf> {
    let (dir, inner) = package(folder, import)?;
    let package: Value = fs::read_to_string(dir.join("package.json")).ok().and_then(|text| crate::plain(&text).ok()).unwrap_or_default();
    let main = || ["style", "main"].iter().find_map(|k| package[*k].as_str().filter(|file| file.ends_with(".css"))).unwrap_or("index.css");
    let plain = if inner.is_empty() { main() } else { inner };
    let files = exported(&package["exports"], inner).into_iter().chain([plain.to_string()]);
    let endings = |file: String| ["", ".css", "/index.css"].map(|e| dir.join(format!("{}{e}", file.trim_start_matches(['.', '/']))));
    // Of a package with components, the usual file is a script.
    let is_css = |p: &PathBuf| p.is_file() && p.extension().is_some_and(|e| e == "css");
    files.flat_map(endings).find_map(|p| p.canonicalize().ok().filter(is_css))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder with these files, and what the main stylesheet brings in: each file from the app folder, with what is asked of it.
    fn loaded(name: &str, tailwind: u32, files: &[(&str, &str)]) -> (Vec<String>, Vec<String>) {
        let root = std::env::temp_dir().join(format!("trueline-finder-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (file, text) in files {
            fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
            fs::write(root.join(file), text).unwrap();
        }
        let root = root.canonicalize().unwrap();
        let package = crate::plain(&fs::read_to_string(root.join("package.json")).unwrap_or_else(|_| "{}".into())).unwrap();
        let planned = BTreeMap::from([(root.join("design/new.css"), String::new())]);
        let found = Finder::new(&root, &package, tailwind, &planned).load(&root.join("src/main.css"));
        let show = |s: &Sheet| {
            let part = s.part.as_ref().map_or(String::new(), |_| format!(": {}", s.text().trim()));
            format!("{}{}{part}", s.path.strip_prefix(&root).unwrap().display(), s.around.iter().map(|a| format!(" {a}")).collect::<String>())
        };
        let all = found.sheets.iter().map(show).collect();
        fs::remove_dir_all(&root).unwrap();
        (all, found.missing)
    }

    #[test]
    fn finds_a_file_by_every_name_that_a_bundler_knows() {
        let settings = r#"{ // where the code is
  "compilerOptions": { "paths": { "@/*": ["./src/*"], "ui.css": ["./src/ui/all.css"], "*": ["./types/*"] } }, }"#;
        let package = r##"{ "imports": { "#styles/*": "./src/styles/*" } }"##;
        let (all, missing) = loaded("names", 4, &[
            ("tsconfig.json", settings), ("package.json", package),
            ("src/main.css", "@import \"tailwindcss\";\n@import url(https://x.com/a.css);\n@import 'plain.css';\n@import \"./ending\";\n@import \"@/styles/alias.css\" print;\n\
@import \"/src/root.css\";\n@import \"#styles/hash.css\" layer(base);\n@import url(./bare.css);\n@import \"./folder\";\n@import \"ui.css\";\n@import \"../design/new.css\";\n\
@import \"@acme/kit/theme.css\";\n@import url(~@acme/kit/more.css);\n@import url(/site.css);\n@import \"./gone.css\";\n@import \"@acme/gone\";\n/* @import \"./no.css\"; */"),
            ("src/plain.css", ""), ("src/ending.css", ""), ("src/styles/alias.css", "@import \"./deep.css\" layer(x);"), ("src/styles/deep.css", ""), ("src/root.css", ""),
            ("src/styles/hash.css", ""), ("src/bare.css", ""), ("src/folder/index.css", ""), ("src/ui/all.css", ""), ("src/no.css", ""),
            // `*` fits every name, and one with `./` in front says itself where the file is.
            ("types/ending.css", ""), ("node_modules/@acme/kit/theme.css", ""), ("node_modules/@acme/kit/more.css", ""), ("public/site.css", ""),
        ]);
        assert_eq!(all, [
            "src/plain.css", "src/ending.css", "src/styles/deep.css @media print @layer x", "src/styles/alias.css @media print", "src/root.css", "src/styles/hash.css @layer base",
            "src/bare.css", "src/folder/index.css", "src/ui/all.css", "design/new.css", "node_modules/@acme/kit/theme.css", "node_modules/@acme/kit/more.css",
            "public/site.css", "src/main.css",
        ]);
        assert_eq!(missing, ["./gone.css", "@acme/gone"]);
        let none = BTreeMap::new();
        let finder = Finder { root: Path::new("/app"), tailwind: 4, aliases: vec![("src/*".into(), "/app/src".into()), ("*".into(), "/app/types".into())], changed: &none };
        assert_eq!(["@acme/gone", "gone.css", "~gone/a.css"].map(|name| finder.is_package(name)), [true; 3]);
        assert_eq!(["./gone.css", "/gone.css", "src/gone.css", "@/gone.css", "#gone", "~/gone"].map(|name| finder.is_package(name)), [false; 6]);
    }

    /// Tailwind 4 puts every file where its import is, also a second time. The last place wins.
    #[test]
    fn the_order_in_which_rules_win() {
        let files = [
            ("src/main.css", "@import \"./a.css\";\n@import \"./b.css\";\n.one {}\n@import \"./late.css\" print;\n@import \"./later.css\";\n.two {}\n@import url(./never.css);\n@import './end.css';"),
            ("src/a.css", "@import \"./shared.css\";"), ("src/b.css", "@import \"./a.css\";\n@import \"./shared.css\";"), ("src/shared.css", ""), ("src/late.css", ""),
            ("src/later.css", ""), ("src/never.css", ""), ("src/end.css", ""),
        ];
        let start = |main: &str| format!("src/main.css: {main}");
        assert_eq!(loaded("order-4", 4, &files).0, [
            "src/a.css".to_string(), "src/shared.css".into(), "src/b.css".into(), start("@import \"./a.css\";\n@import \"./b.css\";\n.one {}"), "src/late.css @media print".into(),
            "src/later.css".into(), start("@import \"./later.css\";\n.two {}\n@import url(./never.css);"), "src/end.css".into(), start(""),
        ]);
        assert_eq!(loaded("order-3", 3, &files).0, [
            "src/shared.css", "src/a.css", "src/b.css", "src/late.css @media print", "src/later.css", "src/never.css", "src/end.css", "src/main.css",
        ]);
    }

    #[test]
    fn a_part_of_a_file_has_its_own_variables() {
        let css = ":root { --a: 1 }\n@import \"./b.css\";\n:root { --c: 1 }";
        let part = |from: usize, to: usize| Sheet { part: Some(from..to), around: vec!["@media print".into()], ..Sheet::new("a.css", css, Origin::App) };
        let names = |s: &Sheet| s.declarations().into_iter().map(|d| format!("{} {} {}", d.name, d.context.join(" "), d.offset)).collect::<Vec<_>>();
        let (first, last) = (part(0, 17), part(35, css.len()));
        assert_eq!((names(&first), names(&last)), (vec!["--a @media print :root 8".to_string()], vec!["--c @media print :root 44".to_string()]));
        assert_eq!((first.is_last(), last.is_last(), last.text().as_str()), (false, true, "@media print { \n:root { --c: 1 }\n}"));
        assert!(Sheet::new("a.css", css, Origin::App).is_last());
    }

    #[test]
    fn settings_with_comments() {
        let file = std::env::temp_dir().join(format!("trueline-settings-{}.json", std::process::id()));
        fs::write(&file, "{\n // a \"note\"\n \"paths\": { \"@/*\": [\"./src/*\"], }, /* more */ \"b\": \"x // y \\\" z\", }").unwrap();
        let v = settings(&file);
        fs::remove_file(&file).unwrap();
        assert_eq!(v["paths"]["@/*"][0], "./src/*");
        assert_eq!(v["b"], "x // y \" z");
    }

    #[test]
    fn finds_what_a_package_exports() {
        for (exports, inner, want) in [
            (r#""./dist/motion.css""#, "", Some("./dist/motion.css")),
            (r#"{ "style": "./a.css", "default": "./a.js" }"#, "", Some("./a.css")),
            (r#"{ ".": { "types": "./a.d.ts", "import": { "style": "./a.css" } } }"#, "", Some("./a.css")),
            (r#"{ ".": "./a.js", "./theme.css": "./dist/theme.css" }"#, "/theme.css", Some("./dist/theme.css")),
            (r#"{ "./*": "./src/*", "./css/*.css": { "default": "./dist/*.css" } }"#, "/css/night.css", Some("./dist/night.css")),
            (r#"{ "./*": "./*.css", "./*.css": "./*.css" }"#, "/400.css", Some("./400.css")),
            (r#"{ ".": "./a.js" }"#, "/theme.css", None),
            (r#""./dist/motion.css""#, "/theme.css", None),
            ("null", "", None),
        ] {
            assert_eq!(exported(&serde_json::from_str(exports).unwrap(), inner).as_deref(), want, "{exports} {inner}");
        }
    }
}
