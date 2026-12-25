//! Comments that allow something, with a reason.

use super::Lines;
use crate::source::Comment;

pub(super) struct Allow {
    pub(super) rules: Vec<String>,
    pub(super) reason: bool,
    pub(super) line: usize,
    pub(super) applies_to: usize,
    pub(super) start: usize,
}

pub(super) fn allows(src: &str, comments: &[Comment], lines: &Lines) -> Vec<Allow> {
    let rows: Vec<&str> = src.lines().collect();
    comments.iter().filter_map(|c| {
        let body = c.text.trim_start_matches('*').trim().strip_prefix("trueline-allow")?;
        let (rules, reason) = body.split_once(':').unwrap_or((body, ""));
        let line = lines.at(c.start).0;
        // The next line that is not blank and not only a comment.
        let end = lines.at(c.end.saturating_sub(1)).0;
        let applies_to = (end..rows.len())
            .find(|i| {
                let r = rows[*i].trim();
                !r.is_empty() && !["//", "/*", "{/*"].iter().any(|c| r.starts_with(c))
            })
            .map_or(end, |i| i + 1);
        Some(Allow {
            rules: rules.split([',', ' ']).map(str::trim).filter(|r| !r.is_empty()).map(str::to_string).collect(),
            reason: reason.trim().len() >= 3,
            line,
            applies_to,
            start: c.start,
        })
    }).collect()
}
