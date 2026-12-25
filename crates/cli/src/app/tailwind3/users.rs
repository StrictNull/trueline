//! Which files use a config.

use super::Tailwind3;
use super::theme::QUOTES;
use crate::app::App;
use crate::app::styles;
use crate::app::taken;
use std::fs;
use std::path::{Path, PathBuf};
use trueline_check::config;
use trueline_project::packages::normal;

/// Files outside the app that use this config, such as the config of another app in the repository.
pub(super) fn users(app: &App, config: &str) -> Vec<PathBuf> {
    let Some(top) = app.folders_up().last().filter(|top| *top != app.root) else { return Vec::new() };
    let here = app.root.join(config);
    let is_config = |path: &PathBuf| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        !path.starts_with(&app.root) && ["tailwind.config.", "postcss.config.", "vite.config."].iter().any(|start| name.starts_with(start))
    };
    // `../web/tailwind.config`, or `shop/tailwind.config` with the name of the package.
    let names_it = |path: &PathBuf, name: &str| {
        let inside = name.strip_prefix(&app.name()).and_then(|rest| rest.strip_prefix('/'));
        let found = inside.map_or_else(|| config::preset(path.parent()?, name), |rest| config::preset(&app.root, &format!("./{rest}")));
        found.is_some_and(|found| normal(&found) == here)
    };
    let uses_it = |path: &PathBuf| fs::read_to_string(path).is_ok_and(|text| text.split(QUOTES).any(|name| names_it(path, name)));
    styles::files_of_all(top, &config::ENDINGS).into_iter().filter(is_config).filter(uses_it).collect()
}

/// A stylesheet in this folder that has Tailwind in it.
pub(super) fn stylesheet(folder: &Path) -> Option<PathBuf> {
    styles::files(folder, &["css"]).into_iter().find(|path| fs::read_to_string(path).is_ok_and(|css| css.contains("@tailwind ")))
}

/// Folders in `content` that are outside the app, such as `../ui/src/**/*.tsx`, or in a package.
pub(super) fn folders(root: &Path, content: &str) -> Vec<PathBuf> {
    let is_named = |path: &&str| !path.starts_with('!') && (path.contains("../") || path.contains("node_modules/"));
    let paths = content.split(QUOTES).filter(is_named).map(|path| &path[path.find("../").unwrap_or_default()..]);
    // All packages together are too much to read, also for Tailwind.
    paths.map(|path| taken::start(root, path)).filter(|folder| !folder.ends_with("node_modules")).collect()
}

impl Tailwind3 {
    /// Files that import the config, not those that only say where it is.
    pub(super) fn importers(&self) -> impl Iterator<Item = &(String, String)> {
        let imports = |text: &str| {
            text.match_indices("tailwind.config").any(|(i, _)| {
                let start = text[..i].trim_end_matches(|c| !matches!(c, '"' | '\'' | '`' | '\n'));
                let start = start.trim_end_matches(['"', '\'', '`']).trim_end();
                ["from", "import", "import(", "require("].iter().any(|w| start.ends_with(w))
            })
        };
        self.code.iter().filter(move |(path, text)| *path != self.file && !path.ends_with(".css") && imports(text))
    }
}
