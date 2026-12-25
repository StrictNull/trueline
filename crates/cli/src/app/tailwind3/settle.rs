//! Decides what moves out of the config, and what has to stay there.

use super::theme::{Part, is_text, opacity, paths, reads};
use super::{Settled, Tailwind3, Wrong, has_moved, inside, on_the_page};
use crate::adopt::SEMANTIC;
use crate::app::styles::{self, Sheet};
use crate::app::taken::{Code, Places};
use crate::design::project;
use crate::design::values;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use trueline_check::config::{self, Config, Entry, Node};
use trueline_export::tailwind3::{Name, bare, names};
use trueline_tokens::css::{Mode, Theme, declarations};
use trueline_tokens::dtcg::{Token, Tokens, reference};
use trueline_tokens::names::namespace;
use trueline_tokens::{EXTENSION, cascade};

impl Tailwind3 {
    /// The config with the preset, and without everything that is a token now. `moved` has the variables that are tokens
    /// now, `classes` those of all their classes, and `sheets` are the stylesheets as they will be.
    pub fn settle(&self, moved: &BTreeSet<String>, classes: &BTreeSet<String>, preset: &str, sheets: &[Sheet], code: &Code) -> Result<Settled, String> {
        let ours = Config::read(preset)?;
        self.hidden(&ours)?;
        let before = self.before();
        // What code reads out of the config stays there.
        let reader = self.importers().find(|(_, text)| text.contains("theme") || text.contains("resolveConfig")).map(|(path, _)| path);
        let mut kept: BTreeSet<String> = self.parts.iter().filter(|_| reader.is_some()).map(|(_, name, _)| name.variable.clone()).collect();
        loop {
            let goes = |(_, name, part): &&(Vec<String>, Name, Part)| part.is_token() && has_moved(name, moved) && !kept.contains(&name.variable);
            let gone: BTreeSet<&Vec<String>> = self.parts.iter().filter(goes).map(|(path, ..)| path).collect();
            let text = self.config.without(&|path| gone.iter().any(|g| **g == path));
            let config = Config::read(&text)?;
            let after = config::theme(&[&config].into_iter().chain(&self.presets).chain([&ours]).collect::<Vec<_>>());
            let mut wrong = self.wrong(&on_the_page(before.clone()), &on_the_page(after.clone()), sheets);
            for (file, text) in &self.code {
                for path in paths(text).filter(|p| is_text(&before, p) && !is_text(&after, p)) {
                    let steps: Vec<&str> = path.split('.').collect();
                    let name = self.parts.iter().find(|(_, n, _)| n.path == steps).map(|(_, n, _)| n.variable.clone());
                    wrong.push(Wrong { name: name.unwrap_or_default(), is_class: true, what: format!("theme('{path}') in {file} would have no value") });
                }
            }
            let is_wrong = |(path, name, _): &&(Vec<String>, Name, Part)| gone.contains(path) && wrong.iter().any(|w| w.name == name.variable);
            let back: BTreeSet<String> = self.parts.iter().filter(is_wrong).map(|(_, name, _)| name.variable.clone()).collect();
            if back.is_empty() {
                let mut left: BTreeMap<String, Vec<String>> = BTreeMap::new();
                for (_, name, part) in self.parts.iter().filter(|(path, _, part)| *part != Part::Own && !gone.contains(path)) {
                    let why = match part {
                        Part::Kept(why) => why.clone(),
                        Part::Local(variable) => format!("`{variable}` has another value on a part of the page"),
                        // The class has the variable in it, so a new value of the token reaches it all the same.
                        Part::Same if reader.is_some() => continue,
                        part if part.is_token() && has_moved(name, moved) => match reader {
                            Some(file) => format!("{file} reads them there"),
                            None => "Something would look different otherwise".into(),
                        },
                        _ if name.path[0] == "screens" => "Their order counts, and only this file has one".into(),
                        _ => "No token can have such a value".into(),
                    };
                    left.entry(why).or_default().push(name.path.join("."));
                }
                let (taken, decided) = (self.taken(code, &before, &after, sheets), self.decided(classes, &before, &after));
                return Ok(Settled { config: self.with_preset(&config)?, moved: gone.len(), left, wrong, taken, decided });
            }
            kept.extend(back);
        }
    }

    /// Names of tokens that the config leaves no place for, as when it has a text for `accent` and the token is
    /// `accent-foreground`, and names of colours that something in it can give too. What the app has itself is known.
    fn decided(&self, classes: &BTreeSet<String>, before: &Value, after: &Value) -> BTreeSet<String> {
        let all = |theme: &Value| names(theme).into_iter().map(|n| n.variable).collect::<BTreeSet<_>>();
        let (old, new, is_unknown) = (all(before), all(after), self.config.has_unknown_colors());
        let is_ours = |name: &str| namespace(name).is_some_and(|(_, name)| name.starts_with("ui-"));
        let is_decided = |n: &&String| !old.contains(*n) && !is_ours(n) && (!new.contains(*n) || is_unknown && n.starts_with("--color-"));
        classes.iter().filter(is_decided).cloned().collect()
    }

