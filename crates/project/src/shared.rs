//! Copies of shared designs, in `design/shared/<name>`. They are committed, so nobody needs the source or a network
//! to build a project, and the lock file says what they should hold.

use crate::compose::inside;
use crate::{RESOLVER, SETTINGS, Settings, Source, State, VOICE, document, explain, resolver, sources, voices};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use trueline_export::fingerprint;
use trueline_tokens::dtcg;

/// Every file of a copy as text, by its path in the folder of the copy.
pub type Files = BTreeMap<String, String>;

/// The folder of a copy, inside `design/`.
pub fn folder(name: &str) -> String {
    format!("shared/{name}")
}

/// Reads a file below a folder. A link could lead anywhere, so there may be none on the way.
pub fn read_file(folder: &Path, path: &str) -> Result<Option<String>, String> {
    let mut at = folder.to_path_buf();
    for part in path.split('/') {
        at.push(part);
        match fs::symlink_metadata(&at) {
            Ok(m) if m.is_symlink() => return Err(format!("{} is a link, and a shared design cannot have links in it", at.display())),
            Ok(_) => {}
            Err(_) => return Ok(None),
        }
    }
    if !at.is_file() {
        return Err(format!("{} is not a file", at.display()));
    }
    fs::read_to_string(&at).map(Some).map_err(|e| format!("{}: {e}", at.display()))
}

/// What a project copies from a design: the resolver file, every token file it names and the words. A design that builds
/// on others is copied with their files in it. `read` gets paths in the `design` folder of the source.
pub fn pack(read: impl Fn(&str) -> Result<Option<String>, String>) -> Result<Files, String> {
    let json = |path: &str| -> Result<Option<Value>, String> {
        let Some(text) = read(path)? else { return Ok(None) };
        crate::json(&text).map(Some).map_err(|e| format!("design/{path} {e}"))
    };
    let settings = json("trueline.json")?.ok_or_else(|| format!("it has no {SETTINGS}, so it is not a shared design"))?;
    let settings = Settings::read(settings)?;
    let doc = document(&settings, json)?;
    // Someone can name another version there and forget to get it.
    let lock = read("lock.json")?.map(|text| crate::lock(&text)).transpose()?.unwrap_or_default();
    for source in &settings.extends {
        let copy = folder(&source.name);
        if !compare(source, &lock["shared"][&source.name], |path| read(&format!("{copy}/{path}")).ok().flatten()).is_empty() {
            return Err(format!(
                "the copy of {source} in design/{copy} is not the one that its settings name. Run `trueline sync` in that design first"
            ));
        }
    }
    let (mut texts, mut files) = (Files::new(), BTreeMap::new());
    for name in sources(&doc) {
        let path = inside(&name).ok_or_else(|| format!("design/{RESOLVER}: `{name}` leads out of the design folder"))?;
        // Other tools read files such as CLAUDE.md in any folder.
        if ![".json", ".tokens"].iter().any(|end| path.ends_with(end)) || path.split('/').any(|part| part.starts_with('.')) {
            return Err(format!("design/{RESOLVER}: `{name}` is not the name of a token file, such as `tokens/semantic.json`"));
        }
        let text = read(path)?.ok_or_else(|| format!("design/{path} is missing, and design/{RESOLVER} names it"))?;
        files.insert(name.clone(), crate::json(&text).map_err(|e| format!("design/{path} {e}"))?);
        texts.insert(path.into(), text);
    }
    let own = if settings.extends.is_empty() { read(RESOLVER)? } else { None };
    texts.insert(RESOLVER.into(), own.unwrap_or_else(|| dtcg::format(&doc)));
    files.insert(RESOLVER.into(), doc);
    if let Some(voice) = voices(&settings.extends).find_map(|(path, _)| read(&path).transpose()) {
        texts.insert(VOICE.into(), voice?);
    }
    check(&files)?;
    Ok(texts)
}

/// A design with a mistake stays out, because the mistake would be in every project that builds on it.
fn check(files: &BTreeMap<String, Value>) -> Result<(), String> {
    let resolver = resolver(files)?;
    for input in resolver.inputs() {
        resolver.usable(&input).map_err(explain)?;
    }
    Ok(())
}

