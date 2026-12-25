//! What moves out of the config.

use super::{App, CONFIG, CSS, LINE, SEMANTIC, classes, copy, themed, values};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

#[test]
fn a_theme_moves_to_the_tokens_and_keeps_every_character() {
    let app = App::new("theme");
    let (css, config) = (app.read(CSS), app.read(CONFIG));
    let said = app.ok(&["init"]);
    assert!(said.contains("9 variables from your stylesheet and 16 names from tailwind.config.js moved to design/tokens"), "{said}");
    assert!(said.contains("in light and dark"), "{said}");
    assert!(said.contains("1 name stays in tailwind.config.js: maxWidth.text. No token can have such a value."), "{said}");

    // The variables hold the same three numbers, in the place where they were.
    let after = app.read(CSS);
    assert_eq!(values(&css, &css), values(&after, &css));
    let (before, rest) = after.split_once("  /* trueline:start */\n").unwrap();
    let (section, rest) = rest.split_once("  /* trueline:end */\n").unwrap();
    assert_eq!(before, css.split_once("  :root {").unwrap().0);
    assert_eq!(rest, css.split_once("15.1%;\n    --ring: 20.5 90.2% 48.2%;\n  }\n").unwrap().1);
    assert!(section.contains("    --primary: 24.6 95% 53.1%;\n") && !section.contains("@layer"), "{section}");
    assert!(!app.has("src/styles"), "there is no second stylesheet");

    // What is a token now is gone from the config, and nothing else in it changed.
    let gone = [
        // The font had the ones of Tailwind behind it, and nothing else needs those.
        ("import {", "/** @type", ""), ("colors: {", "borderRadius: {", ""), ("borderRadius: {", "fontFamily: {", ""),
        ("fontFamily: {", "maxWidth: {", ""), ("page: \"80rem\", ", "text:", ""),
    ];
    let want = gone.iter().fold(config, |text, (from, to, new)| {
        let start = text.find(from).unwrap();
        let end = start + text[start..].find(to).unwrap();
        format!("{}{new}{}", &text[..start], &text[end..])
    });
    assert_eq!(app.read(CONFIG), want.replace("export default {\n", &format!("export default {{\n{LINE}")));

    // The classes have the text that they had.
    for (key, name, want) in [
        ("colors", "border", "hsl(var(--border))"),
        ("colors", "primary.DEFAULT", "hsl(var(--primary))"),
        ("colors", "muted.foreground", "hsl(var(--muted-foreground))"),
        // Tailwind takes a colour apart that is written out, and `bg-opacity-50` works with it.
        ("colors", "brand.500", "hsl(var(--color-brand-500) / <alpha-value>)"),
        ("borderRadius", "sm", "var(--radius-sm)"),
        ("borderRadius", "md", "var(--radius-md)"),
        ("maxWidth", "page", "var(--container-page)"),
        ("fontFamily", "code", "var(--font-code)"),
        ("fontFamily", "sans", "var(--font-sans)"),
        ("spacing", "control-md", "var(--spacing-control-md)"),
    ] {
        assert_eq!(app.class(key, name).as_deref(), Some(want), "{key}.{name}");
    }
    // These are the same as in Tailwind itself.
    for (key, name) in [("borderRadius", "lg"), ("spacing", "4"), ("screens", "md"), ("colors", "white")] {
        assert_eq!(app.class(key, name), None, "{key}.{name}");
    }
    let tokens: Value = serde_json::from_str(&app.read(SEMANTIC)).unwrap();
    assert_eq!(tokens["custom"]["color-brand-500"]["$description"], "Only for boxes.");
    let primary = tokens["color"]["action"]["primary"]["bg"]["$description"].as_str().unwrap();
    assert!(primary.ends_with(" Orange, as on the boxes.") && primary.len() > 30, "{primary}");
    let sans = tokens["font"]["family"]["sans"]["$value"].as_array().unwrap();
    assert_eq!((&sans[0], &sans[4], sans.len()), (&json!("Inter"), &json!("Apple Color Emoji"), 8));

    app.ok(&["sync", "--check"]);
    app.ok(&["check"]);
    let (code, said) = app.run(&["init"]);
    assert!(code == 2 && said.contains("trueline sync"), "{said}");
}

