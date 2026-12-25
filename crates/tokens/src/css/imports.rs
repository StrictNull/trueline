//! What a stylesheet imports, and what it asks of those files.

use super::{Declaration, block_end, declarations, find, next, without_comments};
use crate::cascade::split;
use std::ops::Range;

/// An `@import` that brings in a file.
#[derive(Debug, Clone, PartialEq)]
pub struct Import<'c> {
    /// All of it, with the `;`.
    pub place: Range<usize>,
    pub name: &'c str,
    /// What it asks of the file, as blocks.
    pub around: Vec<String>,
    /// It stands behind a rule.
    pub is_late: bool,
    /// Its name is in a `url()`.
    pub is_url: bool,
}

/// The words in quotes that a text starts with, and what stands behind them.
pub fn quoted(text: &str) -> Option<(&str, &str)> {
    let quote = text.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    text[1..].split_once(quote)
}

/// The names behind a rule such as `@plugin`, outside of comments.
pub fn named<'c>(css: &'c str, rule: &str) -> Vec<&'c str> {
    let (mut out, mut at) = (Vec::new(), 0);
    while let Some(next) = find(css, at, &['@']) {
        out.extend(css[next..].strip_prefix(rule).and_then(|rest| quoted(rest.trim_start())).map(|(name, _)| name));
        at = next + 1;
    }
    out
}

/// The variables that a rule such as `@property --angle { … }` makes.
pub fn registered(css: &str) -> impl Iterator<Item = &str> {
    let places = css.match_indices("@property").map(|(i, rule)| css[i + rule.len()..].trim_start());
    places.filter_map(|rest| rest.split(|c: char| c.is_whitespace() || c == '{').next()).filter(|name| name.starts_with("--"))
}

/// The name in `"theme.css"`, `url("theme.css")` or `url(theme.css)`, what stands behind it, and whether it is in a `url()`.
fn imported(text: &str) -> Option<(&str, &str, bool)> {
    let text = &text[next(text, 0)..];
    if let Some((name, behind)) = quoted(text) {
        return Some((name, behind, false));
    }
    let inside = text.get(..4).filter(|start| start.eq_ignore_ascii_case("url(")).map(|_| text[4..].trim_start())?;
    let (name, behind) = quoted(inside).map(|(name, rest)| Some((name, rest.split_once(')')?.1))).unwrap_or_else(|| inside.split_once(')'))?;
    Some((name.trim_end(), behind, true))
}

/// Every `@import` that brings in a file. Behind a rule Tailwind 4 only follows a name in quotes, and a browser follows none, so
/// a `url()` does nothing there. With Tailwind 3 it does, because webpack takes all of them to the top of the file.
pub fn imports(css: &str, tailwind: u32) -> Vec<Import<'_>> {
    let (mut out, mut is_late) = (Vec::new(), false);
    let Some(last) = css.rfind("@import") else { return out };
    let mut at = next(css, 0);
    while at <= last {
        // The last line of a file needs no `;`.
        let end = find(css, at, &[';', '{']).unwrap_or(css.len());
        let is_block = css[end..].starts_with('{');
        let behind = if is_block { block_end(css, end) } else { (end + 1).min(css.len()) };
        if let Some((name, asks, is_url)) = css[at..end].strip_prefix("@import").and_then(imported)
            && !is_block && !name.is_empty() && !(is_late && is_url && tailwind > 3)
        {
            out.push(Import { place: at..behind, name, around: around(&without_comments(asks)), is_late, is_url });
        }
        is_late |= is_block;
        at = next(css, behind);
    }
    out
}

/// What stands behind the name in an `@import`, as the blocks that say the same around the rules of that file, the outer
/// one first: `layer(base) print` gives `@media print` and `@layer base`.
pub fn around(import: &str) -> Vec<String> {
    let (mut layer, mut supports, mut media) = (None, None, Vec::new());
    for word in split(import, char::is_whitespace) {
        let (name, inside) = word.split_once('(').map_or((word, None), |(name, rest)| (name, rest.strip_suffix(')')));
        match (name.to_ascii_lowercase().as_str(), inside) {
            // Settings for Tailwind.
            ("source" | "theme" | "prefix", Some(_)) | ("important" | "reference", None) => {}
            ("layer", name) if media.is_empty() => layer = Some(format!("@layer {}", name.unwrap_or_default().trim()).trim_end().to_string()),
            ("supports", Some(what)) if media.is_empty() => {
                supports = Some(if what.starts_with('(') { format!("@supports {what}") } else { format!("@supports ({what})") });
            }
            _ => media.push(word),
        }
    }
    let media = (!media.is_empty()).then(|| format!("@media {}", media.join(" ")));
    supports.into_iter().chain(media).chain(layer).collect()
}

/// A stylesheet inside these blocks.
pub fn inside(around: &[String], css: &str) -> String {
    let css = css.trim_start_matches('\u{feff}');
    if around.is_empty() { css.to_string() } else { format!("{} {{ {css}\n{}", around.join(" { "), "}".repeat(around.len())) }
}

/// The declarations of a stylesheet that has these blocks around it. Every one keeps its place in the file.
pub fn declarations_inside(around: &[String], css: &str) -> Vec<Declaration> {
    let mut all = declarations(css);
    all.iter_mut().for_each(|d| _ = d.context.splice(0..0, around.iter().cloned()));
    all
}