    /// Names in `theme`, not in `theme.extend`, that code gives. The preset would win from them, and nobody can see that here.
    pub(super) fn hidden(&self, ours: &Config) -> Result<(), String> {
        for name in ours.names().iter().map(|(_, n)| n) {
            let is_code = |e: &Entry| matches!(e.node, Node::Code(_));
            let Some(entry) = self.config.entry(&["theme", &name.path[0]]) else { continue };
            let hides = match &entry.node {
                Node::Group(all) => all.iter().any(|e| e.is_unknown() || is_code(e) && e.name.as_ref() == name.path.get(1)),
                node => matches!(node, Node::Code(_)),
            };
            if hides {
                return Err(format!(
                    "code gives some of the names in `theme.{0}` of {1}, and the tokens would win from it. Move `{0}` to `theme.extend`, \
where the config has the last word, and try again. Nothing was written",
                    name.path[0], self.file
                ));
            }
        }
        Ok(())
    }

    /// Variables of the design that another stylesheet of the app sets, so init cannot take their values over.
    pub(super) fn set_elsewhere(&self, tokens: &BTreeSet<&str>) -> Result<(), String> {
        let new = |n: &str| tokens.contains(n) && !self.css.defines(n) && !self.is_font_of_the_page(n);
        let entry = inside(&self.root, &self.entry);
        let others = self.code.iter().filter(|(path, _)| path.ends_with(".css") && !self.sheets.iter().any(|s| s.path == self.root.join(path)));
        for (path, css) in others {
            let theme = Theme::parse(css);
            let page = theme.modes(|_| false);
            if let Some(d) = declarations(css).iter().find(|d| new(&d.name) && !theme.applies(&page, &d.context).is_empty()) {
                return Err(format!(
                    "{path} sets `{}`, and {entry} does not import that file, so init cannot take its values over. Import it in {entry}, and \
try again. Nothing was written",
                    d.name
                ));
            }
        }
        Ok(())
    }

    /// As in `sans: ["var(--font-sans)"]`, where code sets the variable. The generated part leaves it out.
    fn is_font_of_the_page(&self, variable: &str) -> bool {
        let Some(family) = variable.strip_prefix("--font-") else { return false };
        let places = [&["theme", "fontFamily", family][..], &["theme", "extend", "fontFamily", family]];
        places.iter().filter_map(|place| self.config.entry(place)).any(|e| match &e.node {
            Node::Plain(value) => reads(&value.to_string()).any(|n| n == variable),
            Node::Code(start) => start.iter().any(|text| reads(text).any(|n| n == variable)),
            Node::Group(_) | Node::Own(_) => false,
        })
    }

    /// Names of new classes and variables that the app uses for something else. Here those are two things: a class can be
    /// new when a variable with its name is not.
    fn taken(&self, code: &Code, before: &Value, after: &Value, sheets: &[Sheet]) -> BTreeMap<String, Places> {
        let classes = |theme: &Value| {
            let lines = names(theme).into_iter().flat_map(|n| n.texts.into_iter().map(move |(end, text)| format!("  {}{end}: {};\n", n.variable, bare(&text))));
            Theme::parse(&format!("@theme {{\n  --*: initial;\n{}}}\n", lines.collect::<String>()))
        };
        let mut out = code.taken_classes(&self.sheets, &classes(before), &classes(after));
        for (name, places) in code.taken_variables(&self.css, &styles::theme("", sheets)) {
            out.entry(name.clone()).or_default().insert(name, places);
        }
        out
    }

    /// Classes and variables that would look different.
    fn wrong(&self, before: &Value, after: &Value, sheets: &[Sheet]) -> Vec<Wrong> {
        let class = |name: &str| format!("--class({name})");
        let theme = |theme: &Value, sheets: &[Sheet]| {
            let all = names(theme);
            let lines = all.iter().flat_map(|n| n.texts.iter().map(|(end, text)| format!("{}: {};\n", class(&format!("{}{end}", n.variable)), bare(text))));
            let classes = format!("@theme {{\n{}}}\n", lines.collect::<String>());
            (all, styles::theme(&classes, sheets))
        };
        let ((was, then), (is, now)) = (theme(before, &self.sheets), theme(after, sheets));
        let mut shown: BTreeMap<String, (String, String)> = BTreeMap::new();
        for name in &was {
            for (end, _) in &name.texts {
                let of = if end.is_empty() { String::new() } else { format!(" ({})", end.trim_start_matches('-').replace('-', " ")) };
                shown.insert(class(&format!("{}{end}", name.variable)), (name.variable.clone(), format!("`theme.{}`{of}", name.path.join("."))));
            }
        }
        let classes = changes(&then, &now, shown.keys()).into_iter().map(|(class, what)| {
            let (name, path) = &shown[&class];
            Wrong { name: name.clone(), is_class: true, what: format!("{path} {what}") }
        });
        let variables: BTreeSet<String> = self.sheets.iter().flat_map(|s| declarations(&s.css)).map(|d| d.name).collect();
        let variables = variables.into_iter().filter_map(|name| {
            let what = cascade::differs(&then.cascade, &now.cascade, &name)?;
            Some(Wrong { name, is_class: false, what })
        });
        let faded = was.iter().filter(|n| n.path[0] == "colors").filter_map(|n| {
            let now = is.iter().find(|m| m.variable == n.variable)?;
            let what = || format!("`theme.{}` would take an opacity in another way", n.path.join("."));
            (opacity(&n.texts[0].1) != opacity(&now.texts[0].1)).then(|| Wrong { name: n.variable.clone(), is_class: true, what: what() })
        });
        classes.chain(variables).chain(faded).collect()
    }
}

