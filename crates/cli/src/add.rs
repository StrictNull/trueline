//! `trueline add`. The files are inside the program, so this works offline.

use crate::adopt::joined;
use crate::app::App;
use crate::new::draft;
use crate::project::{self, New, Project};
use crate::styles;
use crate::taken::dark_classes;
use clap::Args;
use serde_json::{Value, json};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use trueline_check::component::contract_name;
use trueline_check::names::renamed;
use trueline_check::project::is_checked;
use trueline_contracts::Contract;
use trueline_contracts::words::suggest;
use trueline_export::fingerprint;
use trueline_export::tailwind::{DARK_VARIANT, OTHER_DARK, triggers};
use trueline_project::settings::{BESIDE, Target};
use trueline_tokens::names::{css_variable, theme_variable};
use trueline_tokens::resolver::Resolver;

include!(concat!(env!("OUT_DIR"), "/files.rs"));

#[derive(Args)]
pub struct AddArgs {
    /// Names of components, such as `button dialog`
    names: Vec<String>,
    /// Every component there is
    #[arg(long, conflicts_with = "names")]
    all: bool,
    /// Also replace files that were changed in this project
    #[arg(long)]
    overwrite: bool,
    /// Show the components, and add nothing
    #[arg(long)]
    list: bool,
}

pub fn file(kind: &str, name: &str) -> Option<&'static str> {
    let path = format!("{kind}/{name}");
    FILES.iter().find(|(p, _)| *p == path).map(|(_, text)| *text)
}

/// Every component that can be added.
pub fn names() -> Vec<&'static str> {
    FILES.iter().filter_map(|(p, _)| p.strip_prefix("components/")?.strip_suffix(".tsx")).collect()
}

pub fn contract(name: &str) -> Option<Contract> {
    Contract::parse(file("contracts", &format!("{name}.yaml"))?).ok()
}

/// What a file imports.
fn imports(text: &str) -> impl Iterator<Item = &str> + use<'_> {
    text.split(" from \"").skip(1).filter_map(|rest| Some(rest.split_once('"')?.0))
}

/// The other components in the file of a component, or in its example.
pub fn uses(kind: &str, name: &str) -> impl Iterator<Item = &'static str> + use<> {
    imports(file(kind, &format!("{name}.tsx")).unwrap_or_default()).filter_map(|i| i.strip_prefix("@trueline/ui/"))
}

/// The components that a project has in a version of its own, each with the file that shows it.
type Own = BTreeMap<&'static str, String>;

/// Where the version of Trueline is, in the folder for components: `button`, or `trueline/button` beside the project's own. It has
/// this name in the lock file too, where `button` would be the project's own.
fn place(name: &str, own: &Own) -> String {
    if own.contains_key(name) { format!("{BESIDE}/{name}") } else { name.to_string() }
}

/// `trueline/button` is a button.
fn plain(place: &str) -> &str {
    place.rsplit('/').next().unwrap_or(place)
}

/// Those that the example of a component shows and the project has in its own version. Only Trueline's have the options in it.
fn own_in_example(name: &str, own: &Own) -> Vec<&'static str> {
    uses("examples", name).filter(|n| own.contains_key(n)).collect()
}

/// These, and everything that they are made of.
fn with_parts(mut list: Vec<String>, own: &Own) -> Vec<String> {
    let mut at = 0;
    while at < list.len() {
        for part in uses("components", plain(&list[at])).map(|n| place(n, own)) {
            if !list.contains(&part) {
                list.push(part);
            }
        }
        at += 1;
    }
    list
}

/// Everything that comes with these. The example of a field shows five other components, and somebody who only gets the field
/// because a list of choices needs it did not ask for those. So only the examples of what was asked for bring something.
fn with_needs(asked: &[&str], own: &Own) -> Vec<String> {
    let mut out: Vec<String> = asked.iter().map(ToString::to_string).collect();
    for shown in asked.iter().filter(|n| own_in_example(n, own).is_empty()).flat_map(|n| uses("examples", n)) {
        if !out.iter().any(|n| n == shown) {
            out.push(shown.into());
        }
    }
    with_parts(out, own)
}

/// `@base-ui/react/menu` comes from the package `@base-ui/react`.
fn package(import: &str) -> String {
    import.split('/').take(if import.starts_with('@') { 2 } else { 1 }).collect::<Vec<_>>().join("/")
}

/// The variables that have another name in this project than usual: usual name, own name. A colour is in here twice, as
/// `--muted` and as the `--color-muted` that Tailwind reads. `dark:` is in here when the app has one of its own.
fn own_names(project: &Project, resolver: &Resolver) -> Result<BTreeMap<String, String>, String> {
    let tokens = resolver.resolve(&resolver.inputs()[0]).map_err(|p| project::explain(vec![p]))?;
    let mut out = BTreeMap::new();
    for (path, t) in &tokens.tokens {
        let (usual, own) = (css_variable(path, &Value::Null), css_variable(path, &t.extensions));
        if usual != own {
            out.insert(theme_variable(&usual, &t.kind), theme_variable(&own, &t.kind));
            out.insert(usual, own);
        }
    }
    if project.settings.target()?.keep.iter().any(|k| k == DARK_VARIANT) {
        out.insert(DARK.into(), format!("{OTHER_DARK}:"));
    }
    Ok(out)
}

/// Light or dark, whichever is not the usual theme, and what turns it on: `.dark`, or `[data-theme="dark"]`.
fn other_theme(resolver: &Resolver) -> Option<(&'static str, Vec<String>)> {
    let other = if resolver.inputs()[0].get("theme")? == "dark" { "light" } else { "dark" };
    let of_page = |t: &String| t.strip_prefix(":root").or_else(|| t.strip_prefix("html")).unwrap_or(t).to_string();
    Some((other, triggers(resolver, "theme", other).iter().map(of_page).collect()))
}

/// The attribute that chooses between light and dark in this project, such as `data-theme`. `None` where a class does.
fn attribute(resolver: &Resolver) -> Option<String> {
    let (other, all) = other_theme(resolver)?;
    if all.contains(&format!(".{other}")) {
        return None;
    }
    all.iter().find_map(|t| {
        let (name, value) = t.strip_prefix('[')?.strip_suffix(']')?.split_once('=')?;
        (value.trim_matches(['"', '\'']) == other).then(|| name.to_string())
    })
}

