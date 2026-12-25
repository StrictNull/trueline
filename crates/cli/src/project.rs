//! A project that uses Trueline: its settings, what is generated from them, and the record of both.

use crate::adopt::joined;
use crate::app::{App, adopted};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::{env, fs};
use trueline_check::disk::{Ready, why};
use trueline_project::output::{CSS, MARKDOWN, torn, with_section};
pub use trueline_project::{LOCK, Output, RESOLVER, SETTINGS, Settings, State, Target, explain, resolver, sources, token_files};
use trueline_recipe::Recipe;
use trueline_tokens::dtcg;
use trueline_tokens::resolver::Resolver;

/// What a file says that gets a section of Trueline between these markers. Whoever wrote it in another encoding would lose
/// every word of it, and with half of the markers nobody knows where the section ends.
fn words(root: &Path, name: &str, markers: (&str, &str)) -> Result<String, String> {
    match fs::read(root.join(name)).map(String::from_utf8) {
        Ok(Err(_)) => Err(format!("{name} is not UTF-8, and Trueline adds a section to it. Save it as UTF-8 and try again")),
        Ok(Ok(text)) => torn(&text, markers).map_or(Ok(text), |why| Err(format!("{name} {why} and try again"))),
        Err(_) => Ok(String::new()),
    }
}

/// AGENTS.md, with the section for agents.
pub fn agents(root: &Path, section: &str) -> Result<(String, String), String> {
    Ok(("AGENTS.md".into(), with_section(&words(root, "AGENTS.md", MARKDOWN)?, section, MARKDOWN)))
}

/// A CLAUDE.md that does not mention AGENTS.md, with a line that does. In a repository with several apps it can be in a folder
/// above this one, and then the app gets one of its own. Only `init` asks for this. The file is the owner's, and who takes the
/// line out, because the same file is in other repositories, does not get it back.
pub fn claude(root: &Path) -> Result<Option<(String, String)>, String> {
    let claude = words(root, "CLAUDE.md", MARKDOWN)?;
    // One file can have both names.
    let real = |name: &str| root.join(name).canonicalize().ok();
    let is_link = root.join("CLAUDE.md").is_symlink() || real("CLAUDE.md").is_some_and(|file| real("AGENTS.md") == Some(file));
    let above = || {
        let last = root.ancestors().find(|f| f.join(".git").exists())?;
        root.ancestors().skip(1).take_while(|f| f.starts_with(last)).find(|f| f.join("CLAUDE.md").is_file())
    };
    let wants_it = !is_link && !claude.contains("AGENTS.md") && (!claude.is_empty() || above().is_some());
    Ok(wants_it.then(|| ("CLAUDE.md".into(), with_section(&claude, "@AGENTS.md", MARKDOWN))))
}

pub struct Project {
    pub root: PathBuf,
    pub settings: Settings,
    pub lock: Value,
    /// The resolver file and every token file it names, by their path in `design/`.
    pub files: BTreeMap<String, Value>,
}

/// Lets commands that write wait for each other, as long as somebody has what this gives. Each of them reads the lock file at its
/// start and writes all of it at its end, so of two at the same time one would lose what the other wrote. It holds the folder,
/// because a file in it is replaced by another one with its name. Windows opens no folders, so there nobody waits.
pub fn alone(root: &Path) -> Option<File> {
    let folder = File::open(root.join("design")).ok()?;
    folder.lock().ok().map(|()| folder)
}

