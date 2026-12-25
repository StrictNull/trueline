//! Reads the settings out of the code of a config, however they are written.

use super::{Entry, KEYS, Node, words};
use oxc_ast::Comment;
use oxc_ast::ast::*;
use oxc_span::{GetSpan, Span};
use serde_json::{Map, Value, json};
use std::ops::Range;
use trueline_export::tailwind3::OWN;

/// Statements such as `import { fontFamily } from "tailwindcss/defaultTheme"`, with the names that they give.
pub(super) fn brings(program: &Program<'_>, text: &str) -> Vec<(Range<usize>, Vec<String>)> {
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
pub(super) fn uses(code: &str, names: &[String]) -> bool {
    let in_name = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
    let is_use = |(i, name): (usize, &str)| {
        let (before, after) = (&code[..i], &code[i + name.len()..]);
        let is_part = before.ends_with(in_name) || after.starts_with(in_name) || before.ends_with('.') && !before.ends_with("...");
        !is_part && !after.trim_start_matches(['"', '\'']).starts_with(':')
    };
    names.iter().any(|name| code.match_indices(name.as_str()).any(is_use))
}

/// What a constant in this file is set to.
pub(super) fn constant<'a, 'p>(name: &str, program: &'p Program<'a>) -> Option<&'p Expression<'a>> {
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
pub(super) fn prefix(o: &ObjectExpression<'_>, program: &Program<'_>, text: &str, depth: usize) -> Option<Node> {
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
pub(super) fn hidden(o: &ObjectExpression<'_>, program: &Program<'_>, text: &str) -> Option<String> {
    let key = |p: &ObjectPropertyKind<'_>| name(&p.as_property()?.key);
    let behind = o.properties.iter().rev().take_while(|p| key(p).as_deref() != Some("theme"));
    // A constant of this file can be read.
    let is_plain = |e: &Expression<'_>| object(e, program, text, &mut Way::default(), 0)
        .is_some_and(|o| o.properties.iter().all(|p| key(p).is_some_and(|k| !["theme", "presets", "plugins"].contains(&k.as_str()))));
    behind.filter_map(|p| if let ObjectPropertyKind::SpreadProperty(s) = p { Some(s) } else { None })
        .find(|s| !is_plain(&s.argument)).map(|s| text[range(s.span)].to_string())
}

/// The files that are mixed in with `...require("./base")`.
pub(super) fn mixed(o: &ObjectExpression<'_>, program: &Program<'_>) -> Vec<String> {
    o.properties.iter().filter_map(|p| if let ObjectPropertyKind::SpreadProperty(s) = p { module(&s.argument, program) } else { None }).collect()
}

/// How a file gets to its settings.
#[derive(Default)]
pub(super) struct Way {
    /// The constants that hold them.
    pub(super) names: Vec<String>,
    /// The functions around them.
    pub(super) functions: Vec<String>,
}

/// The object that a value stands for: itself, a constant in the same file, or what a function gets.
pub(super) fn object<'a, 'p>(value: &'p Expression<'a>, program: &'p Program<'a>, text: &str, way: &mut Way, depth: usize) -> Option<&'p ObjectExpression<'a>> {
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
pub(super) fn label(e: &Expression<'_>, program: &Program<'_>, text: &str) -> String {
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
pub(super) fn is_nameless(plugin: &Expression<'_>, program: &Program<'_>) -> bool {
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
pub(super) fn exported<'a, 'p>(program: &'p Program<'a>) -> Option<&'p Expression<'a>> {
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
pub(super) fn module(e: &Expression<'_>, program: &Program<'_>) -> Option<String> {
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

/// A part of the theme or the palette of Tailwind itself, such as `defaultTheme.fontFamily.sans`.
pub(super) fn own<'u>(e: &Expression<'_>, program: &Program<'_>, usual: &'u Value) -> Option<&'u Value> {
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

pub(super) fn name(key: &PropertyKey<'_>) -> Option<String> {
    Some(key.static_name()?.as_str()?.to_string())
}

/// A value that is written out.
pub(super) fn plain(e: &Expression<'_>) -> Option<Value> {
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

pub(super) struct Reader<'t, 'p, 'a> {
    pub(super) text: &'t str,
    pub(super) program: &'p Program<'a>,
    /// The theme of Tailwind itself.
    pub(super) usual: &'t Value,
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

    pub(super) fn entries(&self, o: &ObjectExpression<'_>) -> Vec<Entry> {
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
    pub(super) fn again(&self, settings: Span, names: &[String]) -> Option<String> {
        let is_used = |(i, _): (usize, &str)| {
            let at = Span::sized(i as u32, 0);
            let starts = !self.text[..i].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | '.'));
            starts && !settings.contains_inclusive(at) && !self.program.comments.iter().any(|c| c.span.contains_inclusive(at))
        };
        let uses = names.iter().flat_map(|n| ["theme", "presets"].map(|key| format!("{n}.{key}")));
        uses.into_iter().find(|text| self.text.match_indices(text.as_str()).any(is_used))
    }
}

/// The texts at the start of a list that ends in code, such as `["Inter", ...fontFamily.sans]`.
pub(super) fn start(e: &Expression<'_>) -> Vec<String> {
    let Expression::ArrayExpression(a) = e else { return Vec::new() };
    a.elements.iter().map_while(|e| Some(plain(e.as_expression()?)?.as_str()?.to_string())).collect()
}

/// What is known of a text before the code runs, and whether that is all of it.
pub(super) fn beginning(e: &Expression<'_>) -> (String, bool) {
    match e.get_inner_expression() {
        Expression::StringLiteral(s) => (s.value.as_str().unwrap_or_default().to_string(), true),
        Expression::TemplateLiteral(t) => (t.quasis.first().map(|q| q.value.raw.to_string()).unwrap_or_default(), t.expressions.is_empty()),
        Expression::BinaryExpression(b) => (beginning(&b.left).0, false),
        _ => (String::new(), false),
    }
}