/// Which of these names get another value in another theme, and what happens to it: `is 4px and would become 8px (dark)`.
fn changes<'n>(before: &Theme, after: &Theme, names: impl Iterator<Item = &'n String> + Clone) -> Vec<(String, String)> {
    // `.btn-dark` with variables of its own is no theme, unless it sets something that one of these names reads.
    let (mut read, mut open): (BTreeSet<&str>, Vec<&str>) = (BTreeSet::new(), names.clone().map(String::as_str).collect());
    while let Some(name) = open.pop() {
        if read.insert(name) {
            open.extend([before, after].iter().filter_map(|t| t.cascade.rules.get(name)).flatten().flat_map(|r| reads(&r.value)));
        }
    }
    let [old, new] = [before, after].map(|t| t.modes(|name| read.contains(name)));
    let mut found: BTreeMap<(String, String), Vec<&str>> = BTreeMap::new();
    for name in names {
        for mode in &new {
            // More contrast and less motion are new, so there the app must look as it does without them.
            let same = old.iter().find(|m| m.name == mode.name);
            let was = same.or_else(|| old.iter().find(|m| m.name == "dark" && mode.name.ends_with("-dark"))).unwrap_or(&old[0]);
            // What only the browser can fill in has to be the same text.
            let text = |theme: &Theme, mode: &Mode| theme.raw(mode, name).map(|v| theme.expand(mode, v).unwrap_or_else(|| v.into()));
            let (then, now) = (text(before, was), text(after, mode));
            if now.as_deref().map(values::normal) != then.as_deref().map(values::normal) {
                let show = |v: Option<String>| v.unwrap_or_else(|| "nothing".into());
                found.entry((name.clone(), format!("is {} and would become {}", show(then), show(now)))).or_default().push(&mode.name);
            }
        }
    }
    let only = |modes: Vec<&str>| if modes.len() == new.len() { String::new() } else { format!(" ({})", modes.join(", ")) };
    found.into_iter().map(|((name, what), modes)| (name, what + &only(modes))).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hold {
    /// `24 95% 53%`
    Numbers,
    /// `#f97316`
    Whole,
}

/// Three numbers cannot come out of a whole colour, so a token that refers to one in any mode is whole too.
pub(super) fn spread(files: &mut BTreeMap<String, Value>) -> Result<(), String> {
    let mut whole: BTreeSet<String> = BTreeSet::new();
    {
        let resolver = project::resolver(files)?;
        let all: Vec<Tokens> = resolver.inputs().iter().map(|i| resolver.resolve(i)).collect::<Result<_, _>>().map_err(|p| project::explain(vec![p]))?;
        let is_whole = |t: &Token| t.extensions[EXTENSION]["form"] == "whole";
        loop {
            let refers = |t: &Token| reference(&t.source).is_some_and(|path| whole.contains(path));
            let colors = all.iter().flat_map(|t| &t.tokens).filter(|(path, t)| t.kind == "color" && !whole.contains(*path));
            let found: Vec<String> = colors.filter(|(_, t)| is_whole(t) || refers(t)).map(|(path, _)| path.clone()).collect();
            if found.is_empty() {
                break;
            }
            whole.extend(found);
        }
    }
    let Some(semantic) = files.get_mut(SEMANTIC) else { return Ok(()) };
    for path in whole {
        if let Some(token) = semantic.pointer_mut(&format!("/{}", path.replace('.', "/"))) {
            mark(token, "whole");
        }
    }
    Ok(())
}

/// Sets the form of every colour in a group.
pub(super) fn mark(group: &mut Value, form: &str) {
    if group.get("$value").is_some() {
        group["$extensions"][EXTENSION]["form"] = json!(form);
        return;
    }
    let inner = group.as_object_mut().into_iter().flatten().filter(|(name, _)| !name.starts_with('$'));
    inner.for_each(|(_, child)| mark(child, form));
}
