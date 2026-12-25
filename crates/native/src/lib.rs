//! Tokens for SwiftUI, Compose, Flutter, JavaFX and Swing.

use trueline_export::Format;

mod compose;
mod flutter;
mod javafx;
mod material;
mod model;
mod swing;
mod swift;

pub const FORMATS: &[Format] = &[
    Format { name: "swiftui", title: "SwiftUI", language: "swift", run: swift::files },
    Format { name: "compose", title: "Jetpack Compose", language: "kotlin", run: compose::files },
    Format { name: "flutter", title: "Flutter", language: "dart", run: flutter::files },
    Format { name: "javafx", title: "JavaFX", language: "css", run: javafx::files },
    Format { name: "swing", title: "Swing with FlatLaf", language: "properties", run: swing::files },
];

#[cfg(test)]
mod samples {
    use trueline_export::defaults;
    use trueline_tokens::resolver::Resolver;

    fn text(name: &str, path: &str, resolver: &Resolver) -> String {
        let format = super::FORMATS.iter().find(|f| f.name == name).unwrap();
        let files = (format.run)(resolver).unwrap_or_else(|p| panic!("{p:#?}"));
        files.into_iter().find(|f| f.path == path).unwrap_or_else(|| panic!("no {path}")).text
    }

    /// A generated file with the tokens a new project starts with.
    pub fn defaults(name: &str, path: &str) -> String {
        let doc = defaults::file("tokens.resolver.json");
        text(name, path, &Resolver::new(&doc, |f| Ok(defaults::file(f))).ok().unwrap())
    }

    /// The same for a theme that only has an action with two colours, as from another tool.
    pub fn few(name: &str, path: &str) -> String {
        let color = |c: [u8; 3]| serde_json::json!({ "$type": "color", "$value": { "colorSpace": "srgb", "components": c } });
        let tokens = serde_json::json!({ "color": {
            "surface": { "page": color([1, 1, 1]) },
            "action": { "primary": { "bg": color([0, 0, 1]), "fg": color([1, 1, 1]) } }
        } });
        let doc = serde_json::json!({
            "version": "2025-10-01", "sets": { "a": { "sources": [tokens] } }, "resolutionOrder": [{ "$ref": "#/sets/a" }]
        });
        text(name, path, &Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap())
    }

    /// The same with reserved words, wide colours, and every type of token.
    pub fn odd(name: &str, path: &str) -> String {
        let doc = serde_json::from_str(include_str!("../fixtures/odd.resolver.json")).unwrap();
        text(name, path, &Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap())
    }
}
