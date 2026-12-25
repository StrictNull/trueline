//! Reads the config of Tailwind 3 without running it, and changes its text in exact places. Next to source.rs, the only
//! file that knows about the parser.

use crate::deep::is_too_deep;
use oxc_allocator::Allocator;
use oxc_ast::Comment;
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType, Span};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::slice;
use std::sync::LazyLock;
use trueline_export::tailwind3::{self, OWN, bare};
use trueline_project::packages;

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

/// Statements such as `import { fontFamily } from "tailwindcss/defaultTheme"`, with the names that they give.
fn brings(program: &Program<'_>, text: &str) -> Vec<(Range<usize>, Vec<String>)> {
    let names = |s: &Statement<'_>| -> Option<Vec<String>> {
        Some(match s {
            Statement::ImportDeclaration(i) => i.specifiers.iter().flatten().map(|s| s.local().name.to_string()).collect(),
            Statement::VariableDeclaration(d) => match &d.declarations.first().filter(|_| d.declarations.len() == 1)?.id {
                BindingPattern::BindingIdentifier(id) => vec![id.name.to_string()],
                BindingPattern::ObjectPattern(p) => p.properties.iter().map(|p| Some(p.value.get_binding_identifier()?.name.to_string())).collect::<Option<_>>()?,
                _ => return None,
            },
            _ => return None,
        })
    };
    let of_tailwind = program.body.iter().filter(|s| text[range(s.span())].contains("tailwindcss/defaultTheme"));
    of_tailwind.filter_map(|s| Some((range(s.span()), names(s).filter(|n| !n.is_empty())?))).collect()
}

/// Whether code uses one of these names. In `fontFamily: {}` and `theme.fontFamily` it is the name of something else.
fn uses(code: &str, names: &[String]) -> bool {
    let in_name = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
    let is_use = |(i, name): (usize, &str)| {
        let (before, after) = (&code[..i], &code[i + name.len()..]);
        let is_part = before.ends_with(in_name) || after.starts_with(in_name) || before.ends_with('.') && !before.ends_with("...");
        !is_part && !after.trim_start_matches(['"', '\'']).starts_with(':')
    };
    names.iter().any(|name| code.match_indices(name.as_str()).any(is_use))
}

/// What a constant in this file is set to.
fn constant<'a, 'p>(name: &str, program: &'p Program<'a>) -> Option<&'p Expression<'a>> {
    let constants = program.body.iter().filter_map(|s| match s {
        Statement::VariableDeclaration(d) => Some(d),
        Statement::ExportDeclaration(e) => match &e.declaration {
            Declaration::VariableDeclaration(d) => Some(d),
            _ => None,
        },
        _ => None,
    });
    let named = |d: &&'p VariableDeclarator<'a>| matches!(&d.id, BindingPattern::BindingIdentifier(id) if id.name == name);
    constants.flat_map(|d| &d.declarations).find(named)?.init.as_ref()
}

/// The prefix of the classes, also when it is a constant of this file or comes from one with `...base`. The last one counts,
/// and `undefined` sets nothing.
fn prefix(o: &ObjectExpression<'_>, program: &Program<'_>, text: &str, depth: usize) -> Option<Node> {
    o.properties.iter().rev().find_map(|p| match p {
        ObjectPropertyKind::ObjectProperty(p) if name(&p.key).as_deref() == Some("prefix") => {
            let value = p.value.get_inner_expression();
            let value = if let Expression::Identifier(id) = value { constant(&id.name, program).map_or(value, Expression::get_inner_expression) } else { value };
            match value {
                Expression::Identifier(id) if id.name == "undefined" => None,
                Expression::NullLiteral(_) => Some(Node::Plain(json!(""))),
                _ => Some(plain(value).map_or_else(|| Node::Code(start(value)), Node::Plain)),
            }
        }
        ObjectPropertyKind::SpreadProperty(s) if depth < 5 => prefix(object(&s.argument, program, text, &mut Way::default(), depth)?, program, text, depth + 1),
        _ => None,
    })
}

/// Settings that are mixed in and can bring a theme, because no own one stands behind them: `...base`.
fn hidden(o: &ObjectExpression<'_>, program: &Program<'_>, text: &str) -> Option<String> {
    let key = |p: &ObjectPropertyKind<'_>| name(&p.as_property()?.key);
    let behind = o.properties.iter().rev().take_while(|p| key(p).as_deref() != Some("theme"));
    // A constant of this file can be read.
    let is_plain = |e: &Expression<'_>| object(e, program, text, &mut Way::default(), 0)
        .is_some_and(|o| o.properties.iter().all(|p| key(p).is_some_and(|k| !["theme", "presets", "plugins"].contains(&k.as_str()))));
    behind.filter_map(|p| if let ObjectPropertyKind::SpreadProperty(s) = p { Some(s) } else { None })
        .find(|s| !is_plain(&s.argument)).map(|s| text[range(s.span)].to_string())
}

/// The files that are mixed in with `...require("./base")`.
fn mixed(o: &ObjectExpression<'_>, program: &Program<'_>) -> Vec<String> {
    o.properties.iter().filter_map(|p| if let ObjectPropertyKind::SpreadProperty(s) = p { module(&s.argument, program) } else { None }).collect()
}

/// How a file gets to its settings.
#[derive(Default)]
struct Way {
    /// The constants that hold them.
    names: Vec<String>,
    /// The functions around them.
    functions: Vec<String>,
}

