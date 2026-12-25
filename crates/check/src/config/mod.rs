//! Reads the config of Tailwind 3 without running it, and changes its text in exact places. Next to source.rs, the only
//! file that knows about the parser.

mod code;
mod files;
#[cfg(test)]
mod tests;
mod theme;

pub use code::is_known_plugin;
pub use files::{ENDINGS, all, asked, file, handed, preset};
pub use theme::{stylesheet, theme, variables};

use self::code::{Reader, Way, brings, constant, exported, hidden, is_nameless, label, mixed, module, name, object, plain, prefix, uses};
use self::theme::{DEFAULT, find, tree};
use crate::deep::is_too_deep;
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_parser::Parser;
use oxc_span::SourceType;
use serde_json::Value;
use std::ops::Range;
use std::slice;
use trueline_export::tailwind3::{self, OWN};

/// What stands behind a name in a config.
#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Group(Vec<Entry>),
    /// A text, a number or a list that is written out.
    Plain(Value),
    /// A part of Tailwind itself by its name, such as `colors.orange`.
    Own(Value),
    /// Only running the config tells. Of a list, the texts it starts with.
    Code(Vec<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// `None` for `...colors` and `[name]: value`.
    pub name: Option<String>,
    pub node: Node,
    /// The comment that belongs to it.
    pub note: Option<String>,
    /// Something in front of it in the same group can give the same name, and would show without this one.
    pub covers: bool,
    /// From the name to the end of the value.
    inside: Range<usize>,
    /// The same with its comment, its comma and the rest of its line.
    whole: Range<usize>,
}

impl Entry {
    /// Names that only running the config tells, as in `...palette` and `[name]: value`. Those of Tailwind itself are known.
    pub fn is_unknown(&self) -> bool {
        self.name.is_none() && !matches!(self.node, Node::Own(_))
    }

    /// Whether it can give this name.
    fn gives(&self, name: &str) -> bool {
        match (&self.name, &self.node) {
            (Some(own), _) => own == name,
            (None, Node::Own(all)) => all.get(name).is_some(),
            (None, _) => true,
        }
    }
}

#[derive(Debug)]
pub struct Config {
    /// The whole file.
    pub text: String,
    entries: Vec<Entry>,
    /// Right after the brace of the config object.
    start: usize,
    /// The file or package of each preset, in the order of the list. `None` when it is made in another way.
    pub presets: Vec<Option<String>>,
    /// What stands in front of every class.
    pub prefix: Option<Node>,
    /// Other files whose settings are mixed in.
    pub mixed: Vec<String>,
    /// What is mixed in and can hold the theme.
    hidden: Option<String>,
    /// Plugins, and functions around the settings, that can bring names of their own.
    pub others: Vec<String>,
    /// Where the file uses the settings again after it made them, such as `config.theme`.
    pub again: Option<String>,
    /// Each statement that brings in the theme of Tailwind itself, with the names that it gives.
    brings: Vec<(Range<usize>, Vec<String>)>,
    /// Classes that Tailwind makes also when no file mentions them. What a pattern between them stands for is not known.
    pub safelist: Option<Vec<String>>,
}

const KEYS: [&str; 6] = ["content", "theme", "plugins", "presets", "darkMode", "purge"];

const SYSTEM_IS_DARK: &str = "@media (prefers-color-scheme: dark)";

/// Whether something is written next to the names in a group. What stands behind its brace is about the group itself.
fn has_comments(group: &str) -> bool {
    group.lines().skip(1).any(|l| l.contains("//") || l.contains("/*"))
}

