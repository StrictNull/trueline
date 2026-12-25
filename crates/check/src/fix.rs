//! Applies the replacements that look and work the same, so nobody has to review them.

use crate::finding::{By, Finding};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    pub file: String,
    pub line: usize,
    pub from: String,
    pub to: String,
}

/// What Trueline may replace by itself. The rest needs an agent or a person.
fn replacement(f: &Finding) -> Option<&str> {
    f.fix.as_ref().filter(|x| x.by == By::Trueline)?.replace.as_deref()
}

/// The files of an app that change, by their path, with their new text. And what changes in them.
pub fn apply<'a>(root: &Path, findings: impl IntoIterator<Item = &'a Finding>) -> Result<(BTreeMap<String, String>, Vec<Change>), String> {
    let mut files = BTreeMap::<&str, Vec<&Finding>>::new();
    for f in findings.into_iter().filter(|f| replacement(f).is_some()) {
        files.entry(&f.file).or_default().push(f);
    }
    let (mut texts, mut out) = (BTreeMap::new(), Vec::new());
    for (file, list) in files {
        let text = fs::read_to_string(root.join(file)).map_err(|e| format!("{file}: {e}"))?;
        let (text, changes) = rewrite(&text, &list);
        texts.insert(file.to_string(), text);
        out.extend(changes);
    }
    Ok((texts, out))
}

fn rewrite(text: &str, findings: &[&Finding]) -> (String, Vec<Change>) {
    let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
    let (mut out, mut changes, mut done) = (String::with_capacity(text.len()), Vec::new(), 0);
    let mut places: Vec<(usize, &Finding)> = findings.iter().map(|f| (starts[f.line - 1] + f.column - 1, *f)).collect();
    places.sort_by_key(|(at, _)| *at);
    for (at, f) in places {
        let Some(to) = replacement(f).filter(|_| at >= done && text.get(at..).is_some_and(|rest| rest.starts_with(&f.found))) else { continue };
        out.push_str(&text[done..at]);
        out.push_str(to);
        done = at + f.found.len();
        changes.push(Change { file: f.file.clone(), line: f.line, from: f.found.clone(), to: to.to_string() });
    }
    out.push_str(&text[done..]);
    (out, changes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::{Fix, Level, Status};

    fn f(line: usize, column: usize, found: &str, by: By, to: &str) -> Finding {
        Finding {
            rule: "raw-size", level: Level::Block, status: Status::New, file: "a".into(), line, column, found: found.into(),
            message: String::new(), wcag: None, fix: Fix::replace(by, to), contrast: None,
        }
    }

    #[test]
    fn replaces_by_position() {
        let text = "// p-[1rem] stays\n<p a=\"æ p-[1rem] mt-[2rem]\"/>\n<p a=\"p-[1rem]\"/>";
        let list = [
            f(3, 7, "p-[1rem]", By::Trueline, "p-4"),
            f(2, 10, "p-[1rem]", By::Trueline, "p-4"),
            f(2, 19, "mt-[2rem]", By::Agent, "mt-8"),
            // Something that is no longer there, or in the middle of a letter.
            f(1, 1, "gone", By::Trueline, "x"), f(2, 8, "p-[1rem]", By::Trueline, "x"),
        ];
        let (out, changes) = rewrite(text, &list.iter().collect::<Vec<_>>());
        assert_eq!(out, "// p-[1rem] stays\n<p a=\"æ p-4 mt-[2rem]\"/>\n<p a=\"p-4\"/>");
        assert_eq!(changes.iter().map(|c| c.line).collect::<Vec<_>>(), [2, 3]);
    }
}
