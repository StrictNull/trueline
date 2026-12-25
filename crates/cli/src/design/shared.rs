//! Keeps the copies of shared designs, in `design/shared`, the same as their sources.

use crate::design::entries::all;
use crate::design::fetch::Tag;
use crate::design::project::{self, New, RESOLVER, SETTINGS, Settings};
use crate::read_json;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use trueline_export::fingerprint;
use trueline_project::compose::inside;
use trueline_project::shared::{Files, faults, known, pack, read_file, record};
use trueline_project::source::{Kind, masked};
use trueline_project::{Source, State};
use trueline_tokens::names::is_private;

/// A shared design as it is at its source.
pub struct Found {
    pub files: Files,
    /// `commit` or `version`, for the lock file.
    mark: Option<(&'static str, String)>,
}

impl Found {
    pub fn record(&self, source: &Source) -> Value {
        record(source, self.mark.as_ref(), &self.files)
    }
}

/// The folder of a copy, from the folder of the project.
pub fn folder(source: &Source) -> String {
    format!("design/shared/{}", source.name)
}

/// The name of a file in the design that it was copied from.
pub fn own_name(file: &str) -> &str {
    let mut rest = file;
    while let Some((_, inner)) = rest.strip_prefix("shared/").and_then(|r| r.split_once('/')) {
        rest = inner;
    }
    rest.trim_start_matches("./")
}

/// What to do after a change in a shared design, so that it gets here.
pub fn then(source: &Source) -> &'static str {
    match source.kind {
        Kind::Folder => "run `trueline sync` here",
        Kind::Git { .. } => "give it a new tag, write that tag in design/trueline.json here, and run `trueline sync`",
        Kind::Package => "publish it, update the package here, and run `trueline sync`",
    }
}

/// The folder of a source and the version it has. Nothing when it is not on this computer.
fn place(root: &Path, source: &Source) -> Option<(PathBuf, Option<String>)> {
    let has_design = |folder: &PathBuf| folder.join(SETTINGS).is_file();
    match source.kind {
        Kind::Git { .. } => None,
        Kind::Folder => Some(root.join(source.text())).filter(has_design).map(|folder| (folder, None)),
        Kind::Package => {
            let root = root.canonicalize().ok()?;
            let package = root.ancestors().map(|a| a.join("node_modules").join(source.text())).find(|d| d.is_dir()).filter(has_design)?;
            let version = read_json(&package.join("package.json")).ok().and_then(|p| Some(p["version"].as_str()?.to_string()));
            Some((package, version))
        }
    }
}

/// Whether a design is this project or builds on it. Every copy would then have the one before it inside.
fn leads_back(folder: &Path, root: &Path, seen: &mut Vec<PathBuf>) -> bool {
    let Ok(folder) = folder.canonicalize() else { return false };
    if folder == *root || seen.contains(&folder) {
        return folder == *root;
    }
    let settings = project::read(&folder.join(SETTINGS)).and_then(Settings::read);
    seen.push(folder.clone());
    settings.is_ok_and(|s| s.extends.iter().filter_map(|source| place(&folder, source)).any(|(next, _)| leads_back(&next, root, seen)))
}

/// Reads a shared design where it comes from. Nothing when it is a path or a package that is not on this computer.
pub fn find(root: &Path, source: &Source) -> Result<Option<Found>, String> {
    let fail = |e: String| format!("the shared design {source} cannot be used, because {e}");
    if let Kind::Git { address, tag } = &source.kind {
        let tag = Tag::get(source, address, tag)?;
        let files = pack(|path| tag.read(path)).map_err(fail)?;
        return Ok(Some(Found { files, mark: Some(("commit", tag.commit.clone())) }));
    }
    let Some((folder, version)) = place(root, source) else { return Ok(None) };
    let real = root.canonicalize().map_err(|e| format!("{}: {e}", root.display()))?;
    if leads_back(&folder, &real, &mut Vec::new()) {
        return Err(fail("it is this project itself, or builds on it".into()));
    }
    let files = pack(|path| read_file(&folder, &format!("design/{path}"))).map_err(fail)?;
    Ok(Some(Found { files, mark: version.map(|v| ("version", v)) }))
}

