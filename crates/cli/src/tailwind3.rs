//! `trueline init` in an app on Tailwind 3. There the theme is in a config, and a class is something else than a variable
//! with the same name. The config is read as one more stylesheet, what becomes a token is cut out of it, and a preset
//! gives the classes back.

use crate::adopt::{Look, SEMANTIC, Three, at, describe, forwards, put, remove};
use crate::app::{App, relative, slashes};
use crate::init::few;
use crate::project;
use crate::styles::{self, Origin, Sheet};
use crate::taken::{self, Code, Places};
use crate::values::{self, literal};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use trueline_check::config::{self, Config, Entry, Node};
use trueline_check::source;
use trueline_export::tailwind3::{DARK_MODE, Name, OWN, bare, names};
use trueline_project::output;
use trueline_project::packages::{self, normal};
use trueline_tokens::{Color, EXTENSION, cascade};
use trueline_tokens::css::{Declaration, Mode, Theme, declarations, without_comments};
use trueline_tokens::dtcg::{Token, Tokens, reference};
use trueline_tokens::names::{css_variable, is_private, namespace, theme_variable};
use trueline_tokens::shadcn::is_theme_color;

/// Next to the config.
pub const PRESET: &str = "trueline.preset.cjs";

const QUOTES: [char; 3] = ['"', '\'', '`'];

/// What becomes of a value that is written out in the config.
#[derive(Debug, Clone, PartialEq)]
enum Part {
    /// Passes on the variable with the same name, so it goes when that one does.
    Same,
    /// Goes to the tokens, with these variables.
    Moves(Vec<(String, String)>),
    /// Fonts of which one is set by code, such as those of Next.js.
    Fonts(Vec<String>),
    /// Uses this variable, which has another value on a part of the page. A token would have one value for all of it.
    Local(String),
    /// A token could have it, and it has to stay for this reason.
    Kept(String),
    Stays,
    /// The same as in Tailwind itself, so there is nothing to say about it.
    Own,
}

impl Part {
    fn is_token(&self) -> bool {
        matches!(self, Self::Same | Self::Moves(_) | Self::Fonts(_))
    }
}

/// Something that would look different.
pub struct Wrong {
    /// The variable, or the one that Tailwind 4 would have for a class.
    pub name: String,
    pub is_class: bool,
    /// What happens to it, in words.
    pub what: String,
}

/// What init makes of the config.
pub struct Settled {
    pub config: String,
    /// How many of its names are tokens now.
    pub moved: usize,
    /// Why some names stay in it, and which.
    pub left: BTreeMap<String, Vec<String>>,
    /// What would look different all the same.
    pub wrong: Vec<Wrong>,
    /// Names that the app uses for something else, with their places.
    pub taken: BTreeMap<String, Places>,
    /// Names of tokens that the config or a plugin decides, so the class is something else or not there at all.
    pub decided: BTreeSet<String>,
}

/// What a class can do with the opacity of its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opacity {
    None,
    /// `bg-primary/50`
    Takes,
    /// Also `bg-opacity-50`
    Follows,
    /// It has one already, and another one comes in its place.
    Replaces,
}

pub struct Tailwind3 {
    root: PathBuf,
    /// The stylesheet with `@tailwind base`.
    pub entry: PathBuf,
    /// Name of the config.
    pub file: String,
    config: Config,
    /// Presets that the config has already, the last one first.
    presets: Vec<Config>,
    /// More folders with code that gets its classes from this config, in the repository and in packages.
    pub outside: Vec<PathBuf>,
    pub sheets: Vec<Sheet>,
    /// What the stylesheets set, without the config.
    css: Theme,
    modes: Vec<Mode>,
    /// Stylesheets and code: path inside the app, text.
    code: Vec<(String, String)>,
    /// Variables that have another value on a part of the page.
    local: BTreeSet<String>,
    /// Names whose value something needs as it is, and what that is. A variable in its place does not always work.
    needed: Vec<(String, String)>,
    /// Path in the config, the names it gives, and what becomes of it.
    parts: Vec<(Vec<String>, Name, Part)>,
}

/// A colour that is written out in a way that Tailwind 3 can take apart.
fn simple(text: &str) -> bool {
    !text.contains("var(") && !["ok", "la", "lc", "hw", "co"].iter().any(|s| text.starts_with(s)) && Color::parse_css(text).is_some()
}

/// An opacity is written out in it, also when that is 1. Tailwind then gives the class nothing else to follow.
fn says_opacity(text: &str) -> bool {
    text.contains('/') || text.matches(',').count() == 3 || text.starts_with('#') && matches!(text.len(), 5 | 9)
}

fn opacity(text: &str) -> Opacity {
    if text.contains("<alpha-value>") {
        return Opacity::Follows;
    }
    match Color::parse_css(text).filter(|_| simple(text)) {
        Some(c) if c.alpha < 1.0 => Opacity::Replaces,
        Some(_) if says_opacity(text) => Opacity::Takes,
        Some(_) => Opacity::Follows,
        None if text.starts_with("hsl") || text.starts_with("rgb") => Opacity::Takes,
        None => Opacity::None,
    }
}

/// The variables that a text reads.
fn reads(text: &str) -> impl Iterator<Item = &str> {
    text.split("var(").skip(1).filter_map(|t| t.trim_start().split([',', ')', ' ']).next()).filter(|n| n.starts_with("--"))
}

/// The paths in `theme('colors.primary.DEFAULT')` and `theme(spacing.4)`.
fn paths(text: &str) -> impl Iterator<Item = String> {
    text.split("theme(").skip(1).filter_map(|rest| {
        let rest = rest.trim_start_matches(['"', '\'', '`', '\\']);
        let path = rest.split(['"', '\'', '`', ')', ',', '/', ' ', '\\']).next()?;
        path.contains('.').then(|| path.replace('[', ".").replace(']', ""))
    })
}

/// Variables that code sets: `style={{ "--radius": 0 }}`, or a class such as `[--radius:0px]`.
fn set_by_code(files: &[(String, String)]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    // Tests too: a part of the app can have that name, and a variable that only a test sets does no harm here.
    for (file, text) in files.iter().filter(|(file, _)| [".tsx", ".ts", ".jsx", ".js"].iter().any(|end| file.ends_with(end))) {
        for found in source::read(Path::new(file), text).texts {
            let classes = found.text.split("[--").skip(1).filter_map(|rest| rest.split_once(':'));
            out.extend(classes.map(|(name, _)| name).filter(|n| n.chars().all(is_word)).map(|n| format!("--{n}")));
            out.extend(Some(found.text).filter(|t| t.starts_with("--") && !t.contains(char::is_whitespace)));
        }
    }
    out
}

/// The same in the head of a rule, such as `@media (min-width: theme('screens.md'))`, where no variable works.
fn paths_in_rules(css: &str) -> Vec<String> {
    let css = without_comments(css);
    let heads = css.match_indices('{').filter_map(|(i, _)| css[..i].rsplit([';', '{', '}']).next());
    heads.filter(|h| h.trim_start().starts_with('@')).flat_map(paths).collect()
}