#[test]
fn a_dry_run_and_a_refusal_write_nothing() {
    let app = App::new("dry");
    let before = app.files();
    assert!(app.ok(&["init", "--dry-run"]).contains("Nothing was written"));
    assert_eq!(app.files(), before);

    // The file, what is changed in it, and what the refusal says.
    for (i, (file, from, to, want)) in [
        (CONFIG, "content:", "prefix: \"tw-\", content:", "has a `prefix`"),
        (CONFIG, "content:", "separator: \"_\", content:", "has a `separator`"),
        (CONFIG, "content:", "...base, content:", "Name that place in `presets` instead, as in `presets: [require(\"../../tailwind.config.js\")]`"),
        (CONFIG, "content:", "presets: [], content:", "turns Tailwind's own theme off. Take that list out"),
        (CONFIG, "content:", "presets: shared, content:", "Write them out in this file, as in `presets: [require(\"./brand.js\")]`"),
        (CONFIG, "theme: {", "theme: shared, other: {", "its `theme` is made in another place. Write it out in this file"),
        (CONFIG, "content:", "presets: [require(\"@acme/preset\")], content:", "@acme/preset"),
        (CONFIG, "    extend: {", "    ...base,\n    extend: {", "takes values from another place"),
        (CONFIG, "    extend: {", "    colors: { ...palette },\n    extend: {", "code gives some of the names in `theme.colors`"),
        (CONFIG, "export default {", "export default merge(a, b);\nconst c = {", "Write them out in this file, and name another config in `presets`"),
        (CONFIG, "export default {", "export { default } from \"../../tailwind.config.js\";\nconst c = {", "Write them out in this file, and name another config in `presets`"),
        (CONFIG, "require(\"tailwindcss-animate\")],\n}", "],\n};\nmodule.exports.theme.extend.zIndex = { top: 60 }", "it uses `module.exports.theme` outside the settings"),
        (CSS, "--primary: 24.6 95% 53.1%", "--primary: 249 115 22", "Write them for hsl, as in `--primary: 24.6 95% 53.1%`"),
        (CSS, "@tailwind base;", "@config \"../other.config.js\";\n@tailwind base;", "names another config"),
        (CSS, "@tailwind base;\n", "", "If that file is in another package, run init there. If not, add the line to the main stylesheet of this app"),
    ]
    .into_iter()
    .enumerate()
    {
        let app = App::new(&format!("refused-{i}"));
        app.edit(file, from, to);
        if to.ends_with("249 115 22") {
            app.edit(CONFIG, "hsl(var(--primary))", "rgb(var(--primary))");
        }
        let before = app.files();
        let (code, said) = app.run(&["init"]);
        assert!(code == 2 && said.contains(want), "{to}: {said}");
        assert!(app.files() == before, "{to}: something was written");
    }

    // A preset can have them too, and an empty one is none.
    let app = App::new("refused-preset");
    app.write("brand.js", "module.exports = { prefix: \"tw-\" };\n");
    app.edit(CONFIG, "content:", "presets: [require(\"./brand.js\")], content:");
    let (code, said) = app.run(&["init"]);
    assert!(code == 2 && said.contains("has a `prefix`") && !app.has("design"), "{said}");
    app.edit(CONFIG, "content:", "prefix: undefined, content:");
    assert_eq!(app.run(&["init"]).0, 2);
    app.edit(CONFIG, "prefix: undefined", "prefix: null");
    app.ok(&["init"]);

    // Without a config here, the one that Tailwind gets can still be known.
    let app = App::new("refused-shared");
    fs::remove_file(app.0.join(CONFIG)).unwrap();
    assert!(app.run(&["init"]).1.contains("there is no tailwind.config.js here"));
    app.write("shared/tailwind.config.js", "module.exports = { content: [\"./src/**/*.tsx\"] };\n");
    app.write("postcss.config.js", "module.exports = { plugins: { tailwindcss: { config: \"./shared/tailwind.config.js\" } } };\n");
    let said = app.run(&["init"]).1;
    let want = "Make a tailwind.config.js here with `presets: [require(\"./shared/tailwind.config.js\")]` and the `content` of this app, name it in postcss.config.js";
    assert!(said.contains(want), "{said}");

    // Trueline writes a stylesheet that a browser can read.
    let app = App::new("refused-sass");
    fs::rename(app.0.join(CSS), app.0.join("src/globals.scss")).unwrap();
    let before = app.files();
    let (code, said) = app.run(&["init"]);
    let want = "src/globals.scss loads Tailwind, and Trueline works with a .css file. Move the lines that load Tailwind and the variables to a .css file, let the app import that one, and try again";
    assert!(code == 2 && said.contains(want) && app.files() == before, "{said}");

    // Two stylesheets with Tailwind belong to one app or to two.
    let app = App::new("refused-two");
    app.write("admin/index.css", "@tailwind base;\n");
    let said = app.run(&["init"]).1;
    assert!(said.contains("let that one import the others. If these are separate apps, run init in the folder of each"), "{said}");
}