/// The object that a value stands for: itself, a constant in the same file, or what a function gets.
fn object<'a, 'p>(value: &'p Expression<'a>, program: &'p Program<'a>, text: &str, way: &mut Way, depth: usize) -> Option<&'p ObjectExpression<'a>> {
    match value.get_inner_expression() {
        _ if depth > 5 => None,
        Expression::ObjectExpression(o) => Some(o),
        Expression::Identifier(id) => {
            way.names.push(id.name.to_string());
            object(constant(&id.name, program)?, program, text, way, depth + 1)
        }
        Expression::CallExpression(call) => {
            way.functions.push(label(&call.callee, program, text));
            let is_config = |o: &&'p ObjectExpression<'a>| {
                o.properties.iter().filter_map(|p| name(&p.as_property()?.key)).any(|n| KEYS.contains(&n.as_str()))
            };
            let all = call.arguments.iter().filter_map(Argument::as_expression);
            let mut found = all.filter_map(|e| object(e, program, text, way, depth + 1)).filter(is_config);
            found.next().filter(|_| found.next().is_none())
        }
        _ => None,
    }
}

/// What a person calls it: the package, or the name that it has in this file.
fn label(e: &Expression<'_>, program: &Program<'_>, text: &str) -> String {
    match e.get_inner_expression() {
        Expression::CallExpression(call) if module(e, program).is_none() => label(&call.callee, program, text),
        inner => module(inner, program).unwrap_or_else(|| text[range(inner.span())].chars().take_while(|c| !c.is_whitespace() && *c != '(').collect()),
    }
}

/// Plugins that many apps have, and that add no name to the theme. Tailwind itself said so, with each of these packages.
const NAMELESS: [&str; 9] = [
    "@headlessui/tailwindcss", "@iconify/tailwind", "preline/plugin", "tailwind-scrollbar", "tailwind-scrollbar-hide", "tailwindcss-animate",
    "tailwindcss-animated", "tailwindcss-radix", "tailwindcss-safe-area",
];

/// A package whose plugin gives the theme no names.
pub fn is_known_plugin(name: &str) -> bool {
    name.starts_with("@tailwindcss/") || NAMELESS.contains(&name)
}

/// A plugin without names of its own: a function, or a package that is known to have none.
fn is_nameless(plugin: &Expression<'_>, program: &Program<'_>) -> bool {
    let part = |e: &Expression<'_>| if let Expression::Identifier(id) = e.get_inner_expression() { member(&id.name, program) } else { None };
    let package = |e: &Expression<'_>| module(e, program).or_else(|| Some(part(e)?.0));
    let known = |e: &Expression<'_>| package(e).is_some_and(|p| is_known_plugin(&p));
    match plugin.get_inner_expression() {
        Expression::FunctionExpression(_) | Expression::ArrowFunctionExpression(_) => true,
        // What comes second can have a theme in it.
        Expression::CallExpression(call) if module(&call.callee, program).as_deref() == Some("tailwindcss/plugin") => call.arguments.len() == 1,
        Expression::CallExpression(call) => known(plugin) || known(&call.callee),
        Expression::Identifier(id) => {
            let is_it = |s: &Statement<'_>| matches!(s, Statement::FunctionDeclaration(f) if f.id.as_ref().is_some_and(|f| f.name == id.name));
            let value = constant(&id.name, program).map(Expression::get_inner_expression).filter(|e| !matches!(e, Expression::Identifier(_)));
            known(plugin) || program.body.iter().any(is_it) || value.is_some_and(|e| is_nameless(e, program))
        }
        _ => false,
    }
}

/// What the file gives to Tailwind.
fn exported<'a, 'p>(program: &'p Program<'a>) -> Option<&'p Expression<'a>> {
    program.body.iter().find_map(|s| match s {
        Statement::ExportDefaultDeclaration(e) => e.declaration.as_expression(),
        Statement::TSExportAssignment(e) => Some(&e.expression),
        Statement::ExpressionStatement(e) => match &e.expression {
            Expression::AssignmentExpression(a) if matches!(&a.left, AssignmentTarget::StaticMemberExpression(m)
                if m.property.name == "exports" && m.object.is_specific_id("module")) => Some(&a.right),
            _ => None,
        },
        _ => None,
    })
}

/// The file or package behind `require("./base")`, or behind a name that was imported.
fn module(e: &Expression<'_>, program: &Program<'_>) -> Option<String> {
    match e.get_inner_expression() {
        Expression::CallExpression(call) if call.callee.is_specific_id("require") => {
            Some(plain(call.arguments.first()?.as_expression()?)?.as_str()?.to_string())
        }
        Expression::Identifier(id) => program.body.iter().find_map(|s| match s {
            Statement::ImportDeclaration(i) => {
                let whole = |s: &ImportDeclarationSpecifier<'_>| !matches!(s, ImportDeclarationSpecifier::ImportSpecifier(_)) && s.local().name == id.name;
                i.specifiers.iter().flatten().any(whole).then(|| Some(i.source.value.as_str()?.to_string()))?
            }
            _ => None,
        }).or_else(|| module(constant(&id.name, program).filter(|e| !matches!(e, Expression::Identifier(_)))?, program)),
        _ => None,
    }
}

/// A name that was taken out of a module, as in `const { fontFamily } = require("tailwindcss/defaultTheme")`: the module,
/// and what it is called there.
fn member(local: &str, program: &Program<'_>) -> Option<(String, String)> {
    program.body.iter().find_map(|s| match s {
        Statement::ImportDeclaration(i) => i.specifiers.iter().flatten().find_map(|s| match s {
            ImportDeclarationSpecifier::ImportSpecifier(s) if s.local.name == local => {
                Some((i.source.value.as_str()?.to_string(), s.imported.name().to_string()))
            }
            _ => None,
        }),
        Statement::VariableDeclaration(d) => d.declarations.iter().find_map(|d| {
            let BindingPattern::ObjectPattern(names) = &d.id else { return None };
            let is_it = |p: &&BindingProperty<'_>| matches!(&p.value, BindingPattern::BindingIdentifier(id) if id.name == local);
            Some((module(d.init.as_ref()?, program)?, name(&names.properties.iter().find(is_it)?.key)?))
        }),
        _ => None,
    })
}

/// `tailwindcss/defaultTheme`. Two parts of it are functions, which have no names before Tailwind calls them.
static DEFAULT: LazyLock<Value> = LazyLock::new(|| {
    let mut all = OWN.clone();
    all.as_object_mut().expect("the theme has groups").retain(|key, _| !matches!(key.as_str(), "colors" | "maxWidth"));
    all
});

