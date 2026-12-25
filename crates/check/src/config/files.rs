//! Where a config is, and which others it asks for.

use super::Config;
use super::code::beginning;
use crate::deep::is_too_deep;
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::SourceType;
use std::fs;
use std::path::{Path, PathBuf};
use trueline_project::packages;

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
