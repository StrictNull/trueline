//! Where the stylesheets of an app are, and who else loads them.

use super::{App, shown};
use serde_json::json;
use std::fs;
use std::process::Command;

#[test]
fn names_from_a_config_stay_what_they_are() {
    let config = |theme: &str| format!("import {{ fontFamily }} from 'tailwindcss/defaultTheme';\nexport default {{ content: [], theme: {{ extend: {{ {theme} }} }}, plugins: [] }};\n");
    let app = App::styled("config", "@config \"../tailwind.config.js\";\n@theme { --radius-xl: 20px; }\n");
    app.write("tailwind.config.js", &config("colors: { brand: { DEFAULT: '#0f766e', dark: '#115e59' }, border: '#cbd5e1' }, borderRadius: { DEFAULT: '10px', lg: '16px', xl: '30px' },
fontFamily: { sans: ['Mulish', ...fontFamily.sans] }, letterSpacing: { tight: '-0.01em' }, screens: { md: '700px' }"));
    app.write("src/a.tsx", "export const A = () => <button className=\"rounded bg-brand px-4 py-2 text-sm text-white hover:bg-brand-dark\">Go</button>;");
    let said = app.ok(&["init"]);
    assert!(said.contains("9 variables from tailwind.config.js are tokens here too, with the same value."), "{said}");
    assert!(said.contains("the main button is --color-brand") && said.contains("corners of buttons are 10px (") && !said.contains("no variables of its own") && !said.contains("does not set"), "{said}");
    for (name, want) in [
        ("--color-brand", "#0f766e"), ("--color-border", "#cbd5e1"), ("--radius-lg", "16px"), ("--tracking-tight", "-0.01em"), ("--breakpoint-md", "700px"),
        ("--radius-xl", "20px"),
    ] {
        assert_eq!(shown(&app, name), want, "{name}: a config wins from Tailwind, and `@theme` wins from the config");
    }
    assert!(shown(&app, "--font-sans").starts_with("Mulish, -apple-system, "), "the fonts of Tailwind 4: {}", shown(&app, "--font-sans"));
    app.ok(&["check"]);

    // What only running it tells would be lost without a word.
    let stops = |css: &str, file: &str, text: &str| {
        let app = App::styled("config-code", css);
        app.write(file, text);
        let (code, said) = app.run(&["init"]);
        assert!(code == 2 && !app.has("design") && said.contains("Nothing was written"), "{said}");
        said
    };
    let css = "@config \"../tailwind.config.js\";";
    for (theme, part) in [("colors: { ...brand }", "colors"), ("fontFamily: { sans: ['Mulish', ...others] }", "fontFamily.sans")] {
        let want = format!("tailwind.config.js gives names to Tailwind, and only running it tells what is in `{part}`");
        assert!(stops(css, "tailwind.config.js", &config(theme)).contains(&want));
    }
    assert!(stops(css, "tailwind.config.js", "export default make();").contains("tailwind.config.js gives names to Tailwind, and only running it tells which."));
    // Settings that are mixed in can have the whole theme.
    for mixed in ["import base from './base.js';\nexport default { ...base };\n", "const base = { theme: { extend: {} } };\nexport default { content: [], ...base };\n"] {
        assert!(stops(css, "tailwind.config.js", mixed).contains("only running it tells what is in `...base`"));
    }
    let app = App::styled("config-mixed", css);
    app.write("tailwind.config.js", "const base = { content: [] };\nexport default { ...base, theme: { extend: { colors: { brand: '#0f766e' } } } };\n");
    app.ok(&["init"]);
    assert_eq!(shown(&app, "--color-brand"), "#0f766e");
    assert!(stops(css, "other.js", "").contains("files that are not here: ../tailwind.config.js"));
    let app = App::styled("config-other", css);
    app.write("tailwind.config.js", &config("typography: (theme) => ({ DEFAULT: { css: { color: theme('colors.brand') } } })"));
    app.ok(&["init"]);
}

#[test]
fn a_plugin_can_have_a_theme_or_any_name() {
    let app = App::styled("plugin-theme", "@plugin \"../brand.js\";\n@plugin \"./hover.js\";\n");
    app.write("brand.js", "import plugin from 'tailwindcss/plugin';\nexport default plugin(() => {}, { theme: { extend: { borderRadius: { lg: '16px' }, colors: { brand: '#0f766e' } } } });");
    app.write("src/hover.js", "module.exports = function ({ addVariant }) { addVariant('hocus', ['&:hover', '&:focus']); };");
    let said = app.ok(&["init"]);
    assert_eq!((shown(&app, "--radius-lg"), shown(&app, "--color-brand")), ("16px".into(), "#0f766e".into()), "{said}");

    // A package can give a name to anything. There `--border` is a width, and a colour in its place would take every line away.
    let app = App::styled("plugin-package", "@plugin \"acme-kit\" { themes: light; }\n/* @plugin \"gone\"; */\n");
    app.write("node_modules/acme-kit/package.json", "{ \"name\": \"acme-kit\" }");
    app.write("node_modules/acme-kit/themes/light.js", "module.exports = { '--color-primary': '#570df8', '--border': '1px' };");
    app.write("src/app.tsx", "export const App = () => <main className=\"hero\"><button className=\"btn btn-primary\">Go</button></main>;");
    let said = app.ok(&["init"]);
    assert!(said.contains("Nothing looks different."), "its components are the look of the app: {said}");
    let css = app.read("design/trueline.css");
    assert!(css.contains("--ui-border:") && css.contains("--ui-primary:") && !css.contains("  --border:") && !css.contains("--color-primary:"), "{css}");
}

#[test]
fn an_import_is_found_the_way_bundlers_find_it() {
    let names = [
        "\"@/styles/theme.css\"", "\"~/styles/theme.css\"", "\"/src/styles/theme.css\"", "\"styles/theme.css\"", "'./styles/theme'", "\"#theme.css\"",
    ];
    for (i, name) in names.iter().enumerate() {
        let app = App::styled(&format!("import-{i}"), &format!("@import {name};\nbody {{ background: var(--color-night); }}\n"));
        app.write("tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"], \"~/*\": [\"./src/*\"] } } }");
        app.write("package.json", "{ \"name\": \"shop\", \"imports\": { \"#theme.css\": \"./src/styles/theme.css\" }, \"dependencies\": { \"react\": \"19\", \"tailwindcss\": \"4\" } }");
        app.write("src/styles/theme.css", "@theme { --color-night: #0f1115; --radius-md: 10px; }\n");
        let said = app.ok(&["init"]);
        assert!(said.contains("2 variables from your stylesheet moved") && said.contains("the page is --color-night"), "{name}: {said}");
        assert_eq!(shown(&app, "--radius-md"), "10px", "{name}");
    }
    let app = App::styled("import-gone", "@import \"@acme/ui/styles.css\";\n@import url(\"https://fonts.example.com/a.css\");\n");
    let (code, said) = app.run(&["init"]);
    assert_eq!((code, app.has("design")), (2, false));
    assert!(said.contains("your stylesheets name files that are not here: @acme/ui/styles.css. Install the packages and try again"), "{said}");
}

/// A page in `public` can load such a file by itself, so nothing is taken out of it.
#[test]
fn a_stylesheet_in_the_public_folder_stays_as_it_is() {
    let app = App::new("empty", "import-public");
    app.write("src/styles.css", "@import url(/site.css);\n@import \"tailwindcss\";\nbody { background: var(--night); }\n");
    app.write("public/site.css", ":root { --night: #0f1115; }\n");
    let said = app.ok(&["init"]);
    assert!(said.contains("1 variable from public/site.css is a token here too, with the same value"), "{said}");
    assert_eq!(app.read("public/site.css"), ":root { --night: #0f1115; }\n");
    app.ok(&["check"]);
}

/// Tailwind 4 puts a name in quotes in its place, also behind rules.
#[test]
fn an_import_behind_a_rule_belongs_to_the_stylesheet() {
    let rule = ".intro { color: red; }\n";
    for (i, (line, count)) in [
        ("@import \"./theme.css\";", 2), ("@import './theme.css' layer(theme)", 2), ("/* @import \"./theme.css\"; */", 0), ("@media print { @import \"./theme.css\"; }", 0),
    ].into_iter().enumerate() {
        let app = App::styled(&format!("late-{i}"), &format!("{rule}{line}"));
        app.write("src/theme.css", "@theme { --color-night: #0f1115; --radius-md: 10px; }\n");
        let said = app.ok(&["init"]);
        assert_eq!(said.contains("2 variables from your stylesheet moved"), count == 2, "{line}: {said}");
        assert_eq!(app.read("src/theme.css").contains("--color-night"), count == 0, "{line}");
        // The design comes with the other imports, and what stood behind them stays there.
        assert_eq!(app.read("src/styles.css"), format!("@import \"tailwindcss\";\n@import \"../design/trueline.css\";\n{rule}{line}"), "{line}");
        app.ok(&["check"]);
    }
}

/// Tailwind 4 leaves a `url()` to others. Some bundlers load it behind other rules, and nothing makes a `@theme` in it work.
#[test]
fn an_import_with_an_address_can_do_nothing() {
    let (theme, page) = ("@theme { --color-night: #0f1115; }\n", ":root { --night: #0f1115; }\n");
    for (i, (css, file, line)) in [
        ("@import url(./theme.css);\n@import \"tailwindcss\";\n", page, 0), ("@import url(./theme.css);\n@import \"tailwindcss\";\n", theme, 1),
        ("@import \"tailwindcss\";\n@import url( './theme.css' );\n", page, 2), ("@import \"tailwindcss\";\n.intro { color: red; }\n@import url(./theme.css);", page, 3),
        ("@import \"tailwindcss\";\n@import url(./theme.css);\n", "@font-face { font-family: Shop; src: url(shop.woff2); }\n", 0),
        ("@import \"tailwindcss\";\n@import url(https://x.com/a.css);\n", page, 0),
    ].into_iter().enumerate() {
        let app = App::new("empty", &format!("address-{i}"));
        app.write("src/styles.css", css);
        app.write("src/theme.css", file);
        let (code, said) = app.run(&["init"]);
        assert_eq!((code, app.has("design")), if line > 0 { (2, false) } else { (0, true) }, "{css}: {said}");
        let want = format!("src/styles.css line {line} loads `./theme.css` with `url()`. Tailwind does not read such a file, and only some bundlers load it there. \
Write `@import \"./theme.css\";` if the app needs it");
        assert!(line == 0 || said.contains(&want), "{said}");
    }
}

/// Folders called `design`, `build` or `vendor` are a part of the code when they are in `src`.
#[test]
fn the_main_stylesheet_can_be_in_any_folder_of_the_code() {
    for folder in ["src/design", "src/routes/vendor", "app/public"] {
        let app = App::new("empty", &folder.replace('/', "-"));
        app.write(&format!("{folder}/site.css"), "@import \"tailwindcss\";\n@theme { --color-night: #0f1115; }\n");
        fs::remove_file(app.0.join("src/styles.css")).unwrap();
        assert!(app.ok(&["init"]).contains("1 variable from your stylesheet moved"));
        assert!(app.read(&format!("{folder}/site.css")).contains(&format!("@import \"{}design/trueline.css\";", "../".repeat(folder.matches('/').count() + 1))));
        app.ok(&["check"]);
    }
    let app = App::new("empty", "built");
    fs::create_dir_all(app.0.join("dist")).unwrap();
    fs::rename(app.0.join("src/styles.css"), app.0.join("dist/styles.css")).unwrap();
    assert!(app.run(&["init"]).1.contains("no stylesheet imports Tailwind"));
}

/// `check` sees a project of its own in it, and so does `init`.
#[test]
fn a_package_in_the_folder_has_its_own_design() {
    let app = App::styled("nested", "@import \"../admin/theme.css\";\n");
    app.write("admin/package.json", "{ \"name\": \"admin\" }");
    app.write("admin/src/index.css", "@import \"tailwindcss\";\n@theme { --color-admin: #0f766e; }\n");
    // Its own pages need this too, so nothing is taken out of it.
    let theme = "@theme { --color-night: #0f1115; }\n";
    app.write("admin/theme.css", theme);
    let said = app.ok(&["init"]);
    assert!(said.contains("1 variable from admin/theme.css is a token here too"), "{said}");
    assert!(app.read("admin/theme.css") == theme && app.read("admin/src/index.css").contains("--color-admin") && !app.styles().contains("--color-admin"));

    let app = App::new("empty", "only-nested");
    fs::remove_file(app.0.join("src/styles.css")).unwrap();
    app.write("apps/web/package.json", "{ \"name\": \"web\" }");
    app.write("apps/web/src/index.css", "@import \"tailwindcss\";\n");
    let (code, said) = app.run(&["init"]);
    let want = "no stylesheet of this folder loads Tailwind, but the package in apps/web has one that does. Run init there";
    assert!(code == 2 && said.contains(want) && !app.has("design"), "{said}");
    app.write("apps/shop/package.json", "{ \"name\": \"shop\" }");
    app.write("apps/shop/app.css", "@import \"tailwindcss\";\n");
    assert!(app.run(&["init"]).1.contains("the packages in apps/shop and apps/web have one that does. Run init in the folder of each"));
}

/// The layout that shadcn makes for a repository with several apps: one package has the components and the theme.
#[test]
fn an_app_can_take_the_stylesheet_of_a_package_beside_it() {
    let app = App::new("empty", "beside");
    fs::remove_file(app.0.join("src/styles.css")).unwrap();
    let web = |file: &str| format!("apps/web/{file}");
    app.write(&web("package.json"), "{ \"name\": \"web\", \"dependencies\": { \"react\": \"19.2.0\", \"@acme/ui\": \"*\" } }");
    app.write("packages/ui/package.json", "{ \"name\": \"@acme/ui\", \"exports\": { \"./globals.css\": \"./src/globals.css\" }, \"dependencies\": { \"react\": \"19.2.0\", \"tailwindcss\": \"4.3.0\" } }");
    app.write("packages/ui/src/globals.css", "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n");
    #[cfg(unix)]
    {
        fs::create_dir_all(app.0.join("node_modules/@acme")).unwrap();
        std::os::unix::fs::symlink("../../packages/ui", app.0.join("node_modules/@acme/ui")).unwrap();
    }
    let said = || {
        let out = Command::new(env!("CARGO_BIN_EXE_trueline")).arg("init").current_dir(app.0.join("apps/web")).output().unwrap();
        (out.status.code().unwrap(), String::from_utf8(out.stderr).unwrap())
    };
    let want = "no stylesheet of this folder loads Tailwind, but the one that this app uses is in ../../packages/ui. Run init there";
    let none = "this app does not use Tailwind. Install Tailwind 4 first";
    app.write(&web("src/main.tsx"), "import \"./app.css\";\n");
    app.write(&web("src/app.css"), ".a { color: red }\n");
    assert!(said().1.contains(none), "{}", said().1);
    // By components.json, by the code, and by a stylesheet of its own.
    app.write(&web("components.json"), "{ \"tailwind\": { \"css\": \"../../packages/ui/src/globals.css\" } }");
    assert!(said().0 == 2 && said().1.contains(want), "{}", said().1);
    app.write(&web("components.json"), "{}");
    if cfg!(unix) {
        app.write(&web("src/main.tsx"), "import \"@acme/ui/globals.css\";\n");
        assert!(said().1.contains(want), "{}", said().1);
        app.write(&web("src/main.tsx"), "import \"./app.css\";\n");
        app.write(&web("src/app.css"), "@import \"@acme/ui/globals.css\";\n");
        assert!(said().1.contains(want), "{}", said().1);
    }
    assert!(!app.has("apps/web/design"));

    // `check` works in the app itself, and knows the names of that theme.
    let check = || app.run(&["check", "apps/web"]).1;
    app.write(&web("src/page.tsx"), "export const Page = () => <p className=\"text-moss bg-mos\">Moss</p>;\n");
    app.write(&web("components.json"), "{ \"tailwind\": { \"css\": \"../../packages/ui/src/globals.css\" } }");
    app.write(&web("src/app.css"), ".a { color: red }\n");
    let finds = |said: &str| said.contains("bg-mos\n") && said.contains("The nearest name is `bg-moss`") && said.contains("1 blocking") && !said.contains("looked up");
    assert!(finds(&check()), "{}", check());
    if cfg!(unix) {
        app.write(&web("components.json"), "{}");
        assert!(check().contains("no stylesheet brings in Tailwind"), "{}", check());
        app.write(&web("src/app.css"), "@import \"@acme/ui/globals.css\";\n@theme { --color-mos: #ecfdf5; }\n");
        assert!(check().contains("0 blocking"), "its own stylesheet can add names: {}", check());
        app.write(&web("src/main.tsx"), "import \"@acme/ui/globals.css\";\n");
        app.write(&web("src/app.css"), ".a { color: red }\n");
        assert!(finds(&check()), "{}", check());
    }
}

/// A token file that several apps share stays as it is, and its lines are in no layer. The tokens win from it all the same.
#[cfg(unix)]
#[test]
fn tokens_win_from_a_file_that_several_apps_share() {
    let app = App::new("empty", "shared-file");
    app.write("packages/tokens/package.json", "{ \"name\": \"@acme/tokens\" }");
    let (night, day) = ("--brand: #2f6f9f; --page: #0e0f11;", "--brand: #2f6f9f; --page: #f4f4f5;");
    let shared = format!(":root {{ {day} --text-base: 13px; --radius-md: 6px; --measure: 65ch; }}\n[data-theme=\"dark\"] {{ {night} }}\n");
    app.write("packages/tokens/tokens.css", &shared);
    fs::create_dir_all(app.0.join("node_modules/@acme")).unwrap();
    std::os::unix::fs::symlink("../../packages/tokens", app.0.join("node_modules/@acme/tokens")).unwrap();
    app.write("apps/web/package.json", "{ \"name\": \"web\", \"dependencies\": { \"react\": \"19.2.0\", \"tailwindcss\": \"4.3.0\", \"@acme/tokens\": \"*\" } }");
    app.write("apps/web/src/styles.css", "@import \"tailwindcss\";\n@import \"@acme/tokens/tokens.css\";\nbody { background: var(--page); }\n");
    app.write("apps/web/src/page.tsx", "export const Page = () => <p className=\"text-base rounded-md\">Moss</p>;\n");
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_trueline")).args(args).current_dir(app.0.join("apps/web")).output().unwrap();
        (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap())
    };
    let (code, said) = run(&["init"]);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("4 of the 5 variables from ../../packages/tokens/tokens.css are tokens here too, with the same value"), "{said}");
    assert!(said.contains("\n  Only --measure still comes from there, because tokens cannot say exactly the same.\n") && !said.contains("stays in your stylesheet"), "{said}");
    let block = |css: &str, start: &str| css.split(&format!("\n{start} {{\n")).nth(1).unwrap_or_else(|| panic!("no {start} in {css}")).split('}').next().unwrap().to_string();
    let css = app.read("apps/web/design/trueline.css");
    for start in ["@theme static", ":root"] {
        assert!(block(&css, start).contains("--text-base: 13px;") && block(&css, start).contains("--radius-md: 6px;"), "{start}: {css}");
    }
    assert!(!block(&css, ":root").contains("--text-label-md:"), "only what the other file sets: {css}");
    assert!(block(&css, "[data-theme=\"dark\"]").contains("--brand: #2f6f9f;"), "{css}");

    // A new value reaches the page, and the line in the other file does nothing here.
    let file = "apps/web/design/tokens/semantic.json";
    let mut doc = app.json(file);
    doc["custom"]["text-base"]["$value"] = json!({ "value": 20, "unit": "px" });
    app.write(file, &doc.to_string());
    assert_eq!(run(&["sync"]).0, 0);
    let (code, said) = run(&["check", "--warnings"]);
    assert!(code == 0 && said.contains("--text-base") && said.contains("does nothing in this app"), "{said}");
    assert_eq!(app.read("packages/tokens/tokens.css"), shared);
}

