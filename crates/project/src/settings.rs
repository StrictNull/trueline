//! `design/trueline.json`

use crate::{SETTINGS, Source};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use trueline_export::Format;
use trueline_export::tailwind::{DARK_VARIANT, Own};
use trueline_export::tailwind3::DARK_MODE;

pub const REACT: &str = "react-tailwind";
pub const REACT3: &str = "react-tailwind3";
/// Rules about good design, which people can have a reason to break. They only warn, and a project can turn them off.
pub const ADVICE: [&str; 6] = ["body-size", "font-count", "heading-order", "line-length", "main-action", "thin-text"];
/// In the folder for components: what Trueline's components are made of, where the project has its own version of a part. A button here
/// is no component of the project, so it has no contract.
pub const BESIDE: &str = "trueline";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub name: String,
    /// Designs that this one builds on. A later one wins from an earlier one, and the project's own tokens win from all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extends: Vec<Source>,
    /// How people start Trueline here, such as `bunx trueline`. Without it the guides say `npx trueline`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command: String,
    pub targets: Vec<Target>,
    /// Rules about good design that this project breaks on purpose, each with the reason.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub allow: BTreeMap<String, String>,
    /// The first number of the version of tailwind-merge that the project has. It is not in this file, so whoever opens
    /// the project says it.
    #[serde(skip)]
    pub merge: Option<u32>,
}

/// One place that gets generated files. Paths are inside the project, and empty when the adapter has no use for them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Target {
    /// `react-tailwind`, `react-tailwind3`, or a format of `trueline export`, such as `javafx`.
    pub adapter: String,
    /// Folder for components.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub components: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub css: String,
    /// The class helper.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub helper: String,
    /// The preset for the config of Tailwind 3.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub preset: String,
    /// Parts of Tailwind's own theme that this project does without, such as `--color-*`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub clear: Vec<String>,
    /// What the project goes on setting itself: variables such as `--primary`, and `@custom-variant dark`. With Tailwind 3
    /// that last one is `darkMode`. The tokens know their value, and the generated files leave them out.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keep: Vec<String>,
    /// Selectors of parts of a page where the project sets variables again, such as `.festival`, each with the names of tokens
    /// that point at one of those. The generated files write these names again there.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<String, Vec<String>>,
    /// Folder for the files of a format.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub folder: String,
}

/// Every format that `trueline export` knows.
pub fn formats() -> impl Iterator<Item = &'static Format> {
    trueline_export::FORMATS.iter().chain(trueline_native::FORMATS)
}

