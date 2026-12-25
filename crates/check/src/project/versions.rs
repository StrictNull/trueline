//! What package.json says about the packages of an app.

use super::folders::walk;
use ignore::DirEntry;
use serde_json::Value;
use std::fs;
use std::path::Path;
use trueline_project::packages;
use trueline_project::{SETTINGS, Settings};

pub(crate) fn package(dir: &Path) -> Option<Value> {
    trueline_project::plain(&fs::read_to_string(dir.join("package.json")).ok()?).ok()
}

pub(super) fn dependency<'v>(p: &'v Value, name: &str) -> Option<&'v str> {
    ["dependencies", "devDependencies", "peerDependencies"].iter().find_map(|k| p[*k][name].as_str())
}

/// `catalog:react19` names a list in another file, and no version.
fn first_number(version: &str) -> Option<u32> {
    if ["catalog:", "file:", "link:", "portal:", "git", "http"].iter().any(|start| version.starts_with(start)) {
        return None;
    }
    version.trim_start_matches(|c: char| !c.is_ascii_digit()).split('.').next()?.parse().ok()
}

/// The first number of the version of a package. What package.json says is the same on every computer. With `catalog:` it
/// says none, and then the one that is installed counts.
pub fn major(root: &Path, package: &Value, name: &str) -> Option<u32> {
    let installed = || {
        let file = root.ancestors().map(|a| a.join("node_modules").join(name).join("package.json")).find(|f| f.is_file())?;
        let found = trueline_project::plain(&fs::read_to_string(file).ok()?).ok()?;
        first_number(found["version"].as_str()?)
    };
    dependency(package, name).and_then(first_number).or_else(installed)
}

/// The version of Tailwind that package.json asks for. `catalog:` does not say one, and in a workspace the root can be the
/// only one that names Tailwind. Then the settings of Trueline say it, or what is installed. Only version 3 has `@tailwind base`.
pub(super) fn tailwind(root: &Path, package: &Value) -> u32 {
    let asked = || dependency(package, "tailwindcss").and_then(first_number);
    let settings = || Settings::read(trueline_project::plain(&fs::read_to_string(root.join(SETTINGS)).ok()?).ok()?).ok();
    let is_old = |e: DirEntry| e.path().extension().is_some_and(|x| x == "css") && packages::text(e.path()).is_ok_and(|css| css.contains("@tailwind base"));
    asked().or_else(|| Some(settings()?.tailwind())).or_else(|| major(root, package, "tailwindcss")).unwrap_or_else(|| if walk(root, false).any(is_old) { 3 } else { 4 })
}