/// A part of the theme or the palette of Tailwind itself, such as `defaultTheme.fontFamily.sans`.
fn own<'u>(e: &Expression<'_>, program: &Program<'_>, usual: &'u Value) -> Option<&'u Value> {
    let inner = e.get_inner_expression();
    let (file, part) = match inner {
        Expression::StaticMemberExpression(m) => return own(&m.object, program, usual)?.get(m.property.name.as_str()),
        Expression::ComputedMemberExpression(m) => return own(&m.object, program, usual)?.get(plain(&m.expression)?.as_str()?),
        Expression::Identifier(id) if module(inner, program).is_none() => member(&id.name, program).map(|(file, part)| (file, Some(part)))?,
        _ => (module(inner, program)?, None),
    };
    let all = match file.as_str() {
        "tailwindcss/defaultTheme" => usual,
        "tailwindcss/colors" => &OWN["colors"],
        _ => return None,
    };
    part.map_or(Some(all), |part| all.get(part))
}

fn name(key: &PropertyKey<'_>) -> Option<String> {
    Some(key.static_name()?.as_str()?.to_string())
}

/// A value that is written out.
fn plain(e: &Expression<'_>) -> Option<Value> {
    Some(match e.get_inner_expression() {
        Expression::StringLiteral(s) => json!(s.value.as_str()),
        Expression::TemplateLiteral(t) => json!(t.single_quasi()?.as_str()),
        Expression::NumericLiteral(n) => number(n.value),
        Expression::BooleanLiteral(b) => json!(b.value),
        Expression::UnaryExpression(u) if u.operator == UnaryOperator::UnaryNegation => number(-plain(&u.argument)?.as_f64()?),
        Expression::ArrayExpression(a) => a.elements.iter().map(|e| plain(e.as_expression()?)).collect::<Option<Vec<Value>>>()?.into(),
        Expression::ObjectExpression(o) => {
            let field = |p: &ObjectPropertyKind<'_>| {
                let p = p.as_property()?;
                Some((name(&p.key)?, plain(&p.value)?))
            };
            o.properties.iter().map(field).collect::<Option<Map<_, _>>>()?.into()
        }
        _ => return None,
    })
}

fn number(n: f64) -> Value {
    if n.fract() == 0.0 { json!(n as i64) } else { json!(n) }
}

struct Reader<'t, 'p, 'a> {
    text: &'t str,
    program: &'p Program<'a>,
    /// The theme of Tailwind itself.
    usual: &'t Value,
}

fn range(span: Span) -> Range<usize> {
    span.start as usize..span.end as usize
}

/// Comments for other programs, which say nothing about the design.
const DIRECTIVES: [&str; 5] = ["eslint", "@ts-", "biome-", "prettier-", "@type"];

impl Reader<'_, '_, '_> {
    fn node(&self, e: &Expression<'_>) -> Node {
        match e.get_inner_expression() {
            Expression::ObjectExpression(o) => Node::Group(self.entries(o)),
            inner => match plain(inner).or_else(|| self.list(inner)) {
                Some(value) => Node::Plain(value),
                None => own(inner, self.program, self.usual).map_or_else(|| Node::Code(start(inner)), |value| Node::Own(value.clone())),
            },
        }
    }

    /// A list that ends in one of Tailwind itself, such as `["Inter", ...fontFamily.sans]`.
    fn list(&self, e: &Expression<'_>) -> Option<Value> {
        let Expression::ArrayExpression(a) = e else { return None };
        let part = |e: &ArrayExpressionElement<'_>| match e {
            ArrayExpressionElement::SpreadElement(s) => own(&s.argument, self.program, self.usual)?.as_array().cloned(),
            other => Some(vec![plain(other.as_expression()?)?]),
        };
        Some(a.elements.iter().map(part).collect::<Option<Vec<_>>>()?.concat().into())
    }

    fn entries(&self, o: &ObjectExpression<'_>) -> Vec<Entry> {
        let mut free = o.span.start as usize + 1;
        let last = o.span.end as usize - 1;
        let mut out: Vec<Entry> = Vec::new();
        for p in &o.properties {
            let (name, node) = match p {
                ObjectPropertyKind::ObjectProperty(p) => (name(&p.key), self.node(&p.value)),
                ObjectPropertyKind::MethodProperty(p) => (name(&p.key), Node::Code(Vec::new())),
                ObjectPropertyKind::SpreadProperty(s) => {
                    (None, own(&s.argument, self.program, self.usual).map_or(Node::Code(Vec::new()), |v| Node::Own(v.clone())))
                },
            };
            let inside = range(p.span());
            let (whole, note) = self.surroundings(free, &inside, last);
            free = whole.end;
            let covers = name.as_ref().is_some_and(|name| out.iter().any(|e| e.gives(name)));
            out.push(Entry { name, node, note, covers, inside, whole });
        }
        out
    }

    /// What goes when an entry goes, and the words of the comments in it. `free` is where the entry before it ends.
    fn surroundings(&self, free: usize, entry: &Range<usize>, last: usize) -> (Range<usize>, Option<String>) {
        let (mut start, mut end) = (entry.start, entry.end);
        let between = |from: usize, to: usize| &self.text[from..to];
        let words = |c: &Comment| words(between(c.content_span().start as usize, c.content_span().end as usize));
        // An entry that is switched off says nothing about its neighbours, and stays.
        let is_code = |c: &Comment| words(c).ends_with([',', ';', '{', '}', '[', ']']);
        let mut found: Vec<&Comment> = Vec::new();
        for c in self.program.comments.iter().rev().filter(|c| c.span.start as usize >= free && c.span.end as usize <= entry.start) {
            let lines = between(c.span.end as usize, start).matches('\n').count();
            // Behind something else on a line of its own, such as the brace of the group.
            let is_behind = lines == 1 && !self.line(c.span.start as usize).trim().is_empty();
            if lines > 1 || is_behind || is_code(c) {
                break;
            }
            start = c.span.start as usize;
            found.insert(0, c);
        }
        // A comma, and a comment on the same line as the value.
        let spaces = |from: usize| between(from, last).len() - between(from, last).trim_start_matches([' ', '\t']).len();
        let ends_line = |at: usize| between(at, last)[spaces(at)..].starts_with(['\n', '\r']);
        let mut comma = false;
        while end < last {
            let at = end + spaces(end);
            match self.program.comments.iter().find(|c| c.span.start as usize == at && !is_code(c)) {
                // Between a comma and the next one on the line, it is about that one.
                Some(c) if comma && !ends_line(c.span.end as usize) && at + between(at, last).trim_end().len() != c.span.end as usize => break,
                Some(c) => {
                    found.push(c);
                    end = c.span.end as usize;
                }
                None if !comma && between(at, last).trim_start().starts_with(',') => {
                    end = at + between(at, last).find(',').unwrap_or_default() + 1;
                    comma = true;
                }
                None => break,
            }
        }
        // The whole line when nothing else is on it, or else the space on one side.
        let line = start - self.line(start).len();
        match (line >= free && self.line(start).trim().is_empty(), ends_line(end)) {
            (true, true) => (start, end) = (line, end + between(end, last).find('\n').unwrap_or_default() + 1),
            (false, true) => start = self.text[..start].trim_end_matches([' ', '\t']).len(),
            _ => end += spaces(end),
        }
        let words: Vec<String> = found.into_iter().map(words).filter(|w| !w.is_empty() && !DIRECTIVES.iter().any(|d| w.starts_with(d))).collect();
        (start..end, (!words.is_empty()).then(|| words.join(" ")))
    }

    /// What is in front of this place on its line.
    fn line(&self, at: usize) -> &str {
        self.text[..at].rsplit('\n').next().unwrap_or_default()
    }

    /// The first place outside the settings that uses them again. Comments do not count.
    fn again(&self, settings: Span, names: &[String]) -> Option<String> {
        let is_used = |(i, _): (usize, &str)| {
            let at = Span::sized(i as u32, 0);
            let starts = !self.text[..i].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | '.'));
            starts && !settings.contains_inclusive(at) && !self.program.comments.iter().any(|c| c.span.contains_inclusive(at))
        };
        let uses = names.iter().flat_map(|n| ["theme", "presets"].map(|key| format!("{n}.{key}")));
        uses.into_iter().find(|text| self.text.match_indices(text.as_str()).any(is_used))
    }
}