/// Why a source could not be read, for a message.
pub fn absent(root: &Path, source: &Source) -> String {
    match source.kind {
        Kind::Folder if root.join(source.text()).is_dir() => format!("{source} has no {SETTINGS}"),
        Kind::Folder => format!("{source} is not on this computer"),
        _ => format!("{source} is not installed here, or has no {SETTINGS} in it"),
    }
}

/// The place of a file in this project. A link on the way would lead somewhere else, so it stops there.
pub fn real_place(root: &Path, path: &str) -> Result<PathBuf, String> {
    let mut at = root.to_path_buf();
    for part in path.split('/') {
        at.push(part);
        if at.is_symlink() {
            return Err(format!("{} is a link, and Trueline does not write through links there. Remove it and try again", at.display()));
        }
    }
    Ok(at)
}

/// Removes files of a copy that nobody changed, and the folders that are empty then. Gives the ones that stay.
fn remove(root: &Path, folder: &str, files: &[(String, String)]) -> Result<Vec<String>, String> {
    let mut kept = Vec::new();
    for (path, print) in files {
        let file = format!("{folder}/{path}");
        let Ok(place) = real_place(root, &file) else { continue };
        let Ok(text) = fs::read_to_string(&place) else { continue };
        if fingerprint(&text) != *print {
            kept.push(file);
            continue;
        }
        project::remove(&place)?;
        // Stops at the first folder that still has something in it, and at the last one at `design`.
        place.ancestors().skip(1).take(path.split('/').count() + 1).try_for_each(|folder| fs::remove_dir(folder).ok());
    }
    Ok(kept)
}

/// The files of a copy, by their path in this project.
pub fn copy(root: &Path, source: &Source, files: &Files) -> Result<New, String> {
    let folder = folder(source);
    let one = |(path, text): (&String, &String)| {
        let path = format!("{folder}/{path}");
        real_place(root, &path).map(|_| (path, text.clone()))
    };
    files.iter().map(one).collect()
}

/// Files of a copy that no design has any more.
struct Old {
    folder: String,
    /// Those that Trueline wrote, with their fingerprints.
    files: Vec<(String, String)>,
    /// The settings do not name the design any more.
    is_all: bool,
}

/// What `trueline sync` does to the copies, besides the files that it writes.
#[derive(Default)]
pub struct Changes {
    /// Whether there is more to do than to remember another version.
    pub is_some: bool,
    /// What to tell about it.
    pub said: Vec<String>,
    old: Vec<Old>,
}

impl Changes {
    /// Removes what nothing needs any more, once everything is written.
    pub fn clean(&self, root: &Path) -> Result<(), String> {
        for Old { folder, files, is_all } in &self.old {
            if *is_all {
                println!("{folder} is removed, because no design in `extends` has that name");
            }
            for file in remove(root, folder, files)?.iter().filter(|_| *is_all) {
                println!("{file} was edited by hand, so it stays. Remove it when you do not need it.");
            }
        }
        Ok(())
    }
}

/// What is wrong with a copy: which file or folder, and words that follow its name.
fn why(source: &Source, before: &Value, (path, state): &(String, State)) -> (String, String) {
    let folder = folder(source);
    match state {
        State::Missing if path == RESOLVER => (folder, "is missing".into()),
        State::Stale => match before["source"].as_str() {
            Some(old) if old != source.text() => (folder, format!("is a copy of {}", masked(old))),
            _ => (folder, "is not in design/lock.json".into()),
        },
        State::Edited => (format!("{folder}/{path}"), "was edited by hand".into()),
        _ => (format!("{folder}/{path}"), "is missing".into()),
    }
}

/// Copies in the lock file that belong to no design in the settings.
fn left_over<'l>(settings: &Settings, lock: &'l Value) -> impl Iterator<Item = (&'l String, &'l Value)> {
    let all = lock["shared"].as_object().into_iter().flatten();
    all.filter(|(name, _)| !settings.extends.iter().any(|s| s.name == **name))
}

/// Every token that the copies of shared designs have for the code of this project.
pub fn tokens(root: &Path, lock: &Value) -> BTreeSet<String> {
    let copies = lock["shared"].as_object().into_iter().flatten();
    let files = copies.flat_map(|(name, entry)| known(entry).map(move |(path, _)| format!("design/shared/{name}/{path}")));
    let docs = files.filter_map(|file| read_json(&real_place(root, &file).ok()?).ok());
    docs.flat_map(|doc| all(&doc)).map(|e| e.path).filter(|path| !is_private(path)).collect()
}

