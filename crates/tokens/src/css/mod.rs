//! Reads theme variables from CSS. This is a small scanner, not a full CSS parser: it only needs
//! custom properties and the blocks they sit in.

mod imports;
#[cfg(test)]
mod tests;
mod theme;

pub use imports::{Import, around, declarations_inside, imports, inside, named, quoted, registered};
pub use theme::{Mode, Theme};

use std::borrow::Cow;
use std::ops::Range;

#[derive(Debug, Clone, PartialEq)]
pub struct Declaration {
    /// Enclosing selectors and at-rules, outermost first.
    pub context: Vec<String>,
    /// Name with the leading dashes, for example `--primary`.
    pub name: String,
    pub value: String,
    pub important: bool,
    pub offset: usize,
}

/// Where the comments of a stylesheet are. What looks like one inside quotes is text, as in `@source "../packages/*/src"`.
pub fn comments(css: &str) -> Vec<Range<usize>> {
    let (mut out, mut quote, mut at) = (Vec::new(), None, 0);
    let bytes = css.as_bytes();
    while let Some(byte) = bytes.get(at) {
        let mut next = at + 1;
        match (quote, byte) {
            (_, b'\\') => next += 1,
            // A quote without its other half ends with the line.
            (Some(q), b) if b == q || *b == b'\n' => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => quote = Some(byte),
            (None, b'/') if bytes[at..].starts_with(b"/*") => {
                next = css[at + 2..].find("*/").map_or(css.len(), |end| at + 2 + end + 2);
                out.push(at..next);
            }
            _ => {}
        }
        at = next;
    }
    out
}

/// Replaces comments with spaces so offsets stay correct. The same for the mark that some editors on Windows put in front.
pub fn without_comments(css: &str) -> String {
    let start = css.len() - css.trim_start_matches('\u{feff}').len();
    let (mut out, mut from) = (" ".repeat(start), start);
    for comment in comments(css) {
        out.push_str(&css[from..comment.start]);
        from = comment.end;
        out.extend(css[comment].bytes().map(|b| if b == b'\n' { '\n' } else { ' ' }));
    }
    out.push_str(&css[from..]);
    out
}

/// Replaces what stands between quotes with spaces, because `"var(--x)"` and `"#fff"` are only words there.
pub fn without_strings(value: &str) -> Cow<'_, str> {
    let (mut out, mut from) = (String::new(), 0);
    while let Some(open) = value[from..].find(['"', '\'']).map(|i| from + i) {
        let quote = value.as_bytes()[open];
        let mut is_escaped = false;
        let close = value.bytes().enumerate().skip(open + 1).find(|(_, b)| {
            let is_end = *b == quote && !is_escaped;
            is_escaped = *b == b'\\' && !is_escaped;
            is_end
        });
        let Some((close, _)) = close else { break };
        out.push_str(&value[from..=open]);
        out.push_str(&" ".repeat(close - open - 1));
        out.push(quote.into());
        from = close + 1;
    }
    if from == 0 { value.into() } else { (out + &value[from..]).into() }
}

/// All custom property declarations in a stylesheet.
pub fn declarations(css: &str) -> Vec<Declaration> {
    let mut all = properties(css);
    all.retain(|d| d.name.starts_with("--"));
    all
}

/// The first of `stops` from a place on that is not inside quotes, brackets or a comment.
pub fn find(css: &str, from: usize, stops: &[char]) -> Option<usize> {
    let (mut quote, mut depth, mut at) = (None, 0, from);
    while let Some(c) = css[at..].chars().next() {
        let mut step = c.len_utf8();
        match (quote, c) {
            (_, '\\') => step += css[at + 1..].chars().next().map_or(0, char::len_utf8),
            // A quote without its other half ends with the line.
            (Some(q), c) if c == q || c == '\n' => quote = None,
            (Some(_), _) => {}
            (None, '/') if css[at..].starts_with("/*") => step = css[at..].find("*/").map_or(css.len() - at, |e| e + 2),
            (None, '"' | '\'') => quote = Some(c),
            (None, c) if depth <= 0 && stops.contains(&c) => return Some(at),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            _ => {}
        }
        at += step;
    }
    None
}

