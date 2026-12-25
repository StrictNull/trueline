//! Compares a component with its contract.

use crate::class::{Class, classes};
use crate::finding::{By, Fix, Level};
use crate::rules::Draft;
use crate::source::{Facts, Place, Prop, Text};
use std::collections::{BTreeMap, BTreeSet};
use trueline_contracts::{Contract, words};

/// What the token files and contracts of a project say.
#[derive(Debug, Default)]
pub struct Design {
    /// Class name part of a colour, such as `primary-hover`, and its token.
    pub colors: BTreeMap<String, String>,
    /// Class name part of a raw value, such as `brand-600`, and the names to use instead.
    pub private: BTreeMap<String, Vec<String>>,
    /// Names of every component with a contract. Its file can be in another project.
    pub contracts: BTreeSet<String>,
    /// By the file of the component.
    pub components: BTreeMap<String, Component>,
    /// Text and background that are measured where the tokens are, and the contrast they need there.
    pub measured: BTreeMap<(String, String), f64>,
}

#[derive(Debug)]
pub struct Component {
    pub contract: Contract,
    /// Where the contract is.
    pub file: String,
    /// Colours that show through the project's other components in this one.
    pub borrowed: BTreeSet<String>,
}

impl Design {
    /// The colour token behind a class.
    fn token(&self, c: &Class<'_>) -> Option<&String> {
        self.colors.get(c.color_name()?.1)
    }

    /// Every colour token in a text: from classes, and from variables such as `var(--primary)`.
    fn tokens_in(&self, text: &Text) -> Vec<(usize, String, &String)> {
        let mut out: Vec<_> =
            classes(&text.text).filter_map(|c| Some((text.start + c.start, c.full.to_string(), self.token(&c)?))).collect();
        for (i, _) in text.text.match_indices("--") {
            let name = text.text[i + 2..].split(|c: char| !c.is_ascii_alphanumeric() && c != '-').next().unwrap_or_default();
            if let Some(token) = self.colors.get(name.strip_prefix("color-").unwrap_or(name)) {
                out.push((text.start + i, format!("--{name}"), token));
            }
        }
        out
    }

    pub fn colors_in(&self, facts: &Facts) -> BTreeSet<String> {
        facts.texts.iter().flat_map(|t| self.tokens_in(t)).map(|(_, _, token)| token.clone()).collect()
    }

    /// Whether a problem with these two colours is reported at the tokens. The contract measures a text colour on the background
    /// it belongs to. In the class list it can stand next to another one, such as the tick of an empty checkbox.
    pub fn is_measured(&self, file: &str, text: &str, background: &str, min: f64) -> bool {
        let Some(text) = self.colors.get(text) else { return false };
        let by_contract = || self.components.get(file).is_some_and(|c| c.contract.pairs().iter().any(|p| p.foreground == *text));
        let by_tokens = |on: &String| self.measured.get(&(text.clone(), on.clone())).is_some_and(|needs| *needs >= min);
        self.colors.get(background).is_some_and(by_tokens) || by_contract()
    }
}

/// `icon-only` is `iconOnly` in React.
fn camel(name: &str) -> String {
    let mut parts = name.split('-');
    let first = parts.next().unwrap_or_default().to_string();
    parts.filter(|p| !p.is_empty()).fold(first, |out, p| {
        let mut letters = p.chars();
        out + &letters.next().map(|c| c.to_ascii_uppercase()).into_iter().chain(letters).collect::<String>()
    })
}

/// What the contract of a component file is called: `product-card` for `ProductCard.tsx`, and `button` for `button/index.tsx`.
pub fn contract_name(file: &str) -> String {
    let mut parts = file.rsplit('/').map(|p| p.split('.').next().unwrap_or(p));
    let name = parts.next().filter(|name| *name != "index").or_else(|| parts.next()).unwrap_or("index");
    let letters: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, c) in letters.iter().enumerate() {
        // `OTPInput` is `otp-input`.
        let is_start = c.is_ascii_uppercase() && i > 0 && (!letters[i - 1].is_ascii_uppercase() || letters.get(i + 1).is_some_and(char::is_ascii_lowercase));
        if (is_start || !c.is_alphanumeric()) && !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        out.extend(Some(c.to_ascii_lowercase()).filter(|c| c.is_alphanumeric()));
    }
    out
}

pub(crate) fn kebab(name: &str) -> String {
    name.chars().flat_map(|c| [c.is_ascii_uppercase().then_some('-'), Some(c.to_ascii_lowercase())]).flatten().collect()
}

/// Options that the element or library underneath accepts, so a component only has to pass them on.
const STANDARD: [&str; 22] = [
    "disabled", "required", "readOnly", "checked", "indeterminate", "open", "multiple", "modal", "pressed", "orientation", "side",
    "align", "type", "value", "min", "max", "step", "defaultOpen", "defaultChecked", "loopFocus", "dismissible", "hidden",
];

