//! `trueline sync`

use crate::app::{App, relative};
use crate::design::entries::all;
use crate::design::project::{self, New, Project, RESOLVER, Settings, State, sources};
use crate::{count, few};
use crate::design::shared;
use crate::app::styles;
use clap::Args;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use trueline_check::project::is_ignored;
use trueline_export::{fingerprint, guide};
use trueline_project::compose::inside;
use trueline_tokens::dtcg::on_one_line;

#[derive(Args)]
pub struct SyncArgs {
    /// Change nothing, and fail when something is out of date
    #[arg(long)]
    pub check: bool,
}

/// A file that has to be written: its path, its text, and what is wrong with it now, with its name.
type Old = (String, String, String);

/// Every file that is made from the tokens and is not what it should be, and what the lock file says when all of them are.
fn old_files(project: &Project) -> Result<(Vec<Old>, Value), String> {
    let resolver = project.resolver()?;
    let outputs = project.outputs(&resolver).map_err(|e| {
        // A shared design with a mistake in it is not copied, so what is left is a value of this project.
        if project.settings.extends.is_empty() || !e.contains("which does not exist") {
            return e;
        }
        format!("{e}\nThe shared design does not have it, or not any more. Change this value in design/tokens, and run `trueline sync` again")
    })?;
    project::free(&project.root, &outputs, &project.lock).map_err(project::unwritten)?;
    let lock = project::lock(&outputs);
    let section = project.settings.words(&guide::agents_section(&resolver, project.settings.tailwind()).map_err(project::explain)?);
    // The guide is about classes and components, so only an app with React gets it.
    let agents = project.settings.react().map(|_| project::agents(&project.root, &section)).transpose()?;
    let read = |path: &str| fs::read_to_string(project.root.join(path)).ok();
    let mut old = Vec::new();
    for (path, output) in outputs {
        let now = read(&path);
        let why = match output.state(now.as_deref(), project.lock["generated"][&path].as_str()) {
            State::Fresh => continue,
            State::Missing => "is missing",
            State::Edited => "was edited by hand",
            State::Stale => "is out of date",
        };
        let what = format!("{} {why}", output.title(&path));
        old.push((path, output.text(now.as_deref()), what));
    }
    if let Some((path, text)) = agents {
        let why = match read(&path) {
            Some(now) if fingerprint(&now) == fingerprint(&text) => None,
            Some(_) => Some("is out of date"),
            None => Some("is missing"),
        };
        if let Some(why) = why {
            let what = format!("{path} {why}");
            old.push((path, text, what));
        }
    }
    Ok((old, lock))
}

/// Own token files that do nothing. One with the name that the shared design has for dark looks right, but nothing reads it.
fn say_idle(project: &Project) {
    let mut named: BTreeSet<String> = project.files.keys().filter_map(|f| inside(f)).map(str::to_string).collect();
    let modifiers = project.files[RESOLVER]["modifiers"].as_object().into_iter().flatten();
    for (modifier, context, list) in modifiers.flat_map(|(m, v)| v["contexts"].as_object().into_iter().flatten().map(move |(c, list)| (m, c, list))) {
        // One that the project names itself can be anywhere, such as in `../other`.
        for file in sources(list).iter().filter(|f| f.starts_with("shared/")).map(|f| shared::own_name(f)) {
            if project.root.join("design").join(file).is_file() && named.insert(file.to_string()) {
                let line = on_one_line(&json!({ modifier: { "contexts": { context: [{ "$ref": file }] } } }));
                println!("design/{file} does nothing, because design/{RESOLVER} does not name it. Add this there: `\"modifiers\": {line}`");
            }
        }
    }
    let design = project.root.join("design");
    let all = styles::files(&design.join("tokens"), &["json"]).into_iter().map(|path| relative(&design, &path).trim_start_matches("./").to_string());
    for file in all.filter(|file| !named.contains(file)) {
        let how = match file.strip_prefix("tokens/modes/") {
            // The first theme beside the one that an app had.
            Some("dark.json") if project.files[RESOLVER]["modifiers"]["theme"].is_null() => {
                let line = on_one_line(&json!({ "theme": { "contexts": { "light": [], "dark": [{ "$ref": file }] }, "default": "light" } }));
                let line = line.trim_start_matches("{ ").strip_suffix(" }").unwrap_or(&line);
                format!("Add `{line}` to `modifiers` there, and `{{ \"$ref\": \"#/modifiers/theme\" }}` to `resolutionOrder`, after the sets")
            }
            Some(_) => "Name it in a choice under `modifiers` there, and that choice in `resolutionOrder`, or delete it".into(),
            None => "Name it in a set under `sets` there, and that set in `resolutionOrder`, or delete it".into(),
        };
        println!("design/{file} does nothing, because design/{RESOLVER} does not name it. {how}.");
    }
}