/// The file with `cn`, for a component that somebody writes themselves. Nothing when there is one with that name. The lock file gets it too.
pub fn helper(project: &mut Project) -> Result<Option<(String, String)>, String> {
    let path = project.settings.target()?.helper.clone();
    if project.root.join(&path).exists() {
        return Ok(None);
    }
    let output = project.settings.outputs(&project.resolver()?)?.remove(&path).ok_or("the settings name no class helper")?;
    project.lock["generated"][&path] = json!(output.fingerprint());
    Ok(Some((path, output.text(None))))
}

/// What that file imports.
pub const HELPED_BY: [&str; 2] = ["clsx", "tailwind-merge"];

/// Why the theme switch does nothing in this project, and what to change.
fn idle_switch(resolver: &Resolver) -> Option<String> {
    let has = |context: &str| resolver.contexts().iter().any(|(m, all)| m == "theme" && all.iter().any(|c| c == context));
    let Some((other, all)) = other_theme(resolver).filter(|_| has("light") && has("dark")) else {
        return Some(crate::commands(
            "This project has one theme, so theme-switch has nothing to switch between yet. The colours of a dark one go in design/tokens/modes/dark.json, and \
`trueline sync` says how to turn it on.",
        ));
    };
    if all.contains(&format!(".{other}")) || attribute(resolver).is_some() {
        return None;
    }
    let sets = format!("theme-switch sets the class `{other}` on the page");
    Some(match all.iter().find(|t| !t.starts_with('@')) {
        Some(on) => format!("{sets}, and this project turns {other} with `{on}`. Change the class in theme-switch.tsx, or the switch does nothing."),
        None => crate::commands(&format!(
            "{sets}, and this project is only {other} when the system is. Write `.{other}` for it in design/tokens.resolver.json and run \
`trueline sync`, or the switch does nothing. It follows the system too."
        )),
    })
}

