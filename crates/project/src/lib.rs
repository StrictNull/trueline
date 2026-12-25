//! What the `design` folder of a project holds: its settings, its token files, and what is made from them.
//! Whoever calls this says how to read a file, so the command and the checker see the same thing, on disk and in an old commit.

use serde::de::{Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use trueline_tokens::dtcg::Problem;
use trueline_tokens::resolver::Resolver;

pub mod compose;
pub mod output;
pub mod packages;
pub mod settings;
pub mod shared;
pub mod source;

pub use output::{Output, State};
pub use settings::{Settings, Target};
pub use source::Source;

pub const SETTINGS: &str = "design/trueline.json";
/// Inside `design/`.
pub const RESOLVER: &str = "tokens.resolver.json";
/// Inside `design/`.
pub const VOICE: &str = "voice.yaml";
pub const LOCK: &str = "design/lock.json";

/// JSON as any other program reads it, such as package.json. Some editors on Windows put a mark in front of every file.
pub fn plain(text: &str) -> serde_json::Result<Value> {
    serde_json::from_str(text.trim_start_matches('\u{feff}'))
}

/// The lock file as JSON. When two branches changed the design, git leaves both versions in it.
pub fn lock(text: &str) -> Result<Value, String> {
    plain(text).map_err(|e| {
        if !text.lines().any(|l| l.starts_with("<<<<<<< ")) {
            return format!("{LOCK} is not valid JSON: {e}");
        }
        format!(
            "git left a conflict in {LOCK}. Keep either side, such as with `git checkout --theirs {LOCK}`, and run `trueline sync`. \
When a branch added components, run `trueline add` with their names too"
        )
    })
}

/// Reads JSON of which no group has the same name twice. Usually the last one counts, and the others are gone without a word.
/// What is wrong comes in words that go behind the name of the file.
pub fn json(text: &str) -> Result<Value, String> {
    let wrong = |e: serde_json::Error| match e.to_string().rsplit_once(" at line ") {
        Some((name, _)) if e.is_data() => {
            format!("has `{name}` twice in one group, the second time on line {}. Only the last one would count, so put the two together", e.line())
        }
        _ => format!("is not valid JSON: {e}"),
    };
    serde_json::from_str::<Once>(text.trim_start_matches('\u{feff}')).map_err(wrong)?;
    plain(text).map_err(wrong)
}

/// JSON that is only looked at.
struct Once;

impl<'de> Deserialize<'de> for Once {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        from.deserialize_any(Self)
    }
}

impl<'de> Visitor<'de> for Once {
    type Value = Self;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("JSON")
    }

    fn visit_unit<E>(self) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_str<E>(self, _: &str) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut all: A) -> Result<Self, A::Error> {
        while all.next_element::<Self>()?.is_some() {}
        Ok(self)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut all: A) -> Result<Self, A::Error> {
        let mut names = BTreeSet::new();
        while let Some(name) = all.next_key::<String>()? {
            if names.contains(&name) {
                return Err(A::Error::custom(name));
            }
            names.insert(name);
            all.next_value::<Self>()?;
        }
        Ok(self)
    }
}

/// Problems with tokens, one per line.
pub fn explain(problems: Vec<Problem>) -> String {
    let list: Vec<String> = problems.into_iter().map(|p| format!("{}: {}", p.path, p.message)).collect();
    format!("the tokens have a problem\n  {}", list.join("\n  "))
}

pub fn resolver(files: &BTreeMap<String, Value>) -> Result<Resolver<'_>, String> {
    let doc = files.get(RESOLVER).ok_or_else(|| format!("{RESOLVER} is missing"))?;
    Resolver::new(doc, |f| files.get(f).cloned().ok_or_else(|| "not found".to_string())).map_err(explain)
}

/// Every file that part of a resolver names, wherever it is.
pub fn sources(v: &Value) -> Vec<String> {
    match v {
        Value::Object(m) => {
            let own = m.get("$ref").and_then(Value::as_str).filter(|r| !r.starts_with('#')).map(str::to_string);
            own.into_iter().chain(m.values().flat_map(sources)).collect()
        }
        Value::Array(a) => a.iter().flat_map(sources).collect(),
        _ => Vec::new(),
    }
}

/// The resolver file of a project, on top of those of the designs it builds on. `read` gets paths in `design/`, and gives
/// nothing for a file that is not there.
pub fn document(settings: &Settings, read: impl Fn(&str) -> Result<Option<Value>, String>) -> Result<Value, String> {
    let own = read(RESOLVER)?;
    if settings.extends.is_empty() {
        return own.ok_or_else(|| format!("design/{RESOLVER} is missing"));
    }
    let copy = |source: &Source| {
        let folder = shared::folder(&source.name);
        let missing = || format!("the copy of {source} in design/{folder} is missing. `trueline sync` makes it again");
        Ok((folder.clone(), read(&format!("{folder}/{RESOLVER}"))?.ok_or_else(missing)?))
    };
    compose::compose(settings.extends.iter().map(copy).collect::<Result<_, String>>()?, own)
}

/// The resolver file and every file it names, by their path in `design/`.
pub fn token_files(settings: &Settings, read: impl Fn(&str) -> Result<Option<Value>, String>) -> Result<BTreeMap<String, Value>, String> {
    let doc = document(settings, &read)?;
    let mut files = BTreeMap::new();
    for name in sources(&doc) {
        let file = read(&name)?.ok_or_else(|| format!("design/{name} is missing, and design/{RESOLVER} names it"))?;
        files.insert(name, file);
    }
    files.insert(RESOLVER.into(), doc);
    Ok(files)
}

/// Where the words of a project can be, inside `design/`, and the design they come from when that is a shared one.
/// The first file that is there counts, as a whole.
pub fn voices(extends: &[Source]) -> impl Iterator<Item = (String, Option<&Source>)> {
    let shared = extends.iter().rev().map(|source| (format!("{}/{VOICE}", shared::folder(&source.name)), Some(source)));
    std::iter::once((VOICE.to_string(), None)).chain(shared)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_is_there_twice_is_refused() {
        assert_eq!(json(r#"{ "a": { "b": [{ "c": 1 }, { "c": 2 }] }, "b": null }"#).unwrap()["a"]["b"][1]["c"], 2);
        let said = json("{\n  \"a\": {\n    \"b\": 1,\n    \"c\": [],\n    \"b\": 2\n  }\n}").unwrap_err();
        assert_eq!(said, "has `b` twice in one group, the second time on line 5. Only the last one would count, so put the two together");
        assert!(json(r#"{ "text at line end": 1, "text at line end": 2 }"#).unwrap_err().starts_with("has `text at line end` twice in one group, "));
        assert!(json("{ \"a\": 1, }").unwrap_err().starts_with("is not valid JSON: "));
        assert!(json("{} {}").unwrap_err().starts_with("is not valid JSON: "));
    }
}
