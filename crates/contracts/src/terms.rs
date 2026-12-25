//! Finds web terms, which would make a contract useless for a native platform.

use serde_json::Value;
use trueline_tokens::dtcg::Problem;

/// Element names that mean nothing else. `button`, `table` and `label` are ordinary words too.
const ELEMENTS: [&str; 24] = [
    "div", "span", "a", "p", "ul", "ol", "li", "h1", "h2", "h3", "h4", "h5", "h6", "img", "svg", "tr", "td", "th", "thead",
    "tbody", "tfoot", "nav", "br", "hr",
];

const PROSE: [&str; 5] = ["summary", "description", "note", "do", "avoid"];

fn unit(word: &str) -> bool {
    let word = word.trim_start_matches('-');
    let digits = word.len() - word.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.').len();
    digits > 0 && matches!(&word[digits..], "px" | "rem" | "em" | "pt" | "vh" | "vw" | "ch" | "%")
}

fn hex(word: &str, prose: bool) -> bool {
    word.strip_prefix('#').is_some_and(|h| {
        // "#1234" in a sentence can be an order number.
        matches!(h.len(), 3 | 4 | 6 | 8)
            && h.chars().all(|c| c.is_ascii_hexdigit())
            && (!prose || h.chars().any(|c| c.is_ascii_alphabetic()))
    })
}

/// The web term in a text and what kind of thing it is.
fn find(text: &str, prose: bool) -> Option<(String, &'static str)> {
    for word in text.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '"' | '`')) {
        let word = word.trim_end_matches(['.', ':', '!', '?']).trim_start_matches('(');
        let bare = word.trim_end_matches(')');
        let kind = if unit(bare) && !(prose && bare.ends_with('%')) || hex(bare, prose) {
            "a fixed value"
        } else if ["rgb(", "rgba(", "hsl(", "oklch(", "calc(", "var("].iter().any(|f| word.starts_with(f)) || bare.starts_with("--") && bare.len() > 2 {
            "a CSS value"
        } else if bare.starts_with("aria-") || !prose && bare.starts_with("data-") {
            "an attribute name"
        } else if matches!(bare, "className" | "class" | "tabIndex" | "tabindex") && !(prose && bare == "class") || is_handler(bare) {
            "a web property"
        } else if !prose && ELEMENTS.contains(&bare) || is_tag(word) {
            "an element name"
        } else {
            continue;
        };
        return Some((if kind == "a CSS value" { word } else { bare }.to_string(), kind));
    }
    None
}

/// `onClick`, `onKeyDown`
fn is_handler(word: &str) -> bool {
    word.strip_prefix("on").is_some_and(|r| r.starts_with(|c: char| c.is_ascii_uppercase()) && r.chars().all(|c| c.is_ascii_alphabetic()))
}

/// `<div>`
fn is_tag(word: &str) -> bool {
    word.strip_prefix('<').is_some_and(|r| r.trim_start_matches('/').starts_with(|c: char| c.is_ascii_alphabetic()))
}

pub fn check(path: &str, value: &Value, prose: bool, out: &mut Vec<Problem>) {
    let mut report = |text: &str, prose: bool| {
        if let Some((term, kind)) = find(text, prose) {
            let fix = match kind {
                "a fixed value" | "a CSS value" => "Use a token path, or describe it in words",
                "an element name" => "Use the name of the part or the role",
                _ => "Say what it does instead, such as \"gets its name from the label\"",
            };
            out.push(Problem::new(path, format!("`{term}` is {kind}, which only exists on the web. {fix}.")));
        }
    };
    match value {
        // A sentence outside the prose fields is still a sentence.
        Value::String(s) => report(s, prose || s.contains(' ')),
        Value::Array(list) => list.iter().enumerate().for_each(|(i, v)| check(&format!("{path}.{i}"), v, prose, out)),
        Value::Object(map) => {
            for (key, v) in map {
                let here = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
                // A component may be called `data-table`.
                if here == "name" {
                    continue;
                }
                if let Some((term, kind)) = find(key, false) {
                    out.push(Problem::new(&here, format!("`{term}` is {kind}, which only exists on the web. Use a name that fits every platform.")));
                    continue;
                }
                check(&here, v, prose || PROSE.contains(&key.as_str()), out);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values() {
        for bad in ["12px", "1.5rem", "-4px", "#fff", "rgb(0", "var(--x)", "--primary", "aria-label", "data-open", "className", "onClick", "div", "50%", "li"] {
            assert!(find(bad, false).is_some(), "{bad}");
        }
        for ok in ["button", "label", "table", "color.action.{variant}.bg", "2", "sm", "2xl", "once", "header", "read-only", "on", "#"] {
            assert_eq!(find(ok, false), None, "{ok}");
        }
    }

    #[test]
    fn sentences() {
        for bad in ["Use `aria-label` here.", "At least 44px high.", "Put it in a <div>.", "Set className on it.", "White (#fff) text", "Uses var(--ring)."] {
            assert!(find(bad, true).is_some(), "{bad}");
        }
        for ok in [
            "Good for data-heavy pages.", "Shows order #1234 and a class of tickets.", "Up to 50% off.", "One a day, on hover.",
            "Start with a verb, such as \"Save changes\".", "A table (or list) of p values.", "Ends with a dash -- like this.",
        ] {
            assert_eq!(find(ok, true), None, "{ok}");
        }
    }
}
