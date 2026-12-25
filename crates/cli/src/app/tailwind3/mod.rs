//! `trueline init` in an app on Tailwind 3. There the theme is in a config, and a class is something else than a variable
//! with the same name. The config is read as one more stylesheet, what becomes a token is cut out of it, and a preset
//! gives the classes back.

mod settle;
#[cfg(test)]
mod tests;
mod theme;
mod users;

use self::settle::{Hold, mark, spread};
use self::theme::{Part, paths_in_rules, reads, source};
use self::users::{folders, stylesheet, users};
use crate::adopt::{Look, SEMANTIC, at, describe, forwards, put, remove};
use crate::app::styles::{self, Origin, Sheet};
use crate::app::taken::Places;
use crate::app::{App, relative, slashes};
use crate::commands::init::few;
use crate::design::project;
use crate::design::values::literal;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use trueline_check::config::{self, Config, Entry, Node};
use trueline_check::source;
use trueline_export::tailwind3::{Name, OWN, bare, names};
use trueline_project::output;
use trueline_project::packages::{self, normal};
use trueline_tokens::css::{Declaration, Mode, Theme};
use trueline_tokens::names::{css_variable, is_private, theme_variable};
use trueline_tokens::shadcn::is_theme_color;
use trueline_tokens::{Color, EXTENSION};

/// Next to the config.
pub const PRESET: &str = "trueline.preset.cjs";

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

/// Whether a class in this text starts with `dark:`. In an object there is a space behind it.
fn has_dark(text: &str) -> bool {
    text.match_indices("dark:").any(|(i, start)| {
        let before = text[..i].chars().next_back().is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '.')));
        before && text[i + start.len()..].starts_with(|c: char| c.is_ascii_alphanumeric() || matches!(c, '[' | '-' | '!'))
    })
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
