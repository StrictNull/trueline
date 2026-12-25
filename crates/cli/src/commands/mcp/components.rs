//! The tools about components: the list, and one with its contract and an example.

use super::{Answer, text};
use crate::app::App;
use crate::commands::add;
use crate::design::project::Project;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use trueline_contracts::words::suggest;
use trueline_contracts::{Contract, line};

const ADDED: &str = "in the project";
const AVAILABLE: &str = "can be added";
const BARE: &str = "in the project, without a contract";
const DRAFT: &str = "contract only, the component is not written yet";

/// Folder for components. An app on Tailwind 3 has only its own in there.
fn folder(project: &Project) -> Result<&str, String> {
    Ok(&project.settings.react().map_or_else(|| project.settings.target(), Ok)?.components)
}

/// Whether the components of Trueline work here.
fn has_ours(project: &Project) -> bool {
    project.settings.tailwind() >= 4
}

/// What a component is called, and where it stands.
fn components(project: &Project) -> Result<BTreeMap<String, &'static str>, String> {
    let names = |folder: &str, end: &str| -> BTreeSet<String> {
        let files = fs::read_dir(project.root.join(folder)).into_iter().flatten().flatten();
        files.filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(end)?.to_string())).filter(|n| !n.contains('.')).collect()
    };
    let (code, contracts) = (names(folder(project)?, ".tsx"), names("design/contracts", ".yaml"));
    let ours = add::names().into_iter().filter(|_| has_ours(project));
    let mut out: BTreeMap<String, &str> = ours.map(|n| (n.to_string(), AVAILABLE)).collect();
    for name in code.union(&contracts) {
        let state = match (code.contains(name), contracts.contains(name)) {
            (true, true) => ADDED,
            (true, false) => BARE,
            _ => DRAFT,
        };
        out.insert(name.clone(), state);
    }
    Ok(out)
}

fn contract_text(project: &Project, name: &str, state: &str) -> Result<Option<String>, String> {
    match state {
        AVAILABLE => Ok(add::file("contracts", &format!("{name}.yaml")).map(str::to_string)),
        BARE => Ok(None),
        _ => {
            let file = format!("design/contracts/{name}.yaml");
            fs::read_to_string(project.root.join(&file)).map(Some).map_err(|e| format!("{file}: {e}"))
        }
    }
}

pub(super) fn list_components(project: &Project, _: &Map<String, Value>) -> Answer {
    let (mut out, mut list) = (String::new(), Vec::new());
    let all = components(project)?;
    for state in [ADDED, DRAFT, BARE, AVAILABLE] {
        let names: Vec<&String> = all.iter().filter(|(_, s)| **s == state).map(|(n, _)| n).collect();
        if names.is_empty() {
            continue;
        }
        out += &format!("{}{}:\n", state[..1].to_uppercase(), &state[1..]);
        for name in names {
            let contract = contract_text(project, name, state)?.and_then(|t| Contract::parse(&t).ok());
            // The first sentence says what it is. The rest is in `get_component`.
            let about = contract.map(|c| c.summary.split_inclusive(". ").next().unwrap_or_default().trim().to_string()).unwrap_or_default();
            out += &format!("- {name}{}{about}\n", if about.is_empty() { "" } else { ": " });
            list.push(json!({ "name": name, "for": about, "state": state }));
        }
    }
    out += match has_ours(project) {
        true => "\nAdd one with `trueline add <name>`. When none fits, `trueline new <name>` starts your own.",
        false => "\nTrueline has no components for Tailwind 3. Use these, or write what is missing in the same way.",
    };
    Ok((out, json!({ "components": list })))
}

/// The parts a file exports, without types and helpers.
fn exports(code: &str) -> Vec<&str> {
    let starts = ["export function ", "export const "];
    let names = code.lines().filter_map(|l| starts.iter().find_map(|s| l.strip_prefix(s)));
    let mut out: Vec<&str> = names.map(|n| n.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or_default()).collect();
    for list in code.split("export {").skip(1).filter_map(|rest| rest.split('}').next()) {
        out.extend(list.split(',').map(|n| n.rsplit(" as ").next().unwrap_or(n).trim()));
    }
    out.retain(|n| n.starts_with(char::is_uppercase));
    out
}

pub(super) fn get_component(project: &Project, args: &Map<String, Value>) -> Answer {
    let all = components(project)?;
    let name = text(args, "name").trim().to_lowercase().replace(' ', "-");
    let Some((name, &state)) = all.get_key_value(&name) else {
        let names: Vec<&str> = all.keys().map(String::as_str).collect();
        let hint = suggest(&name, &names);
        let own = if has_ours(project) { format!(" To make your own, run `trueline new {name}`.") } else { String::new() };
        return Err(format!("There is no component called `{name}`. {hint}{own}"));
    };
    let app = App::open(&project.root)?;
    let folder = folder(project)?;
    let file = format!("{folder}/{name}.tsx");
    let read = |path: &str| fs::read_to_string(project.root.join(path)).unwrap_or_default();
    let code = match state {
        AVAILABLE => add::file("components", &format!("{name}.tsx")).unwrap_or_default().to_string(),
        _ => read(&file),
    };
    let own = read(&format!("design/examples/{name}.tsx"));
    // A component that came along with another one has none in the project.
    let borrowed = own.is_empty() && !project.lock["components"][name].is_null();
    let example = if state == AVAILABLE || borrowed { add::example(&app, project, name)? } else { Some(own) };
    let mut data = json!({ "name": name, "state": state, "file": file });
    let mut out = format!("{name}: {state}\n");
    if state == AVAILABLE {
        let command = format!("{} add {name}", crate::me());
        out += &format!("add it first: {command}\n");
        data["add"] = json!(command);
    }
    out += &format!("file: {file}\n");
    let names = exports(&code);
    if !names.is_empty() {
        let import = format!("import {{ {} }} from \"{}\";", names.join(", "), app.import("design/examples", &file));
        // Without an alias the path depends on the file that imports it.
        let note = if import.contains("\"../") { "  (from design/examples, so change the path for another folder)" } else { "" };
        out += &format!("{import}{note}\n");
        data["import"] = json!(import);
    }
    if state == BARE {
        out += "It has no contract, so read the file before you use it.\n";
    }
    if let Some(yaml) = contract_text(project, name, state)? {
        let contract = Contract::parse(&yaml).map_err(|problems| {
            let list: Vec<String> = problems.iter().map(|p| format!("line {}: {}", line(&yaml, &p.path), p.message)).collect();
            format!("design/contracts/{name}.yaml has a problem\n  {}", list.join("\n  "))
        })?;
        out += &format!("\nContract:\n{}\n", yaml.trim_end());
        data["contract"] = json!(contract);
    }
    if example.is_none() {
        out += "\nNo example, because Trueline's shows a component that this project has in its own version.\n";
    }
    if let Some(example) = example.filter(|e| !e.is_empty()) {
        let which = if borrowed { format!(", which is not in this project. `trueline add {name}` brings it, with the components that it shows") } else { String::new() };
        out += &format!("\nExample{which}:\n{}\n", example.trim_end());
        data["example"] = json!(example);
    }
    Ok((out, data))
}
