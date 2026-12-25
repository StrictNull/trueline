//! Which names the stylesheets and packages of an app bring.

use super::{App, CONTRACT};
use serde_json::Value;
use std::fs;

/// The files that it breaks are the same as before, and `--changed` is what an agent looks at.
#[test]
fn a_stylesheet_or_a_contract_can_break_other_files() {
    let app = App::new("breaks");
    let theme = "@theme { --color-shop: #123; }\n";
    app.write("src/shop.css", theme);
    app.edit("src/styles.css", "trueline.css\";\n", "trueline.css\";\n@import \"./shop.css\";\n");
    app.write("src/a.tsx", "export const A = () => <p className=\"bg-shop w-[37px]\">x</p>;\n");
    for args in [&["init", "-q"][..], &["add", "-A"], &["commit", "-qm", "x"]] {
        app.git(args);
    }
    assert_eq!(app.findings(&["--changed"]), [""; 0]);
    let breaks = ["unknown-token! src/a.tsx:1 bg-shop"];
    app.write("src/shop.css", "@theme { --color-shops: #123; }\n");
    assert_eq!(app.findings(&["--changed"]), breaks, "and nothing about the size, which no stylesheet changes");
    fs::remove_file(app.0.join("src/shop.css")).unwrap();
    app.edit("src/styles.css", "@import \"./shop.css\";\n", "");
    assert_eq!(app.findings(&["--changed"]), breaks);
    app.git(&["checkout", "-q", "."]);
    app.edit(CONTRACT, "min: 4.5", "min: 19");
    let found = app.findings(&["--changed"]);
    assert!(!found.is_empty() && found.iter().all(|f| f.starts_with("contrast-text! design/tokens")), "{found:?}");
}

/// Bundlers and `check` have to agree about which files belong to a page.
#[test]
fn a_stylesheet_is_found_the_way_bundlers_find_it() {
    let app = App::new("imports");
    app.write("tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"] } } }");
    app.edit("package.json", "\"dependencies\"", "\"imports\": { \"#theme/*\": \"./src/theme/*\" },\n  \"dependencies\"");
    app.write("src/theme/shop.css", ":root { --primary: #f00; }\n");
    let css = app.read("src/styles.css");
    let look = |before: &str, line: &str| {
        app.write("src/styles.css", &css.replace("trueline.css\";\n", &format!("trueline.css\";\n{before}{line}\n")));
        assert_eq!(app.json(&[])["unchecked"], Value::Null, "{line}");
        app.findings(&[])
    };
    let names = [
        "\"./theme/shop.css\"", "'./theme/shop.css'", "\"theme/shop.css\"", "\"./theme/shop\"", "\"@/theme/shop.css\"", "\"/src/theme/shop.css\"", "\"#theme/shop.css\"",
        "url(./theme/shop.css)", "url(\"./theme/shop.css\")", "url( '@/theme/shop.css' )",
    ];
    for name in names {
        assert_eq!(look("", &format!("@import {name};")), ["token-override! src/theme/shop.css:1 --primary"], "{name}");
    }
    // Tailwind puts a name in quotes where it stands, and a browser reads no address after the first rule.
    for (line, is_there) in [
        ("@import \"./theme/shop.css\";", true), ("@import url(./theme/shop.css);", false), ("/* @import \"./theme/shop.css\"; */", false),
        ("@media print { @import \"./theme/shop.css\"; }", false),
    ] {
        assert_eq!(look(".intro { color: inherit; }\n", line).len(), usize::from(is_there), "{line}");
    }
}

