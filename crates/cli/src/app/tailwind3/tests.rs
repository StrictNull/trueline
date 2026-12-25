use super::settle::spread;
use super::theme::{Opacity, is_text, opacity, paths, reads};
use super::{has_dark, set_by_code};
use crate::adopt::SEMANTIC;
use crate::design::project;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use trueline_export::tailwind3::OWN;
use trueline_tokens::EXTENSION;

#[test]
fn what_a_class_does_with_an_opacity() {
    for (text, want) in [
        ("hsl(var(--primary))", Opacity::Takes),
        ("rgb(var(--primary))", Opacity::Takes),
        ("hsl(var(--primary) / <alpha-value>)", Opacity::Follows),
        ("#f97316", Opacity::Follows),
        ("hsl(24 95% 53%)", Opacity::Follows),
        ("rgba(0, 0, 0, 0.5)", Opacity::Replaces),
        ("#f9731680", Opacity::Replaces),
        ("hsla(24, 95%, 53%, 1)", Opacity::Takes),
        ("rgb(249 115 22 / 100%)", Opacity::Takes),
        ("#f97316ff", Opacity::Takes),
        ("var(--primary)", Opacity::None),
        ("oklch(0.7 0.18 47)", Opacity::None),
    ] {
        assert_eq!(opacity(text), want, "{text}");
    }
}

#[test]
fn finds_what_code_reads() {
    let all = |text: &str| paths(text).collect::<Vec<_>>();
    assert_eq!(all("a { color: theme('colors.primary.DEFAULT'); margin: theme(spacing.4); b: theme(\"fontSize.sm[1].lineHeight\") }"), [
        "colors.primary.DEFAULT", "spacing.4", "fontSize.sm.1.lineHeight",
    ]);
    assert_eq!(all("useTheme(props) + theme('colors')"), Vec::<String>::new());
    assert_eq!(reads("hsl(var(--a) / 0.5) var( --b, 1px) var(--c,2px)").collect::<Vec<_>>(), ["--a", "--b", "--c"]);
    let page = "// [--old:1px]\nexport const A = () => <i style={{ \"--radius\": \"48px\" }} className={cn(\"p-[--gap] md:[--size:1rem]\", \"[color:red]\")} />;\n";
    assert_eq!(set_by_code(&[("src/a.tsx".into(), page.into())]).into_iter().collect::<Vec<_>>(), ["--radius", "--size"]);
    for (text, want) in [
        ("className=\"dark:flex\"", true), ("'hover:dark:[&>a]:flex'", true), ("{ dark: \".dark\" }", false), ("a-dark:flex", false), ("dark:", false),
    ] {
        assert_eq!(has_dark(text), want, "{text}");
    }
    assert!(is_text(&OWN, "spacing.4") && is_text(&OWN, "colors.red.500") && !is_text(&OWN, "colors.red") && !is_text(&OWN, "colors.nope"));
}

#[test]
fn a_token_that_refers_to_a_whole_colour_is_whole() {
    let color = json!({ "colorSpace": "hsl", "components": [24, 95, 53] });
    let whole = json!({ EXTENSION: { "form": "whole" } });
    let mut files: BTreeMap<String, Value> = BTreeMap::new();
    files.insert(SEMANTIC.into(), json!({ "custom": {
        "$type": "color",
        "brand": { "$value": color, "$extensions": whole },
        "mark": { "$value": "{custom.brand}" }, "edge": { "$value": "{custom.mark}" }, "ink": { "$value": color }, "line": { "$value": color },
    } }));
    files.insert("tokens/modes/dark.json".into(), json!({ "custom": { "line": { "$type": "color", "$value": "{custom.edge}" } } }));
    files.insert(project::RESOLVER.into(), json!({
        "version": "2025-10-01",
        "sets": { "s": { "sources": [{ "$ref": SEMANTIC }] } },
        "modifiers": { "theme": { "contexts": { "light": [], "dark": [{ "$ref": "tokens/modes/dark.json" }] }, "default": "light" } },
        "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }],
    }));
    spread(&mut files).unwrap();
    let form = |name: &str| files[SEMANTIC]["custom"][name]["$extensions"][EXTENSION]["form"].clone();
    assert_eq!(["brand", "mark", "edge", "line", "ink"].map(form), [json!("whole"), json!("whole"), json!("whole"), json!("whole"), Value::Null]);
}
