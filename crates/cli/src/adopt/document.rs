//! Reading and changing single places in a token file.

use super::MADE_FROM;
use serde_json::{Value, json};
use trueline_tokens::EXTENSION;
use trueline_tokens::dtcg::merge;

pub fn at<'v>(doc: &'v Value, path: &str) -> Option<&'v Value> {
    path.split('.').try_fold(doc, |v, key| v.get(key))
}

pub fn put(doc: &mut Value, path: &str, token: Value) {
    let mut slot = doc;
    for key in path.split('.') {
        if !slot.is_object() {
            *slot = json!({});
        }
        slot = &mut slot[key];
    }
    *slot = token;
}

/// Removes how a colour is written, and what is empty without that.
pub(super) fn drop_form(token: &mut Value) {
    let Some(all) = token.get_mut("$extensions").and_then(Value::as_object_mut) else { return };
    let ours = all.get_mut(EXTENSION).and_then(Value::as_object_mut);
    if ours.is_some_and(|o| o.shift_remove("form").is_some() && o.is_empty()) {
        all.shift_remove(EXTENSION);
    }
    if all.is_empty() {
        token.as_object_mut().expect("it has extensions").shift_remove("$extensions");
    }
}

/// Removes a token, and the groups that are empty without it.
pub fn remove(doc: &mut Value, path: &str) {
    let Some(group) = doc.as_object_mut() else { return };
    match path.split_once('.') {
        None => _ = group.shift_remove(path),
        Some((key, rest)) => {
            if let Some(child) = group.get_mut(key) {
                remove(child, rest);
                if child.as_object().is_some_and(|c| c.keys().all(|k| k.starts_with('$'))) {
                    group.shift_remove(key);
                }
            }
        }
    }
}

/// Every token in a file: path, token.
pub(super) fn tokens<'v>(doc: &'v Value, path: &str, out: &mut Vec<(String, &'v Value)>) {
    if doc.get("$value").is_some() {
        return out.push((path.to_string(), doc));
    }
    for (key, child) in doc.as_object().into_iter().flatten().filter(|(k, _)| !k.starts_with('$')) {
        tokens(child, &if path.is_empty() { key.clone() } else { format!("{path}.{key}") }, out);
    }
}

/// Adds the words of a comment to what a token is for.
pub fn describe(token: &mut Value, note: &str) {
    let known = token["$description"].as_str().map(|d| format!("{d} ")).unwrap_or_default();
    token["$description"] = json!(format!("{known}{note}"));
}

/// Takes away what the usual value of a token was made from. The app has a value of its own for it.
pub(super) fn drop_origin(token: &mut Value) {
    let about = token["$description"].as_str().and_then(|d| d.split_once(MADE_FROM)).map(|(about, _)| json!(about));
    if let Some(about) = about {
        token["$description"] = about;
    }
}

/// A token file that begins with what the app says about its theme.
pub(super) fn with_words(doc: Value, words: Option<&Vec<String>>) -> Value {
    let Some(words) = words else { return doc };
    let mut out = json!({ "$description": words.join(" ") });
    merge(&mut out, &doc);
    out
}
