//! Turns the theme an app already has into token files. Nothing on screen may change.

mod document;
mod look;
mod plan;
mod text_styles;
mod themes;
mod words;

pub use document::{at, describe, put, remove};
pub use look::{Look, Three, forwards};
pub use plan::Bounds;

use self::document::{drop_form, drop_origin, tokens, with_words};
use self::look::{dark, takes_away, way_back};
use self::plan::Plan;
use self::text_styles::{write_loaded, write_styles};
use self::themes::{chosen, follow, marks, readable};
use crate::app::styles::{self, Origin, Sheet};
use crate::design::project::{RESOLVER, resolver};
use crate::design::values::{Literal, literal};
use crate::look::paint::{FROM_FILE, INHERIT};
use crate::look::purpose::{MAIN, MUTED, PAGE};
use serde_json::{Value, json};
use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use trueline_tokens::EXTENSION;
use trueline_tokens::cascade;
use trueline_tokens::css::{Declaration, Theme};
use trueline_tokens::dtcg::{merge, reference};
use trueline_tokens::resolver::Input;

/// Tailwind's own theme, for when it is not installed yet. Without it `rounded-md` or `tracking-tight` would change in an app
/// that never mentions them in its stylesheet, and nobody would know which colour `bg-indigo-600` has.
pub const TAILWIND: &str = include_str!("../../data/tailwind4.css");
const SIDEBAR: &str = "--sidebar-background";
pub const BREAKPOINT: &str = "--breakpoint-";
const EDGE: &str = "color.action.primary.border";
const CHOSEN: &str = "color.surface.selected";
const SECTION: &str = "space.section";
const MARKER: &str = "color.marker";
const LINK: &str = "color.text.link";
/// The style of long texts, of the text in components, and of what stands on buttons.
const READING: &str = "body.md";
const READING_STYLE: &str = "type.body.md";
const LARGE: &str = "body.lg";
const LARGE_STYLE: &str = "type.body.lg";
const SMALL_STYLE: &str = "type.body.sm";
const LABEL_STYLE: &str = "type.label.md";
/// No text of ours is smaller than 12 px.
const SMALLEST: f64 = 0.75;

/// `a, b and c`
pub fn joined(words: &[impl Borrow<str>]) -> String {
    match words {
        [others @ .., last] if !others.is_empty() => format!("{} and {}", others.join(", "), last.borrow()),
        _ => words.concat(),
    }
}

pub struct Adopted {
    /// Token files, by their path in `design/`.
    pub files: BTreeMap<String, Value>,
    /// The app's stylesheets without the variables that are tokens now.
    pub sheets: BTreeMap<PathBuf, String>,
    /// Variables that are tokens now, with the other names for them.
    pub moved: BTreeSet<String>,
    /// Variables that stay in the stylesheet, because the app would look different without them there.
    pub left: Vec<String>,
    /// Variables with a token of their own, which the generated stylesheet sets now.
    pub names: BTreeSet<String>,
    /// What new components take from the code, in words.
    pub purposes: Vec<String>,
    /// Parts of Tailwind's own theme that the app switches off, such as `--color-*`.
    pub clear: Vec<String>,
    /// Stylesheets of other packages in the repository.
    pub shared: Vec<Shared>,
}

/// A stylesheet of another package, which stays as it is.
pub struct Shared {
    pub path: PathBuf,
    /// How many of its variables are tokens now.
    pub moved: usize,
    /// Those that the app still has from there.
    pub left: Vec<String>,
}

const DARK: &str = "tokens/modes/dark.json";
/// What follows this in a description is about the usual value of a token.
pub const MADE_FROM: &str = " Made from ";
/// What the description of a text style says when its size does that.
pub const SHRINKS: &str = "Shrinks on small screens.";
/// What the file with the ranges says in an app that has colours of its own.
pub const NOT_THESE: &str = "They are for what the app has no colour for. Its own colours are in semantic.json, and a change here does not reach them.";
pub const SEMANTIC: &str = "tokens/semantic.json";
const PRIMITIVE: &str = "tokens/primitive.json";