/// Where Tailwind gets a part of its theme from: `backgroundColor` has every colour, and `padding` every size.
fn source(key: &str) -> &str {
    match key {
        "fill" | "stroke" | "gradientColorStops" => "colors",
        "borderSpacing" | "flexBasis" | "gap" | "height" | "inset" | "margin" | "maxHeight" | "minHeight" | "minWidth" | "padding" | "scrollMargin"
        | "scrollPadding" | "size" | "space" | "textIndent" | "translate" | "width" => "spacing",
        "divideWidth" => "borderWidth",
        "backdropBlur" => "blur",
        _ if key.ends_with("Color") => "colors",
        _ if key.ends_with("Opacity") => "opacity",
        _ => key,
    }
}

/// A value in a theme that a stylesheet can have, which a group of values is not.
fn is_text(theme: &Value, path: &str) -> bool {
    let found = path.split('.').try_fold(theme, |v, key| v.get(key).or_else(|| v.get(key.parse::<usize>().ok()?)));
    found.is_some_and(|v| v.is_string() || v.is_number() || v.is_array())
}

/// Whether a class in this text starts with `dark:`. In an object there is a space behind it.
fn has_dark(text: &str) -> bool {
    text.match_indices("dark:").any(|(i, start)| {
        let before = text[..i].chars().next_back().is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '.')));
        before && text[i + start.len()..].starts_with(|c: char| c.is_ascii_alphanumeric() || matches!(c, '[' | '-' | '!'))
    })
}

/// Files outside the app that use this config, such as the config of another app in the repository.
fn users(app: &App, config: &str) -> Vec<PathBuf> {
    let Some(top) = app.folders_up().last().filter(|top| *top != app.root) else { return Vec::new() };
    let here = app.root.join(config);
    let is_config = |path: &PathBuf| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        !path.starts_with(&app.root) && ["tailwind.config.", "postcss.config.", "vite.config."].iter().any(|start| name.starts_with(start))
    };
    // `../web/tailwind.config`, or `shop/tailwind.config` with the name of the package.
    let names_it = |path: &PathBuf, name: &str| {
        let inside = name.strip_prefix(&app.name()).and_then(|rest| rest.strip_prefix('/'));
        let found = inside.map_or_else(|| config::preset(path.parent()?, name), |rest| config::preset(&app.root, &format!("./{rest}")));
        found.is_some_and(|found| normal(&found) == here)
    };
    let uses_it = |path: &PathBuf| fs::read_to_string(path).is_ok_and(|text| text.split(QUOTES).any(|name| names_it(path, name)));
    styles::files_of_all(top, &config::ENDINGS).into_iter().filter(is_config).filter(uses_it).collect()
}

/// A stylesheet in this folder that has Tailwind in it.
fn stylesheet(folder: &Path) -> Option<PathBuf> {
    styles::files(folder, &["css"]).into_iter().find(|path| fs::read_to_string(path).is_ok_and(|css| css.contains("@tailwind ")))
}

/// Folders in `content` that are outside the app, such as `../ui/src/**/*.tsx`, or in a package.
fn folders(root: &Path, content: &str) -> Vec<PathBuf> {
    let is_named = |path: &&str| !path.starts_with('!') && (path.contains("../") || path.contains("node_modules/"));
    let paths = content.split(QUOTES).filter(is_named).map(|path| &path[path.find("../").unwrap_or_default()..]);
    // All packages together are too much to read, also for Tailwind.
    paths.map(|path| taken::start(root, path)).filter(|folder| !folder.ends_with("node_modules")).collect()
}

/// Without these in the theme, the base rules of Tailwind write its own lists out. With a token of that name they take
/// the token.
const PAGE_FONTS: [&str; 2] = ["sans", "mono"];

/// The theme as the page shows it.
fn on_the_page(mut theme: Value) -> Value {
    if let Some(fonts) = theme["fontFamily"].as_object_mut() {
        for name in PAGE_FONTS {
            fonts.entry(name).or_insert_with(|| OWN["fontFamily"][name].clone());
        }
    }
    theme
}