impl Target {
    /// The settings that this adapter needs.
    fn needs(&self) -> Option<&'static [&'static str]> {
        match self.adapter.as_str() {
            REACT => Some(&["components", "css", "helper"]),
            REACT3 => Some(&["components", "css", "helper", "preset"]),
            name => formats().any(|f| f.name == name).then_some(&["folder"]),
        }
    }

    fn check(&self) -> Result<(), String> {
        let name = &self.adapter;
        if name.is_empty() {
            return Err("a target has no `adapter`".into());
        }
        let needs = self.needs().ok_or_else(|| {
            let known: Vec<&str> = [REACT, REACT3].into_iter().chain(formats().map(|f| f.name)).collect();
            format!("there is no adapter called `{name}`. Use one of {}", known.join(", "))
        })?;
        let all = [
            ("components", &self.components), ("css", &self.css), ("helper", &self.helper), ("preset", &self.preset), ("folder", &self.folder),
        ];
        for (field, value) in all {
            match (needs.contains(&field), value.is_empty()) {
                (true, true) => return Err(format!("the target {name} needs `{field}`")),
                (false, false) => return Err(format!("the target {name} has no use for `{field}`. Remove it")),
                _ => {}
            }
        }
        let is_part = |c: &String| c.strip_prefix("--").and_then(|c| c.strip_suffix('*')).is_some_and(|c| c.chars().all(|c| c.is_ascii_lowercase() || c == '-'));
        let is_variable = |k: &String| k.strip_prefix("--").is_some_and(|k| !k.is_empty() && k.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_')));
        if let Some(wrong) = self.clear.iter().find(|c| !is_part(c) && !is_variable(c)) {
            return Err(format!("`clear` of the target {name} has `{wrong}`, and it takes names such as `--color-*` and `--shadow-2xl`"));
        }
        let dark = if name == REACT3 { DARK_MODE } else { DARK_VARIANT };
        if let Some(wrong) = self.keep.iter().find(|k| !is_variable(k) && *k != dark) {
            return Err(format!("`keep` of the target {name} has `{wrong}`, and it takes names such as `--primary`, and `{dark}`"));
        }
        if let Some(wrong) = self.parts.keys().find(|p| p.trim().is_empty() || p.contains(['{', '}', ';', '@'])) {
            return Err(format!("`parts` of the target {name} has `{wrong}`, and it takes a selector, such as `.festival`"));
        }
        if let Some(wrong) = self.parts.values().flatten().find(|k| !is_variable(k)) {
            return Err(format!("`parts` of the target {name} has `{wrong}`, and it takes names such as `--primary`"));
        }
        let react = &[REACT, REACT3][..];
        for (field, is_empty, users) in [("clear", self.clear.is_empty(), &[REACT][..]), ("keep", self.keep.is_empty(), react), ("parts", self.parts.is_empty(), react)] {
            if !is_empty && !users.contains(&name.as_str()) {
                return Err(format!("the target {name} has no use for `{field}`. Remove it"));
            }
        }
        // These files are written, so a path may not lead out of the project.
        let outside = |p: &String| p.starts_with(['/', '\\']) || p.contains(':') || p.split(['/', '\\']).any(|part| part == "..");
        match all.iter().find(|(_, value)| outside(value)) {
            Some((field, value)) => Err(format!("`{field}` of the target {name} is `{value}`, and it has to be a path inside the project")),
            None => Ok(()),
        }
    }

    /// What the stylesheet of the project does itself.
    pub fn own(&self) -> Own {
        Own { keep: self.keep.iter().cloned().collect(), parts: self.parts.clone() }
    }
}

impl Settings {
    pub fn read(value: Value) -> Result<Self, String> {
        let me: Self = serde_json::from_value(value).map_err(|e| format!("{SETTINGS}: {e}"))?;
        me.targets.iter().try_for_each(Target::check).map_err(|e| format!("{SETTINGS}: {e}"))?;
        if !me.command.is_empty() && !me.command.split(' ').any(|word| word.contains("trueline")) {
            return Err(format!("{SETTINGS}: `command` is `{}`, and it has to start Trueline, such as `bunx trueline`", me.command));
        }
        if let Some(wrong) = me.allow.keys().find(|rule| !ADVICE.contains(&rule.as_str())) {
            return Err(format!("{SETTINGS}: `allow` has `{wrong}`, and it only takes rules about design: {}", ADVICE.join(", ")));
        }
        if let Some((rule, _)) = me.allow.iter().find(|(_, why)| why.trim().chars().count() < 3) {
            return Err(format!("{SETTINGS}: `allow` has `{rule}` without a reason. Write why this project does it another way"));
        }
        // Some computers take Brand and brand for the same folder.
        let same = |a: &Source, b: &Source| a.name.eq_ignore_ascii_case(&b.name);
        let twin = me.extends.iter().enumerate().find_map(|(i, a)| Some((me.extends[..i].iter().find(|b| same(a, b))?, a)));
        if let Some((a, b)) = twin {
            return Err(format!("{SETTINGS}: {a} and {b} in `extends` would both have their copy in design/shared/{}. Give one of them another name", b.name));
        }
        Ok(me)
    }

    /// The app that gets components.
    pub fn target(&self) -> Result<&Target, String> {
        if let Some(target) = self.targets.iter().find(|t| t.adapter == REACT) {
            return Ok(target);
        }
        if self.targets.iter().any(|t| t.adapter == REACT3) {
            return Err("this app uses Tailwind 3, and the components need Tailwind 4. Tokens and checks work here".into());
        }
        Err(format!("{SETTINGS} has no target with the adapter {REACT}, which components need"))
    }

    /// A text for people and agents, with the commands of this project.
    pub fn words(&self, text: &str) -> String {
        if self.command.is_empty() { text.into() } else { text.replace("npx trueline", &self.command) }
    }

    /// The React app, whichever Tailwind it uses.
    pub fn react(&self) -> Option<&Target> {
        self.targets.iter().find(|t| matches!(t.adapter.as_str(), REACT | REACT3))
    }