/// What in a component shows a state, and what to write when nothing does.
fn shows(state: &str) -> (&'static [&'static str], &'static str) {
    match state {
        "hover" => (&["hover", "highlighted"], "hover:"),
        "focus" => (&["focus", "highlighted"], "focus-visible:"),
        "pressed" => (&["active", "pressed"], "active:"),
        "disabled" => (&["disabled"], "disabled:"),
        "loading" => (&["loading", "busy"], "aria-busy:"),
        "checked" => (&["checked", "pressed"], "data-checked:"),
        "mixed" => (&["indeterminate", "mixed"], "data-indeterminate:"),
        "selected" => (&["selected", "active", "current", "pressed", "checked"], "data-[selected]:"),
        "open" => (&["open", "expanded", "starting-style"], "data-open:"),
        "closed" => (&["closed", "open", "expanded", "ending-style"], "data-closed:"),
        "expanded" => (&["expanded", "open"], "aria-expanded:"),
        "invalid" => (&["invalid"], "aria-invalid:"),
        "read-only" => (&["read-only", "readonly"], "read-only:"),
        "empty" => (&["empty", "placeholder"], "empty:"),
        _ => (&[""], ""),
    }
}

/// Everything in a component that can show a state: variants of classes, attributes and options.
fn signs(facts: &Facts) -> BTreeSet<String> {
    let variants = facts.texts.iter().flat_map(|t| classes(&t.text)).flat_map(|c| c.variants).map(str::to_string);
    let attributes = facts.elements.iter().flat_map(|e| &e.attrs).map(|a| a.name.to_ascii_lowercase());
    let options = facts.props.iter().filter(|p| p.variant).map(|p| p.name.to_ascii_lowercase());
    variants.chain(attributes).chain(options).collect()
}

/// Whether a class draws a line, and says nothing about its colour: `border`, `border-t-2` or `divide-y`.
fn is_plain_line(c: &Class<'_>) -> bool {
    let is_width = |rest: &str| rest.is_empty() || rest.strip_prefix('-').is_some_and(|n| n != "0" && n.bytes().all(|b| b.is_ascii_digit()));
    let is_side = |rest: &str| rest.strip_prefix('-').and_then(|r| r.strip_prefix(['x', 'y', 't', 'r', 'b', 'l', 's', 'e'])).is_some_and(is_width);
    c.base.strip_prefix("border").is_some_and(|rest| is_width(rest) || is_side(rest)) || c.base.strip_prefix("divide").is_some_and(is_side)
}

struct Compare<'a> {
    component: &'a Component,
    facts: &'a Facts,
    out: Vec<Draft>,
}

pub(crate) fn compare(component: &Component, design: &Design, facts: &Facts) -> Vec<Draft> {
    let mut c = Compare { component, facts, out: Vec::new() };
    if facts.failed {
        c.add("contract-props", 0, &component.contract.name, format!(
            "This file cannot be read, so nothing says whether the component follows {}. Look for a mistake in the code, such as the marks of a merge conflict.",
            component.file,
        ));
        return c.out;
    }
    c.props();
    c.states();
    // Without tokens there is nothing to compare with, and that has its own finding.
    if !design.colors.is_empty() {
        c.colors(design);
    }
    c.out
}