/// A package can set a variable with the name of a token, and the app a class of its own for it. New components have the usual class.
#[test]
fn a_variable_from_a_package_has_the_usual_class_too() {
    for (name, page) in [("class", "bg-leaf"), ("dead-class", "bg-leaf hover:bg-primary border-border")] {
        let app = App::new("empty", &format!("from-package-{name}"));
        app.write("node_modules/@garden/tokens/package.json", "{ \"name\": \"@garden/tokens\", \"version\": \"1.0.0\" }");
        let theme = |primary: &str, border: &str| format!("{{ --primary: {primary}; --border: {border}; }}");
        app.write("node_modules/@garden/tokens/tokens.css", &format!(":root {}\n[data-theme=\"dark\"] {}\n", theme("#0f766e", "#d6e4d6"), theme("#5eead4", "#2c3a2c")));
        let css = "@import \"tailwindcss\";\n@import \"@garden/tokens/tokens.css\";\n@theme inline { --color-leaf: var(--primary); --color-edge: var(--border); }\n";
        app.write("src/styles.css", css);
        app.write("src/page.tsx", &format!("export const Page = () => <a href=\"/\" className=\"{page} border border-edge\">Go</a>;\n"));
        app.ok(&["init"]);
        assert_eq!(app.differences(css), [""; 0], "{name}");
        app.ok(&["add", "button", "table"]);
        assert!(app.ok(&["check"]).contains("0 blocking"), "{name}: {}", app.read("design/trueline.css"));
        let ours = app.read("design/trueline.css");
        let usual = ["  --color-primary: var(--primary);", "  --color-border: var(--border);"].map(|line| ours.contains(line));
        assert_eq!((usual, ours.contains("\n  --primary: ")), ([name == "class"; 2], false), "{name}: {ours}");
    }
}