/// The settings and the lock file, which is all there is to read before the copies of shared designs are there.
pub fn settings(root: &Path) -> Result<(Settings, Value), String> {
    let file = root.join(SETTINGS);
    if !file.is_file() {
        let there = adopted(root);
        return Err(match there.as_slice() {
            [] => format!("{SETTINGS} does not exist here. Run `trueline init` first, or go to the folder of the app"),
            [one] => format!("{SETTINGS} does not exist here. Trueline is set up in {one}, so run this there"),
            _ => format!("{SETTINGS} does not exist here. Trueline is set up in {}. Run this in the folder of one of them", joined(&there)),
        });
    }
    let lock = fs::read_to_string(root.join(LOCK)).ok().map(|text| trueline_project::lock(&text)).transpose()?;
    let mut lock = lock.filter(Value::is_object).unwrap_or_else(|| json!({}));
    // A program writes this file, so anything but a list is as good as none.
    if let Some(lock) = lock.as_object_mut() {
        lock.retain(|name, list| list.is_object() || !matches!(name.as_str(), "shared" | "generated" | "components"));
    }
    let mut settings = Settings::read(read(&file)?)?;
    settings.merge = App::open(root).ok().and_then(|app| app.major("tailwind-merge"));
    Ok((settings, lock))
}

/// The files that a command is going to write, by their path in the project.
pub type New = BTreeMap<String, String>;

impl Project {
    pub fn open(root: &Path) -> Result<Self, String> {
        let (settings, lock) = settings(root)?;
        Self::with(root, settings, lock, &New::new())
    }

    /// The project as it will be once these files are written.
    pub fn with(root: &Path, settings: Settings, lock: Value, new: &New) -> Result<Self, String> {
        let read = |name: &str| match new.get(&format!("design/{name}")) {
            Some(text) => trueline_project::json(text).map(Some).map_err(|e| format!("design/{name} {e}")),
            None => read_if_there(&root.join("design").join(name)),
        };
        let files = token_files(&settings, read)?;
        Ok(Self { root: root.to_path_buf(), settings, lock, files })
    }

    pub fn resolver(&self) -> Result<Resolver<'_>, String> {
        resolver(&self.files)
    }

    /// Everything that is generated here. The class helper needs two packages, so an app without them has none until its
    /// first component comes.
    pub fn outputs(&self, resolver: &Resolver) -> Result<BTreeMap<String, Output>, String> {
        let mut out = self.settings.outputs(resolver)?;
        out.retain(|path, _| {
            let is_helper = self.settings.react().is_some_and(|t| t.helper == *path);
            !is_helper || self.lock["generated"][path].is_string() || self.root.join(path).is_file()
        });
        Ok(out)
    }

    /// The design that restyle gave the project last. Values that differ from it were changed by hand.
    pub fn recipe(&self) -> Option<Recipe> {
        Recipe::from_code(self.lock["recipe"]["code"].as_str()?).ok()
    }

    pub fn set_recipe(&mut self, recipe: &Recipe) {
        self.lock["recipe"] = json!({ "code": recipe.code(), "version": env!("CARGO_PKG_VERSION") });
    }

    /// Writes these files and the lock file, or nothing.
    pub fn write(&self, new: &New) -> Result<(), String> {
        write_all(&self.root, new.iter().chain([(&LOCK.to_string(), &dtcg::format(&self.lock))]))
    }
}

/// What a file says, also when somebody saved it in another encoding. `None` only when there is no such file.
pub fn text_of(path: &Path) -> Option<String> {
    match fs::read(path) {
        Ok(text) => Some(String::from_utf8_lossy(&text).into_owned()),
        // One that is closed to us is there, and has something that we do not know.
        Err(_) => path.is_file().then(|| "?".to_string()),
    }
}

/// A file in the `design` folder. No group in it can have the same name twice.
pub fn read(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    trueline_project::json(&text).map_err(|e| format!("{} {e}", path.display().to_string().trim_start_matches("./")))
}

pub fn read_if_there(path: &Path) -> Result<Option<Value>, String> {
    if path.exists() { read(path).map(Some) } else { Ok(None) }
}

/// The start of `design/lock.json`.
pub fn lock(generated: &BTreeMap<String, Output>) -> Value {
    let list: BTreeMap<&String, String> = generated.iter().map(|(path, output)| (path, output.fingerprint())).collect();
    json!({ "version": env!("CARGO_PKG_VERSION"), "generated": list, "components": {} })
}