/// Whether something is written next to the names in a group. What stands behind its brace is about the group itself.
fn has_comments(group: &str) -> bool {
    group.lines().skip(1).any(|l| l.contains("//") || l.contains("/*"))
}

/// A comment on one line.
fn words(comment: &str) -> String {
    comment.lines().map(|l| l.trim().trim_start_matches('*').trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")
}

/// The texts at the start of a list that ends in code, such as `["Inter", ...fontFamily.sans]`.
fn start(e: &Expression<'_>) -> Vec<String> {
    let Expression::ArrayExpression(a) = e else { return Vec::new() };
    a.elements.iter().map_while(|e| Some(plain(e.as_expression()?)?.as_str()?.to_string())).collect()
}

fn find<'e>(entries: &'e [Entry], path: &[&str]) -> Option<&'e Entry> {
    // The last one wins when a name is there twice.
    let entry = entries.iter().rfind(|e| e.name.as_deref() == Some(path[0]))?;
    match (&entry.node, &path[1..]) {
        (_, []) => Some(entry),
        (Node::Group(inner), rest) => find(inner, rest),
        _ => None,
    }
}

/// The same as a tree, in which `null` stands for what only running the config tells.
fn tree(node: &Node) -> Value {
    match node {
        Node::Group(entries) => {
            let names = |e: &Entry| match (&e.name, tree(&e.node)) {
                (Some(name), value) => vec![(name.clone(), value)],
                (None, Value::Object(all)) => all.into_iter().collect(),
                (None, _) => Vec::new(),
            };
            entries.iter().flat_map(names).collect::<Map<_, _>>().into()
        }
        Node::Plain(v) | Node::Own(v) => v.clone(),
        Node::Code(_) => Value::Null,
    }
}

/// Puts one part of a theme over another, as Tailwind does for `extend`.
fn extend(base: &mut Value, over: Value) {
    match (base, over) {
        (Value::Object(base), Value::Object(over)) => {
            for (name, value) in over {
                match base.get_mut(&name) {
                    Some(now) if now.is_object() && value.is_object() => extend(now, value),
                    _ => _ = base.insert(name, value),
                }
            }
        }
        // The names are not known, and they come on top of what is there.
        (_, Value::Null) => {}
        (base, over) => *base = over,
    }
}

/// In the order in which Tailwind looks for them.
pub const ENDINGS: [&str; 6] = ["js", "cjs", "mjs", "ts", "cts", "mts"];

/// The name of the config of an app.
pub fn file(root: &Path) -> Option<String> {
    ENDINGS.iter().map(|e| format!("tailwind.config.{e}")).find(|name| root.join(name).is_file())
}

/// The file behind a preset such as `./brand`. `None` for a package.
pub fn preset(root: &Path, name: &str) -> Option<PathBuf> {
    let path = root.join(Some(name).filter(|n| n.starts_with('.'))?.trim_start_matches("./"));
    let endings = ENDINGS.iter().map(|e| PathBuf::from(format!("{}.{e}", path.display())));
    [path.clone()].into_iter().chain(endings).find(|p| p.is_file())
}

/// The config of an app and the presets that it names, the one with the last word first. What cannot be read is left out.
pub fn all(root: &Path) -> Vec<Config> {
    let read = |path: PathBuf| Config::read(&packages::text(&path).ok()?).ok();
    let Some(config) = file(root).and_then(|name| read(root.join(name))) else { return Vec::new() };
    let presets: Vec<Config> = config.presets.iter().rev().flatten().filter_map(|name| read(preset(root, name)?)).collect();
    [config].into_iter().chain(presets).collect()
}