impl Tailwind3 {
    /// `None` in an app on another version. An error when this one cannot be set up without a change on screen.
    pub fn find(app: &App) -> Result<Option<Self>, String> {
        let file = config::file(&app.root);
        let installed = app.installed("tailwindcss");
        let is_three = match installed.clone().or_else(|| app.asked("tailwindcss")) {
            Some(version) => version[0] <= 3,
            None => file.is_some() && styles::entry(&app.root, 4).is_err(),
        };
        if !is_three {
            return Ok(None);
        }
        if let Some(old) = installed.filter(|v| *v < vec![3, 4, 1]) {
            let old = old.iter().map(u32::to_string).collect::<Vec<_>>().join(".");
            let command = app.install(["tailwindcss@3"]).unwrap_or_default();
            return Err(format!("this app has Tailwind {old}, and init needs 3.4.1 or later. Run `{command}` and try again"));
        }
        let file = file.ok_or_else(|| {
            let start = "this app uses Tailwind 3, and there is no tailwind.config.js here. The classes of the tokens go through that file";
            match config::handed(&app.root, "") {
                Some((tool, other)) => format!(
                    "{start}. Make a tailwind.config.js here with `presets: [require(\"{0}{other}\")]` and the `content` of this app, name it in {tool}, \
and try again",
                    if other.starts_with('.') { "" } else { "./" }
                ),
                None => format!("{start}, so make one and try again"),
            }
        })?;
        let entry = styles::entry(&app.root, 3)?;
        let read = |path: &Path| fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()));
        let refuse = |why: &str| format!("{file} cannot be changed safely, because {why}. Nothing was written");
        let mut config = Config::read(&read(&app.root.join(&file))?).map_err(|why| refuse(&why))?;
        if let Some((tool, other)) = config::handed(&app.root, &file) {
            return Err(format!("{tool} gives Tailwind {other}, and init would change {file}. Use one config and try again. Nothing was written"));
        }
        let users = users(app, &file);
        if let Some((user, css)) = users.iter().find_map(|user| Some((user, stylesheet(user.parent()?)?))) {
            return Err(format!(
                "{} takes its theme from {file} here, and {} would not have the variables of the tokens. Give that app a config of its own and try \
again. Nothing was written",
                relative(&app.root, user), relative(&app.root, &css)
            ));
        }
        if let Some(again) = &config.again {
            return Err(refuse(&format!("it uses `{again}` outside the settings, and names go out of those. Put that into the settings")));
        }

        if config.entry(&["theme"]).is_some_and(|e| !matches!(e.node, Node::Group(_))) {
            return Err(refuse("its `theme` is made in another place. Write it out in this file"));
        }
        if config.entry(&["theme"]).is_some_and(|e| matches!(&e.node, Node::Group(all) if all.iter().any(Entry::is_unknown))) {
            return Err(refuse("its `theme` takes values from another place, and the tokens would win from them. Move those to `theme.extend`"));
        }
        let mut presets = Vec::new();
        for preset in config.presets.clone().iter().rev() {
            let name = preset.as_deref().unwrap_or("one that is made by code");
            let unread = || refuse(&format!("the names in its preset ({name}) are not known. Copy that preset into the app, or its theme into this file"));
            let path = preset.as_deref().and_then(|name| config::preset(&app.root, name)).ok_or_else(unread)?;
            let read = Config::read(&read(&path)?).ok().filter(|c| c.presets.is_empty() && c.entry(&["presets"]).is_none() && !c.is_open());
            let read = read.ok_or_else(unread)?;
            config.others.extend(read.others.iter().cloned().chain(read.is_made().then(|| name.to_string())));
            presets.push(read);
        }

        // The config wins from its presets here.
        let all = || [&config].into_iter().chain(&presets);
        let separator = all().find_map(|c| c.entry(&["separator"])).map(|e| &e.node);
        for (key, usual, node) in [("prefix", "", all().find_map(|c| c.prefix.as_ref())), ("separator", ":", separator)] {
            if node.is_some_and(|node| *node != Node::Plain(json!(usual))) {
                return Err(format!("{file} has a `{key}`, and the classes of the tokens have no place for it yet. Nothing was written"));
            }
        }
        let content = [&config].into_iter().chain(&presets).find_map(Config::content).unwrap_or_default();
        let outside = users.iter().filter_map(|user| user.parent()).map(Path::to_path_buf).chain(folders(&app.root, content)).collect();

        let sheets = styles::load(&app.root, &entry, 3, &BTreeMap::new());
        let other = |s: &&Sheet| {
            let path = s.css.split("@config").nth(1).and_then(|t| t.split(['"', '\'']).nth(1));
            s.origin == Origin::App && path.is_some_and(|p| normal(&s.path.with_file_name(p)) != app.root.join(&file))
        };
        if let Some(sheet) = sheets.iter().find(other) {
            let sheet = inside(&app.root, &sheet.path);
            return Err(format!(
                "{sheet} names another config than {file} with `@config`, and init can change only one. Use one config and try again. Nothing \
was written"
            ));
        }
        let css = styles::theme("", &sheets);
        let modes = css.modes(|_| true);
        // Tailwind can read the code of a package in this folder too. Its stylesheets are for its own pages.
        let mut code = styles::files(&app.root, &["css"]);
        code.extend(styles::files_of_all(&app.root, &["tsx", "ts", "jsx", "js", "mjs", "cjs", "mdx", "html"]));
        let code: Vec<_> = code.iter().filter_map(|p| Some((inside(&app.root, p), packages::text(p).ok()?))).collect();
        let themes = css.modes(is_theme_color);
        let parts = sheets.iter().flat_map(Sheet::declarations).filter(|d| css.applies(&themes, &d.context).is_empty());
        let local = parts.map(|d| d.name).chain(set_by_code(&code)).collect();
        let (needed, parts) = (Vec::new(), Vec::new());
        let mut me = Self { root: app.root.clone(), entry, file, config, presets, outside, sheets, css, modes, code, local, needed, parts };
        me.numbers_of_another_kind()?;
        me.needed = me.needed();
        me.parts = me.config.names().into_iter().map(|(path, name)| (path.clone(), name.clone(), me.part(&path, &name))).collect();
        Ok(Some(me))
    }

    fn value(&self, mode: &Mode, name: &str) -> Option<String> {
        self.css.expand(mode, self.css.raw(mode, name)?)
    }

    /// The variable is a colour in every mode, and three numbers in all of them or in none.
    fn holds(&self, name: &str) -> Option<Hold> {
        let all: Vec<String> = self.modes.iter().map(|m| self.value(m, name)).collect::<Option<_>>()?;
        let numbers = all.iter().filter(|t| !t.starts_with(['#', '-']) && !t.starts_with(|c: char| c.is_alphabetic())).count();
        let is_color = all.iter().all(|t| Color::parse_css(t).is_some());
        match numbers {
            _ if !is_color => None,
            0 => Some(Hold::Whole),
            n if n == all.len() => Some(Hold::Numbers),
            _ => None,
        }
    }

    /// `255 115 179` inside `rgb()`. Read as a token it would have to become hsl, and code that uses it would break.
    fn numbers_of_another_kind(&self) -> Result<(), String> {
        let mut found = Vec::new();
        for (_, name) in self.config.names().iter().filter(|(_, n)| n.path[0] == "colors") {
            let text = bare(&name.texts[0].1);
            let Some((call, variable)) = text.split_once('(').and_then(|(call, _)| Some((call, reads(&text).next()?))) else { continue };
            let Some(numbers) = self.value(&self.modes[0], variable).filter(|_| call.starts_with("rgb") || call.starts_with("hsl")) else { continue };
            if let Some(color) = Color::parse_css(&format!("{call}({numbers})")).filter(|_| Color::parse_css(&numbers).is_none()) {
                found.push(format!("`{variable}: {}`", color.hsl_numbers()));
            }
        }
        found.dedup();
        if found.is_empty() {
            return Ok(());
        }
        Err(format!(
            "some colours are written as numbers that Trueline does not keep, such as `255 115 179` for rgb. Write them for hsl, as in {}, \
use them as `hsl(var(--name) / <alpha-value>)` in {} and in your code, and try again. Nothing was written",
            few(&found, 3), self.file
        ))
    }

    /// `dark:` follows the system until the config says something else, and the preset would say what the theme does.
    fn has_its_own_dark(&self) -> bool {
        let by_system = |d: &Declaration| d.context.iter().any(|c| c.contains("prefers-color-scheme"));
        let by_class = self.modes.len() > 1 && !self.sheets.iter().flat_map(Sheet::declarations).any(|d| by_system(&d));
        let says = [&self.config].into_iter().chain(&self.presets).any(|c| c.follows_system().is_some());
        !says && by_class && self.uses_dark()
    }

    fn uses_dark(&self) -> bool {
        self.code.iter().any(|(path, text)| *path != self.file && has_dark(text))
    }

    /// The dark colours of a new theme have to come on with `dark:`, which follows the system when nobody says otherwise.
    pub fn follows_system(&self) -> bool {
        self.config.follows_system().unwrap_or_else(|| self.uses_dark())
    }

    fn needed(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        // The arrow in a `<select>` is a picture, and `ring` has this blue with half its opacity.
        let forms = self.config.text.contains("@tailwindcss/forms").then_some(["colors.gray.500", "colors.blue.600"]);
        out.extend(forms.into_iter().flatten().map(|name| (name.to_string(), "@tailwindcss/forms".to_string())));
        out.push(("colors.blue.500".into(), "Tailwind".into()));
        for (file, text) in self.code.iter().filter(|(_, text)| text.contains("theme(")) {
            let names = if file.ends_with(".css") { paths_in_rules(text) } else { config::asked(text) };
            // In the code of an app, `theme(name)` can be anything.
            out.extend(names.into_iter().filter(|n| !n.is_empty() || *file == self.file).map(|n| (n, format!("Code in {file}"))));
        }
        out
    }

    /// Why a name has to stay in the config, although a token could have its value.
    fn reason(&self, path: &[String], name: &Name, part: &Part) -> Option<String> {
        if self.entry_at(path).is_some_and(|e| e.covers) {
            return Some("Code in front can give the same name".into());
        }
        if let Some(other) = self.config.others.first() {
            return Some(format!("`{other}` can give the same name, and this file has the last word"));
        }
        let keeps_text = match name.path[0].as_str() {
            "colors" => forwards(&bare(&name.texts[0].1)).is_some_and(|n| theme_variable(n, "color") == name.variable),
            // A list of fonts becomes one text.
            "fontFamily" => false,
            _ => *part == Part::Same,
        };
        if keeps_text {
            return None;
        }
        let own = format!("{}.", name.path.join("."));
        let is_it = |asked: &String| {
            let (key, rest) = asked.split_once('.').unwrap_or((asked, ""));
            let asked = format!("{}.{rest}.", source(key)).replace("..", ".");
            key.is_empty() || own.starts_with(&asked) || asked.starts_with(&own)
        };
        self.needed.iter().find(|(asked, _)| is_it(asked)).map(|(_, who)| format!("{who} needs the value itself, not a variable"))
    }

    fn part(&self, path: &[String], name: &Name) -> Part {
        let part = self.shared(path, name);
        if let Some(why) = Some(&part).filter(|p| p.is_token()).and_then(|p| self.reason(path, name, p)) {
            return Part::Kept(why);
        }
        // Of a colour, the class still has the variable in it.
        let texts = name.texts.iter().filter(|_| part.is_token() && !(name.path[0] == "colors" && part == Part::Same));
        let local = texts.flat_map(|(_, text)| reads(text)).find(|n| self.local.contains(*n));
        match local {
            Some(variable) if !matches!(part, Part::Fonts(_)) => Part::Local(variable.to_string()),
            _ => part,
        }
    }

    /// The same, for the page as a whole.
    fn shared(&self, path: &[String], name: &Name) -> Part {
        let own = names(&json!({ &name.path[0]: OWN[&name.path[0]] }));
        if own.iter().any(|n| n.variable == name.variable && n.texts == name.texts) {
            return Part::Own;
        }
        let texts: Vec<(String, String)> = name.texts.iter().map(|(end, text)| (format!("{}{end}", name.variable), bare(text))).collect();
        let is_color = name.path[0] == "colors";
        if texts.iter().all(|(n, text)| forwards(text) == Some(n) && self.css.defines(n)) && !is_color {
            return Part::Same;
        }
        // The app has a variable with this name, and something else in the class.
        if texts.iter().any(|(n, _)| self.css.defines(n) && !(is_color && forwards(&texts[0].1) == Some(n))) {
            return Part::Stays;
        }
        let text = &texts[0].1;
        match name.path[0].as_str() {
            "fontFamily" if reads(text).any(|n| !self.css.defines(n)) => Part::Fonts(text.split(", ").map(unquoted).collect()),
            "colors" => match forwards(text) {
                // A class that does not work now, because it has numbers without `hsl()`, has to stay that way.
                Some(n) if self.holds(n) != Some(if text.starts_with("hsl") { Hold::Numbers } else { Hold::Whole }) => Part::Stays,
                Some(n) if n == name.variable => Part::Same,
                Some(_) => Part::Moves(texts),
                None if text.contains("var(") => Part::Stays,
                None => match Color::parse_css(text) {
                    Some(c) if c.alpha == 1.0 || !simple(text) => Part::Moves(texts),
                    _ => Part::Stays,
                },
            },
            // The order of screens matters, and only a config can give one to a new name.
            "screens" => {
                let known = OWN["screens"].get(&name.path[1]).is_some();
                if known && path[1] == "extend" && text.ends_with("px") { Part::Moves(texts) } else { Part::Stays }
            }
            _ => Part::Moves(texts),
        }
    }

    /// Everything that gives Tailwind names today, the one with the last word first.
    fn before(&self) -> Value {
        config::theme(&[&self.config].into_iter().chain(&self.presets).collect::<Vec<_>>())
    }

    /// The theme of the app, with the config as one more stylesheet and a place for the generated part.
    pub fn look(&self) -> Result<Look, String> {
        let before = names(&on_the_page(self.before()));
        let line = |(name, text): (String, &str)| format!("  {name}: {};\n", bare(text));
        let all: String = before.iter().flat_map(|n| n.texts.iter().map(|(end, text)| line((format!("{}{end}", n.variable), text)))).collect();
        let mut css = String::new();
        for (path, _, part) in &self.parts {
            let Part::Moves(texts) = part else { continue };
            if let Some(note) = self.note(path, part) {
                css += &format!("  /* {} */\n", note.replace("*/", "* /"));
            }
            css.extend(texts.iter().map(|(name, text)| line((name.clone(), text))));
        }
        // An empty variant is one that nobody knows without running the config.
        let dark = [&self.config].into_iter().chain(&self.presets).find_map(Config::dark).map(|asks| format!("@custom-variant dark ({asks});\n"));
        let config = Sheet::new(self.root.join(&self.file), format!("@theme {{\n{css}}}\n{}", dark.unwrap_or_default()), Origin::App);
        // Tailwind 4 has more names of its own, and none of those exist here.
        let mut look = Look::new([vec![config], self.sheets.clone()].concat(), Some(format!("@theme default {{\n  --*: initial;\n{all}}}\n")), &[]);
        let css = self.with_markers(&look)?;
        if let Some(sheet) = look.sheets.iter_mut().find(|s| s.path == self.entry) {
            sheet.css = css;
        }
        look.three = Some(self.three(&before));
        Ok(look)
    }

    /// The main stylesheet with a place for the generated part. In a `@layer`, Tailwind drops a class that no file
    /// mentions, so the part only goes in or out of one when that makes no difference for the themes of the app.
    fn with_markers(&self, look: &Look) -> Result<String, String> {
        let entry = inside(&self.root, &self.entry);
        let blocks = |s: &Sheet| s.declarations().into_iter().filter(|d| !look.applies(&d.context).is_empty()).collect::<Vec<_>>();
        let mut all: Vec<Vec<String>> = self.sheets.iter().filter(|s| s.origin != Origin::Package).flat_map(blocks).map(|d| d.context).collect();
        all.dedup();
        let selectors = |c: &[String]| c.iter().rev().find(|c| !c.starts_with('@')).cloned().unwrap_or_default();
        let is_dropped = |c: &&Vec<String>| styles::in_layer(c) && !self.mentions(&selectors(c));
        for dropped in all.iter().filter(is_dropped) {
            let themes = look.applies(dropped);
            let shares = |c: &&Vec<String>| {
                let own = look.applies(c);
                own.len() < look.mode_names().len() && own.iter().any(|t| themes.contains(t))
            };
            if let Some(other) = all.iter().filter(|c| !is_dropped(c)).find(shares) {
                return Err(format!(
                    "Tailwind leaves `{}` out of the CSS today, because it is in `@layer base` and no file mentions that class. The tokens would \
bring it back where `{}` is used. Add the class to `safelist` in {} to use it, or take it out of {entry}, and try again. Nothing was written",
                    selectors(dropped), selectors(other), self.file
                ));
            }
        }
        // A dark theme that only classes had so far gets a block too, and that one may not be left out.
        let with_block: BTreeSet<usize> = all.iter().flat_map(|c| look.switches(c)).map(|(mode, _)| mode).collect();
        let new = look.triggers().into_iter().enumerate().skip(1).filter(|(mode, _)| !with_block.contains(mode));
        let new: Vec<String> = new.flat_map(|(_, triggers)| triggers).collect();
        let fits = |layer: bool| {
            all.iter().filter(|c| styles::in_layer(c) != layer).all(|c| self.mentions(&selectors(c))) && (!layer || new.iter().all(|s| self.mentions(s)))
        };
        let usual = all.first().is_some_and(|c| styles::in_layer(c));
        let layer = [usual, !usual].into_iter().find(|layer| fits(*layer)).ok_or_else(|| {
            format!("some themes in {entry} are inside `@layer base` and some are not, and Tailwind treats those in different ways. \
Put all of them inside it, or all outside, and try again. Nothing was written")
        })?;
        let markers = format!("{}\n{}", output::CSS.0, output::CSS.1);
        let sheet = self.sheets.iter().find(|s| s.path == self.entry).ok_or_else(|| format!("{entry} cannot be read"))?;
        Ok(match blocks(sheet).iter().find(|d| styles::in_layer(&d.context) == layer) {
            Some(place) => styles::insert(&sheet.css, &markers, place),
            None if layer => styles::insert_first(&sheet.css, &format!("@layer base {{\n  {}\n}}", markers.replace('\n', "\n  "))),
            None => styles::insert_first(&sheet.css, &markers),
        })
    }

    /// Whether Tailwind keeps a rule in a layer: one of its selectors has no class, or a class that code or `safelist` mentions.
    fn mentions(&self, selectors: &str) -> bool {
        let classes = |s: &str| s.split('.').skip(1).filter_map(|c| c.split(|c: char| !is_word(c)).next()).map(str::to_string).collect::<Vec<_>>();
        let all: Vec<Vec<String>> = selectors.split(',').map(classes).collect();
        let code = || self.code.iter().filter(|(path, _)| *path != self.file && !path.ends_with(".css")).map(|(_, text)| text);
        // `dark` on its own is a mention, and in `dark:flex` it is not.
        let parts = |text: &'_ String, class: &str| {
            text.split(|c: char| !(is_word(c) || matches!(c, ':' | '/' | '@'))).any(|w| w.trim_end_matches(':') == class)
        };
        // Tailwind takes the list of the first that has one, and does not put them together.
        let safe = [&self.config].into_iter().chain(&self.presets).find_map(|c| c.safelist.as_ref());
        let is_safe = |class: &String| safe.is_some_and(|list| list.contains(class));
        all.iter().any(Vec::is_empty) || all.iter().flatten().any(|class| is_safe(class) || code().any(|text| parts(text, class)))
    }

    fn entry_at(&self, path: &[String]) -> Option<&Entry> {
        self.config.entry(&path.iter().map(String::as_str).collect::<Vec<_>>())
    }

    /// The comment on a name. One on `primary` as a whole is about its `DEFAULT`, and names that only this app has take one
    /// from any group around them.
    fn note(&self, path: &[String], part: &Part) -> Option<&String> {
        let top = match part {
            Part::Same if path.ends_with(&["DEFAULT".into()]) => path.len() - 1,
            Part::Same => path.len(),
            _ => if path[1] == "extend" { 3 } else { 2 },
        };
        (top..=path.len()).rev().find_map(|end| self.entry_at(&path[..end])?.note.as_ref())
    }

    /// The variables that the app sets.
    fn declared(&self) -> BTreeSet<String> {
        self.sheets.iter().filter(|s| s.origin != Origin::Package).flat_map(|s| declarations(&s.css)).map(|d| d.name).collect()
    }

    /// The config says something about the look, although nothing of it may become a token.
    fn has_look(&self) -> bool {
        let says = |c: &Config| c.is_made() || OWN.as_object().is_some_and(|own| own.keys().any(|key| c.says(key)));
        !self.config.others.is_empty() || [&self.config].into_iter().chain(&self.presets).any(says)
    }

    fn three(&self, before: &[Name]) -> Three {
        let has_colors = [&self.config].into_iter().chain(&self.presets).any(|c| c.says("colors"));
        let mut out = Three { has_look: self.has_look(), has_colors, ..Three::default() };
        out.apart.extend(self.has_its_own_dark().then(|| DARK_MODE.to_string()));
        for name in self.declared() {
            let hold = self.holds(&name);
            if hold == Some(Hold::Whole) {
                out.forms.insert(name.clone(), "whole");
            }
            // Numbers in one mode and a whole colour in another are no token.
            let is_mixed = hold.is_none() && self.modes.iter().any(|m| self.value(m, &name).is_some_and(|v| Color::parse_css(&v).is_some()));
            let class = theme_variable(&name, if hold.is_some() { "color" } else { "" });
            let other = |n: &&Name| {
                let text = bare(&n.texts[0].1);
                let shown = |text: Option<String>| text.as_deref().map(values::normal);
                let same = |m: &Mode| shown(self.css.expand(m, &text)) == shown(self.value(m, &name));
                n.variable == class && forwards(&text) != Some(&name) && !self.modes.iter().all(same)
            };
            if is_mixed || namespace(&class).is_some() && before.iter().any(|n| other(&n)) {
                out.apart.insert(name);
            }
        }
        for (path, name, part) in self.parts.iter().filter(|(.., part)| *part == Part::Same) {
            let text = bare(&name.texts[0].1);
            let behind = forwards(&text).unwrap_or(&name.variable).to_string();
            out.notes.extend(self.note(path, part).map(|note| (behind, note.clone())));
        }
        for (_, name, part) in self.parts.iter().filter(|(_, n, _)| n.path[0] == "colors") {
            let (raw, text) = (&name.texts[0].1, bare(&name.texts[0].1));
            let form = match part {
                Part::Same | Part::Moves(_) if raw.contains("<alpha-value>") => "opacity",
                Part::Moves(_) if text.starts_with("var(") || !text.contains("var(") && !simple(&text) => "whole",
                // Tailwind takes a colour apart that is written out, so its class follows `bg-opacity-50`.
                Part::Moves(_) if !text.contains("var(") && !says_opacity(&text) => "opacity",
                _ => continue,
            };
            let behind = forwards(&text).filter(|n| theme_variable(n, "color") == name.variable);
            out.forms.insert(behind.unwrap_or(&name.variable).to_string(), form);
        }
        out
    }

    /// The design to start with, in a form that fits this app. `is_new` is for an app without a look of its own.
    pub fn design(&self, mut files: BTreeMap<String, Value>, is_new: bool) -> Result<BTreeMap<String, Value>, String> {
        let before = names(&self.before());
        let mut gone = Vec::new();
        {
            let resolver = project::resolver(&files)?;
            let all = resolver.resolve(&resolver.inputs()[0]).map_err(|p| project::explain(vec![p]))?;
            let tokens: Vec<_> = all.tokens.iter().filter(|(p, _)| !is_private(p)).map(|(p, t)| (p, t.kind.as_str(), css_variable(p, &t.extensions))).collect();
            self.set_elsewhere(&tokens.iter().map(|(.., variable)| variable.as_str()).collect())?;
            for (path, kind, variable) in &tokens {
                let class = before.iter().find(|n| n.variable == *variable);
                let value = class.and_then(|n| self.css.expand(&self.modes[0], &n.texts[0].1));
                let is_lost = match *kind {
                    "color" | "fontFamily" => false,
                    // A text style of the app with the same name.
                    "typography" => class.is_some(),
                    // A value that no token can have, such as that of `max-w-prose`.
                    _ => value.is_some_and(|text| literal(variable, &text).is_none()),
                };
                gone.extend(is_lost.then(|| (*path).clone()));
            }
        }
        for doc in files.values_mut() {
            gone.iter().for_each(|path| remove(doc, path));
        }
        // New colours get the form that most colours of the app have.
        let (whole, numbers): (Vec<Hold>, Vec<Hold>) = self.declared().iter().filter_map(|n| self.holds(n)).partition(|h| *h == Hold::Whole);
        if whole.len() > numbers.len() && let Some(doc) = files.get_mut(SEMANTIC) {
            mark(&mut doc["color"], "whole");
        }
        if is_new && self.follows_system() {
            let doc = files.get_mut(project::RESOLVER).ok_or("the recipe has no resolver file")?;
            doc["modifiers"]["theme"]["$extensions"][EXTENSION]["selectors"]["dark"] = json!("@media (prefers-color-scheme: dark)");
        }
        Ok(files)
    }

    /// What a stylesheet cannot say about the tokens of this app.
    pub fn finish(&self, files: &mut BTreeMap<String, Value>, moved: &mut BTreeSet<String>) -> Result<(), String> {
        if let Some(semantic) = files.get_mut(SEMANTIC) {
            self.fonts(semantic, moved);
        }
        spread(files)
    }

    /// The fonts of the page when the config has none for it. Those of the config that only the page can fill in, or that
    /// code adds to, are tokens as they are written.
    fn fonts(&self, semantic: &mut Value, moved: &mut BTreeSet<String>) {
        let known = |semantic: &Value, family: &str| Some(format!("font.family.{family}")).filter(|p| at(semantic, p).is_some());
        let own = |family: &str| OWN["fontFamily"][family].as_array().into_iter().flatten().filter_map(Value::as_str).map(unquoted).collect::<Vec<_>>();
        let theme = self.before();
        for family in PAGE_FONTS.into_iter().filter(|f| theme["fontFamily"].get(*f).is_none()) {
            if let Some(place) = known(semantic, family) {
                put(semantic, &format!("{place}.$value"), json!(own(family)));
            }
        }
        for (path, name, part) in &self.parts {
            if let Part::Fonts(list) = part {
                let place = known(semantic, &name.path[1]).unwrap_or_else(|| format!("custom.font-{}", name.path[1]));
                let mut token = at(semantic, &place).cloned().unwrap_or_else(|| json!({ "$type": "fontFamily" }));
                token["$value"] = json!(list);
                if let Some(note) = self.note(path, part) {
                    describe(&mut token, note);
                }
                put(semantic, &place, token);
                moved.insert(name.variable.clone());
            }
        }
        for place in [&["theme", "fontFamily"][..], &["theme", "extend", "fontFamily"]] {
            let Some(Node::Group(all)) = self.config.entry(place).map(|e| &e.node) else { continue };
            for (family, start) in all.iter().filter_map(|e| Some((e.name.as_ref()?, if let Node::Code(start) = &e.node { start } else { return None }))) {
                if let Some(place) = known(semantic, family).filter(|_| !start.is_empty()) {
                    let list: Vec<String> = start.iter().map(|f| unquoted(f)).chain(own(family)).collect();
                    put(semantic, &format!("{place}.$value"), json!(list));
                }
            }
        }
    }

    pub fn is_in_a_stylesheet(&self, name: &str) -> bool {
        self.css.defines(name)
    }

    /// The config with the preset.
    fn with_preset(&self, config: &Config) -> Result<String, String> {
        self.needs_require()?;
        let unsafe_ = |why: String| format!("{} cannot be changed safely, because {why}. Nothing was written", self.file);
        config.with_preset(&format!("./{PRESET}")).map_err(unsafe_)
    }

    /// The same for an app that gets a new theme, so nothing goes out of the config.
    pub fn start(&self, preset: &str) -> Result<Settled, String> {
        self.hidden(&Config::read(preset)?)?;
        let config = self.with_preset(&self.config)?;
        Ok(Settled { config, moved: 0, left: BTreeMap::new(), wrong: Vec::new(), taken: BTreeMap::new(), decided: BTreeSet::new() })
    }

    /// The config with the preset, and without everything that is a token now. `moved` has the variables that are tokens
    /// now, `classes` those of all their classes, and `sheets` are the stylesheets as they will be.
    pub fn settle(&self, moved: &BTreeSet<String>, classes: &BTreeSet<String>, preset: &str, sheets: &[Sheet], code: &Code) -> Result<Settled, String> {
        let ours = Config::read(preset)?;
        self.hidden(&ours)?;
        let before = self.before();
        // What code reads out of the config stays there.
        let reader = self.importers().find(|(_, text)| text.contains("theme") || text.contains("resolveConfig")).map(|(path, _)| path);
        let mut kept: BTreeSet<String> = self.parts.iter().filter(|_| reader.is_some()).map(|(_, name, _)| name.variable.clone()).collect();
        loop {
            let goes = |(_, name, part): &&(Vec<String>, Name, Part)| part.is_token() && has_moved(name, moved) && !kept.contains(&name.variable);
            let gone: BTreeSet<&Vec<String>> = self.parts.iter().filter(goes).map(|(path, ..)| path).collect();
            let text = self.config.without(&|path| gone.iter().any(|g| **g == path));
            let config = Config::read(&text)?;
            let after = config::theme(&[&config].into_iter().chain(&self.presets).chain([&ours]).collect::<Vec<_>>());
            let mut wrong = self.wrong(&on_the_page(before.clone()), &on_the_page(after.clone()), sheets);
            for (file, text) in &self.code {
                for path in paths(text).filter(|p| is_text(&before, p) && !is_text(&after, p)) {
                    let steps: Vec<&str> = path.split('.').collect();
                    let name = self.parts.iter().find(|(_, n, _)| n.path == steps).map(|(_, n, _)| n.variable.clone());
                    wrong.push(Wrong { name: name.unwrap_or_default(), is_class: true, what: format!("theme('{path}') in {file} would have no value") });
                }
            }
            let is_wrong = |(path, name, _): &&(Vec<String>, Name, Part)| gone.contains(path) && wrong.iter().any(|w| w.name == name.variable);
            let back: BTreeSet<String> = self.parts.iter().filter(is_wrong).map(|(_, name, _)| name.variable.clone()).collect();
            if back.is_empty() {
                let mut left: BTreeMap<String, Vec<String>> = BTreeMap::new();
                for (_, name, part) in self.parts.iter().filter(|(path, _, part)| *part != Part::Own && !gone.contains(path)) {
                    let why = match part {
                        Part::Kept(why) => why.clone(),
                        Part::Local(variable) => format!("`{variable}` has another value on a part of the page"),
                        // The class has the variable in it, so a new value of the token reaches it all the same.
                        Part::Same if reader.is_some() => continue,
                        part if part.is_token() && has_moved(name, moved) => match reader {
                            Some(file) => format!("{file} reads them there"),
                            None => "Something would look different otherwise".into(),
                        },
                        _ if name.path[0] == "screens" => "Their order counts, and only this file has one".into(),
                        _ => "No token can have such a value".into(),
                    };
                    left.entry(why).or_default().push(name.path.join("."));
                }
                let (taken, decided) = (self.taken(code, &before, &after, sheets), self.decided(classes, &before, &after));
                return Ok(Settled { config: self.with_preset(&config)?, moved: gone.len(), left, wrong, taken, decided });
            }
            kept.extend(back);
        }
    }

    /// Names of tokens that the config leaves no place for, as when it has a text for `accent` and the token is
    /// `accent-foreground`, and names of colours that something in it can give too. What the app has itself is known.
    fn decided(&self, classes: &BTreeSet<String>, before: &Value, after: &Value) -> BTreeSet<String> {
        let all = |theme: &Value| names(theme).into_iter().map(|n| n.variable).collect::<BTreeSet<_>>();
        let (old, new, is_unknown) = (all(before), all(after), self.config.has_unknown_colors());
        let is_ours = |name: &str| namespace(name).is_some_and(|(_, name)| name.starts_with("ui-"));
        let is_decided = |n: &&String| !old.contains(*n) && !is_ours(n) && (!new.contains(*n) || is_unknown && n.starts_with("--color-"));
        classes.iter().filter(is_decided).cloned().collect()
    }

    /// Names in `theme`, not in `theme.extend`, that code gives. The preset would win from them, and nobody can see that here.
    fn hidden(&self, ours: &Config) -> Result<(), String> {
        for name in ours.names().iter().map(|(_, n)| n) {
            let is_code = |e: &Entry| matches!(e.node, Node::Code(_));
            let Some(entry) = self.config.entry(&["theme", &name.path[0]]) else { continue };
            let hides = match &entry.node {
                Node::Group(all) => all.iter().any(|e| e.is_unknown() || is_code(e) && e.name.as_ref() == name.path.get(1)),
                node => matches!(node, Node::Code(_)),
            };
            if hides {
                return Err(format!(
                    "code gives some of the names in `theme.{0}` of {1}, and the tokens would win from it. Move `{0}` to `theme.extend`, \
where the config has the last word, and try again. Nothing was written",
                    name.path[0], self.file
                ));
            }
        }
        Ok(())
    }

    /// Variables of the design that another stylesheet of the app sets, so init cannot take their values over.
    fn set_elsewhere(&self, tokens: &BTreeSet<&str>) -> Result<(), String> {
        let new = |n: &str| tokens.contains(n) && !self.css.defines(n) && !self.is_font_of_the_page(n);
        let entry = inside(&self.root, &self.entry);
        let others = self.code.iter().filter(|(path, _)| path.ends_with(".css") && !self.sheets.iter().any(|s| s.path == self.root.join(path)));
        for (path, css) in others {
            let theme = Theme::parse(css);
            let page = theme.modes(|_| false);
            if let Some(d) = declarations(css).iter().find(|d| new(&d.name) && !theme.applies(&page, &d.context).is_empty()) {
                return Err(format!(
                    "{path} sets `{}`, and {entry} does not import that file, so init cannot take its values over. Import it in {entry}, and \
try again. Nothing was written",
                    d.name
                ));
            }
        }
        Ok(())
    }

    /// As in `sans: ["var(--font-sans)"]`, where code sets the variable. The generated part leaves it out.
    fn is_font_of_the_page(&self, variable: &str) -> bool {
        let Some(family) = variable.strip_prefix("--font-") else { return false };
        let places = [&["theme", "fontFamily", family][..], &["theme", "extend", "fontFamily", family]];
        places.iter().filter_map(|place| self.config.entry(place)).any(|e| match &e.node {
            Node::Plain(value) => reads(&value.to_string()).any(|n| n == variable),
            Node::Code(start) => start.iter().any(|text| reads(text).any(|n| n == variable)),
            Node::Group(_) | Node::Own(_) => false,
        })
    }

    /// Names of new classes and variables that the app uses for something else. Here those are two things: a class can be
    /// new when a variable with its name is not.
    fn taken(&self, code: &Code, before: &Value, after: &Value, sheets: &[Sheet]) -> BTreeMap<String, Places> {
        let classes = |theme: &Value| {
            let lines = names(theme).into_iter().flat_map(|n| n.texts.into_iter().map(move |(end, text)| format!("  {}{end}: {};\n", n.variable, bare(&text))));
            Theme::parse(&format!("@theme {{\n  --*: initial;\n{}}}\n", lines.collect::<String>()))
        };
        let mut out = code.taken_classes(&self.sheets, &classes(before), &classes(after));
        for (name, places) in code.taken_variables(&self.css, &styles::theme("", sheets)) {
            out.entry(name.clone()).or_default().insert(name, places);
        }
        out
    }

    /// Files that import the config, not those that only say where it is.
    fn importers(&self) -> impl Iterator<Item = &(String, String)> {
        let imports = |text: &str| {
            text.match_indices("tailwind.config").any(|(i, _)| {
                let start = text[..i].trim_end_matches(|c| !matches!(c, '"' | '\'' | '`' | '\n'));
                let start = start.trim_end_matches(['"', '\'', '`']).trim_end();
                ["from", "import", "import(", "require("].iter().any(|w| start.ends_with(w))
            })
        };
        self.code.iter().filter(move |(path, text)| *path != self.file && !path.ends_with(".css") && imports(text))
    }

    /// The config gets a `require`, which only works in an ES module when something puts the files together first.
    fn needs_require(&self) -> Result<(), String> {
        if ["require(", "module.exports"].iter().any(|w| self.config.text.contains(w)) {
            return Ok(());
        }
        // Vite does that for its own config.
        match self.importers().find(|(path, _)| !path.starts_with("vite.config.")) {
            Some((path, _)) => Err(format!(
                "{path} imports {0}. Init has to add a `require` to {0}, and that breaks this import. Let {path} read the CSS variables of the \
theme instead, and try again. Nothing was written",
                self.file
            )),
            None => Ok(()),
        }
    }

    /// Classes and variables that would look different.
    fn wrong(&self, before: &Value, after: &Value, sheets: &[Sheet]) -> Vec<Wrong> {
        let class = |name: &str| format!("--class({name})");
        let theme = |theme: &Value, sheets: &[Sheet]| {
            let all = names(theme);
            let lines = all.iter().flat_map(|n| n.texts.iter().map(|(end, text)| format!("{}: {};\n", class(&format!("{}{end}", n.variable)), bare(text))));
            let classes = format!("@theme {{\n{}}}\n", lines.collect::<String>());
            (all, styles::theme(&classes, sheets))
        };
        let ((was, then), (is, now)) = (theme(before, &self.sheets), theme(after, sheets));
        let mut shown: BTreeMap<String, (String, String)> = BTreeMap::new();
        for name in &was {
            for (end, _) in &name.texts {
                let of = if end.is_empty() { String::new() } else { format!(" ({})", end.trim_start_matches('-').replace('-', " ")) };
                shown.insert(class(&format!("{}{end}", name.variable)), (name.variable.clone(), format!("`theme.{}`{of}", name.path.join("."))));
            }
        }
        let classes = changes(&then, &now, shown.keys()).into_iter().map(|(class, what)| {
            let (name, path) = &shown[&class];
            Wrong { name: name.clone(), is_class: true, what: format!("{path} {what}") }
        });
        let variables: BTreeSet<String> = self.sheets.iter().flat_map(|s| declarations(&s.css)).map(|d| d.name).collect();
        let variables = variables.into_iter().filter_map(|name| {
            let what = cascade::differs(&then.cascade, &now.cascade, &name)?;
            Some(Wrong { name, is_class: false, what })
        });
        let faded = was.iter().filter(|n| n.path[0] == "colors").filter_map(|n| {
            let now = is.iter().find(|m| m.variable == n.variable)?;
            let what = || format!("`theme.{}` would take an opacity in another way", n.path.join("."));
            (opacity(&n.texts[0].1) != opacity(&now.texts[0].1)).then(|| Wrong { name: n.variable.clone(), is_class: true, what: what() })
        });
        classes.chain(variables).chain(faded).collect()
    }
}