#[test]
fn another_app_that_uses_the_config_keeps_its_look() {
    let repo = App(std::env::temp_dir().join(format!("trueline-tailwind3-neighbour-{}", std::process::id())));
    let _ = fs::remove_dir_all(&repo.0);
    repo.write(".git/HEAD", "");
    let app = App(repo.0.join("web"));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tailwind3"), &app.0);
    repo.write("admin/src/index.css", "@tailwind base;\n@tailwind utilities;\n");
    for (file, text) in [
        ("tailwind.config.js", "module.exports = { ...require(\"../web/tailwind.config\"), content: [\"./src/**/*.tsx\"] };\n"),
        ("tailwind.config.ts", "import web from 'shop/tailwind.config.js';\nexport default { presets: [web], content: ['./src/**/*.tsx'] };\n"),
        ("postcss.config.js", "module.exports = { plugins: { tailwindcss: { config: \"../web/tailwind.config.js\" } } };\n"),
    ] {
        repo.write(&format!("admin/{file}"), text);
        let before = repo.files();
        let (code, said) = app.run(&["init"]);
        let want = format!("../admin/{file} takes its theme from tailwind.config.js here, and ../admin/src/index.css would not have the variables of the tokens");
        assert!(code == 2 && said.contains(&want) && repo.files() == before, "{said}");
        fs::remove_file(repo.0.join(format!("admin/{file}"))).unwrap();
    }
    // One that has the stylesheet of this app gets the variables with it. Its classes and those of a package that Tailwind
    // reads do nothing today, and go on like that.
    repo.write("admin/tailwind.config.js", "module.exports = require(\"../web/tailwind.config\");\n");
    repo.write("admin/src/index.css", "@import \"../../web/src/index.css\";\n");
    repo.write("admin/src/page.tsx", "export const Page = () => <main className=\"bg-popover\">Hello</main>;\n");
    repo.write("ui/src/card.tsx", "export const Card = () => <div className=\"rounded-card\">Hello</div>;\n");
    app.write("node_modules/@acme/kit/dist/kit.js", "export const kit = \"bg-success\";\n");
    app.write("node_modules/@acme/other/index.js", "export const other = \"bg-warning\";\n");
    app.edit(CONFIG, "content: [", "content: [\"../ui/src/**/*.tsx\", \"./node_modules/@acme/kit/dist/**/*.js\", ");
    let said = app.ok(&["init"]);
    for want in ["`bg-popover` (../admin/src/page.tsx:1)", "`rounded-card` (../ui/src/card.tsx:1)", "`bg-success` (node_modules/@acme/kit/dist/kit.js:1)"] {
        assert!(said.contains(want), "{want}: {said}");
    }
    let words = classes(&app.read("AGENTS.md"));
    let all = ["bg-ui-popover", "rounded-ui-card", "bg-ui-success", "bg-warning"];
    assert!(all.iter().all(|class| words.contains(*class)), "{words:?}");
}