/// Another config that a file next to this one hands to Tailwind, as in `tailwindcss: { config: "./site.js" }`, and that file.
pub fn handed(root: &Path, config: &str) -> Option<(String, String)> {
    let is_config = |name: &str| fs::read_to_string(root.join(name)).ok().and_then(|t| Config::read(&t).ok()).is_some_and(|c| c.entry(&["content"]).is_some());
    let tools = ["postcss", "vite"].into_iter().flat_map(|tool| ENDINGS.map(|e| format!("{tool}.config.{e}")));
    tools.into_iter().find_map(|tool| {
        let text = fs::read_to_string(root.join(&tool)).ok()?;
        let mut names = text.split(['"', '\'', '`']).map(|n| n.trim_start_matches("./"));
        let other = names.find(|n| *n != config && ENDINGS.iter().any(|e| n.ends_with(&format!(".{e}"))) && is_config(n))?.to_string();
        Some((tool, other))
    })
}

/// The names that code asks Tailwind for, such as `colors.brand` in `theme("colors.brand")`. Of a name that is put
/// together when the code runs only the start, which can be empty.
pub fn asked(text: &str) -> Vec<String> {
    #[derive(Default)]
    struct Asked(Vec<String>);
    impl<'a> Visit<'a> for Asked {
        fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
            let is_theme = match &call.callee {
                Expression::Identifier(id) => id.name == "theme",
                Expression::StaticMemberExpression(m) => m.property.name == "theme",
                _ => false,
            };
            if let Some(name) = call.arguments.first().and_then(Argument::as_expression).filter(|_| is_theme) {
                let (text, is_whole) = beginning(name);
                let text = if is_whole { &text } else { text.rsplit_once('.').map_or("", |(start, _)| start) };
                let name = text.split(['/', ' ']).next().unwrap_or_default();
                self.0.push(name.replace('[', ".").replace(']', ""));
            }
            walk::walk_call_expression(self, call);
        }
    }
    let mut out = Asked::default();
    // `<Config>{}` is a type in one and an element in the other, which then cannot be read at all.
    for kind in [SourceType::tsx(), SourceType::ts()].into_iter().take_while(|_| !is_too_deep(text)) {
        let allocator = Allocator::default();
        let program = Parser::new(&allocator, text, kind).parse().program;
        if !program.body.is_empty() {
            out.visit_program(&program);
            break;
        }
    }
    out.0
}

/// What is known of a text before the code runs, and whether that is all of it.
fn beginning(e: &Expression<'_>) -> (String, bool) {
    match e.get_inner_expression() {
        Expression::StringLiteral(s) => (s.value.as_str().unwrap_or_default().to_string(), true),
        Expression::TemplateLiteral(t) => (t.quasis.first().map(|q| q.value.raw.to_string()).unwrap_or_default(), t.expressions.is_empty()),
        Expression::BinaryExpression(b) => (beginning(&b.left).0, false),
        _ => (String::new(), false),
    }
}

/// The names that these give to Tailwind, as Tailwind 4 would have them in a stylesheet.
pub fn variables(configs: &[Config]) -> BTreeMap<String, String> {
    let all = configs.iter().rev().flat_map(Config::names).map(|(_, name)| name);
    // `4.5` and `1/7` cannot be part of a variable.
    let clean = |n: &tailwind3::Name| n.variable.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'));
    let texts = |n: tailwind3::Name| n.texts.iter().map(|(end, text)| (format!("{}{end}", n.variable), bare(text))).collect::<Vec<_>>();
    all.filter(clean).flat_map(texts).collect()
}

/// What these give to Tailwind 4 behind `@config`, as a stylesheet: their names win from Tailwind's own, and lose from those
/// in `@theme`. Or the part of a theme that only running them tells.
pub fn stylesheet(configs: &[Config]) -> Result<String, String> {
    if let Some(part) = configs.iter().find_map(|c| c.hidden.clone().or_else(|| c.made())) {
        return Err(part);
    }
    let mut names = variables(configs);
    // The class `rounded` reads a variable there.
    let corner = |c: &Config| [&["theme", "extend", "borderRadius", "DEFAULT"][..], &["theme", "borderRadius", "DEFAULT"]].into_iter().find_map(|path| {
        if let Node::Plain(Value::String(text)) = &c.entry(path)?.node { Some(("--radius".to_string(), bare(text))) } else { None }
    });
    names.extend(configs.iter().find_map(corner));
    let names: String = names.iter().map(|(name, value)| format!("  {name}: {value};\n")).collect();
    let dark = configs.iter().find_map(Config::dark).map(|asks| format!("@custom-variant dark ({asks});\n"));
    Ok(format!("@theme default inline reference {{\n{names}}}\n{}", dark.unwrap_or_default()))
}

