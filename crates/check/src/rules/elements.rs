//! What people need from elements: names, labels, and a way to press them.

use super::Report;
use super::focus::only_stops_events;
use super::sizes::absolute;
use crate::class::{Class, classes};
use crate::component;
use crate::finding::{By, Fix, Level};
use crate::source::{AttrValue, Content, Element, Picture, Place, is_of, is_own};
use std::collections::{BTreeSet, HashMap};

fn is_interactive(e: &Element) -> bool {
    matches!(e.name.as_str(), "button" | "a" | "input" | "select" | "textarea" | "summary")
        || ["Button", "Link", "Trigger", "Checkbox", "Switch", "NavLink"].iter().any(|n| e.name.ends_with(n))
}

pub(super) fn is_field(e: &Element) -> bool {
    matches!(e.name.as_str(), "input" | "textarea" | "select" | "Input" | "Textarea")
}

/// The controls of shadcn that need a label as much as a text field does. A select says which value it has, and not of what.
/// A box with something inside is one of the app's own, with its label in it.
fn is_choice(e: &Element) -> bool {
    e.name == "SelectTrigger" || matches!(e.name.as_str(), "Checkbox" | "Switch" | "Slider") && !e.has_children
}

pub(super) fn is_button_like(e: &Element) -> bool {
    matches!(e.name.as_str(), "button" | "a" | "Button" | "Link" | "NavLink" | "IconButton")
}

/// Any of these gives an element an accessible name.
fn has_name(e: &Element) -> bool {
    ["aria-label", "aria-labelledby", "title"].iter().any(|a| e.has(a))
}

pub(super) fn is_named(e: &Element) -> bool {
    // A project's own component usually turns these into a name.
    has_name(e) || !e.is_native() && ["label", "tooltip", "ariaLabel", "srText"].iter().any(|a| e.has(a))
}

/// Written out as on, as in `aria-hidden="true"` and `disabled`. What `disabled={busy}` is changes while the app runs.
pub(super) fn is_on(e: &Element, attribute: &str) -> bool {
    match e.attr(attribute).map(|a| &a.value) {
        Some(AttrValue::True) => true,
        Some(AttrValue::Text(t)) => t == "true" || t == attribute,
        _ => false,
    }
}

fn handles_keys(e: &Element) -> bool {
    ["onKeyDown", "onKeyUp", "onKeyPress"].iter().any(|k| e.attr(k).is_some())
}

const ARIA: &str = "react-aria-components";

/// Packages with a field that connects the label in it to the control: the names of such fields, and of the label.
/// No `htmlFor` and `id` are needed there.
const FIELDS: [(&str, &[&str], &[&str]); 5] = [
    ("@headlessui/react", &["Field", "Switch.Group", "SwitchGroup"], &["Label", "Switch.Label", "SwitchLabel"]),
    (
        ARIA,
        &["TextField", "NumberField", "SearchField", "ColorField", "DateField", "TimeField", "ComboBox", "Select", "DatePicker", "DateRangePicker"],
        &["Label"],
    ),
    ("radix-ui", &["Form.Field", "Form.FormField"], &["Form.Label", "Form.FormLabel"]),
    ("@radix-ui/react-form", &["Field", "FormField"], &["Label", "FormLabel"]),
    ("@base-ui/react", &["Field.Root"], &["Field.Label"]),
];

struct PackageField {
    package: &'static str,
    /// Whether it has a name for its control: `None` when it has none, and `Some(false)` when nobody can see that here.
    has_name: Option<bool>,
}

/// Packages with components that have no classes of their own, or that keep the last one.
pub(super) const HANDS_ON: [&str; 17] = [
    "next", "react-router", "react-router-dom", "@tanstack/react-router", "wouter", "motion", "framer-motion", "radix-ui", "@radix-ui",
    "@base-ui/react", "@base-ui-components/react", "@headlessui/react", "react-aria-components", "@ariakit/react", "cmdk", "vaul", "@unpic/react",
];

/// Roles whose keys work through an element around them, and the roles of that one.
const OPERATED: [(&str, &[&str]); 5] = [
    ("tab", &["tablist"]), ("radio", &["radiogroup"]), ("menuitemradio", &["menu", "menubar"]), ("menuitemcheckbox", &["menu", "menubar"]),
    ("row", &["grid", "treegrid", "table"]),
];

