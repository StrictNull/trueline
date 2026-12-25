//! `trueline import`: an existing shadcn theme as token files.

use crate::design::project;
use crate::{count, print};
use serde_json::json;
use std::path::Path;
use trueline_tokens::dtcg;

pub fn run(app: &Path, out: Option<&Path>) -> Result<bool, String> {
    let import = trueline_check::project::import(app)?;
    if import.names.is_empty() {
        return Err(format!("no theme variables found in {}", app.display()));
    }
    match out {
        Some(dir) => {
            if let Some(name) = import.files.keys().find(|n| dir.join(n).exists()) {
                return Err(format!("{} already exists; nothing was written", dir.join(name).display()));
            }
            let files: project::New = import.files.iter().map(|(name, value)| (name.clone(), dtcg::format(value))).collect();
            project::write_all(dir, &files)?;
            println!("{} written to {}", count(files.len(), "file"), dir.display());
        }
        None => print(&serde_json::to_string_pretty(&json!(import.files)).map_err(|e| e.to_string())?)?,
    }
    for p in &import.skipped {
        eprintln!("skipped {}: {}", p.path, p.message);
    }
    Ok(true)
}