/// The theme that Tailwind makes of these, without running them. The first has the last word, as with a config and its
/// presets, and Tailwind's own values come last.
pub fn theme(configs: &[&Config]) -> Value {
    let mut out = OWN.clone();
    for (key, all) in out.as_object_mut().into_iter().flatten() {
        if let Some(entry) = configs.iter().find_map(|c| c.entry(&["theme", key])) {
            *all = tree(&entry.node);
        }
        for config in configs.iter().rev() {
            if let Some(entry) = config.entry(&["theme", "extend", key]) {
                extend(all, tree(&entry.node));
            }
        }
    }
    out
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

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = r#"import type { Config } from 'tailwindcss';
import { fontFamily } from 'tailwindcss/defaultTheme';

const config = {
	darkMode: ['class'],
	content: ['./src/**/*.{ts,tsx}'],
	theme: {
		container: { center: true },
		extend: {
			fontFamily: { sans: ['var(--font-sans)', ...fontFamily.sans], code: ['Geist Mono', 'monospace'] },
			colors: {
				border: 'hsl(var(--border))',
				primary: { DEFAULT: 'hsl(var(--primary))', foreground: 'hsl(var(--primary-foreground))' },
				// From the logo.
				// Never as text.
				brand: {
					500: '#f97316', // the usual one
					'600': `#ea580c`,
				},
				...more,
				zinc: colors.zinc,
			},
			borderRadius: {
				lg: 'var(--radius)',
				md: 'calc(var(--radius) - 2px)',
			},
			fontSize: { tiny: ['0.625rem', { lineHeight: '0.875rem' }], note: ['13px', '18px'], big: '3rem' },
			zIndex: { top: 60 },
			keyframes: { up: { to: { height: '0' } } },
		},
	},
	plugins: [require('tailwindcss-animate')],
} satisfies Config;

export default config;
"#;

    fn texts(config: &Config) -> BTreeMap<String, String> {
        let all = config.names().into_iter();
        all.flat_map(|(_, n)| n.texts.iter().map(|(end, text)| (format!("{}{end}", n.variable), text.clone())).collect::<Vec<_>>()).collect()
    }

    #[test]
    fn finds_the_settings_however_they_are_exported() {
        for text in [
            "export default { darkMode: 'class' }",
            "module.exports = { darkMode: 'class' }",
            "/** @type {import('tailwindcss').Config} */\nexport default ({ darkMode: 'class' }) satisfies Config",
            "const config: Config = { darkMode: 'class' } as const;\nexport default config;",
            "const base = { darkMode: 'class' };\nmodule.exports = withUI(withTypes(base), { theme: 'x' } && 1);",
            "export default defineConfig({ darkMode: 'class' }, { other: 1 });",
            "export = { darkMode: 'class' }",
        ] {
            let config = Config::read(text).unwrap_or_else(|e| panic!("{e}: {text}"));
            assert_eq!(config.follows_system(), Some(false), "{text}");
        }
        let made = ["export default merge({ theme: {} }, { theme: {} })", "export default require('./base')", "export default ({ a: 1 }, b)"];
        for text in ["", "const a = 1"].into_iter().chain(made) {
            assert!(Config::read(text).is_err(), "{text}");
        }
        let presets = "import a from './a';\nimport { b } from './b';\nconst c = require('@acme/c');\n\
export default { presets: [a, b, c, require('./d'), e()] };";
        let text = |s: &str| Some(s.to_string());
        assert_eq!(Config::read(presets).unwrap().presets, [text("./a"), None, text("@acme/c"), text("./d"), None]);
        assert_eq!(Config::read("export default { darkMode: 'media' }").unwrap().follows_system(), Some(true));
        assert_eq!(Config::read("export default { content: [] }").unwrap().follows_system(), None);
    }

    #[test]
    fn what_dark_asks() {
        for (value, want) in [
            ("'class'", "&:is(.dark *)"), ("['class']", "&:is(.dark *)"), ("['class', '[data-mode=\"dark\"]']", "&:is([data-mode=\"dark\"] *)"),
            ("'selector'", "&:where(.dark, .dark *)"), ("['selector', '.night']", "&:where(.night, .night *)"),
            ("'media'", SYSTEM_IS_DARK), ("['media']", SYSTEM_IS_DARK), ("false", SYSTEM_IS_DARK),
            ("['variant', '&:not(.light *)']", "&:not(.light *)"), ("['variant', ['&:is(.dark *)', '&:is(.dim *)']]", "&:is(.dark *), &:is(.dim *)"),
            ("['variant', '@media (prefers-color-scheme: dark) { &:not(.light *) }']", ""), ("process.env.DARK", ""),
        ] {
            assert_eq!(Config::read(&format!("export default {{ darkMode: {value} }}")).unwrap().dark().as_deref(), Some(want), "{value}");
        }
        assert_eq!(Config::read("export default { content: [] }").unwrap().dark(), None);
    }

    #[test]
    fn names_are_those_of_tailwind_4() {
        let config = Config::read(CONFIG).unwrap();
        let found = texts(&config);
        for (name, want) in [
            ("--color-border", "hsl(var(--border))"),
            ("--color-primary", "hsl(var(--primary))"),
            ("--color-primary-foreground", "hsl(var(--primary-foreground))"),
            ("--color-brand-500", "#f97316"),
            ("--color-brand-600", "#ea580c"),
            ("--radius-md", "calc(var(--radius) - 2px)"),
            ("--font-code", "Geist Mono, monospace"),
            ("--font-sans", "var(--font-sans), ui-sans-serif, system-ui, sans-serif, \"Apple Color Emoji\", \"Segoe UI Emoji\", \"Segoe UI Symbol\", \"Noto Color Emoji\""),
            ("--text-tiny", "0.625rem"),
            ("--text-tiny--line-height", "0.875rem"),
            ("--text-note--line-height", "18px"),
            ("--text-big", "3rem"),
            ("--z-index-top", "60"),
        ] {
            assert_eq!(found.get(name).map(String::as_str), Some(want), "{name}");
        }
        assert!(!found.keys().any(|n| n.contains("zinc") || n.contains("up")), "{found:?}");
        let note = |path: &[&str]| config.entry(path).unwrap().note.clone();
        assert_eq!(note(&["theme", "extend", "colors", "brand"]).as_deref(), Some("From the logo. Never as text."));
        assert_eq!(note(&["theme", "extend", "colors", "brand", "500"]).as_deref(), Some("the usual one"));
    }

    #[test]
    fn knows_what_tailwind_has_itself() {
        let fonts = |head: &str, list: &str| {
            let text = format!("{head}\n\nexport default {{ content: [], theme: {{ extend: {{ fontFamily: {{ sans: ['Inter', {list}] }} }} }} }};\n");
            Config::read(&text).unwrap()
        };
        let sans = |config: &Config| config.entry(&["theme", "extend", "fontFamily", "sans"]).unwrap().node.clone();
        let list = [vec![json!("Inter")], OWN["fontFamily"]["sans"].as_array().unwrap().clone()].concat();
        for (head, end) in [
            ("import theme from 'tailwindcss/defaultTheme';", "...theme.fontFamily.sans"),
            ("import * as theme from 'tailwindcss/defaultTheme';", "...theme.fontFamily['sans']"),
            ("import { fontFamily as own } from 'tailwindcss/defaultTheme';", "...own.sans"),
            ("const { fontFamily } = require('tailwindcss/defaultTheme');", "...fontFamily.sans"),
            ("const theme = require('tailwindcss/defaultTheme');", "...theme.fontFamily.sans"),
            ("", "...require('tailwindcss/defaultTheme').fontFamily.sans"),
        ] {
            let config = fonts(head, end);
            assert_eq!(sans(&config), Node::Plain(json!(list)), "{head}");
            // An import that nothing uses any more goes too, or a linter complains about it.
            assert_eq!(config.without(&|path| path.contains(&"sans")).trim_start(), "export default { content: [] };\n", "{head}");
        }
        // Two parts of it are functions, which have no names before Tailwind calls them.
        for part in ["colors", "maxWidth"] {
            let text = format!("import theme from 'tailwindcss/defaultTheme';\nexport default {{ theme: {{ extend: {{ {part}: {{ ...theme.{part} }} }} }} }};");
            assert!(Config::read(&text).unwrap().is_made(), "{part}");
        }
        for (head, end) in [("import { fontFamily } from './fonts';", "...fontFamily.sans"), ("", "...sans"), ("", "...theme('fontFamily.sans')")] {
            assert_eq!(sans(&fonts(head, end)), Node::Code(vec!["Inter".into()]), "{head}{end}");
        }
        // It goes on being used, or it never was.
        let text = "import a from 'a';\nimport { fontFamily } from 'tailwindcss/defaultTheme';\n\nexport default { theme: { extend: { fontFamily: {\n\
sans: ['Inter', ...fontFamily.sans],\ncode: fontFamily.mono,\n} } } };\n";
        let without = |text: &str, name: &str| Config::read(text).unwrap().without(&|path| path.contains(&name));
        assert_eq!(without(text, "sans"), text.replace("sans: ['Inter', ...fontFamily.sans],\n", ""));
        let unused = text.replace("code: fontFamily.mono,\n", "").replace("...fontFamily.sans", "'serif'");
        assert!(without(&unused, "sans").contains("import { fontFamily }"));
        let last = text.replace("code: fontFamily.mono,\n", "").replace("theme:", "content: [], theme:");
        assert_eq!(without(&last, "sans"), "import a from 'a';\n\nexport default { content: [] };\n");
        // What else is on its line stays.
        let line = "const { fontFamily } = require('tailwindcss/defaultTheme'); const a = 1; // fonts\nmodule.exports = { a, theme: { extend: { fontFamily: { sans: fontFamily.serif, code: ['A', ...fontFamily.mono] } } } };";
        assert_eq!(without(&line.replace("sans: fontFamily.serif, ", ""), "code"), "const a = 1; // fonts\nmodule.exports = { a };");

        // So are its names behind `...`, and a name after those can go out of the config when none of them is the same.
        let text = "import colors from 'tailwindcss/colors';\nexport default { theme: { extend: { colors: { ...colors, brand: '#f97316', gray: { 500: '#6b7a80' } } } } };";
        let config = Config::read(text).unwrap();
        let covers = |name: &str| config.entry(&["theme", "extend", "colors", name]).unwrap().covers;
        assert!(!covers("brand") && covers("gray") && !config.is_made() && !config.has_unknown_colors());
        let all = theme(&[&config]);
        assert_eq!((&all["colors"]["teal"]["700"], &all["colors"]["gray"]["500"]), (&json!("#0f766e"), &json!("#6b7a80")));

        // Its colours stay in the config, and their names are known.
        let text = "const colors = require('tailwindcss/colors');\nimport { teal } from 'tailwindcss/colors';\n\
export default { theme: { extend: { colors: { brand: colors.orange, sea: teal, page: colors.white, odd: colors.nope } } } };";
        let config = Config::read(text).unwrap();
        let all = theme(&[&config]);
        assert_eq!((&all["colors"]["brand"]["500"], &all["colors"]["sea"]["700"], &all["colors"]["page"]), (&json!("#f97316"), &json!("#0f766e"), &json!("#fff")));
        assert_eq!(all["colors"]["odd"], Value::Null);
        assert!(config.names().is_empty(), "{:?}", config.names());
        assert_eq!(config.without(&|_| true), text);
    }

    #[test]
    fn says_when_nobody_knows_all_colours() {
        for (theme, want) in [
            ("extend: { colors: { brand: '#f97316', sea: shared.sea } }", false),
            ("extend: { ...shared, colors: { brand: '#f97316' } }", false),
            ("extend: { spacing: { ...sizes } }", false),
            ("extend: { colors: { brand: '#f97316' }, ...shared }", true),
            ("extend: { ...shared }", true),
            ("extend: { colors: { ...shared } }", true),
            ("extend: { colors: { [name]: '#f97316' } }", true),
            ("extend: { colors: palette() }", true),
            ("colors: shared", true),
            ("extend: shared", true),
        ] {
            assert_eq!(Config::read(&format!("export default {{ theme: {{ {theme} }} }};")).unwrap().has_unknown_colors(), want, "{theme}");
        }
        let head = "const { addDynamicIconSelectors } = require('@iconify/tailwind');\nimport { heroui } from '@heroui/react';\n";
        let plugins = |list: &str| Config::read(&format!("{head}export default {{ plugins: [{list}] }};")).unwrap().has_unknown_colors();
        for unknown in ["require('@acme/ui')", "require('tailwindcss/plugin')(() => {}, { theme })", "require('daisyui')", "heroui()", "require('flowbite/plugin')"] {
            assert!(plugins(unknown), "{unknown}");
        }
        for known in [
            "require('tailwindcss-animate')", "require('@tailwindcss/forms')({})", "require('tailwindcss-radix')()", "addDynamicIconSelectors()",
            "require('tailwind-scrollbar')({ nocompatible: true })", "require('@headlessui/tailwindcss')", "require('preline/plugin')",
        ] {
            assert!(!plugins(known), "{known}");
        }
    }

    #[test]
    fn a_preset_gives_names_under_the_config() {
        let config = Config::read(CONFIG).unwrap();
        let preset = "module.exports = { theme: { extend: { borderRadius: { md: '1px', card: '2px' }, colors: { scrim: 'hsl(var(--scrim) / <alpha-value>)' }, \
spacing: { 4.5: '18px', '1/7': '14%', gutter: '1rem' } } } };";
        let all = variables(&[config, Config::read(preset).unwrap()]);
        for (name, want) in [
            ("--radius-md", "calc(var(--radius) - 2px)"),
            ("--radius-card", "2px"),
            ("--color-scrim", "hsl(var(--scrim))"),
            ("--spacing-gutter", "1rem"),
        ] {
            assert_eq!(all.get(name).map(String::as_str), Some(want), "{name}");
        }
        assert!(!all.keys().any(|n| n.contains(['.', '/'])), "{all:?}");
    }

    #[test]
    fn cuts_entries_and_keeps_every_other_character() {
        let config = Config::read(CONFIG).unwrap();
        let cut = config.without(&|path| ["borderRadius", "border", "foreground", "500", "code", "tiny", "zIndex"].iter().any(|n| path.contains(n)));
        let want = CONFIG
            .replace(", code: ['Geist Mono', 'monospace']", "")
            .replace("\t\t\t\tborder: 'hsl(var(--border))',\n", "")
            .replace(", foreground: 'hsl(var(--primary-foreground))'", "")
            .replace("\t\t\t\t\t500: '#f97316', // the usual one\n", "")
            .replace("\t\t\tborderRadius: {\n\t\t\t\tlg: 'var(--radius)',\n\t\t\t\tmd: 'calc(var(--radius) - 2px)',\n\t\t\t},\n", "")
            .replace("tiny: ['0.625rem', { lineHeight: '0.875rem' }], ", "")
            .replace("\t\t\tzIndex: { top: 60 },\n", "");
        assert_eq!(cut, want);
        assert_eq!(config.without(&|_| false), CONFIG);

        let of = |text: &str| Config::read(text).unwrap().without(&|path| path.contains(&"colors"));
        assert_eq!(of("export default { theme: { extend: { colors: { a: '#fff' } } }, content: [] }"), "export default { content: [] }");
        assert_eq!(of("export default { content: [], theme: { extend: { colors: { a: '#fff', b: '#000' } } } }"), "export default { content: [] }");
        // What is switched off stays, and a comment goes along with what it is about.
        let off = "export default {\n  theme: {\n    // fontSize: { xl: '2rem' },\n    colors: { a: '#fff' }, // b: '#000',\n  },\n\
  // Ours.\n  plugins: [],\n};";
        assert_eq!(of(off), off.replace(" a: '#fff' ", " "));
        let extend = "export default {\n  theme: { extend: {\n    // zIndex: { a: 1 },\n    // From the logo.\n    colors: { a: '#fff' },\n\
    blur: x,\n  } },\n};";
        assert_eq!(of(extend), extend.replace("    // From the logo.\n    colors: { a: '#fff' },\n", ""));
        // Without the group, Tailwind's own colours would come back.
        let alone = "export default {\n  theme: {\n    colors: {\n      a: '#fff',\n    },\n  },\n};";
        assert_eq!(of(alone), alone.replace("      a: '#fff',\n", ""));
        assert_eq!(of("export default { theme: { colors: { a: '#fff', b: c } } }"), "export default { theme: { colors: { b: c } } }");
    }

    #[test]
    fn adds_a_preset_in_the_style_of_the_file() {
        let add = |text: &str| Config::read(text).unwrap().with_preset("./a.cjs");
        assert_eq!(add(CONFIG).unwrap(), CONFIG.replace("const config = {\n", "const config = {\n\tpresets: [require('./a.cjs')],\n"));
        assert_eq!(add("module.exports = { content: [\"a\"] }").unwrap(), "module.exports = { presets: [require(\"./a.cjs\")], content: [\"a\"] }");
        assert_eq!(add("export default { presets: [b] }").unwrap(), "export default { presets: [require(\"./a.cjs\"), b] }");
        assert_eq!(
            add("export default {\n  presets: [\n    b,\n  ],\n}").unwrap(),
            "export default {\n  presets: [\n    require(\"./a.cjs\"),\n    b,\n  ],\n}"
        );
        for (text, want) in [
            ("export default { presets: [] }", "empty"),
            ("export default { presets: list, theme: {} }", "made in another place"),
            ("export default { ...base, theme: {} }", "another place"),
        ] {
            assert!(add(text).unwrap_err().contains(want), "{text}");
        }
    }

    #[test]
    fn themes_come_together_as_in_tailwind() {
        let read = |text: &str| Config::read(&format!("export default {{ theme: {text} }}")).unwrap();
        let app = read("{ borderRadius: { md: '1px' }, extend: { colors: { brand: '#000', card: { DEFAULT: 'a' }, own: fn() } } }");
        let preset = read(
            "{ extend: { colors: { brand: { DEFAULT: 'x', 500: 'y' }, card: { DEFAULT: 'b', foreground: 'c' }, own: { 1: 'd' } }, \
borderRadius: { lg: '2px' } } }",
        );
        let all = theme(&[&app, &preset]);
        assert_eq!(all["colors"]["brand"], "#000");
        assert_eq!(all["colors"]["card"], json!({ "DEFAULT": "a", "foreground": "c" }));
        assert_eq!(all["colors"]["own"], Value::Null);
        assert_eq!(all["colors"]["white"], "#fff");
        assert_eq!(all["borderRadius"], json!({ "md": "1px", "lg": "2px" }));
        assert_eq!(theme(&[&preset])["borderRadius"]["md"], "0.375rem");
    }
}