pub fn adopt(look: &Look, recipe: &BTreeMap<String, Value>, bounds: &Bounds) -> Result<Adopted, String> {
    let plan = Plan::new(look, recipe, bounds)?;
    let Taken { sheets, notes, moved, written, clear, about } = take(look, &plan);
    let note_of = |name: &str, mode: usize| notes.get(&(name.to_string(), mode)).or_else(|| notes.get(&(name.to_string(), 0)));

    let mut files = recipe.clone();
    let recipe_dark = files.remove(DARK).unwrap_or_default();
    let light = recipe[SEMANTIC].clone();
    let is_dark = |mode: usize| plan.surface(PAGE, mode).map_or(look.modes[mode].name == "dark", |c| dark(&c));
    let dark_first = is_dark(0);
    let mut semantic = light.clone();
    if dark_first {
        merge(&mut semantic, &recipe_dark);
    }

    // What the app does not say about its surfaces follows from its page.
    let (decided, purposes) = plan.decided(0);
    for (path, value) in &purposes {
        put(&mut semantic, &format!("{path}.$value"), value.clone());
        semantic.pointer_mut(&format!("/{}", path.replace('.', "/"))).into_iter().for_each(drop_origin);
    }
    write_styles(&mut semantic, &plan);

    let make = |name: &str, path: &str, mode: usize, l: Literal| -> Value {
        let mut token = at(&light, path).cloned().unwrap_or_else(|| json!({}));
        drop_origin(&mut token);
        let is_new = !path.starts_with("custom.");
        if !is_new && !l.value.as_str().is_some_and(|v| v.starts_with('{')) {
            token["$type"] = json!(l.kind);
        }
        token["$value"] = l.value.clone();
        if let Some(note) = note_of(name, mode) {
            describe(&mut token, note);
        } else if token["$description"].is_null() {
            token.as_object_mut().expect("a token is an object").shift_remove("$description");
        }
        if let Some(extensions) = l.extensions().filter(|_| !is_new) {
            token["$extensions"] = extensions;
        }
        for (key, value) in plan.extras(name, &look.modes[mode], &l) {
            token["$extensions"][EXTENSION][key] = value;
        }
        if let Some(three) = &look.three {
            // The modes take this over from the default.
            match three.forms.get(name).filter(|_| mode == 0) {
                Some(form) => token["$extensions"][EXTENSION]["form"] = json!(form),
                None => drop_form(&mut token),
            }
        }
        token
    };
    for (name, path) in &plan.tokens {
        if let Some(l) = plan.value(name, &look.modes[0]) {
            put(&mut semantic, path, make(name, path, 0, l));
        }
    }

    write_fonts(&mut semantic, look, &plan);
    plan.without.iter().for_each(|path| remove(&mut semantic, path));

    if let Some(name) = plan.quiet.as_ref().filter(|n| plan.tokens.contains_key(*n)) {
        let own = json!({ "$value": format!("{{{MUTED}}}"), "$description": "The name this app has for supporting text." });
        put(&mut semantic, &format!("custom.{}", &name[2..]), own);
    }
    for (path, name) in &plan.renamed {
        path.split('.').fold(&mut semantic, |v, key| &mut v[key])["$extensions"][EXTENSION]["css"] = json!(name);
    }

    let mut contexts = json!({ look.modes[0].name.clone(): [] });
    let mut selectors = json!({});
    let mut themes: Vec<(usize, String, BTreeSet<String>)> = Vec::new();
    for (i, (mode, triggers)) in look.modes.iter().zip(look.triggers()).enumerate().skip(1) {
        if triggers.is_empty() {
            continue;
        }
        let mut doc = json!({ "color": { "$type": "color" } });
        let usual = |path: &str| at(&recipe_dark, path).filter(|_| is_dark(i)).or_else(|| at(&light, path)).cloned().unwrap_or_default();
        if is_dark(i) != dark_first {
            let mut both = Vec::new();
            tokens(&recipe_dark, "", &mut both);
            both.iter().for_each(|(path, _)| put(&mut doc, path, usual(path)));
        }
        let (here, values) = plan.decided(i);
        for path in &here {
            remove(&mut doc, path);
        }
        // What the code only shows in the default theme says nothing about this one.
        for path in decided.difference(&here) {
            put(&mut doc, path, usual(path));
        }
        for (path, value) in values.into_iter().filter(|v| !purposes.contains(v)) {
            put(&mut doc, &format!("{path}.$value"), value);
        }
        for (name, path) in &plan.tokens {
            let (now, base) = (plan.value(name, mode), plan.value(name, &look.modes[0]));
            if let Some(l) = now.filter(|l| Some(l) != base.as_ref() || written.contains(&(i, name.clone()))) {
                put(&mut doc, path, make(name, path, i, l));
            }
        }
        doc = with_words(doc, about.get(&i));
        // A theme that is called `compact` or `more-contrast` is not the mode of Trueline with that name.
        let mut file = format!("tokens/modes/{}.json", mode.name);
        while files.contains_key(&file) {
            file = file.replacen("modes/", "modes/theme-", 1);
        }
        contexts[&mode.name] = json!([{ "$ref": file }]);
        let mut choose = |name: &str, list: Vec<String>| {
            // Dark and light have these selectors anyway, and any other name has an attribute.
            let usual = if matches!(name, "dark" | "light") { format!(".{name}") } else { format!("[data-theme=\"{name}\"]") };
            if list != [usual] {
                selectors[name] = if let [one] = list.as_slice() { json!(one) } else { json!(list) };
            }
        };
        if themes.is_empty() {
            choose(&look.modes[0].name, way_back(look, &triggers, &bounds.parts));
        }
        choose(&mode.name, triggers);
        files.insert(file.clone(), doc);
        themes.push((i, file, here));
    }
    // The guide asks for sentence case, also on buttons, and a class of the app makes capitals of it.
    let found = &look.purposes[0];
    let upper = match (found.capitals.is_some(), found.titles.values().any(|title| title.is_upper)) {
        (true, true) => Some("Buttons and titles"),
        (true, false) => Some("Buttons"),
        (false, true) => Some("Titles"),
        (false, false) => None,
    };
    if let Some(what) = upper.filter(|_| semantic["voice"].is_object()) {
        semantic["voice"]["$extensions"][EXTENSION]["case"] = json!(format!("Write every text in sentence case. {what} in this app get their capitals from a class."));
    }
    files.insert(SEMANTIC.into(), with_words(semantic, about.get(&0)));
    if look.has_colors() {
        describe(&mut files.get_mut(PRIMITIVE).ok_or("the recipe has no ranges")?["primitive"], NOT_THESE);
    }

    // The app has no other modes yet, so they may not change what it has. No class of the app reads a colour that was only
    // found in its code, so for more contrast that one gets stronger.
    let stays = |path: &&String| !path.starts_with("color.") || plan.tokens.values().any(|own| own == *path);
    let others: Vec<String> = files.keys().filter(|f| f.starts_with("tokens/modes/") && themes.iter().all(|(_, t, _)| t != *f)).cloned().collect();
    for file in others {
        for path in decided.iter().filter(stays) {
            remove(files.get_mut(&file).expect("the name comes from this map"), path);
        }
    }

    write_choice(&mut files, look, !themes.is_empty(), contexts, &selectors)?;

    let first = resolver(&files)?.inputs()[0].clone();
    let theme = |name: &str| if themes.is_empty() { first.clone() } else { [("theme".to_string(), name.to_string())].into() };
    let mut all: Themes = vec![(theme(&look.modes[0].name), SEMANTIC.to_string(), decided)];
    all.extend(themes.iter().map(|(i, file, here)| (theme(&look.modes[*i].name), file.clone(), here.clone())));
    // The edge of a main button may change when the page swallows it. A checkbox has nothing else that shows.
    all.iter_mut().filter(|_| !plan.tokens.values().any(|path| path == EDGE)).for_each(|(_, _, decided)| _ = decided.remove(EDGE));
    follow(&mut files, &all)?;
    readable(&mut files, &all)?;
    chosen(&mut files, &all)?;
    marks(&mut files, &all)?;
    for (_, file, _) in all.iter().filter(|(_, _, decided)| decided.contains(MAIN) && !decided.contains(EDGE)) {
        let doc = files.get_mut(file).ok_or("a mode has no file")?;
        // It moved to a step of its own, and no longer goes along with the button.
        if at(doc, &format!("{EDGE}.$value")).and_then(reference).is_some_and(|to| to.starts_with("primitive.")) {
            put(doc, &format!("{EDGE}.$description"), json!("Edge of the main button. Made from the colour of the button, so change both together."));
        }
    }
    write_loaded(&mut files, &all[0].0, &look.loaded)?;
    let named = |n: &&String| !plan.moves(n) && !n.ends_with('*');
    let mut left: Vec<String> = look.own.iter().filter(named).cloned().collect();
    let each: Vec<(usize, Input)> = [0].into_iter().chain(themes.iter().map(|(i, ..)| *i)).zip(all.iter().map(|(input, ..)| input.clone())).collect();
    for (path, words) in plan.exceptions(&files, &each)? {
        let name = plan.tokens.iter().find(|(_, own)| *own == path).map(|(name, _)| name);
        for ((_, file, _), (mode, _)) in all.iter().zip(&each) {
            let doc = files.get_mut(file).ok_or("a mode has no file")?;
            if file == SEMANTIC || at(doc, &format!("{path}.$description")).is_some() {
                // A comment of the app says more about it.
                let note = name.and_then(|name| note_of(name, *mode)).map(|note| format!(" {note}")).unwrap_or_default();
                put(doc, &format!("{path}.$description"), json!(format!("{words}{note}")));
            }
        }
    }
    let purposes = plan.words(&files, &all[0].0)?;
    let shared = shared(look, &plan, &left);
    left.retain(|name| !shared.iter().any(|s| s.left.contains(name)));
    let names = plan.tokens.keys().filter(|n| plan.moves(n)).cloned().collect();
    Ok(Adopted { files, sheets, moved, left, names, purposes, clear, shared })
}

