//! The theme switch, which has to remember the theme the way the app does already.

use crate::app::App;
use crate::app::styles;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use trueline_check::project::is_checked;
use trueline_export::tailwind::triggers;
use trueline_tokens::resolver::Resolver;

/// Light or dark, whichever is not the usual theme, and what turns it on: `.dark`, or `[data-theme="dark"]`.
fn other_theme(resolver: &Resolver) -> Option<(&'static str, Vec<String>)> {
    let other = if resolver.inputs()[0].get("theme")? == "dark" { "light" } else { "dark" };
    let of_page = |t: &String| t.strip_prefix(":root").or_else(|| t.strip_prefix("html")).unwrap_or(t).to_string();
    Some((other, triggers(resolver, "theme", other).iter().map(of_page).collect()))
}

/// The attribute that chooses between light and dark in this project, such as `data-theme`. `None` where a class does.
pub(super) fn attribute(resolver: &Resolver) -> Option<String> {
    let (other, all) = other_theme(resolver)?;
    if all.contains(&format!(".{other}")) {
        return None;
    }
    all.iter().find_map(|t| {
        let (name, value) = t.strip_prefix('[')?.strip_suffix(']')?.split_once('=')?;
        (value.trim_matches(['"', '\'']) == other).then(|| name.to_string())
    })
}

/// Why the theme switch does nothing in this project, and what to change.
pub(super) fn idle_switch(resolver: &Resolver) -> Option<String> {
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
pub(super) const SETS: [(&str, &str); 4] = [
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
pub(super) const KEYS: [&str; 2] = [r#"KEY = "theme""#, r#"localStorage.getItem("theme")"#];

/// What the theme switch takes when the code of this project has something else under `theme`.
pub(super) const OTHER_KEY: &str = "ui-theme";

/// The name under which a project remembers the theme, with the reason when it says one that the switch would not take by itself.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Key {
    pub(super) name: String,
    pub(super) why: Option<&'static str>,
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
pub(super) fn asked(code: &str) -> Vec<(String, u8)> {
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
pub(super) fn theme_key(app: &App, switch: &str) -> Option<Key> {
    let mut files = styles::files(&app.root, &["html", "ts", "tsx", "js", "jsx"]);
    let place = |file: &Path| file.strip_prefix(&app.root).unwrap_or(file).to_path_buf();
    files.retain(|file| file.extension().is_some_and(|e| e == "html") || is_checked(&place(file)));
    key_in(files.iter().filter_map(|file| Some((place(file) == Path::new(switch), fs::read_to_string(file).ok()?))))
}

/// The same for the text of each file, with whether it is the one of the theme switch.
pub(super) fn key_in(texts: impl Iterator<Item = (bool, String)>) -> Option<Key> {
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
