//! Single tokens in a token file.

use serde_json::{Value, json};
use trueline_tokens::EXTENSION;
use trueline_tokens::dtcg::reference;

/// One token in a file.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub path: String,
    /// Its own type, or that of a group around it. Empty when the file does not say.
    pub kind: String,
    pub token: Value,
}

fn collect(doc: &Value, path: &str, kind: &str, out: &mut Vec<Entry>) {
    let kind = doc["$type"].as_str().unwrap_or(kind);
    if is_token(doc) {
        return out.push(Entry { path: path.into(), kind: kind.into(), token: doc.clone() });
    }
    for (path, child) in children(doc, path) {
        collect(child, &path, kind, out);
    }
}

/// Everything in a group, with its path.
fn children<'d>(doc: &'d Value, path: &str) -> impl Iterator<Item = (String, &'d Value)> {
    let is_child = |(key, v): &(&String, &Value)| (!key.starts_with('$') || *key == "$root") && v.is_object();
    doc.as_object().into_iter().flatten().filter(is_child).map(move |(key, child)| (below(path, key), child))
}

/// What people and other tools wrote beside tokens and groups, with the path that it is about.
pub fn notes(doc: &Value, path: &str, out: &mut Vec<(String, String)>) {
    let others = doc["$extensions"].as_object().into_iter().flatten().filter(|(tool, _)| *tool != EXTENSION);
    let own = doc.as_object().into_iter().flatten().filter(|(key, _)| matches!(key.as_str(), "$description" | "$deprecated"));
    out.extend(others.chain(own).map(|(key, note)| (path.to_string(), format!("{key} {note}"))));
    if !is_token(doc) {
        children(doc, path).for_each(|(path, child)| notes(child, &path, out));
    }
}

pub fn is_token(doc: &Value) -> bool {
    doc.get("$value").or(doc.get("$ref")).is_some()
}

/// The path of something in a group.
pub fn below(group: &str, key: &str) -> String {
    if group.is_empty() { key.into() } else { format!("{group}.{key}") }
}

/// Every token in a file, in its order.
pub fn all(doc: &Value) -> Vec<Entry> {
    let mut out = Vec::new();
    collect(doc, "", "", &mut out);
    out
}

/// Sets a token, and names its type when no group around it does.
pub fn put(doc: &mut Value, entry: Entry) {
    let (mut slot, mut inherited) = (doc, None);
    for key in entry.path.split('.') {
        if !slot.is_object() {
            *slot = json!({});
        }
        inherited = slot["$type"].as_str().map(str::to_string).or(inherited);
        slot = &mut slot[key];
    }
    *slot = entry.token;
    let is_reference = reference(&slot["$value"]).is_some();
    if !slot["$type"].is_null() || inherited.as_ref() != Some(&entry.kind) && !is_reference && !entry.kind.is_empty() {
        slot["$type"] = json!(entry.kind);
    }
}