/// What the stylesheets of the app say, taken out of them.
struct Taken {
    sheets: BTreeMap<PathBuf, String>,
    /// Comments beside a variable, by its name and mode.
    notes: BTreeMap<(String, usize), String>,
    moved: BTreeSet<String>,
    written: BTreeSet<(usize, String)>,
    clear: Vec<String>,
    /// What the app says about a whole theme, by mode.
    about: BTreeMap<usize, Vec<String>>,
}

fn take(look: &Look, plan: &Plan) -> Taken {
    let mut sheets = BTreeMap::new();
    let mut notes: BTreeMap<(String, usize), String> = BTreeMap::new();
    let mut moved = BTreeSet::new();
    // What the app writes in a mode of its own, by mode. It stays there, also when the value is the same. So does what a package
    // writes there: its line stays, and on a part of a page with that mode it wins when the tokens say nothing about it.
    let own_name = |name: &str| plan.aliases.get(name).cloned().unwrap_or_else(|| name.to_string());
    let mut written = BTreeSet::new();
    for d in look.sheets.iter().filter(|s| s.origin != Origin::App).flat_map(Sheet::declarations) {
        let modes = look.applies(&d.context);
        if modes.first().is_some_and(|mode| *mode != 0) {
            written.extend(modes.into_iter().map(|mode| (mode, own_name(&d.name))));
        }
    }
    let mut clear = Vec::new();
    let mut about: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let first = look.sheets.iter().take_while(|s| Some(&s.path) != look.sheets.last().map(|main| &main.path)).count();
    for (i, sheet) in look.sheets.iter().enumerate().filter(|(_, s)| s.origin == Origin::App && s.is_last()) {
        // Behind the tokens this line would switch them off too. Only what the main stylesheet starts with comes before them.
        let clears = |d: &Declaration| i >= first && (takes_away(d) || d.name.ends_with('*') && d.value == "initial");
        let modes = |d: &Declaration| look.applies(&[sheet.around.as_slice(), &d.context].concat());
        let taken = styles::take(&sheet.css, |d| clears(d) || plan.moves(&d.name) && !modes(d).is_empty());
        for (block, note) in taken.notes {
            let first = taken.lines.iter().find(|(d, _)| d.context.contains(&block));
            about.entry(first.and_then(|(d, _)| modes(d).first().copied()).unwrap_or(0)).or_default().push(note);
        }
        for (d, note) in taken.lines {
            if clears(&d) {
                clear.push(d.name);
                continue;
            }
            let name = own_name(&d.name);
            let modes = modes(&d);
            if modes[0] != 0 {
                written.extend(modes.iter().map(|m| (*m, name.clone())));
            }
            // A variable and the name that `@theme` has for it can both have one.
            if let Some(note) = note {
                notes.entry((name, modes[0])).and_modify(|n: &mut String| if !n.contains(&note) { *n = format!("{n} {note}") }).or_insert(note);
            }
            moved.insert(d.name);
        }
        sheets.insert(sheet.path.clone(), taken.css);
    }
    for (name, note) in look.three.iter().flat_map(|t| &t.notes) {
        notes.entry((name.clone(), 0)).and_modify(|n| *n = format!("{n} {note}")).or_insert_with(|| note.clone());
    }
    Taken { sheets, notes, moved, written, clear, about }
}

