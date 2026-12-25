//! The imports at the top of a file, with their places, for code that changes them.

use crate::deep::is_too_deep;
use oxc_allocator::Allocator;
use oxc_ast::ast::{ImportDeclarationSpecifier, Statement};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};
use std::ops::Range;

pub struct Import {
    pub package: String,
    /// The name in the package, and the one that this file has for it. A default import has the first name `default`.
    pub names: Vec<(String, String)>,
    /// From `import` to the semicolon.
    pub place: Range<usize>,
}

/// Empty for a file that is no TypeScript.
pub fn imports(text: &str) -> Vec<Import> {
    if is_too_deep(text) {
        return Vec::new();
    }
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, text, SourceType::ts()).parse();
    let inside = |span: oxc_span::Span| text[span.start as usize..span.end as usize].to_string();
    let one = |s: &Statement| {
        let Statement::ImportDeclaration(import) = s else { return None };
        let names = import.specifiers.iter().flatten().map(|s| {
            let name = match s {
                ImportDeclarationSpecifier::ImportSpecifier(s) => inside(s.imported.span()),
                ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => "default".into(),
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => "*".into(),
            };
            (name, inside(s.local().span))
        });
        let package = inside(import.source.span).trim_matches(['"', '\'']).to_string();
        Some(Import { package, names: names.collect(), place: import.span.start as usize..import.span.end as usize })
    };
    if parsed.fatal_error { Vec::new() } else { parsed.program.body.iter().filter_map(one).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_and_nothing_that_looks_like_one() {
        let text = "/*\nimport helpers for class names\n*/\nimport a, {\n  b, // don't rename\n  type C as D,\n} from \"x/y\";\nimport 'z'\nimport * as e from 'e' with { type: 'json' }\nimport(f);\n";
        let found: Vec<String> = imports(text).iter().map(|i| format!("{} {:?} {}", i.package, i.names, text[i.place.clone()].lines().count())).collect();
        assert_eq!(found, ["x/y [(\"default\", \"a\"), (\"b\", \"b\"), (\"C\", \"D\")] 4", "z [] 1", "e [(\"*\", \"e\")] 1"]);
        assert!(imports("import { a from 'b'").is_empty());
    }
}
