//! Checks a contract against the tokens it names.

use crate::words::{PROPERTIES, nearest, suggest};
use crate::{Contract, Paths, Prop};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use trueline_tokens::dtcg::{Problem, Tokens};
use trueline_tokens::names::is_private;

/// One value per placeholder, such as `variant` = `primary`.
pub type Choice = BTreeMap<String, String>;

/// `color.action.{variant}.bg` gives `variant`.
fn placeholders(path: &str) -> impl Iterator<Item = &str> {
    path.split('{').skip(1).filter_map(|p| Some(p.split_once('}')?.0))
}

pub fn fill(path: &str, choice: &Choice) -> String {
    choice.iter().fold(path.to_string(), |p, (name, value)| p.replace(&format!("{{{name}}}"), value))
}

/// The token types that fit a property.
fn kinds(property: &str) -> &'static [&'static str] {
    match property {
        "background" => &["color", "gradient"],
        "color" | "border" | "focus-ring" => &["color"],
        "text" => &["typography"],
        "transition" => &["transition"],
        "shadow" => &["shadow"],
        "opacity" | "layer" => &["number"],
        _ => &["dimension"],
    }
}

impl Contract {
    /// Every combination of values for the placeholders in these paths.
    pub(crate) fn choices(&self, paths: &[&str]) -> Vec<Choice> {
        let names: BTreeSet<&str> = paths.iter().flat_map(|p| placeholders(p)).collect();
        let mut out = vec![Choice::new()];
        for name in names {
            let values = self.props.get(name).and_then(|p| p.values.as_deref()).unwrap_or_default();
            let with = |c: &Choice, v: &String| c.clone().into_iter().chain([(name.to_string(), v.clone())]).collect();
            out = out.iter().flat_map(|c| values.iter().map(move |v| with(c, v))).collect();
        }
        out
    }

    /// A path with every value filled in.
    fn expand(&self, path: &str) -> Vec<String> {
        self.choices(&[path]).iter().map(|c| fill(path, c)).collect()
    }

    /// Every place that names a token: where in the contract, the property, the path as written.
    fn uses(&self) -> Vec<(String, &str, &str)> {
        let mut out = Vec::new();
        for (part, properties) in &self.tokens {
            for (property, paths) in properties {
                let here = format!("tokens.{part}.{property}");
                match paths {
                    Paths::Always(p) => out.push((here, property.as_str(), p.as_str())),
                    Paths::PerState(m) => out.extend(m.iter().map(|(state, p)| (format!("{here}.{state}"), property.as_str(), p.as_str()))),
                }
            }
        }
        if let Some(t) = &self.accessibility.target {
            out.push(("accessibility.target.min".into(), "min-height", &t.min));
            out.extend(t.touch.iter().map(|p| ("accessibility.target.touch".into(), "min-height", p.as_str())));
        }
        out
    }

    /// Every token the component may use.
    pub fn tokens(&self) -> BTreeSet<String> {
        self.uses().iter().flat_map(|(_, _, path)| self.expand(path)).collect()
    }

    pub fn validate(&self, tokens: &Tokens) -> Vec<Problem> {
        let mut out = Vec::new();
        if !self.parts.contains_key("root") {
            out.push(Problem::new("parts", "Add `root`, the outermost part."));
        }
        for (name, prop) in &self.props {
            if let Some(message) = wrong_prop(prop) {
                out.push(Problem::new(format!("props.{name}"), message));
            }
        }
        for (name, part) in &self.parts {
            if let Some(when) = &part.shown_when
                && !self.states.contains(when)
                && !self.props.contains_key(when)
            {
                out.push(Problem::new(format!("parts.{name}.shown-when"), format!("`{when}` is not a state or an option of this component.")));
            }
        }
        let parts: Vec<&str> = self.parts.keys().map(String::as_str).collect();
        for (part, properties) in &self.tokens {
            if !self.parts.contains_key(part) {
                out.push(Problem::new(format!("tokens.{part}"), format!("`{part}` is not one of the parts. {}", suggest(part, &parts))));
            }
            for (property, paths) in properties {
                let Paths::PerState(m) = paths else { continue };
                self.check_states(&format!("tokens.{part}.{property}"), m.keys(), &mut out);
            }
        }
        for (place, property, path) in self.uses() {
            self.check_path(&place, property, path, tokens, &mut out);
        }
        for (i, c) in self.accessibility.contrast.iter().enumerate() {
            let place = format!("accessibility.contrast.{i}");
            if !(1.0..=21.0).contains(&c.min) {
                out.push(Problem::new(format!("{place}.min"), "A contrast ratio is between 1 and 21. Use 4.5 for text and 3 for icons and edges."));
            }
            self.check_states(&format!("{place}.states"), c.states.iter().flatten(), &mut out);
            for (field, name) in [("part", &c.part), ("on", &c.on)] {
                let place = format!("{place}.{field}");
                match self.look_up(name, field == "on") {
                    Ok(None) => self.check_path(&place, "color", name, tokens, &mut out),
                    Ok(Some(found)) => {
                        let missing = c.states().find(|s| found.iter().all(|p| p.in_state(s).is_none()));
                        if let Some(state) = missing {
                            out.push(Problem::new(place, format!("`{name}` has no colour in the state `{state}`. List the states to measure under `states`.")));
                        }
                    }
                    Err(message) => out.push(Problem::new(place, message)),
                }
            }
        }
        out
    }

