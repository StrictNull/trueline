//! What turns a theme on: a class, an attribute or the system.

use super::variables::ENDS;
use trueline_tokens::cascade::split;
use trueline_tokens::resolver::Resolver;

pub(super) fn is_trigger(trigger: &str) -> bool {
    let (media, element) = parts(trigger);
    !element.contains(ENDS) && media.is_none_or(|m| m.starts_with("@media") && !m.contains(ENDS))
}

/// What switches a mode on in the browser.
pub fn triggers(resolver: &Resolver, modifier: &str, context: &str) -> Vec<String> {
    if let Some(own) = resolver.selectors(modifier, context) {
        // `.dark, .night` are two.
        let each = |t: &str| match (parts(t), split(parts(t).1, |c| c == ',')) {
            (_, one) if one.len() < 2 => vec![t.to_string()],
            ((media, _), all) => all.into_iter().map(|e| media.map_or(e.into(), |m| format!("{m} {{ {e} }}"))).collect(),
        };
        return own.into_iter().flat_map(each).collect();
    }
    match (modifier, context) {
        ("theme", c @ ("dark" | "light")) => vec![format!(".{c}")],
        ("contrast", "more") => vec!["@media (prefers-contrast: more)".into(), "[data-contrast=\"more\"]".into()],
        ("motion", "reduced") => vec!["@media (prefers-reduced-motion: reduce)".into(), "[data-motion=\"reduced\"]".into()],
        (m, c) => vec![format!("[data-{m}=\"{c}\"]")],
    }
}

/// The media query of a trigger, if it has one, and the element that it is about.
pub(crate) fn parts(trigger: &str) -> (Option<&str>, &str) {
    if !trigger.starts_with('@') {
        return (None, trigger);
    }
    let (media, element) = trigger.split_once('{').unwrap_or((trigger, ":root"));
    (Some(media.trim()), element.trim_end_matches('}').trim())
}

/// What a selector asks of the page itself, such as `[data-theme="dark"]` in `:root[data-theme="dark"]`. `None` when it can also
/// be a part of the page.
pub(super) fn of_page(element: &str) -> Option<&str> {
    let asks = element.strip_prefix(":root").or_else(|| element.strip_prefix("html"))?;
    let is_one = || split(asks, |c| c.is_whitespace() || matches!(c, '>' | '+' | '~')).len() == 1;
    (asks.is_empty() || asks.starts_with(['.', '#', '[', ':']) && is_one()).then_some(asks)
}
