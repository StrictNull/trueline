//! The fixed words of the contract format, and the nearest one to a typing mistake.

/// The summary that `trueline new` writes, for a person or an agent to replace.
pub const UNFINISHED: &str = "What it is for, in one sentence. Say what to use instead when it does not fit.";

pub const CATEGORIES: [&str; 6] = ["forms", "actions", "overlays", "navigation", "display", "feedback"];

pub const TYPES: [&str; 3] = ["boolean", "text", "number"];

pub const STATES: [&str; 15] = [
    "rest", "hover", "focus", "pressed", "disabled", "loading", "checked", "mixed", "selected", "open", "closed", "invalid",
    "read-only", "empty", "expanded",
];

/// What a part can take from the tokens.
pub const PROPERTIES: [&str; 19] = [
    "background", "color", "border", "border-width", "radius", "shadow", "opacity", "height", "width", "min-height",
    "max-width", "padding", "gap", "icon-size", "text", "transition", "focus-ring", "layer", "blur",
];

pub const ROLES: [&str; 26] = [
    "button", "link", "textbox", "checkbox", "radio", "radiogroup", "switch", "slider", "spinbutton", "combobox", "listbox",
    "menu", "dialog", "alertdialog", "tablist", "tooltip", "table", "status", "alert", "progressbar", "navigation", "region",
    "group", "separator", "image", "none",
];

pub const KEYS: [&str; 14] = [
    "Enter", "Space", "Escape", "Tab", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Home", "End", "PageUp", "PageDown",
    "Backspace", "Delete",
];

pub const ACTIONS: [&str; 11] =
    ["activate", "toggle", "open", "close", "next", "previous", "first", "last", "select", "increase", "decrease"];

/// Letters that have to be added, removed, replaced or swapped to get from one word to the other.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows = vec![(0..=b.len()).collect::<Vec<usize>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let mut best = (rows[i - 1][j] + 1).min(row[j - 1] + 1).min(rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            row.push(best);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}

/// The name that was probably meant. `None` when nothing is close.
pub fn nearest<'a>(word: &str, names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let limit = (word.len() / 3).clamp(1, 3);
    names
        .into_iter()
        .filter(|n| n.len().abs_diff(word.len()) <= limit)
        .map(|n| (distance(word, n), n))
        .filter(|(d, _)| *d <= limit)
        .min_by_key(|(d, _)| *d)
        .map(|(_, n)| n)
}

/// `Did you mean x?`, or the whole list when nothing is close.
pub fn suggest(word: &str, names: &[&str]) -> String {
    match nearest(word, names.iter().copied()) {
        Some(n) => format!("Did you mean `{n}`?"),
        None => format!("Use one of: {}.", names.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_was_meant() {
        for (word, want) in [
            ("primry", Some("primary")), ("priamry", Some("primary")), ("primary", Some("primary")),
            ("buton", None), ("xyz", None), ("primary-foregroud", Some("primary-foreground")),
        ] {
            assert_eq!(nearest(word, ["primary", "primary-foreground", "secondary"]), want, "{word}");
        }
        assert_eq!(suggest("pressd", &STATES), "Did you mean `pressed`?");
        assert!(suggest("sideways", &STATES).starts_with("Use one of: rest, hover"));
    }
}