    fn check_states<'a>(&self, place: &str, states: impl Iterator<Item = &'a String>, out: &mut Vec<Problem>) {
        for state in states.filter(|s| !self.states.contains(s)) {
            out.push(Problem::new(place, format!("`{state}` is not listed under `states`. Add it there if the component has it.")));
        }
    }

    fn check_path(&self, place: &str, property: &str, path: &str, tokens: &Tokens, out: &mut Vec<Problem>) {
        for name in placeholders(path) {
            let message = match self.props.get(name) {
                None => format!("`{{{name}}}` is not one of the props."),
                Some(p) if p.values.is_none() => format!("`{{{name}}}` has no fixed values, so it cannot be part of a token path."),
                Some(_) => continue,
            };
            return out.push(Problem::new(place, message));
        }
        // One message per path as written, not one per value.
        for full in self.expand(path) {
            let shown = if full == path { format!("`{path}`") } else { format!("`{path}` becomes `{full}`, which") };
            let message = match tokens.tokens.get(&full) {
                _ if is_private(&full) => format!("{shown} is a raw value. Use a token that says what it is for, such as `color.surface.page`."),
                None => {
                    let near = nearest(&full, tokens.tokens.keys().map(String::as_str).filter(|p| !is_private(p)));
                    let hint = near.map_or("Look in design/tokens for the names.".to_string(), |n| format!("Did you mean `{n}`?"));
                    format!("{shown} is not a token. {hint}")
                }
                Some(t) if !kinds(property).contains(&t.kind.as_str()) => {
                    format!("{shown} is a {} token, and this needs a {} token.", t.kind, kinds(property)[0])
                }
                Some(_) => continue,
            };
            return out.push(Problem::new(place, message));
        }
    }

    /// The token paths behind a name in a contrast entry. `Ok(None)` when it is a token path itself.
    pub(crate) fn look_up(&self, name: &str, below: bool) -> Result<Option<Vec<&Paths>>, String> {
        let (part, property) = match name.split_once('.') {
            Some((part, property)) if self.parts.contains_key(part) && PROPERTIES.contains(&property) => (Some(part), Some(property)),
            Some(_) => return Ok(None),
            None if self.parts.contains_key(name) => (Some(name), None),
            None if PROPERTIES.contains(&name) => (None, Some(name)),
            None => return Err(format!("`{name}` is not a part, a property or a token path.")),
        };
        let Some(property) = property else {
            let part = part.unwrap_or_default();
            // What a person sees of a part: its text or icon, else its edge, else its fill.
            let order: &[&str] = if below { &["background"] } else { &["color", "border", "background"] };
            let own = self.tokens.get(part);
            return match order.iter().find_map(|p| own?.get(*p)) {
                Some(paths) => Ok(Some(vec![paths])),
                None => Err(format!("`{part}` has no {} under `tokens`. Name a part that has one, or a token path.", order.join(" or "))),
            };
        };
        let found: Vec<&Paths> =
            self.tokens.iter().filter(|(n, _)| part.is_none_or(|p| p == *n)).filter_map(|(_, all)| all.get(property)).collect();
        if found.is_empty() { Err(format!("No part has `{property}` under `tokens`.")) } else { Ok(Some(found)) }
    }
}