impl Report<'_> {
    pub(super) fn element_rules(&mut self) {
        let facts = self.facts;
        let labelled: BTreeSet<&str> = facts
            .elements
            .iter()
            .filter_map(|e| e.text("htmlFor"))
            .collect();
        let mut own_classes: HashMap<usize, Vec<Class<'_>>> = HashMap::new();
        for t in &facts.texts {
            if let (Some(i), Place::Class) = (t.element, &t.place) {
                own_classes.entry(i).or_default().extend(classes(&t.text));
            }
        }
        let shown = self.shown_elsewhere(&own_classes);
        let fields = self.fields_of_packages();
        for (i, e) in facts.elements.iter().enumerate() {
            let own = own_classes.get(&i).map_or(&[][..], Vec::as_slice);
            self.image_alt(i, e);
            if let Some(Element { name, .. }) = is_button_like(e).then_some(e)
                && e.content == Content::Icon
                && !is_named(e)
                && !e.spread
                // With `asChild` the child is the real control and gets its own finding.
                && e.attr("asChild").is_none()
            {
                let d = self.add("control-name", Level::Block, e.start, format!("<{name}>"), "Only contains an icon, so screen readers cannot say what it does. Add `aria-label`.");
                (d.wcag, d.fix) = (Some("4.1.2 A"), Fix::by(By::Agent));
            }
            self.field_label(i, e, own, &labelled, &fields);
            self.static_click(i, e, own);
            self.focus(i, e, own, &own_classes, &shown);
            if let Some(a) = e.attr("tabIndex")
                && (matches!(a.value, AttrValue::Number(n) if n > 0.0) || matches!(&a.value, AttrValue::Text(t) if t.parse::<i32>().is_ok_and(|n| n > 0)))
            {
                let d = self.add("tab-order", Level::Block, a.start, "tabIndex", "A positive tabIndex moves this ahead of everything else on the page.");
                (d.wcag, d.fix) = (Some("2.4.3 A"), Fix::by(By::Agent));
            }
            self.target(e, own);
        }
    }

    fn image_alt(&mut self, i: usize, e: &Element) {
        let (level, message) = match self.facts.picture(&e.name) {
            Some(Picture::Img) => (Level::Block, "Add `alt`. Use an empty one if the image is decoration."),
            Some(Picture::Unknown) => (Level::Warn, "If this puts an image on the page, add `alt`. Use an empty one if the image is decoration."),
            Some(Picture::Drawing) | None => return,
        };
        let is_decoration = || matches!(e.text("role"), Some("presentation" | "none")) || self.is_hidden(i);
        if e.attr("alt").is_some() || e.spread || has_name(e) || is_decoration() {
            return;
        }
        let d = self.add("image-alt", level, e.start, format!("<{}>", e.name), message);
        (d.wcag, d.fix) = (Some("1.1.1 A"), Fix::by(By::Agent));
    }

    fn field_label(&mut self, i: usize, e: &Element, own: &[Class<'_>], labelled: &BTreeSet<&str>, fields: &HashMap<usize, PackageField>) {
        if !is_field(e) && !is_choice(e) || e.spread || is_named(e) {
            return;
        }
        if matches!(e.text("type"), Some("hidden" | "submit" | "button" | "reset" | "image")) {
            return;
        }
        let class = |n: &str| own.iter().any(|c| c.base == n && c.variants.is_empty());
        // A visible button opens this one.
        let behind_button = e.text("type") == Some("file") && class("sr-only");
        // The row of a table or a list names the one that selects it, in React Aria.
        let selects = e.text("slot") == Some("selection");
        if class("hidden") || behind_button || selects || e.has("hidden") || e.has("aria-hidden") {
            return;
        }
        let wrapped = self.facts.ancestors(i).any(|a| {
            matches!(a.name.as_str(), "label" | "Label" | "Label.Root" | "FieldLabel" | "FormControl" | "Field.Root" | "FormField")
                // A project's own field wrapper with a label prop, such as <Field label="Name">.
                || (!a.is_native() && (a.has("label") || a.has("title") && a.name.contains("Field")))
        });
        let in_own = self.in_labelled_field(i, e);
        let in_field = in_own.or_else(|| self.in_field_of_package(i, e, fields));
        if wrapped || in_field == Some(true) {
            return;
        }
        let (level, message) = match e.attr("id").map(|a| &a.value) {
            Some(AttrValue::Text(id)) if labelled.contains(id.as_str()) => return,
            Some(AttrValue::Text(_)) => (Level::Warn, "Has an `id`, but no label in this file points to it."),
            Some(_) => return,
            // Such as <SettingRow title="Refunds"><Switch /></SettingRow>. The row can make a label of it.
            None if self.facts.ancestors(i).next().is_some_and(|a| !a.is_native() && a.has("title")) => {
                (Level::Warn, "Only named when the part around it makes a label of its title. If it does not, add `aria-label`.")
            }
            None if in_own.is_some() && e.is_native() => {
                (Level::Block, "The label in this field does not reach a plain element. Put it in a `FieldControl`, as in `<FieldControl render={<input />} />`, or connect the two with `htmlFor` and `id`.")
            }
            None if in_own.is_some() => {
                (Level::Warn, "Only named when it finds the field it is in, as Trueline's own controls do. If it does not, put it in a `FieldControl`: `<FieldControl render={<Input />} />`.")
            }
            None if in_field == Some(false) => {
                (Level::Warn, "Only named when the field around it knows its label: the `Label` of the same package, or an `aria-label` on the field. If there is none, add one.")
            }
            None if e.name == "SelectTrigger" => (Level::Block, "It says what is chosen, and not what for. Add a label or `aria-label`."),
            None if e.has("placeholder") => (Level::Block, "A placeholder is not a label: it disappears while typing. Add a label or `aria-label`."),
            None => (Level::Block, "Add a label or `aria-label`."),
        };
        let d = self.add("field-label", level, e.start, format!("<{}>", e.name), message);
        (d.wcag, d.fix) = (Some("1.3.1 A, 4.1.2 A"), Fix::by(By::Agent));
    }

    /// Whether the label in Trueline's own `Field` reaches this control without an `id`. It does for Trueline's controls, and for what a
    /// `FieldControl` holds. `None` outside of a field with a label.
    fn in_labelled_field(&self, i: usize, e: &Element) -> Option<bool> {
        let (elements, contracts) = (&self.facts.elements, &self.context.design.as_ref()?.contracts);
        let parents = || std::iter::successors(elements[i].parent, |p| elements[*p].parent);
        let is_field = |p: &usize| matches!(elements[*p].name.as_str(), "Field" | "FieldItem") && self.facts.descendants(*p).any(|e| e.name == "FieldLabel");
        let field = parents().find(is_field).filter(|_| contracts.contains("field"))?;
        let is_held = parents().take_while(|p| *p != field).any(|p| matches!(elements[p].name.as_str(), "FieldControl" | "Field.Control"));
        // A contract is about a component of the project. `SelectTrigger` is a part of `select`.
        let has_contract = |name: &str| {
            let name = component::kebab(name);
            contracts.iter().any(|c| name.trim_start_matches('-').strip_prefix(c.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('-')))
        };
        let is_known = || match self.facts.origin(&e.name) {
            Some((from, name)) => is_of(from, "@base-ui/react") || has_contract(&name),
            None => !e.is_native() && has_contract(&e.name),
        };
        Some(is_held || is_known())
    }

    /// The fields of packages in this file. A label from a file of the app can be the one of the package with other classes, and a
    /// spread can hold an `aria-label`.
    fn fields_of_packages(&self) -> HashMap<usize, PackageField> {
        let facts = self.facts;
        let field = |(i, e): (usize, &Element)| {
            let (from, name) = facts.origin(&e.name)?;
            let (package, _, labels) = FIELDS.iter().find(|(package, fields, _)| is_of(from, package) && fields.contains(&&*name))?;
            let is_label = |e: &Element| facts.origin(&e.name).is_some_and(|(from, name)| is_of(from, package) && labels.contains(&&*name));
            let can_be_label = |e: &Element| e.name == "Label" && facts.origin(&e.name).is_none_or(|(from, _)| is_own(from));
            // A field of React Aria hands its own `aria-label` to the control in it.
            let is_aria = *package == ARIA;
            let is_certain = facts.descendants(i).any(is_label) || is_aria && (e.has("aria-label") || e.has("aria-labelledby"));
            let is_possible = || facts.descendants(i).any(can_be_label) || is_aria && e.spread;
            Some((i, PackageField { package, has_name: (is_certain || is_possible()).then_some(is_certain) }))
        };
        facts.elements.iter().enumerate().filter_map(field).collect()
    }

    /// Whether a field of a package gives this control its name, as in `has_name` of the field.
    fn in_field_of_package(&self, i: usize, e: &Element, fields: &HashMap<usize, PackageField>) -> Option<bool> {
        let facts = self.facts;
        let parents = || std::iter::successors(facts.elements[i].parent, |p| facts.elements[*p].parent);
        let (at, field) = parents().find_map(|p| Some((p, fields.get(&p)?)))?;
        // Nothing tells a plain `<input>` its name, unless a control of the package hands it on: `<Form.Control asChild>`.
        let hands_on = |p: usize| facts.origin(&facts.elements[p].name).is_some_and(|(from, _)| is_of(from, field.package));
        field.has_name.filter(|_| !e.is_native() || parents().take_while(|p| *p != at).any(hands_on))
    }

    /// Whether an element around this one handles its keys, as in `<div role="tablist" onKeyDown={…}>` around a tab. When the
    /// tab list is a component or stands in another file, nobody can see here what it does.
    fn is_operated(&self, i: usize, e: &Element) -> bool {
        let Some((_, owners)) = OPERATED.iter().find(|(role, _)| e.text("role") == Some(role)) else { return false };
        let is_owner = |e: &&Element| e.text("role").map_or(e.name == "table" && owners.contains(&"table"), |role| owners.contains(&role));
        let owner = self.facts.ancestors(i).find(is_owner);
        owner.is_none_or(|o| !o.is_native() || o.spread) || self.facts.ancestors(i).any(handles_keys)
    }

    fn static_click(&mut self, i: usize, e: &Element, own: &[Class<'_>]) {
        const STATIC: [&str; 16] = [
            "div", "span", "li", "ul", "p", "section", "article", "tr", "td", "h1", "h2", "h3", "h4", "header", "main", "img",
        ];
        let Some(click) = e.attr("onClick") else { return };
        if !STATIC.contains(&e.name.as_str()) || e.spread || e.has("aria-hidden") {
            return;
        }
        // Items of a list box, menu or tree are operated through their parent.
        if matches!(e.text("role"), Some("presentation" | "none" | "option" | "menuitem" | "treeitem" | "gridcell")) || self.is_operated(i, e) {
            return;
        }
        if matches!(&click.value, AttrValue::Code(c) if only_stops_events(c)) {
            return;
        }
        if handles_keys(e) && e.has("role") && e.has("tabIndex") {
            return;
        }
        let covers = own.iter().any(|c| c.base == "inset-0") && own.iter().any(|c| matches!(c.base, "fixed" | "absolute"));
        let has_control = self.facts.descendants(i).any(is_interactive);
        let (level, message) = if covers {
            (Level::Warn, "Clicking the backdrop needs a keyboard equivalent, such as Escape.")
        } else if has_control {
            (Level::Warn, "Clickable with a mouse only. Fine if a control inside does the same thing.")
        } else {
            (Level::Block, "Cannot be reached or used with a keyboard. Use a button or a link.")
        };
        let d = self.add("static-click", level, e.start, format!("<{} onClick>", e.name), message);
        (d.wcag, d.fix) = (Some("2.1.1 A"), Fix::by(By::Agent));
    }

    /// Only certain when both sides are set and nothing adds padding.
    fn target(&mut self, e: &Element, own: &[Class<'_>]) {
        if !matches!(e.name.as_str(), "button" | "Button" | "IconButton") {
            return;
        }
        let px = |prefix: &str| {
            own.iter().rev().filter(|c| c.variants.is_empty()).find_map(|c| {
                let v = c.base.strip_prefix(prefix)?.strip_prefix('-')?;
                v.parse::<f64>().ok().map(|n| n * 4.0).or_else(|| absolute(v.strip_prefix('[')?.strip_suffix(']')?).map(|a| a.0))
            })
        };
        let (h, w) = (px("size").or_else(|| px("h")), px("size").or_else(|| px("w")));
        let grows = own.iter().any(|c| c.base.starts_with("min-") || c.base.starts_with("after:") || c.has_variant(|v| v == "after" || v == "before"));
        if let (Some(h), Some(w)) = (h, w)
            && h.min(w) < 24.0
            && !grows
        {
            let d = self.add("target-size", Level::Warn, e.start, format!("<{}> {w:.0}×{h:.0} px", e.name), "Smaller than 24 by 24 px. Only allowed with enough space around it.");
            (d.wcag, d.fix) = (Some("2.5.8 AA"), Fix::by(By::Agent));
        }
    }
}
