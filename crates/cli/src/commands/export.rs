//! `trueline export` and `trueline contracts`

use crate::design::project::{self, New, Output, Project};
use crate::count;
use crate::commands::add;
use clap::Args;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use trueline_contracts::Contract;
use trueline_contracts::words::suggest;
use trueline_project::settings::formats;

#[derive(Args)]
pub struct ExportArgs {
    /// Name of a format, such as `tailwind` or `css`
    #[arg(required_unless_present = "list")]
    format: Option<String>,
    /// Folder to write to. Prints to the screen when left out
    #[arg(long)]
    out: Option<PathBuf>,
    /// Show the formats
    #[arg(long)]
    list: bool,
}

pub fn export(args: &ExportArgs) -> Result<bool, String> {
    if args.list {
        formats().for_each(|f| println!("{:<12} {}", f.name, f.title));
        return Ok(true);
    }
    let name = args.format.as_deref().unwrap_or_default();
    let names: Vec<&str> = formats().map(|f| f.name).collect();
    let format = formats().find(|f| f.name == name).ok_or_else(|| format!("there is no format called `{name}`. {}", suggest(name, &names)))?;
    let project = Project::open(Path::new("."))?;
    let mut files = (format.run)(&project.resolver()?).map_err(project::explain)?;
    for file in &mut files {
        file.text = file.text.replacen("run `trueline sync` instead", "run `trueline export` again instead", 1);
    }
    match &args.out {
        Some(folder) => {
            let files: New = files.into_iter().map(|f| (f.path, f.text)).collect();
            let is_theirs = |(path, text): &(&String, &String)| {
                project::text_of(&folder.join(path)).is_some_and(|now| Output::File((*text).clone()).is_theirs(&now))
            };
            if let Some((path, _)) = files.iter().find(is_theirs) {
                return Err(project::unwritten(project::exists(&project::shown(&folder.join(path)))));
            }
            project::write_all(folder, &files)?;
            files.keys().for_each(|path| println!("{}", folder.join(path).display()));
            println!("\n{} written for {}.", count(files.len(), "file"), format.title);
        }
        None => {
            for file in &files {
                if files.len() > 1 {
                    println!("==> {} <==", file.path);
                }
                println!("{}", file.text);
            }
        }
    }
    Ok(true)
}

#[derive(Args)]
pub struct ContractsArgs {
    /// One component. All of them when left out
    name: Option<String>,
    /// Machine-readable output
    #[arg(long)]
    json: bool,
}

/// The contracts of this project, or those that come with Trueline outside one. A component that could be added has one too.
pub fn contracts(args: &ContractsArgs) -> Result<bool, String> {
    let folder = Path::new("design/contracts");
    let with_trueline = |name: &str| Some((name.to_string(), add::file("contracts", &format!("{name}.yaml"))?.to_string()));
    let mut found: Vec<(String, String)> = Vec::new();
    if folder.is_dir() {
        for file in fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?.flatten().map(|e| e.path()) {
            if file.extension().is_some_and(|e| e == "yaml" || e == "yml") {
                let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
                found.push((file.file_stem().unwrap_or_default().to_string_lossy().to_string(), text));
            }
        }
        found.sort();
    } else {
        found.extend(add::names().into_iter().filter_map(with_trueline));
    }
    if let Some(name) = &args.name {
        let names: Vec<String> = found.iter().map(|(n, _)| n.clone()).collect();
        found.retain(|(n, _)| n == name);
        if found.is_empty()
            && let Some(other) = with_trueline(name)
        {
            // Not on standard output, where somebody can be reading JSON.
            eprintln!("{}", crate::commands(&format!("This project does not have this component yet. `trueline add {name}` adds it.")));
            found.push(other);
        }
        if found.is_empty() {
            let names: Vec<&str> = names.iter().map(String::as_str).chain(add::names()).collect::<BTreeSet<_>>().into_iter().collect();
            return Err(format!("there is no contract called `{name}`. {}", suggest(name, &names)));
        }
    }
    let mut all: Vec<Contract> = Vec::new();
    for (name, yaml) in &found {
        all.push(Contract::parse(yaml).map_err(|problems| {
            let list: Vec<String> = problems.iter().map(|p| format!("{name}.yaml, line {}: {}", trueline_contracts::line(yaml, &p.path), p.message)).collect();
            list.join("\n  ")
        })?);
    }
    if args.json {
        let json = match (&args.name, all.as_slice()) {
            (Some(_), [one]) => serde_json::to_string_pretty(one),
            _ => serde_json::to_string_pretty(&all),
        };
        println!("{}", json.map_err(|e| e.to_string())?);
        return Ok(true);
    }
    for c in &all {
        println!("{:<16} {}", c.name, c.summary);
    }
    if all.is_empty() {
        println!("{}", crate::commands("This project has no contracts yet. `trueline add button` or `trueline new pricing-card` makes one."));
    }
    Ok(true)
}