fn wrong_prop(p: &Prop) -> Option<&'static str> {
    let fits = |v: &Value| match (&p.values, p.kind.as_deref()) {
        (Some(values), _) => v.as_str().is_some_and(|v| values.iter().any(|x| x == v)),
        (None, Some("boolean")) => v.is_boolean(),
        (None, Some("number")) => v.is_number(),
        _ => v.is_string(),
    };
    match (&p.values, &p.kind, &p.default) {
        (None, None, _) => Some("Add `values` with the choices, or `type` with boolean, text or number."),
        (Some(_), Some(_), _) => Some("Has both `values` and `type`. Keep one of them."),
        (Some(v), ..) if v.is_empty() => Some("`values` is empty. List the choices."),
        (_, _, None) if p.required != Some(true) => Some("Add a `default`, or `required: true` when there is none."),
        (Some(_), _, Some(d)) if !fits(d) => Some("The default is not one of the values."),
        (None, _, Some(d)) if !fits(d) => Some("The default does not fit the type."),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contrast::tests::defaults;

    const BUTTON: &str = include_str!("../../../fixtures/adopted/design/contracts/button.yaml");

    fn problems(from: &str, to: &str) -> Vec<String> {
        assert!(BUTTON.contains(from), "{from} is not in button.yaml");
        let c = Contract::parse(&BUTTON.replacen(from, to, 1)).unwrap_or_else(|p| panic!("{to}: {p:#?}"));
        c.validate(&defaults(&Default::default())).iter().map(|p| format!("{}: {}", p.path, p.message)).collect()
    }

    #[test]
    fn the_reference_is_valid() {
        let c = Contract::parse(BUTTON).unwrap();
        assert_eq!(c.validate(&defaults(&Default::default())), []);
        let tokens = c.tokens();
        for t in ["color.action.ghost.bg-pressed", "size.control.lg", "color.focus.ring", "opacity.disabled", "size.target.touch"] {
            assert!(tokens.contains(t), "{t} is missing");
        }
        assert!(!tokens.contains("color.surface.page"), "the page is measured against, not used");
        assert!(tokens.iter().all(|t| !t.contains('{')));
    }

    #[test]
    fn mistakes_have_a_place_and_a_fix() {
        for (from, to, want) in [
            ("ghost, danger]", "ghost, destructive]", "tokens.root.background.rest: `color.action.{variant}.bg` becomes `color.action.destructive.bg`, which is not a token."),
            ("radius.control", "radius.controls", "tokens.root.radius: `radius.controls` is not a token. Did you mean `radius.control`?"),
            ("radius.control", "color.focus.ring", "tokens.root.radius: `color.focus.ring` is a color token, and this needs a dimension token."),
            ("focus-ring: color.focus.ring", "focus-ring: primitive.brand.600", "tokens.root.focus-ring: `primitive.brand.600` is a raw value."),
            ("size.control.{size}", "size.control.{sise}", "tokens.root.height: `{sise}` is not one of the props."),
            ("size.control.{size}", "size.control.{loading}", "tokens.root.height: `{loading}` has no fixed values"),
            ("default: primary", "default: main", "props.variant: The default is not one of the values."),
            ("type: boolean, default: false", "type: boolean, default: \"no\"", "props.icon-only: The default does not fit the type."),
            ("type: boolean, default: false", "type: boolean", "props.icon-only: Add a `default`"),
            ("[rest, hover, focus, pressed, disabled, loading]", "[rest, focus, pressed, disabled, loading]", "tokens.root.background: `hover` is not listed under `states`."),
            ("shown-when: loading", "shown-when: busy", "parts.spinner.shown-when: `busy` is not a state or an option"),
            ("  spinner:\n", "  spiner:\n", "tokens.spiner: `spiner` is not one of the parts. Did you mean `spinner`?"),
            ("part: label", "part: lable", "accessibility.contrast.0.part: `lable` is not a part"),
            ("part: label", "part: root", ""),
            ("on: root", "on: label", "accessibility.contrast.0.on: `label` has no background"),
            ("on: color.surface.page", "on: color.surface.paper", "accessibility.contrast.1.on: `color.surface.paper` is not a token. Did you mean `color.surface.page`?"),
            ("on: color.surface.page", "on: shadow", "accessibility.contrast.1.on: No part has `shadow`"),
            ("min: 3 }", "min: 30 }", "accessibility.contrast.1.min: A contrast ratio is between 1 and 21."),
            ("size.target.min", "size.target.tiny", "accessibility.target.min: `size.target.tiny` is not a token."),
        ] {
            let got = problems(from, to);
            let hit = if want.is_empty() { got.is_empty() } else { got.iter().any(|p| p.starts_with(want)) };
            assert!(hit, "{to} should give `{want}`, gave {got:#?}");
        }
    }

    #[test]
    fn a_wrong_path_is_reported_once() {
        assert_eq!(problems("color.action.{variant}.border", "color.actions.{variant}.border").len(), 1);
    }
}