/// The fonts that the variables of the app do not name themselves.
fn write_fonts(semantic: &mut Value, look: &Look, plan: &Plan) {
    // A font can be in a variable that only exists while the app runs. The app keeps that line, and the token has the
    // name of the font as far as the code gives it. If nothing sets the variable, people see what Tailwind has.
    let usual = Theme::parse(&look.tailwind);
    let from_next = &look.purposes[0].fonts;
    let names: BTreeSet<&String> = look.own.iter().chain(from_next.keys()).filter(|n| !plan.moves(n)).collect();
    for (name, slot) in names.into_iter().filter_map(|n| Some((n, plan.slots.get(n)?))).filter(|(_, slot)| slot.kind == "fontFamily") {
        let after = usual.utilities.get(name).and_then(|v| literal(name, v)).and_then(|l| l.value.as_array().cloned()).unwrap_or_default();
        // Tailwind has no `--font-heading`, so there a font from a file is all that the token can stand for.
        let own = from_next.get(name).filter(|font| *font != INHERIT || after.is_empty()).map(|f| json!(f));
        let fonts: Vec<Value> = own.into_iter().chain(after).collect();
        if fonts == [json!(INHERIT)] {
            put(semantic, &format!("{}.$description", slot.path), json!(FROM_FILE));
        }
        if !fonts.is_empty() {
            put(semantic, &format!("{}.$value", slot.path), json!(fonts));
        }
    }
    for (name, font) in look.purposes[0].fonts.iter().filter(|(n, _)| !plan.slots.contains_key(*n)) {
        let mut token = json!({ "$type": "fontFamily", "$value": [font] });
        if font == INHERIT {
            token["$description"] = json!(FROM_FILE);
        }
        if look.place(name) == "none" {
            token["$extensions"] = json!({ EXTENSION: { "tailwind": "none" } });
        }
        put(semantic, &format!("custom.{}", &name[2..]), token);
    }
    // An app that switches Tailwind's names off has its own lists on the page, unless a token has the name again.
    for name in ["--font-sans", "--font-mono"].into_iter().filter(|n| look.three.is_none() && !look.theme.utilities.contains_key(*n)) {
        if let Some((slot, list)) = plan.slots.get(name).zip(usual.utilities.get(name).and_then(|v| literal(name, v))) {
            put(semantic, &format!("{}.$value", slot.path), list.value);
        }
    }
}