/// Whether a link leads out of the repository that it is in, or to nothing. In the repository of somebody else that could be
/// any file on this computer.
fn leads_out(link: &Path) -> bool {
    let folder = link.parent().map(|p| if p.as_os_str().is_empty() { Path::new(".") } else { p }).and_then(|p| p.canonicalize().ok());
    let repository = folder.as_ref().and_then(|f| f.ancestors().find(|f| f.join(".git").exists()));
    repository.is_some_and(|r| link.canonicalize().map_or(true, |real| !real.starts_with(r)))
}

/// Stops where somebody else wrote a file with the name of one of these, or where words would be lost.
pub fn free(root: &Path, outputs: &BTreeMap<String, Output>, lock: &Value) -> Result<(), String> {
    let is_theirs = |(path, output): &(&String, &Output)| {
        let known = lock["generated"][path.as_str()].is_string();
        !known && fs::read(root.join(path)).is_ok_and(|now| output.is_theirs(&String::from_utf8_lossy(&now)))
    };
    if let Some((path, _)) = outputs.iter().find(is_theirs) {
        return Err(exists(path));
    }
    // Somebody moved the stylesheet of the app. A new one with only our part in it would never reach a page.
    let is_gone = |(path, output): &(&String, &Output)| matches!(output, Output::Section(_)) && !root.join(path).exists();
    if let Some((path, _)) = outputs.iter().find(is_gone) {
        return Err(format!(
            "{path} is not there any more, and the theme belongs in the stylesheet that loads Tailwind. Write its new place behind `css` in \
design/trueline.json and try again"
        ));
    }
    // Only an app with React has a guide, and gets the section for agents.
    let agents = outputs.contains_key("DESIGN.md").then_some(("AGENTS.md", MARKDOWN));
    let parts = outputs.iter().filter(|(_, output)| matches!(output, Output::Section(_))).map(|(path, _)| (path.as_str(), CSS));
    agents.into_iter().chain(parts).try_for_each(|(path, markers)| words(root, path, markers).map(|_| ()))
}

pub fn exists(path: &str) -> String {
    format!("{path} exists already, and Trueline writes a file with that name. Rename yours and try again")
}

/// For a command that stops before it writes anything.
pub fn unwritten(why: String) -> String {
    format!("{why}. Nothing was written")
}

/// A path as people write it, from the folder that they are in.
pub fn shown(path: &Path) -> String {
    let here = env::current_dir().and_then(|folder| folder.canonicalize()).unwrap_or_default();
    path.strip_prefix(".").or_else(|_| path.strip_prefix(here)).unwrap_or(path).display().to_string()
}

fn ready<'t>(path: &Path, text: &'t str) -> Result<Ready<'t>, String> {
    if let Some(link) = path.ancestors().find(|p| p.is_symlink() && leads_out(p)) {
        let link = link.display();
        return Err(format!("{link} is a link that leads out of this repository, so nothing is written there. Remove the link and try again"));
    }
    Ready::new(path, text).map_err(|e| why(&shown(path), &e))
}

pub fn write(path: &Path, text: &str) -> Result<(), String> {
    ready(path, text)?.finish().map_err(|e| why(&shown(path), &e))
}

/// Writes all of these files into a folder, or none when one of them cannot be written.
pub fn write_all<'t>(folder: &Path, files: impl IntoIterator<Item = (&'t String, &'t String)>) -> Result<(), String> {
    let mut all = Vec::new();
    for (path, text) in files {
        let path = folder.join(path);
        match ready(&path, text) {
            Ok(file) => all.push((path, file)),
            Err(why) => {
                // The last one first, so that the folders are empty in the end.
                all.into_iter().rev().for_each(drop);
                return Err(unwritten(why));
            }
        }
    }
    all.into_iter().try_for_each(|(path, file)| file.finish().map_err(|e| why(&shown(&path), &e)))
}

/// Removes a file that nothing needs any more, once everything else is written.
pub fn remove(path: &Path) -> Result<(), String> {
    fs::remove_file(path).map_err(|e| format!("{} is not needed any more, and could not be removed: {e}. Remove it yourself", shown(path)))
}
