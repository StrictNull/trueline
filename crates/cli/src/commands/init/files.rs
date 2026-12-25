//! Every file that `init` makes or changes, by its path.

use super::draft::{Draft, Now};
use super::report::Say;
use super::{few, share_helper};
use crate::app::slashes;
use crate::design::project::{self, LOCK, Output};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use trueline_export::guide;
use trueline_recipe::Recipe;
use trueline_tokens::dtcg;
use trueline_tokens::resolver::Resolver;

pub(super) fn files(now: &Now, draft: &Draft, recipe: &Recipe, resolver: &Resolver, say: &mut Say) -> Result<BTreeMap<String, String>, String> {
    let Now { app, look, code, three, .. } = *now;
    let inside = |p: &Path| slashes(p.strip_prefix(&app.root).unwrap_or(p));
    let mut files: BTreeMap<String, String> = draft.tokens.iter().map(|(path, v)| (format!("design/{path}"), dtcg::format(v))).collect();
    files.insert("design/trueline.json".into(), dtcg::format(&serde_json::to_value(&draft.settings).map_err(|e| e.to_string())?));
    if three.is_none() {
        files.insert("design/contracts/.gitkeep".into(), String::new());
    }
    files.insert("design/voice.yaml".into(), include_str!("../../../../../templates/voice.yaml").into());
    // The class helper needs two packages. An app that does not have them gets it with its first component.
    let is_old = draft.settings.merge.is_some_and(|v| v < 2);
    if is_old {
        let command = app.install([format!("tailwind-merge@{}", if three.is_some() { 2 } else { 3 })]).unwrap_or_default();
        say(format!("This app has tailwind-merge 1, and the class helper of Trueline needs a later version, so it was left out. Run `{command}` and `trueline sync` to get it."))?;
    }
    let has_packages = !is_old && ["clsx", "tailwind-merge"].iter().all(|p| app.dependency(p).is_some());
    let mut outputs = draft.outputs.clone();
    project::free(&app.root, &outputs, &Value::Null).map_err(project::unwritten)?;
    outputs.retain(|path, _| has_packages || *path != draft.target().helper);
    // With this, `trueline restyle` can tell what the project changed by hand.
    let mut lock = project::lock(&outputs);
    lock["recipe"] = json!({ "code": recipe.code(), "version": env!("CARGO_PKG_VERSION") });
    files.insert(LOCK.into(), dtcg::format(&lock));
    for (path, output) in &outputs {
        if let Output::File(text) = output {
            files.insert(path.clone(), text.clone());
        }
    }
    files.extend(draft.sheets.iter().map(|(path, text)| (inside(path), text.clone())));
    files.extend(three.iter().zip(&draft.config).map(|(three, settled)| (three.file.clone(), settled.config.clone())));
    let section = draft.settings.words(&guide::agents_section(&resolver, draft.settings.tailwind()).map_err(project::explain)?);
    files.extend([project::agents(&app.root, &section).map_err(project::unwritten)?]);
    files.extend(project::claude(&app.root).map_err(project::unwritten)?);
    let helper = draft.target().helper.replace("/trueline.ts", "/utils.ts");
    if let Ok(text) = fs::read_to_string(app.root.join(&helper)).map(|t| if has_packages { t } else { String::new() }) {
        let other = code.merged_differently(&look.own_utilities());
        match share_helper(&text) {
            Some(_) if !other.is_empty() => {
                say(format!("{helper} keeps its own `cn`, because the one in {} knows your names and would give {} another look in places. New code can use the new one.",
                    draft.target().helper, few(&other, 3)))?;
            }
            Some(new) => _ = files.insert(helper, new),
            None if ["twMerge", "tailwind-merge"].iter().any(|w| text.contains(w)) => {
                say(format!("{helper} merges classes in its own way. Let it use `cn` from ./trueline, or names such as text-label-md get lost."))?;
            }
            None => {}
        }
    }
    Ok(files)
}
