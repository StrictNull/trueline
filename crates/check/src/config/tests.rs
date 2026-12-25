use super::theme::{theme, variables};
use super::{Config, Node, SYSTEM_IS_DARK};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use trueline_export::tailwind3::OWN;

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