/// A variable that nobody sets does nothing, so it blocks. One that is set where `check` does not look does its work.
#[test]
fn a_variable_can_be_set_anywhere_in_the_app() {
    let app = App::new("set-elsewhere");
    app.write("src/a.tsx", "export const A = () => <p className=\"h-(--app-h)\">1</p>;\n");
    let blocks = ["unknown-token! src/a.tsx:1 --app-h"];
    assert_eq!(app.findings(&[]), blocks);
    let sets = ":root { --app-h: 10px; }\n";
    let with = |file: &str, text: &str| {
        let old = fs::read(app.0.join(file)).ok();
        app.write(file, text);
        let found = app.findings(&["--rule", "unknown-token"]);
        old.map_or_else(|| fs::remove_file(app.0.join(file)), |old| fs::write(app.0.join(file), old)).unwrap();
        found
    };
    for (file, text) in [
        ("public/page.css", sets), ("src/page.scss", ":root {\n  // The bar\n  --app-h: #{$h};\n}\n"), ("src/page.less", sets), ("src/page.styl", ":root\n  --app-h: 10px\n"),
        ("src/page.pcss", sets), ("index.html", "<html style=\"--app-h: 10px\"></html>"), ("src/Page.vue", "<style>\n:root { --app-h: 10px; }\n</style>\n"),
        ("src/Page.svelte", "<div style:--app-h=\"10px\">"), ("src/page.astro", "<style is:global>:root { --app-h: 10px }</style>"), ("src/page.mdx", "<div style={{ \"--app-h\": 10 }} />"),
        ("src/page.js", "root.style.setProperty(\"--app-h\", h);\n"), ("src/a.test.tsx", "const style = { '--app-h': 10 };\n"), ("src/page.ts", "const list = [[\"--app-h\", h]];\n"),
        ("src/Global.tsx", "export const Global = createGlobalStyle`\n  :root { --app-h: ${h}px; }\n`;\n"),
        ("src/extra.css", "@property --app-h { syntax: \"<length>\"; inherits: true; initial-value: 0px; }\n"),
    ] {
        assert_eq!(with(file, text), Vec::<String>::new(), "{file}: {text}");
    }
    // These read it, name another one, or are not a part of the app.
    for (file, text) in [
        ("src/page.scss", ".a { height: var(--app-h); }\n"), ("src/page.scss", "// --app-h: 10px;\n:root { --app-height: 1px; }\n"), ("public/page.css", "/* :root { --app-h: 10px; } */\n"),
        ("src/page.ts", "// style[\"--app-h\"] was here\nconst h = \"var(--app-h)\";\n"), ("node_modules/kit/kit.css", sets), ("dist/page.css", sets), ("widget/node_modules/a.css", sets),
    ] {
        assert_eq!(with(file, text), blocks, "{file}: {text}");
    }

    // The same for a class that a rule defines.
    app.write("src/a.tsx", "export const A = () => <p className=\"bg-hero\">1</p>;\n");
    assert_eq!(with("src/page.scss", ".page {\n  .bg-hero { color: red; }\n}\n"), Vec::<String>::new());
    assert_eq!(with("src/page.scss", ".bg-heroes { color: red; }\n// .bg-hero {}\n"), ["unknown-token! src/a.tsx:1 bg-hero"]);
}

/// In an app that has no design yet, what `check` names has to be there.
#[test]
fn a_class_that_is_advised_exists() {
    let app = App(std::env::temp_dir().join(format!("trueline-check-advised-{}", std::process::id())));
    let _ = fs::remove_dir_all(&app.0);
    app.write("package.json", "{ \"name\": \"shop\", \"dependencies\": { \"react\": \"^19.0.0\", \"tailwindcss\": \"^4.1.0\" } }");
    app.write("src/a.tsx", "export const A = () => <p className=\"border border-gray-200 bg-[#abcdef]\">Sale</p>;\n");
    let advised = |css: &str| {
        app.write("src/index.css", &format!("@import \"tailwindcss\";\n{css}\n"));
        let found = app.json(&["--rule", "palette-class"])["findings"][0].clone();
        found["fix"]["replace"].as_str().unwrap_or_default().to_string()
    };
    assert_eq!(advised(":root { --border: #e5e4e7; }"), "");
    assert_eq!(advised(":root { --border: #e5e4e7; } @theme inline { --color-border: var(--border); }"), "border-border");
    // A config of Tailwind 3 has the names there, and other values for those of Tailwind.
    app.write("package.json", "{ \"name\": \"shop\", \"dependencies\": { \"react\": \"^19.0.0\", \"tailwindcss\": \"^3.4.0\" } }");
    app.write("src/index.css", "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n");
    app.write("src/a.tsx", "export const A = () => <><p className=\"bg-orange-500 text-white\">Sale</p><p className=\"bg-pale text-white\">Sale</p></>;\n");
    app.write("tailwind.config.js", "module.exports = { content: [\"./src/**/*.tsx\"], theme: { extend: { colors: { orange: { 500: \"#b34700\" }, pale: \"#fde68a\" } } }, plugins: [] };\n");
    assert_eq!(app.findings(&["--rule", "contrast-text"]), ["contrast-text! src/a.tsx:1 text-white on bg-pale"]);
    // One kind of class can have another colour under the same name.
    let config = |theme: &str| app.write("tailwind.config.js", &format!("module.exports = {{ content: [\"./src/**/*.tsx\"], theme: {{ extend: {{ {theme} }} }} }};\n"));
    app.write("src/a.tsx", "export const A = () => <><p className=\"bg-white text-moss\">Paid</p><p className=\"border-[hsl(var(--moss))] p-[1rem] m-[1rem]\">Paid</p></>;\n");
    app.write("src/index.css", "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n:root { --moss: 222 47% 11%; }\n.p-4 { padding: 3px; }\n");
    config("colors: { moss: \"#bbf7d0\" }");
    assert_eq!(app.findings(&["--rule", "contrast-text"]), ["contrast-text! src/a.tsx:1 text-moss on bg-white"]);
    config("colors: { moss: \"#bbf7d0\" }, textColor: { moss: \"#166534\" }");
    assert_eq!(app.findings(&["--rule", "contrast-text"]), [""; 0]);
    // The edge has a colour of its own, and the app has more in a class that is called like one of Tailwind.
    config("colors: { moss: \"hsl(var(--moss))\" }, borderColor: { moss: \"#d4d4d8\" }, textColor: { moss: \"#166534\" }");
    app.run(&["--fix"]);
    let now = fs::read_to_string(app.0.join("src/a.tsx")).unwrap();
    assert!(now.contains("border-[hsl(var(--moss))] p-[1rem] m-4"), "{now}");
}