/// The place of the next word, behind spaces and comments.
fn next(css: &str, mut at: usize) -> usize {
    loop {
        at += css[at..].len() - css[at..].trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}').len();
        if !css[at..].starts_with("/*") {
            return at;
        }
        at = css[at..].find("*/").map_or(css.len(), |end| at + end + 2);
    }
}

/// The place behind a block that opens here.
fn block_end(css: &str, open: usize) -> usize {
    let (mut depth, mut at) = (0, open);
    while let Some(i) = find(css, at, &['{', '}']) {
        depth += if css[i..].starts_with('{') { 1 } else { -1 };
        at = i + 1;
        if depth == 0 {
            return at;
        }
    }
    css.len()
}

/// Whether a rule is for every element that has the focus.
pub fn is_for_focus(d: &Declaration) -> bool {
    let is_global = |s: &str| matches!(s.trim(), ":focus-visible" | "*:focus-visible" | ":focus" | "*:focus" | ":where(:focus-visible)");
    d.context.last().is_some_and(|selector| selector.split(',').any(is_global))
}

/// True when a rule for every element shows focus in a way that `outline-none` does not undo.
pub fn has_global_focus_style(css: &str) -> bool {
    properties(css).iter().any(|d| {
        let visible = !matches!(d.value.as_str(), "none" | "0" | "unset" | "initial");
        // Utilities sit in a later layer than base styles, so a layered outline loses to them.
        let layered = d.context.iter().any(|c| c.starts_with("@layer"));
        is_for_focus(d) && visible && (d.name == "box-shadow" || !layered && matches!(d.name.as_str(), "outline" | "outline-width" | "outline-style"))
    })
}

/// Every declaration in a stylesheet.
pub fn properties(css: &str) -> Vec<Declaration> {
    let css = without_comments(css);
    let mut out = Vec::new();
    scan(&css, &mut |stack, place, opens| {
        let text = &css[place.clone()];
        let trimmed = text.trim_start();
        if let Some((name, value)) = trimmed.split_once(':')
            && !opens
            && !trimmed.starts_with('@')
        {
            let value = value.trim();
            // Written with or without a space.
            let plain = value.rsplit_once('!').filter(|(_, last)| last.trim().eq_ignore_ascii_case("important")).map(|(v, _)| v.trim_end());
            out.push(Declaration {
                context: stack.to_vec(),
                name: name.trim().to_string(),
                value: plain.unwrap_or(value).to_string(),
                important: plain.is_some(),
                offset: place.start + (text.len() - trimmed.len()),
            });
        }
    });
    out
}

/// Gets the blocks around a piece of a stylesheet, where the piece is, and whether a block starts behind it.
type Visit<'a> = dyn FnMut(&[String], Range<usize>, bool) + 'a;

/// Goes through a stylesheet without comments, and gives every line in it, and what stands in front of every block.
pub(crate) fn scan(css: &str, found: &mut Visit<'_>) {
    let mut stack: Vec<String> = Vec::new();
    let (mut start, mut quote, mut depth) = (0, None, 0i32);
    let mut escaped = false;
    for (i, c) in css.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match (quote, c) {
            (_, '\\') => escaped = true,
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            (None, '{') => {
                found(&stack, start..i, true);
                stack.push(css[start..i].split_whitespace().collect::<Vec<_>>().join(" "));
                (start, depth) = (i + 1, 0);
            }
            (None, ';') if depth <= 0 => {
                found(&stack, start..i, false);
                start = i + 1;
            }
            (None, '}') => {
                found(&stack, start..i, false);
                stack.pop();
                (start, depth) = (i + 1, 0);
            }
            _ => {}
        }
    }
}