/// Storybook, a CSS module or a page of its own can load the theme file without the main stylesheet. Its variables stay there for them,
/// and in the app itself the tokens win.
#[test]
fn a_theme_file_that_something_else_loads_too() {
    let theme = "@custom-variant dark (&:is(.dark *));
:root { --background: #ffffff; --foreground: #171717; --radius-md: 6px; }
.dark { --background: #101010; --foreground: #f5f5f5; }
@theme inline { --color-background: var(--background); --color-foreground: var(--foreground); }\n";
    let main = |import: &str| format!("import {{ App }} from \"./app\";\nimport \"./styles.css\";\n{import}");
    let widget = ("src/widget.css", "@import \"./theme.css\";\n");
    for (name, others, by) in [
        ("module", vec![("src/box.module.css", "@reference \"./theme.css\";\n.box { @apply bg-background; }\n")], "src/box.module.css"),
        ("storybook", vec![(".storybook/preview.css", "@import \"tailwindcss\";\n@import \"../src/theme.css\";\n")], ".storybook/preview.css"),
        ("embed", vec![("embed.html", "<link rel=\"stylesheet\" href=\"/src/theme.css\">\n")], "embed.html"),
        ("frame", vec![("src/frame.ts", "import css from \"./theme.css?inline\";\n")], "src/frame.ts"),
        ("widget", vec![widget, ("src/widget.tsx", "import \"./widget.css\";\n")], "src/widget.css"),
        // Both are on one page here, and that has the tokens.
        ("same-page", vec![widget, ("src/main.tsx", &main("import \"./widget.css\";\n"))], ""),
        ("main-one", vec![("src/box.module.css", "@reference \"./styles.css\";\n.box { @apply bg-background; }\n")], ""),
    ] {
        let app = App::styled(&format!("else-{name}"), "@import \"./theme.css\";\n");
        app.write("src/theme.css", theme);
        others.iter().for_each(|(file, text)| app.write(file, text));
        let said = app.ok(&["init"]);
        let moved = "variables from your stylesheet moved to design/tokens";
        if by.is_empty() {
            assert!(said.contains(moved) && !app.read("src/theme.css").contains("--background: #"), "{name}: {said}");
            continue;
        }
        let stays = format!("5 variables from src/theme.css are tokens now, with the same value, in light and dark. They also stay in that file, because {by} \
loads it without src/styles.css. When it loads src/styles.css instead, it follows the tokens too.\n");
        assert!(said.contains(&stays) && !said.contains(moved), "{name}: {said}");
        assert_eq!(app.read("src/theme.css"), theme, "{name}");
        assert_eq!(app.run(&["check"]).0, 0, "{name}");
        // A new value reaches the page, and the old line is still for the other one.
        let file = "design/tokens/semantic.json";
        let mut doc = app.json(file);
        doc["radius"]["md"]["$value"] = json!({ "value": 9, "unit": "px" });
        app.write(file, &doc.to_string());
        app.ok(&["sync"]);
        let (code, said) = app.run(&["check", "--warnings"]);
        let idle = format!("so this line does nothing on a page with the tokens. {by} loads this file without src/styles.css, so leave the line there");
        assert!(code == 0 && said.contains("src/theme.css") && said.contains(&idle) && !said.contains("Take it out"), "{name}: {said}");
    }
}

/// Bundlers count `../` from the file itself, and not from the link to it.
#[cfg(unix)]
#[test]
fn the_main_stylesheet_can_be_a_link() {
    use std::os::unix::fs::symlink;
    let app = App::new("empty", "link");
    fs::create_dir_all(app.0.join("theme/site")).unwrap();
    fs::rename(app.0.join("src/styles.css"), app.0.join("theme/site/main.css")).unwrap();
    symlink("../theme/site/main.css", app.0.join("src/styles.css")).unwrap();
    app.ok(&["init"]);
    assert!(app.read("theme/site/main.css").contains("@import \"../../design/trueline.css\";"));
    assert!(app.0.join("src/styles.css").is_symlink());
    app.ok(&["sync", "--check"]);
    app.ok(&["check"]);

    let app = App::new("empty", "link-out");
    let (outside, link) = (app.0.with_extension("shared.css"), app.0.join("src/styles.css"));
    fs::rename(&link, &outside).unwrap();
    symlink(&outside, &link).unwrap();
    let before = fs::read_to_string(&outside).unwrap();
    let (code, said) = app.run(&["init"]);
    assert_eq!((code, app.has("design"), fs::read_to_string(&outside).unwrap()), (2, false, before));
    fs::remove_file(&outside).unwrap();
    let want = format!("src/styles.css is a link to ../{}, which is outside this app, and init has to write in that file. Run init in the folder that has it, or put the file itself here", outside.file_name().unwrap().display());
    assert!(said.contains(&want), "{said}");
}

#[test]
fn a_variable_from_a_stylesheet_that_only_the_code_imports() {
    // Tailwind has `--radius` for the class `rounded`, and not on the page.
    let app = App::styled("second-sheet", "@theme inline { --radius-lg: var(--radius); }\n");
    app.write("src/tokens.css", ":root { --radius: 14px; }\n");
    let said = app.ok(&["init"]);
    let css = app.read("design/trueline.css");
    assert!(css.contains("--ui-radius:") && !css.contains("  --radius:"), "{said}\n{css}");
}