/// A theme can lose names of Tailwind, and a package that the app imports after that can bring some again.
#[test]
fn names_come_in_the_order_of_the_imports() {
    let app = App(std::env::temp_dir().join(format!("trueline-check-order-{}", std::process::id())));
    let _ = fs::remove_dir_all(&app.0);
    app.write("package.json", "{ \"name\": \"shop\", \"dependencies\": { \"react\": \"^19.0.0\", \"tailwindcss\": \"^4.1.0\", \"@garden/tokens\": \"^1.0.0\" } }");
    app.write("node_modules/@garden/tokens/package.json", "{ \"name\": \"@garden/tokens\", \"version\": \"1.0.0\" }");
    app.write("node_modules/@garden/tokens/theme.css", "@theme { --color-moss: #0f766e; }\n");
    app.write("node_modules/tailwindcss/package.json", "{ \"name\": \"tailwindcss\", \"version\": \"4.1.0\", \"exports\": { \".\": { \"style\": \"./index.css\" } } }");
    app.write("node_modules/tailwindcss/index.css", "@layer theme, base, components, utilities;\n@layer utilities { @tailwind utilities; }\n");
    app.write("src/reset.css", "@theme { --color-*: initial; --radius-*: initial; }\n");
    app.write("src/a.tsx", "export const A = () => <p className=\"bg-moss rounded-lg\">Sale</p>;\n");
    let found = |imports: [&str; 2]| {
        app.write("src/index.css", &format!("@import \"tailwindcss\";\n@import \"{}\";\n@import \"{}\";\n", imports[0], imports[1]));
        app.findings(&["--rule", "unknown-token"])
    };
    let corner = "unknown-token! src/a.tsx:1 rounded-lg";
    assert_eq!(found(["./reset.css", "@garden/tokens/theme.css"]), [corner]);
    assert_eq!(found(["@garden/tokens/theme.css", "./reset.css"]), ["unknown-token! src/a.tsx:1 bg-moss", corner]);
    // Tailwind makes no `rounded-l` here either.
    let report = app.json(&["--rule", "unknown-token"]);
    assert!(report["findings"].as_array().unwrap().iter().all(|f| f["fix"]["replace"].is_null()), "{report}");
}

