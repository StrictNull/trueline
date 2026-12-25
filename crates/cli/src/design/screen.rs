//! What the browser shows in an app, and what another design would do to that. The tokens alone do not tell: Tailwind
//! has a `rounded-2xl` of its own, and it changes when a design brings a `radius.2xl`.

use crate::adopt::TAILWIND;
use crate::design::project::Output;
use crate::app::styles;
use crate::design::values::normal;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use trueline_check::class::{COLOR_PREFIXES, is_spacing_prefix, parse};
use trueline_check::config::{self, Config};
use trueline_export::tailwind3::{bare, names};
use trueline_project::packages;
use trueline_tokens::css::{Mode, Theme, declarations};
use trueline_tokens::names::{NAMESPACES, namespace};

/// A value that Tailwind writes into the class itself. The generated stylesheet replaces that class.
const PROSE: &str = "@theme { --container-prose: 65ch; }";
const CODE: [&str; 7] = ["css", "tsx", "ts", "jsx", "js", "mdx", "html"];

pub struct Screen {
    theme: Theme,
    /// Every variable that a stylesheet sets.
    names: BTreeSet<String>,
    /// What each class says in an app on Tailwind 3, by the variable that Tailwind 4 has for it. A variable with that name
    /// can have another value there.
    classes: BTreeMap<String, String>,
    /// Tailwind is installed, so its whole theme is in here.
    pub is_whole: bool,
}

/// Whether a class such as `border-t` or `rounded-l` can take a name from a part of the theme.
fn takes(prefix: &str, space: &str) -> bool {
    match space {
        "--color-" => COLOR_PREFIXES.contains(&prefix),
        "--spacing-" => is_spacing_prefix(prefix),
        "--radius-" => prefix == "rounded" || prefix.starts_with("rounded-"),
        _ => NAMESPACES.iter().filter(|(s, _)| *s == space).any(|(_, all)| all.split(", ").any(|c| c.trim_end_matches('-') == prefix)),
    }
}

/// Words in code that use one of these variables: `bg-brand`, `rounded-t-card` or `--brand` itself.
fn uses<'t>(text: &'t str, names: &BTreeSet<&str>) -> BTreeSet<&'t str> {
    let spaces: Vec<(&str, &str)> = names.iter().filter_map(|n| namespace(n)).collect();
    let is_class = |word: &&str| {
        let base = parse(word, 0).base;
        base.match_indices('-').any(|(i, _)| spaces.iter().any(|(space, rest)| base[i + 1..] == **rest && takes(&base[..i], space)))
    };
    let is_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    let words = text.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | ';' | '{' | '}' | ',' | '<' | '>'));
    words.filter(is_class).chain(text.split(|c| !is_name(c)).filter(|w| names.contains(w))).collect()
}

/// The theme of Tailwind 3 with the config of the app and its presets on top. `planned` has files that are not written yet.
fn classes(root: &Path, planned: &BTreeMap<PathBuf, String>) -> Result<BTreeMap<String, String>, String> {
    let read = |path: PathBuf| {
        let text = planned.get(&path).cloned().map_or_else(|| fs::read_to_string(&path).map_err(|e| e.to_string()), Ok);
        text.and_then(|text| Config::read(&text)).map_err(|e| format!("{}: {e}", path.display()))
    };
    let file = config::file(root).ok_or("there is no tailwind.config.js here")?;
    let config = read(root.join(file))?;
    let mut all = Vec::new();
    for preset in config.presets.iter().rev() {
        let path = preset.as_deref().and_then(|name| config::preset(root, name)).ok_or("a preset in the config of Tailwind cannot be read")?;
        all.push(read(path)?);
    }
    let theme = config::theme(&[&config].into_iter().chain(&all).collect::<Vec<_>>());
    Ok(names(&theme).iter().flat_map(|n| n.texts.iter().map(|(end, text)| (format!("{}{end}", n.variable), bare(text)))).collect())
}

impl Screen {
    /// Stylesheets in the order in which later rules win.
    fn new(sheets: impl Iterator<Item = String>) -> Self {
        let sheets: Vec<String> = sheets.collect();
        let sheets: Vec<&str> = sheets.iter().map(String::as_str).collect();
        let names = sheets.iter().flat_map(|css| declarations(css)).map(|d| d.name).collect();
        Self { theme: Theme::read(&sheets), names, classes: BTreeMap::new(), is_whole: false }
    }

    /// The theme of Tailwind with the stylesheets of the app on top. `outputs` holds the generated files, written or not.
    pub fn read(root: &Path, outputs: &BTreeMap<String, Output>, tailwind: u32) -> Result<Self, String> {
        let root = root.canonicalize().map_err(|e| format!("{}: {e}", root.display()))?;
        let planned = |(path, output): (&String, &Output)| {
            let path = root.join(path);
            let now = fs::read_to_string(&path).ok();
            (path, output.text(now.as_deref()))
        };
        let planned = outputs.iter().map(planned).collect();
        let sheets = styles::load(&root, &styles::entry(&root, tailwind)?, tailwind, &planned);
        if tailwind == 3 {
            return Ok(Self { classes: classes(&root, &planned)?, is_whole: true, ..Self::new(sheets.iter().map(styles::Sheet::text)) });
        }
        let tailwind = styles::tailwind(&root);
        let is_whole = tailwind.is_some();
        let first = [PROSE.to_string(), tailwind.unwrap_or_else(|| TAILWIND.into())];
        Ok(Self { is_whole, ..Self::new(first.into_iter().chain(sheets.iter().map(styles::Sheet::text))) })
    }

