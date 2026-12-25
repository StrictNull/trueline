//! From the input of a command to token files.

use crate::text;
use serde_json::Value;
use std::collections::BTreeMap;
use trueline_recipe::Recipe;
use trueline_tokens::dtcg::Problem;
use trueline_tokens::resolver::Resolver;

pub type Files = BTreeMap<String, Value>;

/// The recipe in the input, as JSON or as a code. The default when it has neither.
pub fn recipe(input: &Value) -> Result<Recipe, String> {
    match input.get("recipe") {
        Some(r) => Recipe::from_json(r.clone()),
        None if input.get("code").is_some() => Recipe::from_code(text(input, "code")?),
        None => Ok(Recipe::default()),
    }
}

pub fn explain(problems: Vec<Problem>) -> String {
    let list: Vec<String> = problems.into_iter().take(5).map(|p| format!("{}: {}", p.path, p.message)).collect();
    list.join("\n")
}

pub fn resolver(files: &Files) -> Result<Resolver<'_>, String> {
    let read = |f: &str| files.get(f).cloned().ok_or_else(|| format!("{f} is missing"));
    Resolver::new(&files["tokens.resolver.json"], read).map_err(explain)
}
