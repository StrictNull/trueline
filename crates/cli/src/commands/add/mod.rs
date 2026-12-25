//! `trueline add`. The files are inside the program, so this works offline.

mod here;
mod library;
#[cfg(test)]
mod tests;
mod theme_switch;

pub use here::{component, example};
pub use library::{contract, file, names, uses};

use self::here::{EXAMPLES, Here, SWITCH};
use self::library::{Own, imports, own_in_example, package, plain, with_needs, with_parts};
use self::theme_switch::idle_switch;
use crate::adopt::joined;
use crate::app::App;
use crate::design::project::{self, New, Project};
use clap::Args;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use trueline_contracts::words::suggest;
use trueline_export::fingerprint;
use trueline_project::settings::BESIDE;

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
