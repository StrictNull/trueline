//! The design that a project would get, and what it would change in the app.

use super::advice::{Trouble, date_words};
use super::base;
use crate::adopt::{Adopted, Bounds, Look, adopt, differences};
use crate::app::styles;
use crate::app::tailwind3::{PRESET, Settled, Tailwind3};
use crate::app::taken::{Code, SPACING};
use crate::app::{App, relative, slashes};
use crate::design::project::{self, Output, Settings, Target};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use trueline_export::tailwind3;
use trueline_export::tailwind::Tailwind;
use trueline_project::settings::{REACT, REACT3};
use trueline_recipe::Recipe;
use trueline_tokens::css;
use trueline_tokens::names::{NAMESPACES, namespace, other_name};

/// The word that the code has, with the name that the token got: `text-ui-success` for `text-success`.
pub(super) fn renamed(word: &str, variable: &str) -> String {
    let name = namespace(variable).map_or(variable.trim_start_matches('-'), |(_, name)| name);
    word.rfind(name).map_or_else(|| other_name(variable), |i| format!("{}ui-{}", &word[..i], &word[i..]))
}

/// The first class with the name of a variable: `bg-primary` for `--color-primary`.
pub(super) fn class(variable: &str) -> Option<String> {
    let (space, name) = namespace(variable)?;
    let (_, starts) = NAMESPACES.iter().find(|(start, _)| *start == space)?;
    Some(format!("{}{name}", starts.split(',').next()?))
}

/// Everything that init would write.
pub(super) struct Draft {
    pub(super) settings: Settings,
    pub(super) tokens: BTreeMap<String, Value>,
    pub(super) outputs: BTreeMap<String, Output>,
    /// Stylesheets of the app, as they will be.
    pub(super) sheets: BTreeMap<PathBuf, String>,
    /// All stylesheets, in the order in which later rules win.
    after: Vec<styles::Sheet>,
    /// For an app that keeps its look.
    pub(super) adopted: Option<Adopted>,
    /// For an app on Tailwind 3.
    pub(super) config: Option<Settled>,
}

/// What is known about an app before anything is written.
pub(super) struct Now<'n> {
    pub(super) app: &'n App,
    /// The stylesheet with Tailwind in it.
    pub(super) entry: &'n Path,
    pub(super) look: &'n Look,
    pub(super) code: &'n Code,
    pub(super) three: Option<&'n Tailwind3>,
}

