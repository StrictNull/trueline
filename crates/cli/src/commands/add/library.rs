//! The components that come with Trueline, and what each one needs.

use std::collections::BTreeMap;
use trueline_contracts::Contract;
use trueline_project::settings::BESIDE;

include!(concat!(env!("OUT_DIR"), "/files.rs"));

pub fn file(kind: &str, name: &str) -> Option<&'static str> {
    let path = format!("{kind}/{name}");
    FILES.iter().find(|(p, _)| *p == path).map(|(_, text)| *text)
}

/// Every component that can be added.
pub fn names() -> Vec<&'static str> {
    FILES.iter().filter_map(|(p, _)| p.strip_prefix("components/")?.strip_suffix(".tsx")).collect()
}

pub fn contract(name: &str) -> Option<Contract> {
    Contract::parse(file("contracts", &format!("{name}.yaml"))?).ok()
}

/// What a file imports.
pub(super) fn imports(text: &str) -> impl Iterator<Item = &str> + use<'_> {
    text.split(" from \"").skip(1).filter_map(|rest| Some(rest.split_once('"')?.0))
}

/// The other components in the file of a component, or in its example.
pub fn uses(kind: &str, name: &str) -> impl Iterator<Item = &'static str> + use<> {
    imports(file(kind, &format!("{name}.tsx")).unwrap_or_default()).filter_map(|i| i.strip_prefix("@trueline/ui/"))
}

/// The components that a project has in a version of its own, each with the file that shows it.
pub(super) type Own = BTreeMap<&'static str, String>;

/// Where the version of Trueline is, in the folder for components: `button`, or `trueline/button` beside the project's own. It has
/// this name in the lock file too, where `button` would be the project's own.
pub(super) fn place(name: &str, own: &Own) -> String {
    if own.contains_key(name) { format!("{BESIDE}/{name}") } else { name.to_string() }
}

/// `trueline/button` is a button.
pub(super) fn plain(place: &str) -> &str {
    place.rsplit('/').next().unwrap_or(place)
}

/// Those that the example of a component shows and the project has in its own version. Only Trueline's have the options in it.
pub(super) fn own_in_example(name: &str, own: &Own) -> Vec<&'static str> {
    uses("examples", name).filter(|n| own.contains_key(n)).collect()
}

/// These, and everything that they are made of.
pub(super) fn with_parts(mut list: Vec<String>, own: &Own) -> Vec<String> {
    let mut at = 0;
    while at < list.len() {
        for part in uses("components", plain(&list[at])).map(|n| place(n, own)) {
            if !list.contains(&part) {
                list.push(part);
            }
        }
        at += 1;
    }
    list
}

/// Everything that comes with these. The example of a field shows five other components, and somebody who only gets the field
/// because a list of choices needs it did not ask for those. So only the examples of what was asked for bring something.
pub(super) fn with_needs(asked: &[&str], own: &Own) -> Vec<String> {
    let mut out: Vec<String> = asked.iter().map(ToString::to_string).collect();
    for shown in asked.iter().filter(|n| own_in_example(n, own).is_empty()).flat_map(|n| uses("examples", n)) {
        if !out.iter().any(|n| n == shown) {
            out.push(shown.into());
        }
    }
    with_parts(out, own)
}

/// `@base-ui/react/menu` comes from the package `@base-ui/react`.
pub(super) fn package(import: &str) -> String {
    import.split('/').take(if import.starts_with('@') { 2 } else { 1 }).collect::<Vec<_>>().join("/")
}