/// The themes of the app as a choice in the resolver file.
fn write_choice(files: &mut BTreeMap<String, Value>, look: &Look, has_themes: bool, contexts: Value, selectors: &Value) -> Result<(), String> {
    let doc = files.get_mut(RESOLVER).ok_or("the recipe has no resolver file")?;
    if !has_themes {
        // One theme is not a choice, and the format asks for two or more.
        doc["modifiers"].as_object_mut().and_then(|m| m.shift_remove("theme"));
        if let Some(order) = doc["resolutionOrder"].as_array_mut() {
            order.retain(|r| r["$ref"] != "#/modifiers/theme");
        }
    } else {
        doc["modifiers"]["theme"] = json!({ "contexts": contexts, "default": look.modes[0].name });
        if selectors.as_object().is_some_and(|s| !s.is_empty()) {
            doc["modifiers"]["theme"]["$extensions"] = json!({ EXTENSION: { "selectors": selectors } });
        }
    }
    Ok(())
}

/// Stylesheets of another package, with what the tokens have of them and what only they can say.
fn shared(look: &Look, plan: &Plan, left: &[String]) -> Vec<Shared> {
    let names_in = |s: &Sheet| -> BTreeSet<String> {
        let all = Sheet { part: None, ..s.clone() }.declarations();
        all.into_iter().filter(|d| !look.applies(&d.context).is_empty()).map(|d| d.name).collect()
    };
    let is_other = |s: &&Sheet| s.origin == Origin::Workspace;
    // One that a stylesheet of the app sets as well is the app's own.
    let own: BTreeSet<String> = look.sheets.iter().filter(|s| !is_other(s)).flat_map(|s| s.declarations()).map(|d| d.name).collect();
    let shared = look.sheets.iter().filter(is_other).filter(|s| s.is_last()).map(|s| {
        let all = names_in(s);
        let left = left.iter().filter(|name| all.contains(*name) && !own.contains(*name)).cloned().collect();
        Shared { path: s.path.clone(), moved: all.iter().filter(|name| plan.moves(name)).count(), left }
    });
    shared.filter(|s| s.moved > 0).collect()
}

/// The themes of the app, with the file that each one writes to and the tokens that the app decides in it.
type Themes = Vec<(Input, String, BTreeSet<String>)>;

/// Every variable that some element would get another value of with this theme, with the reason.
pub fn differences(before: &Look, after: &Theme) -> BTreeMap<String, String> {
    let (old, new) = (&before.theme.cascade, &after.cascade);
    let names: BTreeSet<&String> = old.rules.keys().chain(old.theme.keys()).collect();
    names.into_iter().filter_map(|n| Some((n.clone(), cascade::differs(old, new, n)?))).collect()
}
