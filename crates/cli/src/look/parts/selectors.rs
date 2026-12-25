//! Which elements a rule in a stylesheet is about.

use super::Part;
use super::kinds::is_screen_high;
use crate::app::styles::{Origin, Sheet};
use crate::look::paint::{Names, Paint, ends, painted, paints};
use std::collections::{BTreeSet, HashMap};
use trueline_tokens::cascade::{by_layer, split};

/// `.dark .card` and `[data-theme="dark"] .card` are about `.card` in the dark theme.
fn in_theme(selector: &str) -> (&str, bool) {
    let (first, rest) = selector.split_once(' ').unwrap_or((selector, ""));
    let at = first.rfind(['.', '[']).filter(|at| {
        let mark = first[*at..].replace(['"', '\''], "");
        matches!(mark.as_str(), ".dark" | ".theme-dark") || mark.starts_with("[data-") && mark.ends_with("=dark]")
    });
    match at {
        Some(_) if !rest.is_empty() => (rest, true),
        Some(0) => (":root", true),
        Some(at) => (&first[..at], true),
        None => (selector, false),
    }
}

/// The themes in which a line of a stylesheet counts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum When {
    Always,
    Dark,
    Light,
}

/// The selectors of a line with what is around them filled in, and when it counts. None for a line that depends on something
/// else, such as the width of the screen.
pub fn selectors(context: &[String]) -> Vec<(String, When)> {
    let (mut all, mut when) = (vec![String::new()], When::Always);
    for part in context {
        let (name, rest) = part.split_once(' ').unwrap_or((part, ""));
        let own = match (name, rest.replace(' ', "").as_str()) {
            // What an older browser gets instead says nothing about the others.
            ("@supports", rest) if rest.starts_with("not") => return Vec::new(),
            ("@layer" | "@supports", _) => continue,
            ("@media", "(prefers-color-scheme:dark)") | ("@variant", "dark") => {
                when = When::Dark;
                continue;
            }
            ("@media", "(prefers-color-scheme:light)") => {
                when = When::Light;
                continue;
            }
            ("@utility", _) => format!(".{rest}"),
            _ if name.starts_with('@') => return Vec::new(),
            _ => part.clone(),
        };
        let inside = |outer: &String| -> Vec<String> {
            split(&own, |c| c == ',').into_iter().map(str::trim).map(|s| match (outer.is_empty(), s.contains('&')) {
                (_, true) => s.replace('&', outer),
                (true, _) => s.to_string(),
                _ => format!("{outer} {s}"),
            }).collect()
        };
        all = all.iter().flat_map(inside).collect();
    }
    all.retain(|s| !s.is_empty());
    all.iter().map(|s| in_theme(s)).map(|(s, night)| (s.to_string(), if night { When::Dark } else { when })).collect()
}

/// Nothing but classes, with or without an element in front: `.btn`, `a.btn.large`.
pub(super) fn is_by_class(selector: &str) -> bool {
    selector.contains('.') && selector.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Every rule of the app's own stylesheets. Rules for a class count where the class is used, and others once.
pub(super) fn rules(sheets: &[Sheet], own: &Names) -> Vec<Part> {
    let (mut found, mut over_page): (Vec<Part>, BTreeSet<usize>) = (Vec::new(), BTreeSet::new());
    let mut known: HashMap<String, usize> = HashMap::new();
    // `@apply` has the form of a declaration then, and holds classes. Inside a layer, `text-sm` decides about lines.
    let texts: Vec<String> = sheets.iter().filter(|s| s.origin != Origin::Package).map(|s| s.text().replace("@apply ", "--apply:")).collect();
    let all = by_layer(&texts.iter().map(String::as_str).collect::<Vec<_>>()).into_iter();
    for d in all.filter(|d| d.name != "line-height" || d.context.iter().all(|c| !c.starts_with('@'))) {
        for (selector, when) in selectors(&d.context) {
            let still = selector.replace(":not(:disabled)", "").replace(":enabled", "");
            let (one, over) = still.strip_suffix(":hover").map_or((still.as_str(), false), |s| (s, true));
            let paint = if d.name == "--apply" {
                paints(&d.value, own)
            } else if let Some(both) = ends(&d.value, own).filter(|_| d.name == "font-size") {
                both.into()
            } else {
                let one = painted(one, &d.name, &d.value, own);
                one.map(|(slot, value)| Paint { slot, hover: false, dark: false, value }).into_iter().collect()
            };
            let at = known.get(one).copied().unwrap_or_else(|| {
                let is_button = one == "button";
                known.insert(one.into(), found.len());
                found.push(Part { on: one.into(), is_button, is_usual: is_button, uses: usize::from(!is_by_class(one)), ..Part::default() });
                found.len() - 1
            });
            let part = &mut found[at];
            if d.name == "--apply" && !over && when == When::Always {
                part.text = format!("{} {}", part.text, d.value).trim().to_string();
            }
            match (d.name.as_str(), d.value.as_str()) {
                ("height" | "min-height", value) if is_screen_high(value) => part.is_screen = is_by_class(one) || one.starts_with('#') || one == "main",
                ("position", "fixed" | "absolute") => _ = over_page.insert(at),
                ("font-variation-settings" | "font-feature-settings" | "font-stretch" | "font-width", value) if value != "normal" && !over => part.shapes_letters = true,
                _ => {}
            }
            let paint: Vec<Paint> = paint.into_iter().map(|p| Paint { hover: p.hover || over, dark: p.dark || when == When::Dark, ..p }).collect();
            // A line for the light theme alone leaves what was there to the dark one.
            for new in paint.iter().filter(|_| when == When::Light) {
                let was = part.paint.iter().rfind(|p| !p.dark && (p.slot, p.hover) == (new.slot, new.hover)).and_then(|p| p.value.clone());
                part.paint.insert(0, Paint { dark: true, value: was, ..new.clone() });
            }
            // A gradient can lie over a plain colour, and then that is the one people chose.
            let end = if d.name == "background-image" { 0 } else { part.paint.len() };
            part.paint.splice(end..end, paint);
        }
    }
    over_page.into_iter().for_each(|at| found[at].is_screen = false);
    found
}