fn check(root: &Path) -> Result<bool, String> {
    let (settings, lock) = project::settings(root)?;
    let copies = shared::check(root, &settings, &lock)?;
    copies.iter().for_each(|(path, why)| println!("{path} {why}"));
    let old = match Project::open(root) {
        // What is missing was said, and nothing else can be compared without it.
        Err(_) if !copies.is_empty() => Vec::new(),
        project => {
            let project = project?;
            say_idle(&project);
            let mut old = old_files(&project)?.0;
            // A guide that git ignores is in no new copy of the project, and only agents miss it.
            old.retain(|(path, ..)| root.join(path).exists() || !path.ends_with(".md") || !is_ignored(root, path));
            old
        }
    };
    old.iter().for_each(|(.., what)| println!("{what}"));
    if copies.is_empty() && old.is_empty() {
        println!("Everything is up to date.");
        return Ok(true);
    }
    let mut advice = Vec::new();
    if copies.iter().any(|(_, why)| why.contains("by hand")) {
        advice.push(
            "Make the change in the shared design, or give this app its own value in design/tokens. `trueline sync` copies the shared design \
again, and the edits are lost.",
        );
    }
    if old.iter().any(|(.., what)| what.ends_with("by hand")) {
        advice.push("Make the change in design/tokens instead. `trueline sync` writes these files again, and the edits are lost.");
    }
    if advice.is_empty() {
        advice.push("Run `trueline sync`.");
    }
    println!("\n{}", crate::commands(&advice.join("\n")));
    Ok(false)
}

/// Tokens that went with a change in a shared design, or with the design itself.
fn say_gone(project: &Project, before: &BTreeSet<String>) {
    let left: BTreeSet<String> = project.files.values().flat_map(all).map(|e| e.path).collect();
    let gone: Vec<String> = before.difference(&left).cloned().collect();
    if gone.is_empty() {
        return;
    }
    let (are, them) = if gone.len() == 1 { ("is", "it") } else { ("are", "them") };
    let code = project.settings.react().map(|_| format!(", and `trueline check` finds code that still uses {them}")).unwrap_or_default();
    let list = few(&gone, 4);
    println!("{}", crate::commands(&format!("\n{} {are} gone: {list}. `trueline diff HEAD` shows what changed{code}.", count(gone.len(), "token"))));
}

/// What brings a project up to date, worked out before anything is written.
pub struct Update {
    pub project: Project,
    new: New,
    copies: shared::Changes,
    /// What was wrong with each of the files that are made from the tokens.
    wrong: Vec<String>,
    /// The tokens that the copies of shared designs had.
    tokens: BTreeSet<String>,
}

impl Update {
    /// For a project that gets these settings, this lock file and these files.
    pub fn new(root: &Path, settings: Settings, mut lock: Value, mut new: New) -> Result<Self, String> {
        let tokens = shared::tokens(root, &lock);
        let copies = shared::refresh(root, &settings, &mut lock, &mut new)?;
        let mut project = Project::with(root, settings, lock, &new)?;
        let (old, lock) = old_files(&project)?;
        for key in ["version", "generated"] {
            if project.lock[key] != lock[key] {
                project.lock[key] = lock[key].clone();
            }
        }
        let mut wrong = Vec::new();
        for (path, text, what) in old {
            new.insert(path, text);
            wrong.push(what);
        }
        Ok(Self { project, new, copies, wrong, tokens })
    }

    /// Writes all of it, or nothing.
    pub fn write(&self) -> Result<(), String> {
        self.project.write(&self.new)
    }

    /// Removes what nothing needs any more, and says what happened.
    pub fn finish(&self) -> Result<(), String> {
        self.copies.said.iter().for_each(|line| println!("{line}"));
        say_idle(&self.project);
        self.wrong.iter().for_each(|what| println!("{what}, and is written again"));
        self.copies.clean(&self.project.root)?;
        if !self.wrong.is_empty() {
            println!("\n{} written.", count(self.wrong.len(), "file"));
            let written: Vec<&str> = self.new.keys().map(String::as_str).collect();
            let line = App::open(&self.project.root).ok().and_then(|app| app.layout(&written));
            line.into_iter().for_each(|line| println!("{line}"));
        } else if !self.copies.is_some {
            println!("Everything is up to date.");
        }
        say_gone(&self.project, &self.tokens);
        Ok(())
    }
}

pub fn run(args: &SyncArgs) -> Result<bool, String> {
    let root = Path::new(".");
    if args.check {
        return check(root);
    }
    let (settings, lock) = project::settings(root)?;
    let update = Update::new(root, settings, lock.clone(), New::new())?;
    if !update.new.is_empty() || update.project.lock != lock {
        update.write()?;
    }
    update.finish()?;
    Ok(true)
}
