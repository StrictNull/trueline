//! A component in the names and folders of this project.

use super::library::{Own, file, imports, names, own_in_example, place, plain, uses};
use super::theme_switch::{KEYS, Key, SETS, attribute, theme_key};
use crate::app::App;
use crate::app::taken::dark_classes;
use crate::commands::new::draft;
use crate::design::project::{self, Project};
use serde_json::Value;
use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use trueline_check::component::contract_name;
use trueline_check::names::renamed;
use trueline_export::fingerprint;
use trueline_export::tailwind::{DARK_VARIANT, OTHER_DARK};
use trueline_project::settings::{BESIDE, Target};
use trueline_tokens::names::{css_variable, theme_variable};
use trueline_tokens::resolver::Resolver;

/// The variables that have another name in this project than usual: usual name, own name. A colour is in here twice, as
/// `--muted` and as the `--color-muted` that Tailwind reads. `dark:` is in here when the app has one of its own.
fn own_names(project: &Project, resolver: &Resolver) -> Result<BTreeMap<String, String>, String> {
    let tokens = resolver.resolve(&resolver.inputs()[0]).map_err(|p| project::explain(vec![p]))?;
    let mut out = BTreeMap::new();
    for (path, t) in &tokens.tokens {
        let (usual, own) = (css_variable(path, &Value::Null), css_variable(path, &t.extensions));
        if usual != own {
            out.insert(theme_variable(&usual, &t.kind), theme_variable(&own, &t.kind));
            out.insert(usual, own);
        }
    }
    if project.settings.target()?.keep.iter().any(|k| k == DARK_VARIANT) {
        out.insert(DARK.into(), format!("{OTHER_DARK}:"));
    }
    Ok(out)
}

pub(super) const DARK: &str = "dark:";
pub(super) const SWITCH: &str = "theme-switch";
const CONTRACTS: &str = "design/contracts";
pub(super) const EXAMPLES: &str = "design/examples";

/// Classes and variables with the names of this project. `bg-muted` is a class, and `bg-muted-foreground` is another one.
pub(super) fn with_names(text: &str, names: &BTreeMap<String, String>) -> String {
    let in_name = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    let own = |word: &str| -> Option<String> {
        if let Some(name) = word.strip_prefix("--") {
            // `--text-label-md--line-height` belongs to `--text-label-md`.
            let end = name.find("--").map_or(word.len(), |i| i + 2);
            return Some(format!("{}{}", names.get(&word[..end])?, &word[end..]));
        }
        match word.strip_prefix('-') {
            Some(class) => renamed(class, names).map(|c| format!("-{c}")),
            None => renamed(word, names),
        }
    };
    let mut text = text.to_string();
    if let Some(own) = names.get(DARK) {
        let places: Vec<usize> = dark_classes(&text).collect();
        places.into_iter().rev().for_each(|i| text.replace_range(i..i + DARK.len(), own));
    }
    let mut out = String::with_capacity(text.len());
    for part in text.split_inclusive(|c| !in_name(c)) {
        let word = part.trim_end_matches(|c| !in_name(c));
        match own(word).filter(|_| !names.is_empty()) {
            Some(name) => out += &format!("{name}{}", &part[word.len()..]),
            None => out += part,
        }
    }
    out
}

/// The file that an import of a component leads to. Some projects have `button/index.tsx`, and some computers take `Button.tsx` for
/// `button.tsx`.
pub fn code(root: &Path, folder: &str, name: &str) -> Option<String> {
    let find = |folder: &str, names: &[String]| {
        let all: Vec<String> = fs::read_dir(root.join(folder)).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        let named = |name: &String| all.iter().filter(|f| f.eq_ignore_ascii_case(name)).max_by_key(|f| *f == name);
        names.iter().find_map(named).map(|f| format!("{folder}/{f}"))
    };
    let files = |name: &str| ["tsx", "jsx", "ts", "js"].map(|end| format!("{name}.{end}"));
    find(folder, &files(name)).or_else(|| find(&find(folder, &[name.to_string()])?, &files("index")))
}

/// The file in a project that a contract is about. Many teams write `ProductCard.tsx` for `product-card`.
pub fn component(root: &Path, folder: &str, name: &str) -> Option<String> {
    let list = |folder: &str| -> Vec<String> {
        let mut all: Vec<_> = fs::read_dir(root.join(folder)).into_iter().flatten().flatten().map(|e| format!("{folder}/{}", e.file_name().to_string_lossy())).collect();
        all.sort();
        all
    };
    // `ProductCard.stories.tsx` and `ProductCard.test.tsx` only show it.
    let is_plain = |file: &str| file.rsplit('/').next().is_some_and(|name| name.matches('.').count() == 1);
    let is_it = |file: &String| (file.ends_with(".tsx") || file.ends_with(".jsx")) && is_plain(file) && contract_name(file) == name;
    code(root, folder, name).or_else(|| {
        let own = list(folder).into_iter().filter(|f| !f.ends_with(&format!("/{BESIDE}")));
        own.flat_map(|f| if root.join(&f).is_dir() { list(&f) } else { vec![f] }).find(is_it)
    })
}

/// A project that gets components.
pub(super) struct Here<'a> {
    app: &'a App,
    project: &'a Project,
    target: &'a Target,
    names: BTreeMap<String, String>,
    /// What sets the theme, where that is no class.
    attribute: Option<String>,
    /// The name under which the project remembers the theme. Only the theme switch asks for it.
    key: OnceCell<Option<Key>>,
    pub(super) own: Own,
}