/// A comment on one line.
fn words(comment: &str) -> String {
    comment.lines().map(|l| l.trim().trim_start_matches('*').trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")
}

impl Config {
    pub fn read(text: &str) -> Result<Self, String> {
        Self::read_with(text, &DEFAULT)
    }

    /// For another version of Tailwind, with what is known of `tailwindcss/defaultTheme` there.
    pub fn read_with(text: &str, usual: &Value) -> Result<Self, String> {
        let allocator = Allocator::default();
        // Tailwind takes types in any of its endings.
        let parsed = (!is_too_deep(text)).then(|| Parser::new(&allocator, text, SourceType::ts()).parse());
        let parsed = parsed.filter(|p| !p.program.body.is_empty()).ok_or("it could not be read")?;
        let program = &parsed.program;
        let elsewhere = "its settings are made in another place. Write them out in this file, and name another config in `presets`, as in \
`presets: [require(\"../../tailwind.config.js\")]`";
        let value = exported(program).ok_or(elsewhere)?;
        let mut way = Way { names: vec!["module.exports".into()], functions: Vec::new() };
        let object = object(value, program, text, &mut way, 0).ok_or(elsewhere)?;
        let reader = Reader { text, program, usual };
        let setting = |key: &str| {
            let found = object.properties.iter().filter_map(ObjectPropertyKind::as_property).find(|p| name(&p.key).as_deref() == Some(key));
            found.map(|p| p.value.get_inner_expression())
        };
        let presets = match setting("presets") {
            Some(Expression::ArrayExpression(a)) => a.elements.iter().map(|e| module(e.as_expression()?, program)).collect(),
            _ => Vec::new(),
        };
        let list = setting("safelist").and_then(|e| if let Expression::Identifier(id) = e { constant(&id.name, program) } else { Some(e) });
        let safelist = match list.map(Expression::get_inner_expression) {
            // Tailwind reads a text as it reads a file, so there can be several classes in it.
            Some(Expression::ArrayExpression(a)) => {
                let texts = a.elements.iter().filter_map(|e| Some(plain(e.as_expression()?)?.as_str()?.to_string()));
                Some(texts.flat_map(|t| t.split_whitespace().map(str::to_string).collect::<Vec<_>>()).collect())
            }
            _ => None,
        };
        let mut others = way.functions;
        match setting("plugins") {
            Some(Expression::ArrayExpression(a)) => {
                let unknown = a.elements.iter().filter(|e| !e.as_expression().is_some_and(|e| is_nameless(e, program)));
                others.extend(unknown.map(|e| e.as_expression().map_or("plugins".into(), |e| label(e, program, text))));
            }
            Some(_) => others.push("plugins".into()),
            None => {}
        }
        let again = reader.again(object.span, &way.names);
        let (entries, start) = (reader.entries(object), object.span.start as usize + 1);
        let (prefix, mixed, hidden) = (prefix(object, program, text, 0), mixed(object, program), hidden(object, program, text));
        Ok(Self { text: text.into(), entries, start, presets, prefix, mixed, hidden, others, again, brings: brings(program, text), safelist })
    }

    pub fn entry(&self, path: &[&str]) -> Option<&Entry> {
        find(&self.entries, path)
    }

    /// Where Tailwind looks for classes, as it is written.
    pub fn content(&self) -> Option<&str> {
        self.entry(&["content"]).map(|e| &self.text[e.inside.clone()])
    }

    /// Every name in the theme that is written out here, with the keys that lead to it in this config.
    pub fn names(&self) -> Vec<(Vec<String>, tailwind3::Name)> {
        let part = |start: &[&str]| {
            let theme = self.entry(start).map(|e| tree(&e.node)).unwrap_or_default();
            let start: Vec<String> = start.iter().map(|s| (*s).to_string()).collect();
            tailwind3::names(&theme).into_iter().map(move |n| (start.iter().chain(&n.path).cloned().collect(), n)).collect::<Vec<_>>()
        };
        // A colour that Tailwind itself has, as in `brand: colors.orange`, is no value of this config.
        let is_written = |(path, _): &(Vec<String>, tailwind3::Name)| {
            self.entry(&path.iter().map(String::as_str).collect::<Vec<_>>()).is_some_and(|e| matches!(e.node, Node::Plain(_)))
        };
        [part(&["theme"]), part(&["theme", "extend"])].concat().into_iter().filter(is_written).collect()
    }

    /// Other settings are mixed in at the top, such as `{ ...base, theme: {} }`.
    pub fn is_open(&self) -> bool {
        self.entries.iter().any(Entry::is_unknown)
    }

    /// What `dark:` asks, in the words of Tailwind 4: `&:is(.dark *)` for `darkMode: "class"`. `None` when the config does
    /// not say, and empty when only running it tells.
    pub fn dark(&self) -> Option<String> {
        let value = tree(&self.entry(&["darkMode"])?.node);
        let (mode, more) = if value.is_array() { (&value[0], &value[1]) } else { (&value, &Value::Null) };
        let selector = more.as_str().unwrap_or(".dark");
        Some(match mode.as_str() {
            Some("media") => SYSTEM_IS_DARK.into(),
            None if *mode == false => SYSTEM_IS_DARK.into(),
            Some("class") => format!("&:is({selector} *)"),
            Some("selector") => format!("&:where({selector}, {selector} *)"),
            Some("variant") => {
                let list: Vec<&str> = more.as_str().into_iter().chain(more.as_array().into_iter().flatten().filter_map(Value::as_str)).collect();
                if list.iter().any(|v| v.contains('{')) { String::new() } else { list.join(", ") }
            }
            _ => String::new(),
        })
    }

    /// It says something about this part of the theme, in code or not.
    pub fn says(&self, key: &str) -> bool {
        let places = [self.entry(&["theme", key]), self.entry(&["theme", "extend", key])];
        places.into_iter().flatten().any(|e| !matches!(&e.node, Node::Group(all) if all.is_empty()))
    }

    /// The first part of the theme with names of Trueline that only running the config tells.
    fn made(&self) -> Option<String> {
        fn first(node: &Node, path: String) -> Option<String> {
            match node {
                Node::Group(all) => all.iter().find_map(|e| match &e.name {
                    Some(name) => first(&e.node, format!("{path}.{name}")),
                    None => Some(path.clone()),
                }),
                // The values that Tailwind has itself are others in version 4.
                Node::Code(_) | Node::Own(_) => Some(path),
                Node::Plain(_) => None,
            }
        }
        [&["theme"][..], &["theme", "extend"]].into_iter().find_map(|path| match &self.entry(path)?.node {
            Node::Group(all) => all.iter().find_map(|e| match e.name.as_deref() {
                Some(name) => first(&e.node, name.into()).filter(|_| OWN.get(name).is_some()),
                None => Some(path.join(".")),
            }),
            node => first(node, path.join(".")),
        })
    }

    /// Code gives some of the names in the theme.
    pub fn is_made(&self) -> bool {
        fn is_made(node: &Node) -> bool {
            matches!(node, Node::Group(all) if all.iter().any(|e| e.is_unknown() || is_made(&e.node)))
        }
        self.entry(&["theme"]).is_some_and(|e| matches!(e.node, Node::Code(_)) || is_made(&e.node))
    }

    /// A plugin or code in it can give colours whose names nobody knows without running it.
    pub fn has_unknown_colors(&self) -> bool {
        // The last `colors` in a group counts, and what is in front of it does not.
        let is_unknown = |e: &Entry| match &e.node {
            Node::Group(all) => all.iter().rev().take_while(|e| e.name.as_deref() != Some("colors")).any(Entry::is_unknown),
            node => matches!(node, Node::Code(_)),
        };
        let places = [&["theme", "extend"][..], &["theme", "extend", "colors"], &["theme", "colors"]];
        !self.others.is_empty() || places.iter().filter_map(|place| self.entry(place)).any(is_unknown)
    }

    /// `dark:` follows the setting of the system.
    pub fn follows_system(&self) -> Option<bool> {
        self.dark().map(|asks| asks == SYSTEM_IS_DARK)
    }

    /// The text without some of its entries, and without the groups and imports that nothing needs then.
    pub fn without(&self, gone: &impl Fn(&[&str]) -> bool) -> String {
        let mut cuts = Vec::new();
        self.cut(&self.entries, &mut Vec::new(), gone, &mut cuts);
        let unused = |(statement, names): &&(Range<usize>, Vec<String>)| {
            let around = |cuts: &[Range<usize>]| self.except(0..self.text.len(), &mut [cuts, slice::from_ref(statement)].concat());
            uses(&around(&[]), names) && !uses(&around(&cuts), names)
        };
        let unused: Vec<Range<usize>> = self.brings.iter().filter(unused).map(|(statement, _)| self.with_its_lines(statement)).collect();
        cuts.extend(unused);
        self.except(0..self.text.len(), &mut cuts)
    }

    /// A statement with the rest of its line, and the empty line behind it when there is one in front or nothing at all.
    fn with_its_lines(&self, statement: &Range<usize>) -> Range<usize> {
        let line = |from: usize| self.text[from..].find('\n').map_or(self.text.len(), |i| from + i + 1);
        let end = line(statement.end);
        let behind = &self.text[statement.end..end];
        if !behind.trim().is_empty() {
            return statement.start..statement.end + behind.len() - behind.trim_start().len();
        }
        let is_apart = self.text[..statement.start].lines().next_back().is_none_or(|l| l.trim().is_empty());
        let next = line(end);
        statement.start..if is_apart && self.text[end..next].trim().is_empty() { next } else { end }
    }

    /// A part of the text without these pieces of it.
    fn except(&self, part: Range<usize>, cuts: &mut [Range<usize>]) -> String {
        cuts.sort_by_key(|c| (c.start, c.end));
        let (mut out, mut at) = (String::new(), part.start);
        for cut in cuts {
            out += &self.text[at..cut.start.max(at)];
            at = at.max(cut.end);
        }
        out + &self.text[at..part.end]
    }

    /// Whether nothing is left in this group.
    fn cut<'e>(&self, entries: &'e [Entry], path: &mut Vec<&'e str>, gone: &impl Fn(&[&str]) -> bool, cuts: &mut Vec<Range<usize>>) -> bool {
        let mut left = None;
        for (i, entry) in entries.iter().enumerate() {
            path.push(entry.name.as_deref().unwrap_or_default());
            let mut inner = Vec::new();
            let goes = match &entry.node {
                Node::Group(all) => {
                    let empty = self.cut(all, path, gone, &mut inner);
                    // Without this group, other names would come back: Tailwind's own, or those from in front of it.
                    let hides = entry.covers || path.len() == 2 && path[0] == "theme" && path[1] != "extend";
                    empty && !hides && !has_comments(&self.except(entry.inside.clone(), &mut inner))
                }
                Node::Plain(_) => entry.name.is_some() && gone(path),
                Node::Own(_) | Node::Code(_) => false,
            };
            path.pop();
            if goes {
                cuts.push(entry.whole.clone());
            } else {
                cuts.append(&mut inner);
                left = Some(i);
            }
        }
        let Some(i) = left else { return !entries.is_empty() };
        // `{ a: 1, b: 2 }` without `b` is `{ a: 1 }`. A comma at the end of a line stays, and so does a comment.
        let mut rest: Vec<_> = entries[i + 1..].iter().map(|e| e.whole.clone()).collect();
        if let Some(last) = rest.last().cloned() {
            let start = entries[i].inside.end;
            let gap = self.except(start..last.end, &mut rest);
            if gap.trim() == "," && !gap.trim_start().contains('\n') {
                cuts.truncate(cuts.len() - rest.len());
                cuts.push(start..self.text[..last.end].trim_end().len());
            }
        }
        false
    }

    /// The text with one more preset. It comes first in a list, because Tailwind's own theme counts after every preset,
    /// and a later one would hide what another preset replaces.
    pub fn with_preset(&self, file: &str) -> Result<String, String> {
        let quote = if self.text.matches('\'').count() > self.text.matches('"').count() { '\'' } else { '"' };
        let preset = format!("require({quote}{file}{quote})");
        let insert = |at: usize, text: String| format!("{}{text}{}", &self.text[..at], &self.text[at..]);
        if let Some(entry) = self.entry(&["presets"]) {
            let value = self.text[entry.inside.clone()].split_once(':').map_or("", |(_, v)| v.trim_start());
            if !value.starts_with('[') {
                return Err("its `presets` are made in another place. Write them out in this file, as in `presets: [require(\"./brand.js\")]`".into());
            }
            let at = entry.inside.end - value.len() + 1;
            if self.text[at..].trim_start().starts_with(']') {
                return Err("its list of `presets` is empty, which turns Tailwind's own theme off. Take that list out".into());
            }
            let gap: String = self.text[at..].chars().take_while(|c| c.is_whitespace()).collect();
            return Ok(insert(at, if gap.is_empty() { format!("{preset}, ") } else { format!("{gap}{preset},") }));
        }
        if self.is_open() {
            return Err("it takes settings from another place, which can hold `presets` too. Name that place in `presets` instead, as in \
`presets: [require(\"../../tailwind.config.js\")]`".into());
        }
        let first = self.entries.first().map_or(self.start, |e| e.inside.start);
        let line = self.text[..first].rfind('\n').map_or(0, |i| i + 1);
        let indent = &self.text[line..first];
        let end = if self.text[self.start..].starts_with("\r\n") { "\r\n" } else { "\n" };
        Ok(match line > self.start && indent.trim().is_empty() {
            true => insert(self.start, format!("{end}{indent}presets: [{preset}],")),
            false => insert(self.start, format!(" presets: [{preset}],")),
        })
    }
}