    fn all(&self) -> impl Iterator<Item = &String> {
        self.names.iter().chain(self.classes.keys())
    }

    fn has(&self, name: &str) -> bool {
        self.names.contains(name) || self.classes.contains_key(name)
    }

    fn value(&self, mode: &Mode, name: &str) -> Option<String> {
        self.theme.expand(mode, self.theme.raw(mode, name)?)
    }

    fn class(&self, mode: &Mode, name: &str) -> Option<String> {
        self.theme.expand(mode, self.classes.get(name)?)
    }

    /// The value of a class or a variable that is the same in every mode.
    pub fn constant(&self, name: &str) -> Option<String> {
        let mut values = self.theme.modes(|_| true).into_iter().map(|mode| self.class(&mode, name).or_else(|| self.value(&mode, name)));
        let first = values.next()??;
        values.all(|v| v.as_deref().map(normal) == Some(normal(&first))).then_some(first)
    }

    /// Every variable and class of this app that would get another value, with the modes in which it would.
    pub fn differences(&self, after: &Self) -> Vec<String> {
        type Value = fn(&Screen, &Mode, &str) -> Option<String>;
        let kinds: [([Vec<&String>; 2], Value); 2] = [
            ([self, after].map(|s| s.names.iter().collect()), Self::value),
            ([self, after].map(|s| s.classes.keys().collect()), Self::class),
        ];
        let modes = after.theme.modes(|_| true);
        let mut found: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        for ([mine, theirs], value) in &kinds {
            // A weight for `text-sm` changes that class too, also when Tailwind has no weight for it.
            let is_part = |n: &&&String| n[2..].split_once("--").is_some_and(|(start, _)| mine.iter().any(|m| m[2..] == *start));
            let names: BTreeSet<&&String> = mine.iter().chain(theirs.iter().filter(is_part)).collect();
            for (mode, name) in modes.iter().flat_map(|mode| names.iter().map(move |name| (mode, name))) {
                let (then, now) = (value(self, mode, name), value(after, mode, name));
                if then.as_deref().map(normal) != now.as_deref().map(normal) {
                    let show = |v: Option<String>| v.unwrap_or_else(|| "nothing".into());
                    let places = found.entry(format!("{name} is {} and would become {}", show(then), show(now))).or_default();
                    if places.last() != Some(&mode.name.as_str()) {
                        places.push(&mode.name);
                    }
                }
            }
        }
        let places = |all: Vec<&str>| if all.len() == modes.len() { String::new() } else { format!(" in {}", all.join(", ")) };
        found.into_iter().map(|(what, all)| format!("{what}{}", places(all))).collect()
    }

    /// Words in the code that do nothing today, and would do something: `bg-brand` in an app without that colour.
    pub fn woken(&self, after: &Self, root: &Path, outputs: &BTreeMap<String, Output>) -> Vec<String> {
        let names: BTreeSet<&str> = after.all().filter(|n| !self.has(n)).map(String::as_str).collect();
        let mut out = Vec::new();
        for file in styles::files_of_all(root, &CODE) {
            let path = crate::app::slashes(file.strip_prefix(root).unwrap_or(&file));
            if outputs.contains_key(&path) {
                continue;
            }
            let text = packages::text(&file).unwrap_or_default();
            out.extend(uses(&text, &names).into_iter().map(|word| format!("{word} in {path}")));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(css: &str) -> Screen {
        Screen::new([PROSE, TAILWIND, css].into_iter().map(str::to_string))
    }

    #[test]
    fn a_name_that_tailwind_has_too_changes_a_class() {
        let before = screen(":root { --ink: #111; } .dark { --ink: #eee; }");
        assert_eq!(before.constant("--radius-2xl").unwrap(), "1rem");
        assert_eq!((before.constant("--ink"), before.constant("--gone")), (None, None));
        assert_eq!(before.differences(&screen(":root { --ink: #111; --new: 1px; } .dark { --ink: #eee; }")), [""; 0]);
        let after = screen("@theme { --radius-2xl: 1.125rem; --container-prose: 42rem; } :root { --ink: #111111; } .dark { --ink: #ddd; }");
        assert_eq!(before.differences(&after), [
            "--container-prose is 65ch and would become 42rem",
            "--ink is #eee and would become #ddd in dark",
            "--radius-2xl is 1rem and would become 1.125rem",
        ]);
        let heavy = |css: &str| screen(&format!("@theme {{ --text-sm: 14px; {css} }}"));
        assert_eq!(heavy("").differences(&heavy("--text-sm--font-weight: 600;")), ["--text-sm--font-weight is nothing and would become 600"]);
    }

    #[test]
    fn words_that_get_a_meaning() {
        let names = BTreeSet::from(["--color-brand", "--brand", "--radius-card", "--shadow-raised", "--spacing-gutter", "--font-display"]);
        let code = r#"<p className={cn("hover:bg-brand/50 bg-brand-soft rounded-t-card shadow-raised px-gutter", a && 'font-display')}
            style={{ color: "var(--brand)" }} id="brand" title="the-brand card" data-x="gutter text-raised" />"#;
        let want = ["--brand", "font-display", "hover:bg-brand/50", "px-gutter", "rounded-t-card", "shadow-raised"];
        assert_eq!(uses(code, &names).into_iter().collect::<Vec<_>>(), want);
    }
}
