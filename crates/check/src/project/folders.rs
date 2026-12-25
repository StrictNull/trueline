//! Which files and apps there are in a folder.

use super::versions::{dependency, package};
use ignore::gitignore::Gitignore;
use ignore::{DirEntry, WalkBuilder};
use serde_json::Value;
use std::path::{Component, Path, PathBuf};
use trueline_project::SETTINGS;

/// Left out wherever they are.
const SKIP: [&str; 4] = ["node_modules", ".next", ".output", ".git"];
/// Left out beside package.json, where they hold what programs write, what a browser gets as it is, or another platform.
const BESIDE: [&str; 10] = ["dist", "build", "out", "ios", "android", "coverage", "target", "public", "vendor", "storybook-static"];
/// Two of those have files that a page can load without a bundler.
const SERVED: [&str; 2] = ["public", "vendor"];
/// Deeper in an app programs write here too, and people have pages such as `src/routes/build/page.tsx`. The ending tells them apart.
const WRITTEN: [&str; 6] = ["dist", "build", "out", "coverage", "target", "storybook-static"];

/// Whether a program wrote this, by its ending and by the folders around it. No program writes TypeScript or JSX.
fn is_written(e: &DirEntry) -> bool {
    let is_kind = e.path().extension().is_some_and(|x| ["js", "mjs", "cjs", "css", "html"].iter().any(|kind| x == *kind));
    let folders = e.path().ancestors().skip(1).take(e.depth().saturating_sub(1)).filter_map(Path::file_name);
    is_kind && folders.into_iter().any(|name| WRITTEN.iter().any(|w| name == *w))
}

/// The files that people write in a folder. A nested package is a project of its own, so `has_packages` is for a folder that holds
/// several, such as a repository.
pub fn walk(root: &Path, has_packages: bool) -> impl Iterator<Item = DirEntry> {
    entries(root, has_packages, &[])
}

/// The same with what a page can load from `public`, for an app.
pub(crate) fn walk_all(root: &Path) -> impl Iterator<Item = DirEntry> {
    entries(root, false, &SERVED)
}

pub(super) fn entries(root: &Path, has_packages: bool, with: &'static [&'static str]) -> impl Iterator<Item = DirEntry> {
    let is_folder = |e: &DirEntry| e.file_type().is_some_and(|t| t.is_dir());
    WalkBuilder::new(root)
        .filter_entry(move |e| {
            let name = e.file_name().to_string_lossy();
            let is_left_out = SKIP.contains(&name.as_ref()) || e.depth() == 1 && BESIDE.contains(&name.as_ref()) && !with.contains(&name.as_ref());
            e.depth() == 0 || !is_left_out && !(is_folder(e) && !has_packages && e.path().join("package.json").is_file())
        })
        .build()
        .flatten()
        .filter(move |e| !is_folder(e) && !is_written(e))
}

/// Whether git leaves a file out, so that nobody else gets it. Not every computer that checks has git, so this reads its lists as
/// git does: the nearest one decides, and nothing in a folder that is left out can come in again.
pub fn is_ignored(root: &Path, file: &str) -> bool {
    let path = root.canonicalize().unwrap_or_default().join(file);
    let Some(top) = path.ancestors().find(|folder| folder.join(".git").exists()) else { return false };
    let folders = path.ancestors().skip(1).take_while(|folder| folder.starts_with(top));
    let lists: Vec<Gitignore> = folders.map(|folder| Gitignore::new(folder.join(".gitignore")).0).collect();
    let is_left_out = |part: &Path| {
        let above = lists.iter().filter(|list| part != list.path() && part.starts_with(list.path()));
        above.map(|list| list.matched(part, part != path)).find(|m| !m.is_none()).is_some_and(|m| m.is_ignore())
    };
    path.ancestors().take_while(|part| *part != top).any(is_left_out)
}

/// React and Tailwind web apps in a folder, however deep, and projects that have Trueline. In a repository with several packages
/// Tailwind can be in the root, or in the package that an app has its components from.
pub fn discover(dir: &Path) -> Vec<PathBuf> {
    let all: Vec<(PathBuf, Value)> = packages(dir, |_| true).into_iter().filter_map(|folder| Some((folder.clone(), package(&folder)?))).collect();
    let has = |p: &Value, name: &str| dependency(p, name).is_some();
    let with_tailwind: Vec<&(PathBuf, Value)> = all.iter().filter(|(_, p)| has(p, "tailwindcss")).collect();
    let is_wanted = |(folder, p): &&(PathBuf, Value)| {
        let is_styled = || with_tailwind.iter().any(|(other, o)| folder.starts_with(other) || o["name"].as_str().is_some_and(|name| has(p, name)));
        folder.join(SETTINGS).is_file() || has(p, "react") && !has(p, "react-native") && is_styled()
    };
    all.iter().filter(is_wanted).map(|(folder, _)| folder.clone()).collect()
}

/// Projects that have Trueline, however deep.
pub fn adopted(dir: &Path) -> Vec<PathBuf> {
    packages(dir, |folder| folder.join(SETTINGS).is_file())
}

pub(super) fn packages(dir: &Path, is_wanted: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = WalkBuilder::new(dir)
        .filter_entry(|e| !SKIP.iter().chain(&BESIDE).any(|name| e.file_name() == *name))
        // Apps in one folder are often separate repositories, ignored by a parent.
        .git_ignore(false)
        .max_depth(Some(6))
        .build()
        .flatten()
        .filter(|e| e.file_name() == "package.json")
        .filter_map(|e| e.path().parent().map(Path::to_path_buf))
        .filter(|folder| is_wanted(folder))
        .collect();
    found.sort();
    found
}

/// `root` is already a full path.
pub(crate) fn relative(root: &Path, path: &Path) -> String {
    let text = |p: &Path| p.to_string_lossy().replace('\\', "/");
    if let Ok(p) = path.strip_prefix(root) {
        return text(p);
    }
    // A file in another workspace package, such as ../../packages/tokens/theme.css.
    let common = root.ancestors().find(|a| path.starts_with(a)).unwrap_or(Path::new(""));
    let up = root.strip_prefix(common).map_or(0, |p| p.components().count());
    format!("{}{}", "../".repeat(up), text(path.strip_prefix(common).unwrap_or(path)))
}

/// Full path without `..` or links, so files can be compared.
pub(super) fn real(root: &Path) -> Result<PathBuf, String> {
    root.canonicalize().map_err(|e| format!("{}: {e}", root.display()))
}

/// Tests, stories and settings are left out.
pub fn is_checked(path: &Path) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let source = [".tsx", ".jsx", ".ts", ".js"].iter().any(|e| name.ends_with(e));
    let test = [".test.", ".spec.", ".stories.", ".gen.", ".generated.", ".d.ts", ".config."].iter().any(|m| name.contains(m));
    let named = |c: Component| if let Component::Normal(name) = c { name.to_str().map(str::to_string) } else { None };
    let folders: Vec<String> = path.parent().into_iter().flat_map(Path::components).filter_map(named).collect();
    let folders: Vec<&str> = folders.iter().map(String::as_str).collect();
    // Below the folder with the pages, `tests` can be the name of one, and `test` can be one anywhere deeper in an app.
    let folder = folders.iter().any(|c| matches!(*c, "__tests__" | "__mocks__" | "__generated__"))
        || folders.iter().take_while(|c| !matches!(**c, "app" | "pages" | "routes")).any(|c| matches!(*c, "e2e" | "tests"))
        || matches!(folders.strip_prefix(&["src"]).unwrap_or(&folders), ["test", ..]);
    source && !test && !folder
}
