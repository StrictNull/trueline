//! Fonts that a theme names and nothing loads.

use super::folders::walk;
use crate::design;
use crate::finding::{By, Finding, Fix, Level, Status};
use std::collections::BTreeMap;
use std::path::Path;
use trueline_project::packages;

/// Names for whatever the page or the system has, and fonts that come with most computers.
const INSTALLED: [&str; 23] = [
    "inherit", "ui-", "system-ui", "-apple-system", "BlinkMacSystemFont", "sans-serif", "serif", "monospace", "Arial", "Helvetica", "Georgia", "Times",
    "Courier", "Verdana", "Tahoma", "Trebuchet", "Segoe", "Menlo", "Monaco", "Consolas", "Cambria", "SF ", "var(",
];

/// Whether this file makes the browser fetch a font: with a package, a rule of its own, Next.js or a service.
pub fn loads(text: &str, font: &str) -> bool {
    let (name, package) = fontsource(font);
    // `Inter Tight` is another font than `Inter`.
    let has = |what: &str| text.split(what).skip(1).any(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '-' | '_')));
    // `family=Inter:wght@400` or `family=Inter|Lora`, also with every sign written as `%3A`.
    let is_asked = |rest: &str| {
        let list = rest.split(['&', '"', '\'', '`', ')', ' ', '\n']).next().unwrap_or_default();
        let list = [("%20", "+"), ("%7C", "|"), ("%7c", "|"), ("%3A", ":"), ("%3a", ":")].iter().fold(list.to_string(), |l, (sign, is)| l.replace(sign, is));
        list.split('|').any(|one| one.split(':').next() == Some(name.replace(' ', "+").as_str()))
    };
    let is_quote = |c: char| matches!(c, '"' | '\'' | '`');
    // In a stylesheet, or in code that writes one. That can have a list of fonts here.
    let is_named = |rule: &str| {
        // A `${file}` inside it opens and closes too.
        let mut depth = 0;
        let is_end = |c: char| {
            depth += i32::from(matches!(c, '{' | '[')) - i32::from(matches!(c, '}' | ']'));
            matches!(c, '}' | ']') && depth <= 0
        };
        let rule = &rule[..rule.find(is_end).unwrap_or(rule.len())];
        let mut values = ["font-family", "fontFamily"].iter().flat_map(|key| rule.split(key).skip(1));
        values.any(|v| {
            let value = v.trim_start_matches(|c: char| c.is_whitespace() || c == ':' || is_quote(c)).split([';', ',', '\n', '}']).next().unwrap_or_default();
            value.trim().trim_matches(is_quote).eq_ignore_ascii_case(font)
        })
    };
    // `const geist = localFont({ ... })` gives the browser a font called `geist`, whatever the file is called.
    let is_const = || {
        let made = text.split("const ").skip(1).filter_map(|rest| rest.split_once('='));
        let mut made = made.filter(|(left, _)| left.split(':').next().unwrap_or_default().trim().eq_ignore_ascii_case(font));
        let is_call = |(_, right): (&str, &str)| right.split_once('(').is_some_and(|(call, _)| text.contains(&format!("import {} from", call.trim())));
        // Or it says the name itself: `declarations: [{ prop: "font-family", value: "Geist" }]`.
        let mut said = text.split("font-family").skip(1).filter_map(|rest| rest.split('}').next()?.split_once("value:"));
        made.any(is_call) || said.any(|(_, value)| value.trim_start().trim_start_matches(is_quote).split(is_quote).next().is_some_and(|v| v.trim().eq_ignore_ascii_case(font)))
    };
    has(&package)
        || text.split("family=").skip(1).any(is_asked)
        || text.split("@font-face").skip(1).any(is_named)
        || text.contains("next/font/local") && is_const()
        || text.contains("next/font") && has(&name.replace(' ', "_"))
        || text.contains("geist/font") && font.starts_with("Geist")
        // Only that service knows which fonts it sends.
        || text.contains("use.typekit.net")
}

/// The name of a font at Fontsource, and its package. A variable font has a name of its own there, such as `Inter Variable`.
fn fontsource(font: &str) -> (&str, String) {
    let (name, scope) = font.strip_suffix(" Variable").map_or((font, "@fontsource"), |name| (name, "@fontsource-variable"));
    (name, format!("{scope}/{}", name.replace(' ', "-").to_lowercase()))
}

/// Fonts that the design names and nothing loads. The app looks almost right then, so nobody notices.
pub(super) fn missing_fonts(root: &Path, fonts: &BTreeMap<String, design::Place>, sources: &[(String, String)]) -> Vec<Finding> {
    let wanted = fonts.iter().filter(|(name, _)| !INSTALLED.iter().any(|i| name.starts_with(i)));
    let mut wanted: Vec<_> = wanted.filter(|(name, _)| !sources.iter().any(|(_, text)| loads(text, name))).collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    let others = walk(root, false).filter(|e| e.path().extension().is_some_and(|x| ["css", "html", "scss"].iter().any(|kind| x == *kind)));
    let others: Vec<String> = others.filter_map(|e| packages::text(e.path()).ok()).collect();
    wanted.retain(|(name, _)| !others.iter().any(|text| loads(text, name)));
    let finding = |(name, (file, line, column)): (&String, &design::Place)| Finding {
        rule: "font-missing", level: Level::Warn, status: Status::New, file: file.clone(), line: *line, column: *column, found: name.clone(),
        message: format!("Nothing in this app loads {name}, so people see another font. Import it, for example from `{}`.", fontsource(name).1),
        wcag: None, fix: Fix::by(By::Agent), contrast: None,
    };
    wanted.into_iter().map(finding).collect()
}
