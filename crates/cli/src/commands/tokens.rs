//! `trueline tokens`: whether token files are right, and the contrast in every mode.

use crate::commands::check;
use crate::design::project;
use crate::{count, print};
use serde_json::{Value, json};
use std::path::Path;
use trueline_tokens::dtcg::{Pair, Problem};
use trueline_tokens::resolver::{Input, Resolver};

/// What a resolver file says. For the one of a project that is the whole design, with the shared ones it builds on.
fn resolver_file(file: &Path, folder: &Path) -> Result<Value, String> {
    let settings = folder.join("trueline.json");
    if !file.ends_with(project::RESOLVER) || !settings.is_file() {
        return project::read(file);
    }
    trueline_project::document(&project::Settings::read(project::read(&settings)?)?, |name| project::read_if_there(&folder.join(name)))
}

pub fn run(file: &Path, json: bool) -> Result<bool, String> {
    let folder = file.parent().unwrap_or(Path::new("."));
    let doc = resolver_file(file, folder)?;
    let resolver = match Resolver::new(&doc, |f| project::read(&folder.join(f))) {
        Ok(r) => r,
        Err(problems) => {
            for p in problems {
                println!("{}: {}", p.path, p.message);
            }
            return Ok(false);
        }
    };
    let (mut clean, mut modes) = (true, Vec::new());
    for input in resolver.inputs() {
        let tokens = resolver.resolve(&input).map_err(|p| format!("{}: {}", p.path, p.message))?;
        let (pairs, mut problems) = tokens.contrast("color.surface.page");
        problems.extend(tokens.problems.iter().cloned());
        clean &= problems.is_empty() && pairs.iter().all(|p| p.passes());
        if json {
            modes.push(json!({ "mode": input, "tokens": tokens.tokens.len(), "pairs": pairs, "problems": problems }));
        } else {
            print_mode(&input, tokens.tokens.len(), &pairs, &problems)?;
        }
    }
    if json {
        print(&serde_json::to_string_pretty(&modes).map_err(|e| e.to_string())?)?;
    }
    Ok(clean)
}

fn print_mode(input: &Input, tokens: usize, pairs: &[Pair], problems: &[Problem]) -> Result<(), String> {
    let name = input.values().cloned().collect::<Vec<_>>().join(", ");
    let name = if name.is_empty() { "default".to_string() } else { name };
    let failing: Vec<_> = pairs.iter().filter(|p| !p.passes()).collect();
    println!("{name}: {}, {} measured, {} failing", count(tokens, "token"), count(pairs.len(), "pair"), failing.len());
    for p in problems {
        println!("  {}: {}", p.path, p.message);
    }
    for p in &failing {
        println!("  {} on {} is {:.2}:1, needs {}:1", p.foreground, p.background, p.ratio, p.min);
        check::print_options(&mut std::io::stdout(), &p.options).map_err(|e| e.to_string())?;
    }
    Ok(())
}