/// Adds what brings every copy up to date to the files that a command writes and to the lock file. Git is only asked when the
/// copy cannot be right as it is.
pub fn refresh(root: &Path, settings: &Settings, lock: &mut Value, new: &mut New) -> Result<Changes, String> {
    let mut out = Changes::default();
    let files = |entry: &Value| known(entry).map(|(path, print)| (path.to_string(), print.to_string())).collect::<Vec<_>>();
    for source in &settings.extends {
        // The command writes this copy itself.
        if new.contains_key(&format!("{}/{RESOLVER}", folder(source))) {
            continue;
        }
        let before = lock["shared"][&source.name].clone();
        let wrong = faults(root, source, lock);
        if wrong.is_empty() && matches!(source.kind, Kind::Git { .. }) {
            continue;
        }
        let Some(found) = find(root, source)? else {
            let absent = absent(root, source);
            if let Some(first) = wrong.first() {
                let (what, why) = why(source, &before, first);
                return Err(format!("{absent}, and {what} {why}. Take the copy back from git, or get the shared design and try again"));
            }
            out.said.push(format!("{absent}, so its copy in {} was used.", folder(source)));
            continue;
        };
        let now = found.record(source);
        // A package can get a new version for something else.
        if wrong.is_empty() && now["files"] == before["files"] {
            lock["shared"][&source.name] = now;
            continue;
        }
        out.is_some = true;
        new.extend(copy(root, source, &found.files)?);
        let files = files(&before).into_iter().filter(|(path, _)| !found.files.contains_key(path)).collect();
        out.old.push(Old { folder: folder(source), files, is_all: false });
        let (what, why) = wrong.first().map_or_else(|| (folder(source), "is out of date".into()), |first| why(source, &before, first));
        out.said.push(format!("{what} {why}, and is copied again from {source}"));
        if let (Some(was), Some(is)) = (before["commit"].as_str(), now["commit"].as_str())
            && was != is
            && before["source"] == now["source"]
        {
            out.said.push(format!("Someone moved that tag. It was the commit {was}, and it is {is} now."));
        }
        lock["shared"][&source.name] = now;
    }
    let gone: Vec<(String, Value)> = left_over(settings, lock).map(|(name, entry)| (name.clone(), entry.clone())).collect();
    out.is_some |= !gone.is_empty();
    for (name, entry) in &gone {
        let folder = format!("design/shared/{name}");
        // Where Brand and brand are the same folder, it holds the new copy now.
        let is_used = settings.extends.iter().any(|s| s.name.eq_ignore_ascii_case(name));
        if !is_used && inside(&folder) == Some(&folder) {
            out.old.push(Old { folder, files: files(entry), is_all: true });
        }
        if let Some(shared) = lock["shared"].as_object_mut() {
            shared.shift_remove(name);
        }
    }
    if let Some(lock) = lock.as_object_mut().filter(|l| l.get("shared").and_then(Value::as_object).is_some_and(serde_json::Map::is_empty)) {
        lock.shift_remove("shared");
    }
    Ok(out)
}

/// What `trueline sync` would change in the copies: a path and why. Never asks git, and changes nothing.
pub fn check(root: &Path, settings: &Settings, lock: &Value) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for source in &settings.extends {
        let before = &lock["shared"][&source.name];
        let wrong = faults(root, source, lock);
        out.extend(wrong.iter().map(|fault| why(source, before, fault)));
        if !wrong.is_empty() || matches!(source.kind, Kind::Git { .. }) {
            continue;
        }
        match find(root, source)? {
            Some(found) if found.record(source)["files"] != before["files"] => out.push((folder(source), format!("is not the same as {source}"))),
            Some(_) => {}
            None => println!("{}, so only its copy in {} was checked.", absent(root, source), folder(source)),
        }
    }
    let unused = |(name, _): (&String, &Value)| (format!("design/shared/{name}"), "belongs to no design in `extends`".to_string());
    out.extend(left_over(settings, lock).map(unused));
    Ok(out)
}