/// How the theme switch sets a theme with the classes `dark` and `light`, and how with an attribute.
const SETS: [(&str, &str); 4] = [
    ("const c=document.documentElement.classList,", "const e=document.documentElement,"),
    (r#"c.toggle("dark",d);c.toggle("light",!d)"#, r#"e.setAttribute("data-theme",d?"dark":"light")"#),
    (
        r#"const { classList } = document.documentElement;
  classList.toggle("dark", theme === "dark");
  classList.toggle("light", theme === "light");"#,
        r#"document.documentElement.setAttribute("data-theme", theme);"#,
    ),
    ("!document.documentElement.classList.contains(getTheme())", r#"document.documentElement.getAttribute("data-theme") !== getTheme()"#),
];

/// The places in the theme switch with the name under which it remembers what somebody chose.
const KEYS: [&str; 2] = [r#"KEY = "theme""#, r#"localStorage.getItem("theme")"#];

/// What the theme switch takes when the code of this project has something else under `theme`.
const OTHER_KEY: &str = "ui-theme";

/// The name under which a project remembers the theme, with the reason when it says one that the switch would not take by itself.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    name: String,
    why: Option<&'static str>,
}

/// Whether a name is about the theme itself, such as `shop-theme`, `shopTheme` or `theme-mode`. `dark-theme` is a yes or a no, and
/// `theme-banner-closed` and `editor-theme` are about something else.
fn is_theme(name: &str) -> bool {
    let mut words = vec![String::new()];
    let mut was_small = false;
    for c in name.chars() {
        if !c.is_ascii_alphanumeric() || c.is_ascii_uppercase() && was_small {
            words.push(String::new());
        }
        was_small = c.is_ascii_lowercase();
        words.last_mut().expect("there is one").extend(c.is_ascii_alphanumeric().then(|| c.to_ascii_lowercase()));
    }
    let is_version = |word: &String| word.strip_prefix('v').unwrap_or(word).parse::<u32>().is_ok();
    words.retain(|word| !word.is_empty() && !is_version(word));
    let ends: [&[&str]; 5] = [&["theme"], &["theme", "mode"], &["theme", "preference"], &["color", "mode"], &["color", "scheme"]];
    let of_part = |word: &String| matches!(word.as_str(), "editor" | "monaco" | "code" | "syntax" | "highlight" | "terminal" | "chart" | "charts" | "map" | "diagram");
    let ends = ends.iter().any(|end| words.len() >= end.len() && words[words.len() - end.len()..] == **end && !words[..words.len() - end.len()].last().is_some_and(of_part));
    ends && !words.iter().any(|word| matches!(word.as_str(), "dark" | "light" | "is" | "has" | "use"))
}

/// Code in one line, without spaces and comments, and with one kind of quotes.
fn compact(code: &str) -> String {
    let is_note = |line: &&str| ["//", "*", "/*", "{/*", "<!--"].iter().any(|start| line.trim_start().starts_with(start));
    let lines = code.lines().filter(|line| !is_note(line)).map(|line| line.split(" //").next().unwrap_or(line));
    lines.flat_map(str::chars).filter(|c| !c.is_whitespace()).map(|c| if matches!(c, '\'' | '`') { '"' } else { c }).collect()
}

/// Where a name stands in compact code that asks the storage of the browser for something.
const ASKS: [&str; 6] = ["storageKey={", "storageKey=", "storageKey:", "localStorage.getItem(", "localStorage.setItem(", "localStorage["];

/// A name under which code can remember the theme.
struct Stored {
    key: String,
    /// What has it, such as `KEY` or `KEYS.theme`.
    constant: Option<String>,
    /// How much it says: an element that gives it to its component is first, and what a component does without one comes last.
    rank: u8,
}

/// The constants by which compact code asks the storage for something, each with its rank.
fn asked(code: &str) -> Vec<(String, u8)> {
    let name = |at: usize| -> String { code[at..].chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.')).collect() };
    let of = |start: &&str| code.match_indices(*start).map(|(i, _)| (name(i + start.len()), u8::from(!start.ends_with('{')))).collect::<Vec<_>>();
    ASKS.iter().flat_map(of).filter(|(name, _)| name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')).collect()
}

/// The names in compact code under which it can remember the theme. `elsewhere` are the constants by which other files ask.
fn keys(code: &str, elsewhere: &[(String, u8)]) -> Vec<Stored> {
    let is_stored = ["localStorage", "storageKey"].iter().any(|word| code.contains(word));
    let here = asked(code);
    let rank = |list: &[(String, u8)], fits: &dyn Fn(&str) -> bool| list.iter().filter(|(name, _)| fits(name)).min_by_key(|(_, rank)| *rank).cloned();
    let mut out = Vec::new();
    for (i, _) in code.match_indices('"') {
        let word: String = code[i + 1..].chars().take_while(|c| c.is_ascii_alphanumeric() || "-_.:@/".contains(*c)).collect();
        let Some(after) = code[i + 1 + word.len()..].strip_prefix('"').filter(|_| is_theme(&word)) else { continue };
        let before = &code[..i];
        if let Some(start) = ASKS.iter().find(|start| before.ends_with(**start)) {
            // `storageKey = "ui-theme", ...props` is what a component does when nobody gives it one.
            let rank = match *start {
                "storageKey={" => 0,
                "storageKey=" => if after.starts_with([',', '}', ')']) { 2 } else { 0 },
                _ => 1,
            };
            out.push(Stored { key: word, constant: None, rank });
            continue;
        }
        let Some(name) = before.strip_suffix('=').or_else(|| before.strip_suffix(':')).map(|b| b.strip_suffix(":string").unwrap_or(b)) else { continue };
        let name = name.rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().unwrap_or_default();
        let (start, name) = name.rsplit_once("const").map_or((None, name), |(start, name)| (Some(start), name));
        if name.is_empty() {
            continue;
        }
        // `KEYS.theme` and `const KEYS = { theme: "shop-theme" }`.
        let in_object = |asked: &str| {
            let object = asked.strip_suffix(name).and_then(|object| object.strip_suffix('.')).filter(|_| start.is_none());
            object.is_some_and(|object| [format!("const{object}={{"), format!("enum{object}{{")].iter().any(|start| code.contains(start)))
        };
        let known = rank(&here, &|asked| start.is_some() && asked == name || in_object(asked));
        let known = known.or_else(|| rank(elsewhere, &|asked| start.is_some_and(|start| start.ends_with("export")) && asked == name || in_object(asked)));
        // `KEY` can be the name of anything, so the file has to use it for this.
        let known = known.or_else(|| (name.ends_with("STORAGE_KEY") || is_stored && name.ends_with("KEY")).then(|| (name.to_string(), 1)));
        out.extend(known.map(|(constant, rank)| Stored { key: word, constant: Some(constant), rank }));
    }
    out
}

/// Whether compact code keeps something else than `light` or `dark` under a name: JSON, or a yes and a no.
fn keeps_more(code: &str, Stored { key, constant, .. }: &Stored) -> bool {
    let key = format!("\"{key}\"");
    let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    // Another file can have a constant with the same name for something else.
    let is_other = |name: &&String| code.match_indices(name.as_str()).any(|(i, _)| {
        let value = code[i + name.len()..].trim_start_matches(":string").strip_prefix(['=', ':']);
        value.is_some_and(|value| !value.starts_with(['=', '>']) && !value.starts_with(&key)) && !code[..i].ends_with(is_part)
    });
    let names = [Some(&key), constant.as_ref().filter(|name| !is_other(name))];
    names.into_iter().flatten().flat_map(|name| code.match_indices(name.as_str())).any(|(i, name)| {
        let (before, after) = (&code[..i], &code[i + name.len()..]);
        let is_answer = |text: &str| ["true", "false", "1", "0"].iter().any(|v| text.starts_with(&format!("\"{v}\"")));
        if before.ends_with("localStorage.setItem(") {
            let mut depth = 1;
            let end = after.find(|c| {
                depth += i32::from(c == '(') - i32::from(c == ')');
                depth == 0
            });
            let value = &after[..end.unwrap_or(after.len())];
            return value.contains("JSON.") || value.match_indices('"').any(|(at, _)| is_answer(&value[at..]));
        }
        // `useLocalStorage("theme", …)`, `atomWithStorage("theme", …)` and `persist(…, { name: "theme" })` write JSON.
        let hook = before.strip_suffix('(').unwrap_or_default();
        let hook = if hook.ends_with('>') { &hook[..hook.rfind('<').unwrap_or(0)] } else { hook };
        let is_store = before.ends_with("name:") && code.contains("persist(");
        if hook.ends_with("Storage") || hook.ends_with("StorageState") || is_store {
            return true;
        }
        let Some(before) = ["localStorage.getItem(", "localStorage["].iter().find_map(|start| before.strip_suffix(start)) else { return false };
        let before = before.trim_end_matches("window.").trim_end_matches("globalThis.");
        let is_compared = |text: &str| text.starts_with("==") && is_answer(text.trim_start_matches('='));
        // What it reads can have a name first.
        const STARTS: [&str; 3] = ["const", "let", "var"];
        let to = before.strip_suffix('=').and_then(|b| b.split([';', '{', '}', ')', '=', ',']).next_back()).unwrap_or_default();
        let declared = STARTS.iter().find_map(|word| to.rsplit_once(word)).map(|(_, name)| name);
        let to = declared.unwrap_or(to).split(':').next().unwrap_or_default();
        // Another part of the file can have the same one for something else.
        let is_again = |at: usize| {
            let (start, rest) = (&after[..at], &after[at + to.len()..]);
            let is_set = rest.starts_with('=') && !["==", "=>", "={"].iter().any(|other| rest.starts_with(other));
            let is_new = STARTS.iter().any(|word| start.ends_with(word)) && rest.starts_with(['=', ':']);
            is_new || is_set && !start.ends_with(|c: char| is_part(c) || c == '.')
        };
        let again = after.match_indices(to).map(|(at, _)| at).find(|at| !to.is_empty() && is_again(*at));
        let mut depth = 0;
        let end = after.find(|c| {
            depth += i32::from(c == '{') - i32::from(c == '}');
            depth < 0
        });
        let its = &after[..again.into_iter().chain(end.filter(|_| declared.is_some())).min().unwrap_or(after.len())];
        let after_it = |start: &str| -> Vec<&str> {
            let all = its.match_indices(to).filter(|(at, _)| !to.is_empty() && its[..*at].ends_with(start) && !its[..*at].ends_with(is_part));
            all.map(|(at, _)| &its[at + to.len()..]).filter(|rest| !rest.starts_with(is_part)).collect()
        };
        before.ends_with("JSON.parse(") || is_compared(after.trim_start_matches([')', ']'])) || !after_it("JSON.parse(").is_empty() || after_it("").into_iter().any(is_compared)
    })
}

/// The name under which the code of this project remembers the theme. The theme switch says one as well, and that only counts when
/// nothing else does.
fn theme_key(app: &App, switch: &str) -> Option<Key> {
    let mut files = styles::files(&app.root, &["html", "ts", "tsx", "js", "jsx"]);
    let place = |file: &Path| file.strip_prefix(&app.root).unwrap_or(file).to_path_buf();
    files.retain(|file| file.extension().is_some_and(|e| e == "html") || is_checked(&place(file)));
    key_in(files.iter().filter_map(|file| Some((place(file) == Path::new(switch), fs::read_to_string(file).ok()?))))
}

/// The same for the text of each file, with whether it is the one of the theme switch.
fn key_in(texts: impl Iterator<Item = (bool, String)>) -> Option<Key> {
    let is_stored = |text: &str| ["torage", "STORAGE_KEY", "persist("].iter().any(|word| text.contains(word));
    let (stored, others): (Vec<_>, Vec<_>) = texts.partition(|(_, text)| is_stored(text));
    let (ours, codes): (Vec<_>, Vec<_>) = stored.into_iter().map(|(is_ours, text)| (is_ours, compact(&text))).partition(|(is_ours, _)| *is_ours);
    let is_free = |key: &Stored| !codes.iter().any(|(_, code)| keeps_more(code, key));
    // A file with nothing but names has no word for the storage in it.
    let asked: Vec<(String, u8)> = codes.iter().flat_map(|(_, code)| asked(code)).collect();
    let heads: BTreeSet<&str> = asked.iter().filter_map(|(name, _)| name.split('.').next()).collect();
    let has_names = |text: &str| heads.iter().any(|name| ["const", "enum"].iter().any(|word| text.contains(&format!("{word} {name}"))));
    let names: Vec<String> = others.iter().filter(|(_, text)| has_names(text)).map(|(_, text)| compact(text)).collect();
    let found = codes.iter().map(|(_, code)| code).chain(&names).flat_map(|code| keys(code, &asked)).filter(is_free).min_by_key(|key| key.rank);
    if let Some(Stored { key: name, .. }) = found {
        return Some(Key { name, why: Some("as your own code does") });
    }
    if !is_free(&Stored { key: "theme".into(), constant: None, rank: 1 }) {
        return Some(Key { name: OTHER_KEY.into(), why: Some("because your code has something else under `theme`") });
    }
    ours.iter().flat_map(|(_, code)| keys(code, &[])).next().map(|key| Key { name: key.key, why: None })
}

const DARK: &str = "dark:";
const SWITCH: &str = "theme-switch";
const CONTRACTS: &str = "design/contracts";
const EXAMPLES: &str = "design/examples";

/// Classes and variables with the names of this project. `bg-muted` is a class, and `bg-muted-foreground` is another one.
fn with_names(text: &str, names: &BTreeMap<String, String>) -> String {
    let in_name = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    let own = |word: &str| -> Option<String> {
        if let Some(name) = word.strip_prefix("--") {
            // `--text-label-md--line-height` belongs to `--text-label-md`.
            let end = name.find("--").map_or(word.len(), |i| i + 2);
            return Some(format!("{}{}", names.get(&word[..end])?, &word[end..]));
        }
        match word.strip_prefix('-') {
            Some(class) => renamed(class, names).map(|c| format!("-{c}")),
            None => renamed(word, names),
        }
    };
    let mut text = text.to_string();
    if let Some(own) = names.get(DARK) {
        let places: Vec<usize> = dark_classes(&text).collect();
        places.into_iter().rev().for_each(|i| text.replace_range(i..i + DARK.len(), own));
    }
    let mut out = String::with_capacity(text.len());
    for part in text.split_inclusive(|c| !in_name(c)) {
        let word = part.trim_end_matches(|c| !in_name(c));
        match own(word).filter(|_| !names.is_empty()) {
            Some(name) => out += &format!("{name}{}", &part[word.len()..]),
            None => out += part,
        }
    }
    out
}

/// The file that an import of a component leads to. Some projects have `button/index.tsx`, and some computers take `Button.tsx` for
/// `button.tsx`.
pub fn code(root: &Path, folder: &str, name: &str) -> Option<String> {
    let find = |folder: &str, names: &[String]| {
        let all: Vec<String> = fs::read_dir(root.join(folder)).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        let named = |name: &String| all.iter().filter(|f| f.eq_ignore_ascii_case(name)).max_by_key(|f| *f == name);
        names.iter().find_map(named).map(|f| format!("{folder}/{f}"))
    };
    let files = |name: &str| ["tsx", "jsx", "ts", "js"].map(|end| format!("{name}.{end}"));
    find(folder, &files(name)).or_else(|| find(&find(folder, &[name.to_string()])?, &files("index")))
}

/// The file in a project that a contract is about. Many teams write `ProductCard.tsx` for `product-card`.
pub fn component(root: &Path, folder: &str, name: &str) -> Option<String> {
    let list = |folder: &str| -> Vec<String> {
        let mut all: Vec<_> = fs::read_dir(root.join(folder)).into_iter().flatten().flatten().map(|e| format!("{folder}/{}", e.file_name().to_string_lossy())).collect();
        all.sort();
        all
    };
    // `ProductCard.stories.tsx` and `ProductCard.test.tsx` only show it.
    let is_plain = |file: &str| file.rsplit('/').next().is_some_and(|name| name.matches('.').count() == 1);
    let is_it = |file: &String| (file.ends_with(".tsx") || file.ends_with(".jsx")) && is_plain(file) && contract_name(file) == name;
    code(root, folder, name).or_else(|| {
        let own = list(folder).into_iter().filter(|f| !f.ends_with(&format!("/{BESIDE}")));
        own.flat_map(|f| if root.join(&f).is_dir() { list(&f) } else { vec![f] }).find(is_it)
    })
}

/// A project that gets components.
struct Here<'a> {
    app: &'a App,
    project: &'a Project,
    target: &'a Target,
    names: BTreeMap<String, String>,
    /// What sets the theme, where that is no class.
    attribute: Option<String>,
    /// The name under which the project remembers the theme. Only the theme switch asks for it.
    key: OnceCell<Option<Key>>,
    own: Own,
}

impl<'a> Here<'a> {
    /// `replaced` are the ones for which the project gives up its own version.
    fn new(app: &'a App, project: &'a Project, replaced: &[&str]) -> Result<Self, String> {
        let resolver = project.resolver()?;
        let (names, attribute) = (own_names(project, &resolver)?, attribute(&resolver));
        let mut here = Self { app, project, target: project.settings.target()?, names, attribute, key: OnceCell::new(), own: Own::new() };
        let mut left = self::names();
        left.retain(|n| !replaced.contains(n));
        // A component comes after its parts, because where those are decides what its file says.
        while let Some(at) = left.iter().position(|n| uses("components", n).all(|part| !left.contains(&part))) {
            let name = left.remove(at);
            if let Some(file) = here.own_file(name) {
                here.own.insert(name, file);
            }
        }
        Ok(here)
    }

    /// Another name than the usual one under which the project remembers the theme.
    fn key(&self) -> Option<&Key> {
        self.key.get_or_init(|| theme_key(self.app, &self.component(SWITCH))).as_ref().filter(|key| key.name != "theme")
    }

    /// The file with the name of a component that somebody else wrote. A contract without a component is about one in another folder.
    fn own_file(&self, name: &str) -> Option<String> {
        let contract = format!("{CONTRACTS}/{name}.yaml");
        let file = code(&self.project.root, &self.target.components, name).or_else(|| self.now(&contract).map(|_| contract))?;
        let known = self.project.lock["components"][name]["files"][&file].is_string();
        let is_ours = || self.files(name).get(&file).is_some_and(|text| self.now(&file) == Some(fingerprint(text)));
        (!known && !is_ours()).then_some(file)
    }

    /// The fingerprint of a file of the project. A draft that `trueline new` wrote says nothing yet, so it is as good as none.
    fn now(&self, path: &str) -> Option<String> {
        let now = fingerprint(&project::text_of(&self.project.root.join(path))?);
        let name = path.strip_prefix(CONTRACTS).and_then(|file| file.strip_prefix('/')?.strip_suffix(".yaml"));
        name.is_none_or(|name| now != fingerprint(&draft(name))).then_some(now)
    }

    /// The file of a component from its place, such as `trueline/button`. One that is there as `Button.tsx` keeps that name.
    fn component(&self, place: &str) -> String {
        let file = format!("{}/{place}.tsx", self.target.components);
        code(&self.project.root, &self.target.components, place).filter(|now| now.eq_ignore_ascii_case(&file)).unwrap_or(file)
    }

    /// The files of one component in this project: path, text. Beside the project's own there is only the component, because a contract
    /// or an example with this name would be about the other one.
    fn files(&self, place: &str) -> BTreeMap<String, String> {
        let name = plain(place);
        let is_beside = place != name;
        let local = |kind: &str, end: &str, path: String| {
            let (text, folder) = (file(kind, &format!("{name}.{end}"))?, path.rsplit_once('/')?.0);
            let mut out = with_names(text, &self.names).replace("\"@trueline/cn\"", &format!("\"{}\"", self.app.import(folder, &self.target.helper)));
            for import in imports(text).filter_map(|i| i.strip_prefix("@trueline/ui/")) {
                let to = self.app.import(folder, &self.component(&self::place(import, &self.own)));
                out = out.replace(&format!("\"@trueline/ui/{import}\""), &format!("\"{to}\""));
            }
            if let Some(attribute) = &self.attribute {
                out = SETS.iter().fold(out, |text, (class, own)| text.replace(class, &own.replace("data-theme", attribute)));
            }
            if let Some(key) = self.key().filter(|_| name == SWITCH && kind == "components") {
                out = KEYS.iter().fold(out, |text, place| text.replace(place, &place.replace("theme", &key.name)));
            }
            Some((path, out))
        };
        let mut out: BTreeMap<String, String> = local("components", "tsx", self.component(place)).into_iter().collect();
        if is_beside {
            let why = format!("// Only for the components from Trueline, because this project has its own {name}.\n");
            out.values_mut().for_each(|text| text.insert_str(0, &why));
            return out;
        }
        out.extend(local("contracts", "yaml", format!("{CONTRACTS}/{name}.yaml")));
        if own_in_example(name, &self.own).is_empty() {
            out.extend(local("examples", "tsx", format!("{EXAMPLES}/{name}.tsx")));
        }
        out
    }

    /// The files of a component that the project wrote or changed itself.
    fn theirs(&self, place: &str) -> Vec<String> {
        let (known, own) = (&self.project.lock["components"][place]["files"], self.own.get(place));
        let is_theirs = |path: &str, text: &str| self.now(path).is_some_and(|now| now != fingerprint(text) && known[path] != now.as_str());
        // `Button.tsx` can be read as `button.tsx` too, and is still one file.
        let is_other = |path: &str| own.is_none_or(|own| !own.eq_ignore_ascii_case(path));
        let changed = self.files(place).into_iter().filter(|(path, text)| is_other(path) && is_theirs(path, text)).map(|(path, _)| path);
        let mut all: Vec<String> = changed.chain(own.cloned()).collect();
        all.sort();
        all
    }
}

/// The example of a component as it would be in this project. Nothing when it shows one that the project has in its own version.
pub fn example(app: &App, project: &Project, name: &str) -> Result<Option<String>, String> {
    Ok(Here::new(app, project, &[])?.files(name).remove(&format!("{EXAMPLES}/{name}.tsx")))
}

pub fn run(args: &AddArgs) -> Result<bool, String> {
    let known = names();
    let mut project = Project::open(Path::new("."))?;
    project.settings.target()?;
    if args.list {
        for name in &known {
            let mark = if project.lock["components"][*name].is_null() { "" } else { " (added)" };
            let about = contract(name).map(|c| c.summary).unwrap_or_default();
            println!("{:<16} {about}{mark}", name);
        }
        return Ok(true);
    }
    if args.names.is_empty() && !args.all {
        return Err("name one or more components, such as `trueline add button`. `trueline add --list` shows them all".into());
    }
    if let Some(name) = args.names.iter().find(|n| !known.contains(&n.as_str())) {
        return Err(format!("there is no component called `{name}`. {} To make your own, run `trueline new {name}`", suggest(name, &known)));
    }
    let mut asked: Vec<&str> = if args.all { known.clone() } else { args.names.iter().map(String::as_str).collect() };
    let folder = project.settings.target()?.components.clone();

    // The components take `cn` from this file, so one that somebody else wrote has no place for them.
    let helper = project.settings.target()?.helper.clone();
    let output = project.settings.outputs(&project.resolver()?)?.remove(&helper).ok_or("the settings name no class helper")?;
    let idle = idle_switch(&project.resolver()?);
    project::free(&project.root, &BTreeMap::from([(helper.clone(), output.clone())]), &project.lock).map_err(project::unwritten)?;
    let app = App::open(&project.root)?;
    let here = Here::new(&app, &project, if args.overwrite { &asked } else { &[] })?;
    let has: BTreeSet<&str> = known.iter().copied().filter(|n| project.root.join(here.component(n)).is_file()).collect();
    let mut yours = Vec::new();
    asked.retain(|name| {
        let theirs = if args.overwrite { Vec::new() } else { here.theirs(name) };
        if !theirs.is_empty() {
            yours.push(format!("{name} ({})", theirs.join(", ")));
        }
        theirs.is_empty()
    });
    let wanted = with_needs(&asked, &here.own);
    let (mut added, mut updated, mut same, mut beside) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut packages, mut without, mut lone) = (BTreeSet::new(), Vec::new(), Vec::new());
    let (mut new, mut lock) = (New::new(), Vec::new());
    for place in &wanted {
        let name = plain(place);
        let (is_beside, is_asked) = (place != name, asked.contains(&place.as_str()));
        let mut files = here.files(place);
        // An example that shows something that is not there would be broken.
        let with_example = uses("examples", name).all(|n| wanted.iter().any(|w| w == n) || has.contains(n));
        files.retain(|path, _| with_example || !path.starts_with(EXAMPLES));
        let theirs = if is_asked { Vec::new() } else { here.theirs(place) };
        // One that the project wrote or changed knows best what it needs.
        let has_example = files.keys().any(|path| path.starts_with(EXAMPLES));
        for kind in ["components", "examples"].into_iter().filter(|k| theirs.is_empty() && (*k == "components" || has_example)) {
            let text = file(kind, &format!("{name}.tsx")).unwrap_or_default();
            packages.extend(imports(text).filter(|i| !i.starts_with("@trueline/")).map(package));
        }
        // One that only comes along is left alone when it is here. Nobody can ask for one beside, so that one is brought up to date.
        if !is_asked && here.now(&here.component(place)).is_some() && !(is_beside && theirs.is_empty()) {
            continue;
        }
        if !theirs.is_empty() {
            yours.push(format!("{name} ({})", theirs.join(", ")));
            continue;
        }
        let is_new = files.keys().all(|path| here.now(path).is_none());
        // A file that only has another layout stays as the project's formatter left it.
        let old: Vec<&String> = files.iter().filter(|(path, text)| here.now(path) != Some(fingerprint(text))).map(|(path, _)| path).collect();
        match (old.is_empty(), is_beside, is_new) {
            (true, true, _) => {}
            (true, false, _) => same.push(place.clone()),
            (false, true, true) => beside.push(place.clone()),
            (false, false, true) => added.push(place.clone()),
            (false, _, false) => updated.push(place.clone()),
        }
        if !is_beside && !old.is_empty() {
            match (own_in_example(name, &here.own).is_empty(), with_example) {
                (false, _) => lone.push(name),
                (true, false) => without.push(name),
                _ => {}
            }
        }
        new.extend(old.into_iter().map(|path| (path.clone(), files[path].clone())));
        let prints: BTreeMap<&String, String> = files.iter().map(|(path, text)| (path, fingerprint(text))).collect();
        lock.push((place.clone(), json!({ "version": env!("CARGO_PKG_VERSION"), "files": prints })));
    }
    let key = here.key().filter(|_| wanted.iter().any(|n| n == SWITCH)).cloned();
    let own = here.own;
    for (place, files) in lock {
        project.lock["components"][place] = files;
    }
    if let Some(all) = project.lock["components"].as_object_mut() {
        all.sort_keys();
    }
    if !(added.is_empty() && updated.is_empty() && same.is_empty()) {
        packages.extend(HELPED_BY.map(String::from));
        // One that an older version wrote can lack what a component imports.
        let now = project::text_of(&project.root.join(&helper)).map(|text| json!(fingerprint(&text)));
        if now.is_none_or(|now| now == project.lock["generated"][&helper] && now != json!(output.fingerprint())) {
            new.insert(helper.clone(), output.text(None));
            project.lock["generated"][&helper] = json!(output.fingerprint());
        }
    }
    project.write(&new)?;

    for (title, list) in [("Added", &added), ("Updated", &updated), ("Already here", &same)] {
        if !list.is_empty() {
            println!("{title}: {}", list.join(", "));
        }
    }
    if !added.is_empty() || !updated.is_empty() {
        println!("Components are in {folder}, contracts and examples in design.");
        let written: Vec<&str> = new.keys().map(String::as_str).collect();
        app.layout(&written).into_iter().for_each(|line| println!("{line}"));
    }
    if !beside.is_empty() {
        println!("{}", said_beside(&folder, &beside, &wanted, &own));
    }
    if !lone.is_empty() {
        println!("{}", said_lone(&lone, &own));
    }
    if !without.is_empty() {
        let (list, names) = (without.join(", "), without.join(" "));
        println!("{}", crate::commands(&format!("Came along without an example: {list}. `trueline add {names}` brings it, with the components that it shows.")));
    }
    if added.iter().chain(&updated).any(|n| n == SWITCH) {
        let said = key.iter().filter_map(|key| Some(format!("theme-switch keeps the choice of a visitor as `{}`, {}.", key.name, key.why?)));
        said.for_each(|line| println!("{line}"));
        idle.iter().for_each(|why| println!("\n{why}"));
    }
    if added.iter().chain(&updated).any(|n| n == "field")
        && let Some((name, control)) = CONTROLS.iter().find(|(name, _)| own.contains_key(name))
    {
        println!("\nYour own {name} gets the label, the description and the error of a field like this:\n  <FieldControl render={{{control}}} />");
    }
    if added.iter().any(|n| n == "field") {
        println!("\nPut `Form` from `@base-ui/react/form` around the fields. In a plain `<form>` the browser shows its own message, and FieldError stays empty.");
    }
    if !yours.is_empty() {
        println!("\nNot added, because this project has its own version:");
        yours.iter().for_each(|y| println!("  {y}"));
        println!("Use --overwrite to replace your version. Commit it first, so you can compare.");
    }
    if let Some(command) = app.install(packages) {
        println!("\nInstall what they need:\n  {command}");
    }
    Ok(yours.is_empty())
}

/// Controls that know a field of Trueline when they come from Trueline too, and how to put another one in it.
const CONTROLS: [(&str, &str); 2] = [("input", "<Input type=\"email\" />"), ("textarea", "<Textarea />")];

/// What to say about parts beside those of the project, and about who needs them.
fn said_beside(folder: &str, beside: &[String], wanted: &[String], own: &Own) -> String {
    let names: Vec<&str> = beside.iter().map(|place| plain(place)).collect();
    let needs = |n: &&String| plain(n) == n.as_str() && with_parts(vec![(*n).clone()], own).iter().any(|part| beside.contains(part));
    let who: Vec<&str> = wanted.iter().filter(needs).map(String::as_str).collect();
    let who = match who.as_slice() {
        [one] => format!("{one} needs"),
        [_, _] | [_, _, _] => format!("{} need", joined(&who)),
        _ => "the new components need".into(),
    };
    let files = if let [one] = beside { format!(": {folder}/{one}.tsx") } else { format!(", in {folder}/{BESIDE}") };
    format!("Beside your own {}{files}, because {who} options that yours may not have. Your pages keep using yours.", joined(&names))
}

/// Why some components have no example.
fn said_lone(names: &[&str], own: &Own) -> String {
    let shown: BTreeSet<&str> = names.iter().flat_map(|n| own_in_example(n, own)).collect();
    let shown = joined(&shown.into_iter().collect::<Vec<_>>());
    let (start, end) = match names {
        [one] => (format!("The example of {one} is"), "it shows"),
        _ => (format!("The examples of {} are", joined(names)), "they show"),
    };
    format!("{start} left out, because {end} Trueline's {shown}, and this project has its own.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_get_the_names_of_the_project() {
        let names = [
            ("--color-muted", "--color-ui-muted"), ("--muted", "--ui-muted"), ("--radius-card", "--radius-ui-card"), ("--text-label-md", "--text-ui-label-md"),
            ("--spacing-gutter", "--spacing-ui-gutter"), ("--shadow-raised", "--shadow-ui-raised"), ("--transition-control", "--transition-ui-control"),
        ];
        let names = names.map(|(a, b)| (a.to_string(), b.to_string())).into();
        let both = |text: &str, want: &str| assert_eq!(with_names(text, &names), want);
        both(r#"cn("bg-muted text-muted-foreground hover:bg-muted/50 dark:border-s-muted!", muted) // bg-muted."#,
            r#"cn("bg-ui-muted text-muted-foreground hover:bg-ui-muted/50 dark:border-s-ui-muted!", muted) // bg-ui-muted."#);
        both("rounded-t-card text-label-md -mt-gutter shadow-raised transition-control", "rounded-t-ui-card text-ui-label-md -mt-ui-gutter shadow-ui-raised transition-ui-control");
        both("h-[var(--text-label-md--line-height)] bg-(--muted) --muted-foreground", "h-[var(--text-ui-label-md--line-height)] bg-(--ui-muted) --muted-foreground");
        let dark = BTreeMap::from([(DARK.to_string(), "ui-dark:".to_string())]);
        assert_eq!(with_names(r#"{ dark: Moon } "hidden dark:block md:dark:hover:p-2""#, &dark), r#"{ dark: Moon } "hidden ui-dark:block md:ui-dark:hover:p-2""#);
    }

    #[test]
    fn the_theme_switch_sets_what_the_project_reads() {
        let of = |doc: &Value| {
            let project = Resolver::new(doc, |_| Err(String::new())).unwrap();
            (attribute(&project), idle_switch(&project))
        };
        let with = |default: &str, selectors: Value| {
            let theme = json!({ "contexts": { "light": [], "dark": [] }, "default": default, "$extensions": { "dev.trueline": { "selectors": selectors } } });
            of(&json!({ "version": "2025.10", "modifiers": { "theme": theme }, "resolutionOrder": [{ "$ref": "#/modifiers/theme" }] }))
        };
        let system = "@media (prefers-color-scheme: dark) { :root:not([data-theme=\"light\"]) }";
        for (default, selectors, want) in [
            ("light", json!({}), None),
            ("light", json!({ "dark": ":root.dark" }), None),
            ("light", json!({ "dark": [".dark", "[data-theme=\"dark\"]"] }), None),
            ("light", json!({ "dark": ":root[data-theme=\"dark\"]" }), Some("data-theme")),
            ("light", json!({ "dark": [system, "[data-theme=\"dark\"]"] }), Some("data-theme")),
            ("dark", json!({ "dark": "[data-mode='dark']", "light": "[data-mode='light']" }), Some("data-mode")),
        ] {
            assert_eq!(with(default, selectors.clone()), (want.map(str::to_string), None), "{selectors}");
        }
        for (default, selectors, want) in [
            ("light", json!({ "dark": ".theme-dark" }), "the class `dark` on the page, and this project turns dark with `.theme-dark`. Change the class"),
            ("light", json!({ "dark": [system, "[data-theme=\"night\"]"] }), "this project turns dark with `[data-theme=\"night\"]`. Change the class"),
            ("light", json!({ "dark": "@media (prefers-color-scheme: dark)" }), "only dark when the system is. Write `.dark` for it"),
            ("dark", json!({ "light": ".day" }), "the class `light` on the page, and this project turns light with `.day`. Change the class"),
        ] {
            let (attribute, why) = with(default, selectors);
            assert!(attribute.is_none() && why.is_some_and(|why| why.contains(want)), "{want}");
        }
        assert!(of(&json!({ "version": "2025.10", "sets": {}, "resolutionOrder": [] })).1.is_some_and(|why| why.contains("has one theme")));
        let code = file("components", "theme-switch.tsx").unwrap();
        assert!(SETS.iter().map(|(class, _)| *class).chain(KEYS).all(|text| code.contains(text)), "the theme switch says this in another way now");
    }

    #[test]
    fn the_name_under_which_a_project_remembers_the_theme() {
        let key = |files: &[&str]| key_in(files.iter().map(|text| (false, text.to_string()))).map(|key| (key.name, key.why.unwrap_or_default()));
        let own = |name: &str| Some((name.to_string(), "as your own code does"));
        // What an element gives to its provider wins from what that has without it.
        let provider = "export function ThemeProvider({ children, storageKey = 'garden-ui-theme', ...props }) {\n  const [theme] = useState(() => localStorage.getItem(storageKey) || 'system');\n  return children;\n}";
        let given = |attributes: &str| format!("export const Root = () => <ThemeProvider defaultTheme=\"dark\" {attributes}><main /></ThemeProvider>;");
        for attributes in ["storageKey=\"shop-theme\"", "storageKey=\"shop-theme\" enableSystem", "storageKey={'shop-theme'}", "storageKey={NAME}"] {
            let root = format!("const NAME = 'shop-theme';\n{}", given(attributes));
            assert_eq!((key(&[provider, &root]), key(&[&root])), (own("shop-theme"), own("shop-theme")), "{attributes}");
        }
        assert_eq!(key(&[provider, &given("")]), own("garden-ui-theme"));
        // Whatever the constant is called, and wherever it is.
        let read = |name: &str| format!("import {{ names }} from './names';\nexport const read = () => localStorage.getItem({name});");
        for (names, name) in [
            ("export const themeKey = 'shop-theme';", "themeKey"), ("export const themeName: string = \"shop-theme\";", "themeName"),
            ("export const KEYS = { cart: 'shop-cart', theme: 'shop-theme' };", "KEYS.theme"), ("export const NAMES = {\n  theme: 'shop-theme',\n} as const;", "NAMES.theme"), ("export enum Names {\n  Theme = 'shop-theme',\n}", "Names.Theme"),
        ] {
            assert_eq!((key(&[&format!("{names}\n{}", read(name))]), key(&[&read(name), names])), (own("shop-theme"), own("shop-theme")), "{names}");
        }
        assert_eq!(key(&["export const read = (name: string) => localStorage.getItem(name);", "const name = 'color-scheme';\nuseQuery(name);"]), None, "another file has that name for something else");
        // A code editor has a theme of its own.
        let editor = "export const look = localStorage.getItem('editor-theme') ?? 'monokai';";
        assert_eq!((key(&[editor]), key(&[editor, "localStorage.setItem('shop-theme', mode);"])), (None, own("shop-theme")));
        // Two parts of a file can read something into the same name, and only what follows the first one is about the theme.
        let (theme, todos) = ("localStorage.getItem('theme')", "localStorage.getItem('todos')");
        for code in [
            format!("useEffect(() => {{ const saved = {theme}; setDark(saved === 'dark'); }}, []);\nuseEffect(() => {{ const saved = {todos}; if (saved) setTodos(JSON.parse(saved)); }}, []);"),
            format!("(function(){{var t={theme};if(t==='dark')a()}})();(function(){{var t={todos};if(t==='1')b()}})()"), format!("var t={theme},e=t==='dark';t={todos},t==='1'&&b()"),
            format!("export const read = () => {{ const raw = {theme}; return raw; }};\nexport const parse = (raw: string) => JSON.parse(raw);"),
        ] {
            assert_eq!(key(&[&code]), own("theme"), "{code}");
        }
        for code in [
            format!("let saved: string | null = null;\ntry {{ saved = {theme}; }} catch {{}}\nexport const isDark = saved === 'true';"), format!("const saved = {theme}\nif (!saved) {{ start() }}\nexport const all = JSON.parse(saved)"),
            format!("var a=1,t={theme};if(t==='1')b()"),
        ] {
            assert_eq!(key(&[&code]), Some((OTHER_KEY.into(), "because your code has something else under `theme`")), "{code}");
        }
    }

    #[test]
    fn what_a_component_needs() {
        assert!(names().contains(&"button"));
        assert_eq!(package("@base-ui/react/use-render"), "@base-ui/react");
        assert_eq!(package("lucide-react"), "lucide-react");
        assert!(uses("examples", "dialog").any(|n| n == "field") && uses("components", "dialog").all(|n| n != "field"));
        let none = Own::new();
        assert_eq!(with_needs(&["radio-group"], &none), ["radio-group", "field"]);
        assert_eq!(with_needs(&["alert-dialog"], &none), ["alert-dialog", "button"]);
        assert_eq!(with_needs(&names(), &none), names());
        // What the project has itself comes beside, with the parts of that. An example that would show it brings nothing.
        let own = Own::from([("button", String::new()), ("dialog", String::new())]);
        assert_eq!(with_needs(&["sidebar"], &own), ["sidebar", "avatar", "trueline/button", "sheet", "tooltip", "trueline/dialog"]);
        assert_eq!(with_needs(&["sheet"], &own), ["sheet", "trueline/button", "trueline/dialog"]);
        assert!(uses("examples", "sheet").any(|n| n == "field"));
        for name in names() {
            let text = file("components", &format!("{name}.tsx")).unwrap();
            assert!(["components", "examples"].iter().all(|k| uses(k, name).all(|n| names().contains(&n))), "{name} imports a component that is not there");
            assert!(!text.contains("from '"), "{name} uses single quotes, which `add` does not read");
            let example = file("examples", &format!("{name}.tsx")).unwrap_or_default();
            assert!(![text, example].iter().any(|text| text.contains("font-heading")), "{name} sets the font of a title, and its text style does that");
        }
    }
}