/// What the lock file says about a copy. `mark` is the commit or the version.
pub fn record(source: &Source, mark: Option<&(&'static str, String)>, files: &Files) -> Value {
    let mut out = json!({ "source": source.text() });
    if let Some((kind, value)) = mark {
        out[kind] = json!(value);
    }
    out["files"] = files.iter().map(|(path, text)| (path.clone(), json!(fingerprint(text)))).collect::<serde_json::Map<_, _>>().into();
    out
}

/// The files of a copy that the lock file knows, with their fingerprints. The lock file comes with the repository too,
/// so a path that leads out of the copy is left out.
pub fn known(entry: &Value) -> impl Iterator<Item = (&str, &str)> {
    let files = entry["files"].as_object().into_iter().flatten();
    files.filter_map(|(path, print)| Some((inside(path).filter(|p| p == path)?, print.as_str()?)))
}

/// What is wrong with the copy of a design, going by the lock file: a path in the copy, and why.
pub fn faults(root: &Path, source: &Source, lock: &Value) -> Vec<(String, State)> {
    let copy = root.join("design").join(folder(&source.name));
    compare(source, &lock["shared"][&source.name], |path| read_file(&copy, path).ok().flatten())
}

/// `entry` is what the lock file says about this copy, and `read` gets paths in the copy.
fn compare(source: &Source, entry: &Value, read: impl Fn(&str) -> Option<String>) -> Vec<(String, State)> {
    if read(RESOLVER).is_none() {
        return vec![(RESOLVER.into(), State::Missing)];
    }
    if entry["source"] != source.text() || !known(entry).any(|(path, _)| path == RESOLVER) {
        return vec![(RESOLVER.into(), State::Stale)];
    }
    let state = |(path, print): (&str, &str)| match read(path) {
        None => Some((path.to_string(), State::Missing)),
        Some(text) if fingerprint(&text) != print => Some((path.to_string(), State::Edited)),
        Some(_) => None,
    };
    known(entry).filter_map(state).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn design(settings: Value) -> BTreeMap<&'static str, String> {
        let number = |v: i64| json!({ "$type": "number", "$value": v });
        [
            ("trueline.json", settings),
            (RESOLVER, json!({
                "version": "2025-10-01",
                "sets": { "semantic": { "sources": [{ "$ref": "./tokens/semantic.json" }] } },
                "resolutionOrder": [{ "$ref": "#/sets/semantic" }]
            })),
            ("tokens/semantic.json", json!({ "gap": number(4) })),
            ("shared/base/tokens.resolver.json", json!({
                "version": "2025-10-01",
                "sets": { "semantic": { "sources": [{ "$ref": "base.json" }] } },
                "resolutionOrder": [{ "$ref": "#/sets/semantic" }]
            })),
            ("shared/base/base.json", json!({ "gap": number(1), "line": number(2) })),
            ("tokens/unused.json", json!({})),
        ].map(|(name, v)| (name, v.to_string())).into()
    }

    fn pack_from(files: &BTreeMap<&str, String>) -> Result<Files, String> {
        pack(|path| Ok(files.get(path).cloned()))
    }

    #[test]
    fn a_copy_has_the_files_that_the_resolver_names() {
        let mut brand = design(json!({ "name": "brand", "targets": [] }));
        let copy = pack_from(&brand).unwrap();
        assert_eq!(copy.keys().collect::<Vec<_>>(), [RESOLVER, "tokens/semantic.json"]);
        assert_eq!(copy[RESOLVER], brand[RESOLVER], "the text stays as it is");
        brand.insert(VOICE, "case: sentence\n".into());
        assert_eq!(pack_from(&brand).unwrap()[VOICE], "case: sentence\n");
    }

    #[test]
    fn a_design_that_builds_on_another_is_copied_with_it() {
        let mut brand = design(json!({ "name": "brand", "extends": ["../base"], "targets": [] }));
        brand.insert("shared/base/voice.yaml", "case: title\n".into());
        let files = ["tokens.resolver.json", "base.json"].map(|f| (f.to_string(), brand[format!("shared/base/{f}").as_str()].clone())).into();
        brand.insert("lock.json", json!({ "shared": { "base": record(&Source::read("../base").unwrap(), None, &files) } }).to_string());
        let copy = pack_from(&brand).unwrap();
        assert_eq!(copy.keys().collect::<Vec<_>>(), ["shared/base/base.json", RESOLVER, "tokens/semantic.json", VOICE]);
        let doc: Value = serde_json::from_str(&copy[RESOLVER]).unwrap();
        assert_eq!(sources(&doc), ["shared/base/base.json", "./tokens/semantic.json"]);
        assert_eq!(copy[VOICE], "case: title\n", "the words come from below when the design has none of its own");
        let mut edited = brand.clone();
        edited.insert("shared/base/base.json", json!({}).to_string());
        assert!(pack_from(&edited).unwrap_err().contains("the copy of ../base in design/shared/base is not the one that its settings name"));
        brand.remove("shared/base/tokens.resolver.json");
        assert!(pack_from(&brand).unwrap_err().contains("the copy of ../base in design/shared/base is missing"));
    }

    #[test]
    fn a_design_with_a_mistake_is_not_copied() {
        let good = design(json!({ "name": "brand", "targets": [] }));
        for (file, text, want) in [
            ("trueline.json", None, "is not a shared design"),
            ("trueline.json", Some("{}".to_string()), "missing field"),
            (RESOLVER, None, "design/tokens.resolver.json is missing"),
            (RESOLVER, Some(good[RESOLVER].replace("./tokens/semantic.json", "../secret.json")), "leads out of the design folder"),
            (RESOLVER, Some(good[RESOLVER].replace("./tokens/semantic.json", "CLAUDE.md")), "`CLAUDE.md` is not the name of a token file"),
            (RESOLVER, Some(good[RESOLVER].replace("./tokens/semantic.json", ".claude/settings.json")), "is not the name of a token file"),
            ("tokens/semantic.json", None, "design/tokens/semantic.json is missing"),
            ("tokens/semantic.json", Some("{".into()), "design/tokens/semantic.json is not valid JSON: EOF"),
            ("tokens/semantic.json", Some(r#"{ "gap": {}, "gap": {} }"#.into()), "design/tokens/semantic.json has `gap` twice in one group"),
            ("tokens/semantic.json", Some(r#"{ "gap": { "$value": "{gone}" } }"#.into()), "points to gone, which does not exist"),
        ] {
            let mut brand = good.clone();
            match text {
                Some(text) => _ = brand.insert(file, text),
                None => _ = brand.remove(file),
            }
            let error = pack_from(&brand).unwrap_err();
            assert!(error.contains(want), "{error}");
        }
    }

    #[test]
    fn tells_what_is_wrong_with_a_copy() {
        let source = Source::read("../brand").unwrap();
        let files: Files = [(RESOLVER, "{}"), ("a.json", "1"), ("b.json", "2")].map(|(a, b)| (a.to_string(), b.to_string())).into();
        let entry = record(&source, Some(&("version", "1.2.0".into())), &files);
        assert_eq!((&entry["source"], &entry["version"]), (&json!("../brand"), &json!("1.2.0")));
        let faults = |source: &Source, files: &Files| compare(source, &entry, |path| files.get(path).cloned());
        assert_eq!(faults(&source, &files), []);
        let mut now = files.clone();
        now.insert("a.json".into(), "9".into());
        now.remove("b.json");
        assert_eq!(faults(&source, &now), [("a.json".to_string(), State::Edited), ("b.json".to_string(), State::Missing)]);
        assert_eq!(faults(&Source::read("../../brand").unwrap(), &files), [(RESOLVER.to_string(), State::Stale)]);
        assert_eq!(faults(&source, &Files::new()), [(RESOLVER.to_string(), State::Missing)]);
        let odd = json!({ "files": { "../../x": "1", "/etc/x": "1", "./a": "1", "a": "1" } });
        assert_eq!(known(&odd).collect::<Vec<_>>(), [("a", "1")]);
    }
}