    /// The version of Tailwind that the words for agents are about.
    pub fn tailwind(&self) -> u32 {
        if self.react().is_some_and(|t| t.adapter == REACT3) { 3 } else { 4 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_advice_can_be_turned_off_and_with_a_reason() {
        let read = |allow: Value| Settings::read(json!({ "name": "shop", "targets": [], "allow": allow }));
        assert_eq!(read(json!({ "font-count": "The brand book has three." })).unwrap().allow.len(), 1);
        assert!(read(json!({ "font-count": " " })).unwrap_err().contains("without a reason"));
        assert!(read(json!({ "contrast-text": "We like it." })).unwrap_err().contains("only takes rules about design: body-size, "));
    }

    #[test]
    fn a_mistake_in_a_target_is_explained() {
        let read = |target: Value| Settings::read(json!({ "name": "shop", "targets": [target] }));
        let web = json!({ "adapter": "react-tailwind", "components": "src/ui", "css": "src/t.css", "helper": "src/t.ts" });
        let settings = read(web.clone()).unwrap();
        assert_eq!(serde_json::to_value(&settings).unwrap()["targets"][0], web, "empty settings are left out");
        assert!(read(json!({ "adapter": "javafx", "folder": "src/main/resources/design" })).is_ok());
        for (target, want) in [
            (json!({ "css": "a.css" }), "has no `adapter`"),
            (json!({ "adapter": "vue" }), "no adapter called `vue`. Use one of react-tailwind, react-tailwind3, tailwind"),
            (json!({ "adapter": "react-tailwind", "components": "a", "css": "b" }), "needs `helper`"),
            (json!({ "adapter": "javafx", "folder": "a", "css": "b" }), "has no use for `css`"),
            (json!({ "adapter": "javafx", "folder": "../a" }), "inside the project"),
            (json!({ "adapter": "javafx", "folder": "/a" }), "inside the project"),
            (json!({ "adapter": "javafx", "map": "a" }), "unknown field `map`"),
            (json!({ "adapter": "react-tailwind", "components": "a", "css": "b", "helper": "c", "clear": ["--color-*; }"] }), "takes names such as `--color-*` and `--shadow-2xl`"),
            (json!({ "adapter": "javafx", "folder": "a", "clear": ["--color-*"] }), "has no use for `clear`"),
            (json!({ "adapter": "react-tailwind", "components": "a", "css": "b", "helper": "c", "keep": ["primary"] }), "takes names such as `--primary`"),
            (json!({ "adapter": "javafx", "folder": "a", "keep": ["--primary"] }), "has no use for `keep`"),
            (json!({ "adapter": "javafx", "folder": "a", "parts": { ".festival": ["--ink"] } }), "has no use for `parts`"),
            (json!({ "adapter": "react-tailwind", "components": "a", "css": "b", "helper": "c", "parts": { ".a { } b": ["--ink"] } }), "takes a selector, such as `.festival`"),
            (json!({ "adapter": "react-tailwind", "components": "a", "css": "b", "helper": "c", "parts": { ".festival": ["ink"] } }), "takes names such as `--primary`"),
            (json!({ "adapter": "react-tailwind3", "components": "a", "css": "b", "helper": "c", "preset": "d", "keep": ["@custom-variant dark"] }), "and `darkMode`"),
        ] {
            let error = read(target).unwrap_err();
            assert!(error.starts_with("design/trueline.json: ") && error.contains(want), "{error}");
        }
    }

    #[test]
    fn a_mistake_in_extends_is_explained() {
        let read = |extends: Value| Settings::read(json!({ "name": "shop", "extends": extends, "targets": [] }));
        let settings = read(json!(["../brand", "@acme/design"])).unwrap();
        assert_eq!(settings.extends.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["brand", "acme-design"]);
        assert_eq!(serde_json::to_value(&settings).unwrap()["extends"], json!(["../brand", "@acme/design"]));
        for (extends, want) in [
            (json!(["/srv/brand"]), "`/srv/brand` in `extends` is a path that only works on one computer"),
            (json!(["../brand", "@acme/design", "git@acme.com:acme/Brand.git#v1"]), "../brand and git@acme.com:acme/Brand.git#v1 in `extends` would both"),
        ] {
            let error = read(extends).unwrap_err();
            assert!(error.starts_with("design/trueline.json: ") && error.contains(want), "{error}");
        }
    }
}