/// Which of these names get another value in another theme, and what happens to it: `is 4px and would become 8px (dark)`.
fn changes<'n>(before: &Theme, after: &Theme, names: impl Iterator<Item = &'n String> + Clone) -> Vec<(String, String)> {
    // `.btn-dark` with variables of its own is no theme, unless it sets something that one of these names reads.
    let (mut read, mut open): (BTreeSet<&str>, Vec<&str>) = (BTreeSet::new(), names.clone().map(String::as_str).collect());
    while let Some(name) = open.pop() {
        if read.insert(name) {
            open.extend([before, after].iter().filter_map(|t| t.cascade.rules.get(name)).flatten().flat_map(|r| reads(&r.value)));
        }
    }
    let [old, new] = [before, after].map(|t| t.modes(|name| read.contains(name)));
    let mut found: BTreeMap<(String, String), Vec<&str>> = BTreeMap::new();
    for name in names {
        for mode in &new {
            // More contrast and less motion are new, so there the app must look as it does without them.
            let same = old.iter().find(|m| m.name == mode.name);
            let was = same.or_else(|| old.iter().find(|m| m.name == "dark" && mode.name.ends_with("-dark"))).unwrap_or(&old[0]);
            // What only the browser can fill in has to be the same text.
            let text = |theme: &Theme, mode: &Mode| theme.raw(mode, name).map(|v| theme.expand(mode, v).unwrap_or_else(|| v.into()));
            let (then, now) = (text(before, was), text(after, mode));
            if now.as_deref().map(values::normal) != then.as_deref().map(values::normal) {
                let show = |v: Option<String>| v.unwrap_or_else(|| "nothing".into());
                found.entry((name.clone(), format!("is {} and would become {}", show(then), show(now)))).or_default().push(&mode.name);
            }
        }
    }
    let only = |modes: Vec<&str>| if modes.len() == new.len() { String::new() } else { format!(" ({})", modes.join(", ")) };
    found.into_iter().map(|((name, what), modes)| (name, what + &only(modes))).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hold {
    /// `24 95% 53%`
    Numbers,
    /// `#f97316`
    Whole,
}

/// Three numbers cannot come out of a whole colour, so a token that refers to one in any mode is whole too.
fn spread(files: &mut BTreeMap<String, Value>) -> Result<(), String> {
    let mut whole: BTreeSet<String> = BTreeSet::new();
    {
        let resolver = project::resolver(files)?;
        let all: Vec<Tokens> = resolver.inputs().iter().map(|i| resolver.resolve(i)).collect::<Result<_, _>>().map_err(|p| project::explain(vec![p]))?;
        let is_whole = |t: &Token| t.extensions[EXTENSION]["form"] == "whole";
        loop {
            let refers = |t: &Token| reference(&t.source).is_some_and(|path| whole.contains(path));
            let colors = all.iter().flat_map(|t| &t.tokens).filter(|(path, t)| t.kind == "color" && !whole.contains(*path));
            let found: Vec<String> = colors.filter(|(_, t)| is_whole(t) || refers(t)).map(|(path, _)| path.clone()).collect();
            if found.is_empty() {
                break;
            }
            whole.extend(found);
        }
    }
    let Some(semantic) = files.get_mut(SEMANTIC) else { return Ok(()) };
    for path in whole {
        if let Some(token) = semantic.pointer_mut(&format!("/{}", path.replace('.', "/"))) {
            mark(token, "whole");
        }
    }
    Ok(())
}

/// Sets the form of every colour in a group.
fn mark(group: &mut Value, form: &str) {
    if group.get("$value").is_some() {
        group["$extensions"][EXTENSION]["form"] = json!(form);
        return;
    }
    let inner = group.as_object_mut().into_iter().flatten().filter(|(name, _)| !name.starts_with('$'));
    inner.for_each(|(_, child)| mark(child, form));
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_')
}

fn inside(root: &Path, path: &Path) -> String {
    slashes(path.strip_prefix(root).unwrap_or(path))
}

/// Every variable of a name is a token now.
fn has_moved(name: &Name, moved: &BTreeSet<String>) -> bool {
    name.texts.iter().all(|(end, _)| moved.contains(&format!("{}{end}", name.variable)))
}

/// The name of a font, which a token has without quotes.
fn unquoted(name: &str) -> String {
    name.trim().trim_matches(['"', '\'']).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_class_does_with_an_opacity() {
        for (text, want) in [
            ("hsl(var(--primary))", Opacity::Takes),
            ("rgb(var(--primary))", Opacity::Takes),
            ("hsl(var(--primary) / <alpha-value>)", Opacity::Follows),
            ("#f97316", Opacity::Follows),
            ("hsl(24 95% 53%)", Opacity::Follows),
            ("rgba(0, 0, 0, 0.5)", Opacity::Replaces),
            ("#f9731680", Opacity::Replaces),
            ("hsla(24, 95%, 53%, 1)", Opacity::Takes),
            ("rgb(249 115 22 / 100%)", Opacity::Takes),
            ("#f97316ff", Opacity::Takes),
            ("var(--primary)", Opacity::None),
            ("oklch(0.7 0.18 47)", Opacity::None),
        ] {
            assert_eq!(opacity(text), want, "{text}");
        }
    }

    #[test]
    fn finds_what_code_reads() {
        let all = |text: &str| paths(text).collect::<Vec<_>>();
        assert_eq!(all("a { color: theme('colors.primary.DEFAULT'); margin: theme(spacing.4); b: theme(\"fontSize.sm[1].lineHeight\") }"), [
            "colors.primary.DEFAULT", "spacing.4", "fontSize.sm.1.lineHeight",
        ]);
        assert_eq!(all("useTheme(props) + theme('colors')"), Vec::<String>::new());
        assert_eq!(reads("hsl(var(--a) / 0.5) var( --b, 1px) var(--c,2px)").collect::<Vec<_>>(), ["--a", "--b", "--c"]);
        let page = "// [--old:1px]\nexport const A = () => <i style={{ \"--radius\": \"48px\" }} className={cn(\"p-[--gap] md:[--size:1rem]\", \"[color:red]\")} />;\n";
        assert_eq!(set_by_code(&[("src/a.tsx".into(), page.into())]).into_iter().collect::<Vec<_>>(), ["--radius", "--size"]);
        for (text, want) in [
            ("className=\"dark:flex\"", true), ("'hover:dark:[&>a]:flex'", true), ("{ dark: \".dark\" }", false), ("a-dark:flex", false), ("dark:", false),
        ] {
            assert_eq!(has_dark(text), want, "{text}");
        }
        assert!(is_text(&OWN, "spacing.4") && is_text(&OWN, "colors.red.500") && !is_text(&OWN, "colors.red") && !is_text(&OWN, "colors.nope"));
    }

    #[test]
    fn a_token_that_refers_to_a_whole_colour_is_whole() {
        let color = json!({ "colorSpace": "hsl", "components": [24, 95, 53] });
        let whole = json!({ EXTENSION: { "form": "whole" } });
        let mut files: BTreeMap<String, Value> = BTreeMap::new();
        files.insert(SEMANTIC.into(), json!({ "custom": {
            "$type": "color",
            "brand": { "$value": color, "$extensions": whole },
            "mark": { "$value": "{custom.brand}" }, "edge": { "$value": "{custom.mark}" }, "ink": { "$value": color }, "line": { "$value": color },
        } }));
        files.insert("tokens/modes/dark.json".into(), json!({ "custom": { "line": { "$type": "color", "$value": "{custom.edge}" } } }));
        files.insert(project::RESOLVER.into(), json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [{ "$ref": SEMANTIC }] } },
            "modifiers": { "theme": { "contexts": { "light": [], "dark": [{ "$ref": "tokens/modes/dark.json" }] }, "default": "light" } },
            "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }],
        }));
        spread(&mut files).unwrap();
        let form = |name: &str| files[SEMANTIC]["custom"][name]["$extensions"][EXTENSION]["form"].clone();
        assert_eq!(["brand", "mark", "edge", "line", "ink"].map(form), [json!("whole"), json!("whole"), json!("whole"), json!("whole"), Value::Null]);
    }
}