impl Compare<'_> {
    fn add(&mut self, rule: &'static str, start: usize, found: impl Into<String>, message: String) {
        self.out.push(Draft { rule, level: Level::Block, start, found: found.into(), message, wcag: None, fix: Fix::by(By::Agent), ratio: None });
    }

    fn props(&mut self) {
        let (contract, file) = (&self.component.contract, &self.component.file);
        let facts = self.facts;
        for (name, want) in &contract.props {
            let react = camel(name);
            let own: Vec<&Prop> = facts.props.iter().filter(|p| p.name == react).collect();
            let variant = own.iter().find(|p| p.variant);
            let start = variant.or(own.first()).map_or(0, |p| p.start);
            let passed_on = STANDARD.contains(&react.as_str()) && (facts.elements.iter().any(|e| e.spread) || facts.elements.is_empty());
            if own.is_empty() {
                if !passed_on && (want.values.is_some() || want.kind.as_deref() == Some("boolean")) {
                    let values = want.values.as_ref().map_or(String::new(), |v| format!(" with {}", v.join(", ")));
                    self.add("contract-props", start, &react, format!(
                        "The contract has the option `{name}`{values}, but the component does not accept `{react}`. Add it, or remove it from {file} if the change is intended.",
                    ));
                }
                continue;
            }
            let values = variant.or(own.iter().find(|p| p.values.is_some())).and_then(|p| p.values.as_ref());
            if let (Some(want), Some(have)) = (&want.values, values) {
                for v in want.iter().filter(|v| !have.contains(v)) {
                    self.add("contract-props", start, format!("{react}: {v}"), format!(
                        "The contract lets `{react}` be `{v}`, but the component does not. Add it, or remove it from {file} if the change is intended.",
                    ));
                }
                for v in have.iter().filter(|v| !want.contains(v)) {
                    self.add("contract-props", start, format!("{react}: {v}"), format!(
                        "`{v}` is not a value of `{name}` in the contract. Remove it, or add it to {file} if the change is intended.",
                    ));
                }
            }
            let default = own.iter().find_map(|p| p.default.as_deref());
            let text = |v: &serde_json::Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
            let Some(wanted) = want.default.as_ref().map(text) else { continue };
            let message = match default {
                Some(d) if d != wanted => format!("`{react}` is `{d}` by default here and `{wanted}` in the contract."),
                // Leaving out a boolean is the same as false. Other options need one when `cva` picks classes by it.
                None if variant.is_some() && wanted != "false" => format!("`{react}` has no default here. In the contract it is `{wanted}`."),
                _ => continue,
            };
            self.add("contract-props", start, format!("{react} default"), format!("{message} Change it here, or in {file} if the change is intended."));
        }
        for p in facts.props.iter().filter(|p| p.variant && !contract.props.contains_key(&kebab(&p.name))) {
            self.add("contract-props", p.start, &p.name, format!(
                "`{}` is not an option in the contract. Remove it, or add `{}` to {file} if the change is intended.", p.name, kebab(&p.name),
            ));
        }
    }

    fn states(&mut self) {
        let signs = signs(self.facts);
        for state in &self.component.contract.states {
            let (any, example) = shows(state);
            if !any.iter().any(|a| signs.iter().any(|s| a.is_empty() || s.contains(a))) {
                let message = format!(
                    "The contract has the state `{state}`, but no class or attribute here shows it. Add one, such as a class with `{example}`, or remove the state from {} if the change is intended.",
                    self.component.file,
                );
                self.add("contract-states", 0, state, message);
            }
        }
    }

    fn colors(&mut self, design: &Design) {
        let Component { contract, file, borrowed } = self.component;
        let allowed = contract.tokens();
        let names: BTreeMap<&String, &String> = design.colors.iter().map(|(name, token)| (token, name)).collect();
        for text in self.facts.texts.iter().filter(|t| matches!(t.place, Place::Class | Place::Style(_))) {
            for (start, found, token) in design.tokens_in(text) {
                if allowed.contains(token) {
                    continue;
                }
                let near = words::nearest(token, allowed.iter().map(String::as_str)).and_then(|t| names.get(&t.to_string()));
                let hint = near.map_or(String::new(), |n| format!(", such as `{n}`"));
                self.add("contract-tokens", start, found, format!(
                    "`{token}` is not in the contract of {}. Use a colour that is{hint}, or add the token to {file} if the change is intended.", contract.name,
                ));
            }
        }
        let mut used = design.colors_in(self.facts);
        // The stylesheet can give every border its colour, as that of shadcn does, and then `border` alone is enough.
        let has_line = self.facts.texts.iter().flat_map(|t| classes(&t.text)).any(|c| is_plain_line(&c));
        used.extend(design.colors.get("border").filter(|_| has_line).cloned());
        for token in allowed.iter().filter(|t| !used.contains(*t) && !borrowed.contains(*t)) {
            let Some(name) = names.get(token) else { continue };
            self.add("contract-tokens", 0, token, format!(
                "The contract of {} lists this colour, but no class here uses it. Use it as `{name}`, such as in `bg-{name}`, `text-{name}`, `border-{name}` or `outline-{name}`, or remove it from {file} if the change is intended.",
                contract.name,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn a_line_without_a_colour() {
        let is = |class: &str| is_plain_line(&crate::class::parse(class, 0));
        for class in ["border", "border-2", "border-t", "md:border-x-4", "divide-y", "divide-x-2"] {
            assert!(is(class), "{class}");
        }
        for class in ["border-0", "border-t-0", "border-none", "border-dashed", "border-strong", "border-border", "border-spacing-2", "divide-solid", "divide"] {
            assert!(!is(class), "{class}");
        }
    }

    #[test]
    fn names_of_props() {
        assert_eq!(["icon-only", "size", "size-", "a--b", "-x", "\u{e9}t\u{e9}-\u{e9}"].map(camel), ["iconOnly", "size", "size", "aB", "X", "\u{e9}t\u{e9}\u{e9}"]);
    }

    const CONTRACT: &str = r#"
contract: 1
name: chip
summary: A choice that can be on or off.
category: actions
parts:
  root: { required: true }
props:
  tone: { values: [quiet, loud], default: quiet }
  full-width: { type: boolean, default: false }
  disabled: { type: boolean, default: false }
states: [rest, hover, focus, pressed, disabled]
tokens:
  root:
    background: { rest: color.surface.raised, hover: color.surface.sunken }
    color: color.text.default
    focus-ring: color.focus.ring
accessibility: { role: button }
guidance: { do: [Keep it short.], avoid: [Long text.] }
"#;

    const CORRECT: &str = r#"
import { cva } from "class-variance-authority";
const chip = cva("bg-card text-foreground hover:bg-muted focus-visible:ring-ring active:opacity-80 disabled:opacity-50", {
  variants: { tone: { quiet: "", loud: "underline" }, fullWidth: { true: "w-full" } },
  defaultVariants: { tone: "quiet" },
});
export function Chip({ tone, fullWidth, ...props }) {
  return <button className={chip({ tone, fullWidth })} {...props} />;
}"#;

    /// `rule: found` for every difference, after a change in the component.
    fn found(from: &str, to: &str) -> Vec<String> {
        assert!(CORRECT.contains(from), "{from}");
        let facts = crate::source::read(Path::new("chip.tsx"), &CORRECT.replacen(from, to, 1));
        assert!(!facts.failed, "did not parse: {to}");
        let contract = Contract::parse(CONTRACT).unwrap();
        let colors = [
            ("card", "color.surface.raised"), ("muted", "color.surface.sunken"), ("foreground", "color.text.default"),
            ("ring", "color.focus.ring"), ("success", "color.status.success.solid"),
        ];
        let design = Design { colors: colors.map(|(n, t)| (n.to_string(), t.to_string())).into(), ..Design::default() };
        let component = Component { contract, file: "design/contracts/chip.yaml".into(), borrowed: BTreeSet::new() };
        compare(&component, &design, &facts).into_iter().map(|d| format!("{}: {}", d.rule, d.found)).collect()
    }

    #[test]
    fn differences_with_the_contract() {
        for (from, to, want) in [
            ("tone, fullWidth, ...props", "tone, fullWidth, ...props", &[] as &[&str]),
            // The same in another form.
            ("bg-card text", "bg-[var(--card)] text", &[]),
            ("disabled:opacity-50", "aria-disabled:opacity-50", &[]),
            ("quiet: \"\", loud", "\"quiet\": \"\", \"loud\"", &[]),
            ("loud: \"underline\"", "", &["contract-props: tone: loud"]),
            ("quiet: \"\",", "quiet: \"\", huge: \"\",", &["contract-props: tone: huge"]),
            ("{ tone: \"quiet\" }", "{ tone: \"loud\" }", &["contract-props: tone default"]),
            ("{ tone: \"quiet\" }", "{}", &["contract-props: tone default"]),
            ("fullWidth: { true: \"w-full\" }", "size: { sm: \"\" }", &["contract-props: size"]),
            ("active:opacity-80", "", &["contract-states: pressed"]),
            ("disabled:opacity-50", "", &["contract-states: disabled"]),
            ("active:opacity-80", "active:bg-success/20", &["contract-tokens: active:bg-success/20"]),
            ("hover:bg-muted", "hover:underline", &["contract-tokens: color.surface.sunken"]),
        ] {
            assert_eq!(found(from, to), want, "{from} to {to}");
        }
    }

    #[test]
    fn an_option_that_nothing_accepts() {
        let source = CORRECT.replace("fullWidth: { true: \"w-full\" }", "").replace("fullWidth", "wide");
        let facts = crate::source::read(Path::new("chip.tsx"), &source);
        let component = Component { contract: Contract::parse(CONTRACT).unwrap(), file: "chip.yaml".into(), borrowed: BTreeSet::new() };
        let out = compare(&component, &Design::default(), &facts);
        assert_eq!(out.iter().map(|d| d.found.as_str()).collect::<Vec<_>>(), ["fullWidth"]);
        assert!(out[0].message.contains("does not accept `fullWidth`") && out[0].message.contains("chip.yaml if the change is intended"));
    }

    #[test]
    fn names() {
        assert_eq!((camel("icon-only").as_str(), kebab("iconOnly").as_str()), ("iconOnly", "icon-only"));
        let files = ["src/ui/button.tsx", "src/ui/ProductCard.tsx", "src/ui/OTPInput.tsx", "src/ui/pagination_2.jsx", "src/ui/Button/index.tsx", "src/ui/PriceTag/PriceTag.tsx"];
        assert_eq!(files.map(contract_name), ["button", "product-card", "otp-input", "pagination-2", "button", "price-tag"]);
    }
}
