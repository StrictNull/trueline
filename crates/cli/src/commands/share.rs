//! `trueline share`: puts the design of a project in a folder of its own, so other projects can build on it.

use crate::app::relative;
use crate::design::project::{self, LOCK, New, Project, SETTINGS, Settings};
use crate::design::shared;
use clap::Args;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use trueline_project::compose::inside;
use trueline_project::packages::normal;
use trueline_project::shared::{known, pack, read_file};
use trueline_project::source::Kind;
use trueline_project::{Source, VOICE};
use trueline_tokens::dtcg;

#[derive(Args)]
pub struct ShareArgs {
    /// A new folder, such as ../brand
    folder: PathBuf,
}

pub fn run(args: &ShareArgs) -> Result<bool, String> {
    let root = Path::new(".");
    let project = Project::open(root)?;
    let folder = &args.folder;
    if folder.join("design").exists() {
        return Err(format!("{} has a design already. Name a new folder", folder.display()));
    }
    let full = |path: &Path| std::path::absolute(path).map(|p| normal(&p)).map_err(|e| format!("{}: {e}", path.display()));
    let (from, to) = (full(root)?, full(folder)?);
    let name = to.file_name().ok_or("name a new folder, such as `../brand`")?.to_string_lossy().to_string();
    let way = Source::read(&relative(&from, &to))?;

    let read = |path: &str| read_file(root, &format!("design/{path}"));
    // What does not work here would not work in any project that builds on it.
    pack(read).map_err(|e| format!("this design cannot be shared, because {e}"))?;
    let mut lock = project::lock(&BTreeMap::new());
    for part in ["recipe", "shared"].into_iter().filter(|p| !project.lock[*p].is_null()) {
        lock[part] = project.lock[part].clone();
    }
    let mut extends = Vec::new();
    for source in &project.settings.extends {
        // The way to a folder is another one from there.
        let same = match source.kind {
            Kind::Folder => Source::read(&relative(&to, &normal(&from.join(source.text()))))?,
            _ => source.clone(),
        };
        lock["shared"][&source.name]["source"] = same.text().into();
        extends.push(same);
    }

    let own = project.files.keys().filter(|f| !f.starts_with("shared/")).filter_map(|f| inside(f)).map(|f| format!("design/{f}"));
    let mut names: Vec<String> = own.chain([format!("design/{VOICE}")]).collect();
    for source in &project.settings.extends {
        names.extend(known(&project.lock["shared"][&source.name]).map(|(path, _)| format!("{}/{path}", shared::folder(source))));
    }
    let mut files = New::new();
    for name in names {
        files.extend(read_file(root, &name)?.map(|text| (name, text)));
    }
    let settings = Settings { name, extends, command: String::new(), targets: Vec::new(), allow: Default::default(), merge: None };
    files.insert(SETTINGS.into(), dtcg::format(&serde_json::to_value(&settings).map_err(|e| e.to_string())?));
    files.insert(LOCK.into(), dtcg::format(&lock));
    project::write_all(folder, &files)?;

    println!("The design of {} is in {} now, for other projects to build on. This project did not change.", project.settings.name, folder.display());
    println!("{}", crate::commands(&format!(
        "\nNext\n  1. Put {} in git, so everyone can get it.\n  2. Run `trueline extend {way}` in every project that should use it, this one too. \
The path is from the folder of that project.\n\nAfter that, change the design there, and run `trueline sync` in the projects.\n\n\
A folder has no version, so two people can have two versions of it. For projects in other repositories, give the design a tag and name that: \
`trueline extend https://git.acme.com/{}.git#v1.0.0`.",
        folder.display(), settings.name
    )));
    Ok(true)
}