impl<'a> Here<'a> {
    /// `replaced` are the ones for which the project gives up its own version.
    pub(super) fn new(app: &'a App, project: &'a Project, replaced: &[&str]) -> Result<Self, String> {
        let resolver = project.resolver()?;
        let (names, attribute) = (own_names(project, &resolver)?, attribute(&resolver));
        let mut here = Self { app, project, target: project.settings.target()?, names, attribute, key: OnceCell::new(), own: Own::new() };
        let mut left = self::names();
        left.retain(|n| !replaced.contains(n));
        // A component comes after its parts, because where those are decides what its file says.
        while let Some(at) = left.iter().position(|n| uses("components", n).all(|part| !left.contains(&part))) {
            let name = left.remove(at);
            if let Some(file) = here.own_file(name) {
                here.own.insert(name, file);
            }
        }
        Ok(here)
    }

    /// Another name than the usual one under which the project remembers the theme.
    pub(super) fn key(&self) -> Option<&Key> {
        self.key.get_or_init(|| theme_key(self.app, &self.component(SWITCH))).as_ref().filter(|key| key.name != "theme")
    }

    /// The file with the name of a component that somebody else wrote. A contract without a component is about one in another folder.
    fn own_file(&self, name: &str) -> Option<String> {
        let contract = format!("{CONTRACTS}/{name}.yaml");
        let file = code(&self.project.root, &self.target.components, name).or_else(|| self.now(&contract).map(|_| contract))?;
        let known = self.project.lock["components"][name]["files"][&file].is_string();
        let is_ours = || self.files(name).get(&file).is_some_and(|text| self.now(&file) == Some(fingerprint(text)));
        (!known && !is_ours()).then_some(file)
    }

    /// The fingerprint of a file of the project. A draft that `trueline new` wrote says nothing yet, so it is as good as none.
    pub(super) fn now(&self, path: &str) -> Option<String> {
        let now = fingerprint(&project::text_of(&self.project.root.join(path))?);
        let name = path.strip_prefix(CONTRACTS).and_then(|file| file.strip_prefix('/')?.strip_suffix(".yaml"));
        name.is_none_or(|name| now != fingerprint(&draft(name))).then_some(now)
    }

    /// The file of a component from its place, such as `trueline/button`. One that is there as `Button.tsx` keeps that name.
    pub(super) fn component(&self, place: &str) -> String {
        let file = format!("{}/{place}.tsx", self.target.components);
        code(&self.project.root, &self.target.components, place).filter(|now| now.eq_ignore_ascii_case(&file)).unwrap_or(file)
    }

    /// The files of one component in this project: path, text. Beside the project's own there is only the component, because a contract
    /// or an example with this name would be about the other one.
    pub(super) fn files(&self, place: &str) -> BTreeMap<String, String> {
        let name = plain(place);
        let is_beside = place != name;
        let local = |kind: &str, end: &str, path: String| {
            let (text, folder) = (file(kind, &format!("{name}.{end}"))?, path.rsplit_once('/')?.0);
            let mut out = with_names(text, &self.names).replace("\"@trueline/cn\"", &format!("\"{}\"", self.app.import(folder, &self.target.helper)));
            for import in imports(text).filter_map(|i| i.strip_prefix("@trueline/ui/")) {
                let to = self.app.import(folder, &self.component(&self::place(import, &self.own)));
                out = out.replace(&format!("\"@trueline/ui/{import}\""), &format!("\"{to}\""));
            }
            if let Some(attribute) = &self.attribute {
                out = SETS.iter().fold(out, |text, (class, own)| text.replace(class, &own.replace("data-theme", attribute)));
            }
            if let Some(key) = self.key().filter(|_| name == SWITCH && kind == "components") {
                out = KEYS.iter().fold(out, |text, place| text.replace(place, &place.replace("theme", &key.name)));
            }
            Some((path, out))
        };
        let mut out: BTreeMap<String, String> = local("components", "tsx", self.component(place)).into_iter().collect();
        if is_beside {
            let why = format!("// Only for the components from Trueline, because this project has its own {name}.\n");
            out.values_mut().for_each(|text| text.insert_str(0, &why));
            return out;
        }
        out.extend(local("contracts", "yaml", format!("{CONTRACTS}/{name}.yaml")));
        if own_in_example(name, &self.own).is_empty() {
            out.extend(local("examples", "tsx", format!("{EXAMPLES}/{name}.tsx")));
        }
        out
    }

    /// The files of a component that the project wrote or changed itself.
    pub(super) fn theirs(&self, place: &str) -> Vec<String> {
        let (known, own) = (&self.project.lock["components"][place]["files"], self.own.get(place));
        let is_theirs = |path: &str, text: &str| self.now(path).is_some_and(|now| now != fingerprint(text) && known[path] != now.as_str());
        // `Button.tsx` can be read as `button.tsx` too, and is still one file.
        let is_other = |path: &str| own.is_none_or(|own| !own.eq_ignore_ascii_case(path));
        let changed = self.files(place).into_iter().filter(|(path, text)| is_other(path) && is_theirs(path, text)).map(|(path, _)| path);
        let mut all: Vec<String> = changed.chain(own.cloned()).collect();
        all.sort();
        all
    }
}

/// The example of a component as it would be in this project. Nothing when it shows one that the project has in its own version.
pub fn example(app: &App, project: &Project, name: &str) -> Result<Option<String>, String> {
    Ok(Here::new(app, project, &[])?.files(name).remove(&format!("{EXAMPLES}/{name}.tsx")))
}