/// Two pages can each have a stylesheet that brings in Tailwind. Nobody knows which of them has a file, so nothing is written.
#[test]
fn two_stylesheets_that_bring_in_tailwind_have_no_certain_class() {
    let page = "export const Page = () => <main className=\"bg-[var(--color-moss)] p-[1rem]\">Shop</main>;\n";
    for (name, first, second, is_written) in [
        ("two", "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n", "@import \"tailwindcss\";\n:root { --color-moss: #1d4ed8; }\n", false),
        ("one-inside", "@import \"./admin.css\";\n@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n", "@import \"tailwindcss\";\n", true),
        ("one", "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n", "main { margin: 0; }\n", true),
        // Both have the same classes, or only one of them has any.
        ("same", "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n", "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n", true),
        ("reference", "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n", "@import \"tailwindcss\" reference;\n.box { margin: 0; }\n", true),
        ("parts", "@import \"tailwindcss/theme.css\" layer(theme);\n@import \"tailwindcss/utilities.css\" layer(utilities);\n@theme { --color-moss: #0f766e; }\n", "@import \"tailwindcss/preflight.css\" layer(base);\n", true),
        // Tailwind reads the one on top, and that one has more names than the one with Tailwind in it.
        ("on-top", "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n", "@import \"./index.css\";\n@theme { --spacing-4: 3px; --background-color-moss: #ffffff; }\n", false),
        ("on-top-same", "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n", "@import \"./index.css\";\n.box { margin: 0; }\n", true),
    ] {
        let app = App(std::env::temp_dir().join(format!("trueline-check-starts-{name}-{}", std::process::id())));
        let _ = fs::remove_dir_all(&app.0);
        app.write("package.json", "{ \"name\": \"shop\", \"dependencies\": { \"react\": \"^19.0.0\", \"tailwindcss\": \"^4.1.0\" } }");
        app.write("src/index.css", first);
        app.write("src/admin.css", second);
        app.write("src/page.tsx", page);
        app.run(&["--fix"]);
        let now = fs::read_to_string(app.0.join("src/page.tsx")).unwrap();
        assert_eq!(now, if is_written { page.replace("bg-[var(--color-moss)] p-[1rem]", "bg-moss p-4") } else { page.into() }, "{name}");
    }
    // Two pages with a theme each, and one file with the classes of Tailwind for both. Or one page in three files.
    for (name, second, is_written) in [("shared", "@import \"./b.css\";\n@import \"./classes.css\";\n", false), ("split", "", true)] {
        let app = App(std::env::temp_dir().join(format!("trueline-check-starts-{name}-{}", std::process::id())));
        let _ = fs::remove_dir_all(&app.0);
        app.write("package.json", "{ \"name\": \"shop\", \"dependencies\": { \"react\": \"^19.0.0\", \"tailwindcss\": \"^4.1.0\" } }");
        app.write("src/classes.css", "@import \"tailwindcss/utilities.css\" layer(utilities);\n");
        app.write("src/a.css", "@import \"tailwindcss/theme.css\" layer(theme);\n@theme { --color-moss: #0f766e; }\n");
        app.write("src/shop.css", "@import \"./a.css\";\n@import \"./classes.css\";\n");
        if !is_written {
            app.write("src/b.css", "@import \"tailwindcss/theme.css\" layer(theme);\n@theme { --color-moss: #0f766e; --spacing-4: 3px; }\n");
            app.write("src/admin.css", second);
        }
        app.write("src/page.tsx", page);
        app.run(&["--fix"]);
        let now = fs::read_to_string(app.0.join("src/page.tsx")).unwrap();
        assert_eq!(now, if is_written { page.replace("bg-[var(--color-moss)] p-[1rem]", "bg-moss p-4") } else { page.into() }, "{name}");
    }
}

/// `"var(--x)"` and `"#fff"` are words that people read, or a picture.
#[test]
fn what_stands_between_quotes_is_no_value() {
    let app = App::new("quotes");
    let css = app.read("src/styles.css");
    app.write("src/styles.css", &format!("{css}\n.a::after {{ content: \"var(--nope)\"; background: url(\"data:image/svg+xml,#abcdef\") }}\n"));
    app.write("src/a.tsx", "export const A = () => <p className=\"before:content-['#fff'] after:content-['var(--nope)']\">1</p>;\n");
    assert_eq!(app.findings(&[]), Vec::<String>::new());
    app.write("src/a.tsx", "export const A = () => <p className=\"before:content-['#fff'] after:content-[var(--nope)] after:bg-[#fff]\">1</p>;\n");
    assert_eq!(app.findings(&[]), ["unknown-token! src/a.tsx:1 --nope", "raw-color! src/a.tsx:1 after:bg-[#fff]"]);
}