impl Draft {
    pub(super) fn new(now: &Now, recipe: &Recipe, is_new: bool, bounds: &Bounds) -> Result<Self, String> {
        let Now { app, entry, look, code, three } = *now;
        let design = three.map_or_else(|| Ok(recipe.files()), |three| three.design(recipe.files(), is_new))?;
        let mut adopted = if is_new { None } else { Some(adopt(look, &design, bounds)?) };
        // With Tailwind 3 the variables are still in the stylesheet, and so are the comments.
        if let Some(a) = adopted.as_mut().filter(|_| three.is_none()) {
            date_words(app, a);
        }
        if let (Some(three), Some(a)) = (three, &mut adopted) {
            three.finish(&mut a.files, &mut a.moved)?;
            a.sheets.remove(&app.root.join(&three.file));
            a.left.retain(|name| three.is_in_a_stylesheet(name));
        }
        let (components, lib) = app.folders();
        let helper = format!("{lib}/trueline.ts");
        let mut target = match three {
            Some(_) => {
                let css = slashes(entry.strip_prefix(&app.root).unwrap_or(entry));
                Target { adapter: REACT3.into(), components, css, helper, preset: PRESET.into(), ..Target::default() }
            }
            None => Target { adapter: REACT.into(), components, css: "design/trueline.css".into(), helper, ..Target::default() },
        };
        let (tokens, mut sheets) = match &adopted {
            Some(a) => {
                target.clear = a.clear.clone();
                (a.files.clone(), a.sheets.clone())
            }
            None => (design, BTreeMap::new()),
        };
        let mut classes = BTreeSet::new();
        let (settings, outputs) = {
            let resolver = project::resolver(&tokens)?;
            if let Some(a) = &adopted {
                // What stays, and has the name of something that would be written.
                let css = Tailwind::unchecked(&resolver, three.is_some()).map_err(project::explain)?;
                let names = if three.is_some() { tailwind3::kept(&css) } else { css.names() };
                classes = tailwind3::classes(&css);
                let stay = a.left.iter().chain(&bounds.keep).chain(look.fonts_from_outside());
                target.keep = stay.filter(|n| names.contains(*n)).cloned().collect::<BTreeSet<_>>().into_iter().collect();
                // The new names follow the colours that the app has on a part of a page.
                let follow = |(part, sets): (String, BTreeSet<String>)| (part, css.followers(&sets, &|name| !look.sets(name)));
                let mut parts: BTreeMap<String, Vec<String>> = look.parts().into_iter().map(follow).collect();
                let all = parts.clone();
                for (part, names) in &mut parts {
                    // `.dark .festival` is a `.festival` too.
                    let is_in = |other: &str| !part.contains(',') && part.strip_suffix(other).is_some_and(|rest| rest.ends_with(' '));
                    names.retain(|name| !all.iter().any(|(other, names)| is_in(other) && names.contains(name)));
                }
                parts.retain(|_, names| !names.is_empty());
                target.parts = parts;
            }
            let command = Some(app.command()).filter(|c| c != "npx trueline").unwrap_or_default();
            let merge = app.major("tailwind-merge");
            let settings = Settings { name: app.name(), extends: Vec::new(), command, targets: vec![target.clone()], allow: Default::default(), merge };
            let outputs = settings.outputs(&resolver)?;
            (settings, outputs)
        };
        // For Tailwind 3 it has the place for the generated part already.
        let now = || look.sheets.iter().find(|s| s.path == entry).map(|s| s.css.clone()).ok_or_else(|| format!("{} cannot be read", entry.display()));
        let mut css = sheets.remove(entry).map_or_else(now, Ok)?;
        if is_new && !css::properties(&css).iter().any(|d| d.context.last().is_some_and(|c| c == "body")) {
            css = format!("{}\n{}", styles::finished(&css), base(three.is_some_and(Tailwind3::follows_system)));
        }
        if three.is_some() {
            css = outputs[&target.css].text(Some(&css));
        } else {
            css = styles::add_import(&css, &relative(entry.parent().unwrap_or(&app.root), &app.root.join(&target.css)));
        }
        sheets.insert(entry.to_path_buf(), css);
        let mut planned = sheets.clone();
        planned.extend(outputs.iter().filter(|(p, _)| three.is_none() || **p != target.css).map(|(p, output)| (app.root.join(p), output.text(None))));
        let after = styles::load(&app.root, entry, if three.is_some() { 3 } else { 4 }, &planned);
        let config = match (three, &adopted) {
            (Some(three), Some(a)) => Some(three.settle(&a.moved, &classes, &outputs[PRESET].text(None), &after, code)?),
            (Some(three), None) => Some(three.start(&outputs[PRESET].text(None))?),
            _ => None,
        };
        Ok(Self { settings, tokens, outputs, sheets, after, adopted, config })
    }

    /// What this draft would change: names that the app uses for something else, and what looks different.
    pub(super) fn compare(&self, now: &Now, bounds: &mut Bounds) -> Trouble {
        let mut out = Trouble::default();
        let Some(adopted) = &self.adopted else { return out };
        if let Some(config) = &self.config {
            for wrong in &config.wrong {
                // A class with the name of a token goes on without one. A variable stays in the stylesheet.
                out.goes_on |= if wrong.is_class { bounds.avoid.insert(wrong.name.clone()) } else { bounds.narrow(now.look, &wrong.name, true) };
                out.wrong.entry(wrong.name.clone()).or_insert_with(|| wrong.what.clone());
            }
            // Of a name that something in the config may give, nobody can say that it means nothing.
            out.taken = config.taken.clone();
            out.taken.retain(|name, _| !config.decided.contains(name));
        } else {
            let after = now.look.with(&self.after);
            out.wrong = differences(now.look, &after);
            for name in out.wrong.keys() {
                out.goes_on |= bounds.narrow(now.look, name, adopted.names.contains(name));
            }
            out.taken = now.code.taken(&now.look.sheets, &now.look.theme, &after);
        }
        for name in out.taken.keys().filter(|n| *n != SPACING) {
            // One of the app itself, as in `@theme reference`, where `var()` does not know it, can stay where it is.
            out.goes_on |= bounds.avoid.insert(name.clone()) || now.look.sets(name) && bounds.keep.insert(name.clone());
        }
        // Nothing looks different with these. Only the words about the token would be wrong.
        out.decided.extend(self.config.iter().flat_map(|c| &c.decided).filter(|name| bounds.avoid.insert((*name).clone())).cloned());
        out
    }

    pub(super) fn target(&self) -> &Target {
        &self.settings.targets[0]
    }
}