/// Webpack, and Next.js with it, takes every import to the top of the file.
#[test]
fn an_import_counts_wherever_it_stands() {
    let app = App::new("imports");
    app.ok(&["init"]);
    app.write("src/brand.css", ":root { --primary: 0 0% 0%; }\n");
    let css = app.read(CSS);
    let rest = css.strip_prefix("@tailwind base;\n").unwrap();
    let import = "@import \"./brand.css\";";
    for (text, is_there) in [
        (format!("{import}\n{css}"), true), (format!("@tailwind base;\n{import}\n{rest}"), true), (format!("{css}@import url(./brand.css);\n"), true),
        (format!("/* {import} */\n{css}"), false), (format!("{css}@media print {{ {import} }}\n"), false),
    ] {
        app.write(CSS, &text);
        assert_eq!(app.findings().contains(&"token-override --primary".to_string()), is_there, "{text}");
    }
}

/// Only a part of the stylesheet is generated, and the rest cannot be read here.
#[test]
fn a_stylesheet_that_is_no_utf_8_is_not_lost() {
    let app = App::new("latin");
    app.ok(&["init"]);
    let text = [app.read(CSS).as_bytes(), b"/* Gr\xf8nn */\n.note { color: green }\n"].concat();
    fs::write(app.0.join(CSS), &text).unwrap();
    for command in [&["sync"][..], &["sync", "--check"], &["restyle", "poster"]] {
        let (code, said) = app.run(command);
        assert!(code == 2 && said.contains("src/index.css is not UTF-8, and Trueline adds a section to it"), "{command:?}: {said}");
        assert_eq!(fs::read(app.0.join(CSS)).unwrap(), text, "{command:?}");
    }
}

#[test]
fn an_old_tailwind_3_has_to_be_updated_first() {
    let app = App::new("old");
    app.write("node_modules/tailwindcss/package.json", "{ \"version\": \"3.3.7\" }");
    let before = app.files();
    let (code, said) = app.run(&["init"]);
    let want = "this app has Tailwind 3.3.7, and init needs 3.4.1 or later. Run `npm install tailwindcss@3` and try again";
    assert!(code == 2 && said.contains(want), "{said}");
    assert!(app.files() == before);
    app.write("node_modules/tailwindcss/package.json", "{ \"version\": \"3.4.1\" }");
    app.ok(&["init"]);
}

#[test]
fn configs_can_be_written_in_many_ways() {
    let colors = "    extend: {
      colors: {
        background: \"hsl(var(--background))\",
        brand: { DEFAULT: \"#f97316\", 500: \"#ea580c\", dark: \"rgb(0 0 0 / 0.5)\" },
      },
    },
";
    let plain = themed(colors);
    // What is left of the theme, in every one of them.
    let left = plain.replace("        background: \"hsl(var(--background))\",\n", "").replace(" DEFAULT: \"#f97316\", 500: \"#ea580c\",", "");
    let with = |text: &str, line: &str| text.replace("  darkMode", &format!("{line}  darkMode"));
    let typed = |text: &str| text.replace("module.exports = {", "export const config = {").replace("};\n", "} satisfies Config;\n\nexport default config;\n");
    let own = |text: &str| text.replace("  theme", "  important: true,\n  presets: [require(\"./brand.cjs\")],\n  theme");
    for (i, (file, before, after)) in [
        (CONFIG, plain.clone(), with(&left, LINE)),
        ("tailwind.config.ts", typed(&plain), with(&typed(&left), LINE)),
        ("tailwind.config.mjs", plain.replace("module.exports =", "export default"), with(&left.replace("module.exports =", "export default"), LINE)),
        ("tailwind.config.cjs", own(&plain), own(&left).replace("[require(\"./b", "[require(\"./trueline.preset.cjs\"), require(\"./b")),
    ]
    .into_iter()
    .enumerate()
    {
        let app = App::with(&format!("written-{i}"), file, &before, "bg-brand/50 text-brand-500 dark:bg-background");
        app.write("brand.cjs", "module.exports = { theme: { extend: { colors: { gold: '#ffd700' } } } };\n");
        app.ok(&["init"]);
        assert_eq!(app.read(file), after);
        assert_eq!(app.class("colors", "background").as_deref(), Some("hsl(var(--background))"));
        assert_eq!(app.class("colors", "brand.DEFAULT").as_deref(), Some("hsl(var(--color-brand) / <alpha-value>)"));
        assert!(app.read(CSS).contains("    --color-brand: 24.6 95% 53.1%;\n"));
        app.ok(&["sync", "--check"]);
        app.ok(&["check"]);
    }
}