#[test]
fn a_package_brings_its_variables() {
    let app = App::new("package-variables");
    let page = |import: &str| app.write("src/a.tsx", &format!("import \"{import}\";\nexport const A = () => <p className=\"text-(--slider-ink) h-(--slidr-h)\">1</p>;\n"));
    page("slider/css");
    // Nobody can know the variables of a package that is not there. A name that has nothing to do with it still blocks.
    assert_eq!(app.findings(&[]), ["unknown-token src/a.tsx:2 --slider-ink", "unknown-token! src/a.tsx:2 --slidr-h"]);
    app.run(&["--write-baseline"]);
    app.write("node_modules/slider/package.json", "{ \"name\": \"slider\", \"exports\": { \"./css\": \"./dist/slider.css\" } }");
    app.write("node_modules/slider/dist/slider.css", ".slide { color: red; }\n");
    assert_eq!(app.findings(&[]), ["unknown-token! src/a.tsx:2 --slider-ink", "unknown-token! src/a.tsx:2 --slidr-h"]);
    app.write("node_modules/slider/dist/slider.css", ":root { --slider-ink: #111; }\n");
    assert_eq!(app.findings(&[]), ["unknown-token! src/a.tsx:2 --slidr-h"]);
    // A stylesheet that nobody imports does nothing.
    page("other/css");
    let blocks = ["unknown-token! src/a.tsx:2 --slider-ink", "unknown-token! src/a.tsx:2 --slidr-h"];
    assert_eq!(app.findings(&[]), blocks);
    for (text, count) in [("@import \"slider/css\";\n", 1), ("@use '~slider/css';\n", 1), ("// @import \"slider/css\";\n", 2)] {
        app.write("src/page.scss", text);
        assert_eq!(app.findings(&[]), blocks[2 - count..], "{text}");
    }
    // One that the main stylesheet imports can set any variable, but not a font or an animation.
    let app = App::new("package-theme");
    app.write("src/a.tsx", "export const A = () => <p className=\"h-(--bar-h)\">1</p>;\n");
    app.edit("src/styles.css", "@import \"tailwindcss\";", "@import \"tailwindcss\";\n@import \"tw-animate-css\";\n@import \"@fontsource-variable/inter\";");
    assert_eq!(app.findings(&[]), ["unknown-token! src/a.tsx:1 --bar-h"]);
    app.run(&["--write-baseline"]);
    let known = app.read("design/baseline.json");
    for (import, why) in [("@acme/tokens/tokens.css", "is not installed"), ("./made/tokens.css", "cannot be read")] {
        app.edit("src/styles.css", "@import \"tailwindcss\";", &format!("@import \"tailwindcss\";\n@import \"{import}\";"));
        assert_eq!(app.findings(&[]), ["unknown-token src/a.tsx:1 --bar-h"], "{import}");
        let said = String::from_utf8(app.run(&["--write-baseline", "--warnings"]).stdout).unwrap();
        assert!(said.contains(&format!("It can come from `{import}`, which {why} here.")) && known.contains("--bar-h"), "{said}");
        assert_eq!(app.read("design/baseline.json"), known, "{import}");
        let file = if import.starts_with('.') { "src/made/tokens.css" } else { "node_modules/@acme/tokens/tokens.css" };
        app.write(file, ":root { --bar-h: 1px; }\n");
        assert_eq!(app.findings(&[]), Vec::<String>::new(), "{import}");
        fs::remove_file(app.0.join(file)).unwrap();
        app.edit("src/styles.css", &format!("\n@import \"{import}\";"), "");
    }
}

/// Code can call a variable what it wants. Some packages have most of their code in others.
#[test]
fn the_code_of_a_package_brings_its_variables() {
    let app = App::new("package-code");
    let page = |import: &str, name: &str| {
        app.write("src/a.tsx", &format!("import {{ Frame }} from \"{import}\";\nexport const A = () => <Frame className=\"h-({name})\" />;\n"));
        app.findings(&[])
    };
    app.write("node_modules/slider/package.json", "{ \"name\": \"slider\", \"dependencies\": { \"@slider/core\": \"1\" } }");
    app.write("node_modules/slider/index.js", "Vars.height = \"--frame-h\"; // Vars.width = \"--frame-w\";\n");
    app.write("node_modules/@slider/core/package.json", "{ \"name\": \"@slider/core\" }");
    app.write("node_modules/@slider/core/index.js", "const { prefix = \"--slider-\" } = options;\n");
    assert_eq!(page("slider", "--frame-h"), [""; 0]);
    assert_eq!(page("slider", "--slider-dark"), [""; 0], "every name that starts like this");
    assert_eq!(page("slider", "--frame-w"), ["unknown-token! src/a.tsx:2 --frame-w"]);
    assert_eq!(page("other", "--frame-h"), ["unknown-token! src/a.tsx:2 --frame-h"]);
}
