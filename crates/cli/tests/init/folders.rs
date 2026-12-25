//! Where new code goes, also in a repository with several apps.

use super::{App, copy, values};
use serde_json::{Value, json};
use std::fs;
use trueline_tokens::color::Color;

#[test]
fn a_design_gives_way_to_the_colours_of_the_app() {
    let app = App::new("shop", "recipe");
    let said = app.ok(&["init", "--recipe", "poster"]);
    assert!(said.contains("so it kept them. `trueline restyle poster` replaces them with that design"), "{said}");
    // The code in the lock says what is there, so it has the brand of the app and no second colour.
    let code = app.json("design/lock.json")["recipe"]["code"].as_str().unwrap().to_string();
    let recipe = trueline_recipe::Recipe::from_code(&code).unwrap();
    assert_eq!((recipe.brand.hex(), recipe.accent.is_none()), ("#f97316".to_string(), true), "{code}");
    // An app without a main colour gets that of the design.
    for (name, css, has_colors) in [("only-a-size", ":root { --header-height: 4rem; }\n", false), ("only-a-page", ":root { --background: #fafafa; --foreground: #111; }\n", true)] {
        let app = App::styled(name, css);
        let said = app.ok(&["init", "--recipe", "poster"]);
        assert_eq!(said.contains("The app has colours of its own, so it kept them"), has_colors, "{said}");
        assert_eq!(values(&app.styles(), "--primary: x;").into_values().next().as_deref(), Some("#ffd400"), "{name}");
    }
    // A main colour that cannot be read stays too, and white text goes with most of those. One for two themes can be read.
    for (name, main, on) in [
        ("mixed", "color-mix(in oklab, #1d4ed8 80%, black)", "#ffffff"), ("dark-of-two", "light-dark(#1d4ed8, #60a5fa)", "#ffffff"),
        ("light-of-two", "light-dark(#facc15, #fde047)", "#000000"),
    ] {
        let app = App::styled(name, &format!(":root {{ --primary: {main}; }}\n"));
        assert!(app.ok(&["init", "--recipe", "poster"]).contains("so it kept them"), "{name}");
        let text = values(&app.styles(), "--primary-foreground: x;").into_values().next().unwrap();
        assert_eq!(Color::parse_css(&text).unwrap().oklch()[0] > 0.5, on == "#ffffff", "{name}: {text}");
    }
    // Buttons in a colour of Tailwind are a look as well.
    let app = App::styled("only-buttons", ":root { --header-height: 4rem; }\n");
    let button = "<button className=\"bg-indigo-600 text-white px-4 py-2 rounded-md\">Save</button>";
    app.write("src/page.tsx", &format!("export const Page = () => <main>{button}{button}</main>;\n"));
    assert!(app.ok(&["init", "--recipe", "poster"]).contains("so it kept them"));
    // Later it is for another command, and says so.
    let (code, said) = app.run(&["init", "--recipe", "gazette"]);
    assert!(code == 2 && said.contains("this app uses Trueline already. Run `trueline restyle gazette` to give it this design"), "{said}");
}

#[test]
fn new_code_goes_where_the_code_of_the_app_is() {
    let app = |name: &str, code: &str, config: &str| {
        let app = App::new("empty", name);
        let css = app.read("src/styles.css");
        fs::remove_dir_all(app.0.join("src")).unwrap();
        app.write(&format!("{code}/styles.css"), &css);
        app.write(&format!("{code}/root.tsx"), "export const Root = () => <main className=\"p-4\">Hi</main>;\n");
        app.write("tsconfig.json", config);
        app.ok(&["init"]);
        app.ok(&["add", "badge"]);
        app
    };
    let paths = |from: &str, to: &str| format!("{{ \"compilerOptions\": {{ \"paths\": {{ \"{from}\": [\"{to}\"] }} }} }}");
    // Remix and React Router have `app`, Laravel has `resources/js`, and Next.js can have everything at the root.
    for (name, code, config, want) in [
        ("remix", "app", paths("~/*", "./app/*"), "app/"), ("laravel", "resources/js", paths("@/*", "./resources/js/*"), "resources/js/"),
        ("app-router", "app", paths("@/*", "./*"), ""), ("no-alias", "app", "{}".to_string(), ""),
    ] {
        let app = app(name, code, &config);
        assert!(app.has(&format!("{want}components/ui/badge.tsx")) && app.has(&format!("{want}lib/trueline.ts")), "{name}: {}", app.read("design/trueline.json"));
    }
}

/// A workspace can keep the components of shadcn in a package. Trueline writes in its own app only.
#[test]
fn folders_in_another_package_give_way_to_those_of_the_app() {
    let app = App::new("empty", "workspace");
    let root = app.0.with_extension("repo");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("apps")).unwrap();
    fs::rename(&app.0, root.join("apps/web")).unwrap();
    let app = App(root.join("apps/web"));
    app.write("../../packages/ui/src/components/button.tsx", "export const Button = () => <button>Save</button>;\n");
    app.write("tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"], \"@workspace/ui/*\": [\"../../packages/ui/src/*\"] } } }");
    app.write("components.json", "{ \"aliases\": { \"components\": \"@/parts\", \"ui\": \"@workspace/ui/components\", \"utils\": \"@workspace/ui/lib/utils\", \"lib\": \"@/lib\" } }");
    app.ok(&["init"]);
    assert_eq!(app.json("design/trueline.json")["targets"][0]["components"], "src/parts/ui");
    app.ok(&["add", "badge"]);
    assert!(app.has("src/parts/ui/badge.tsx") && !app.has("../../packages/ui/src/components/badge.tsx"));
    app.ok(&["sync", "--check"]);
    app.ok(&["check"]);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn check_and_sync_agree_about_an_older_class_helper() {
    let app = App::new("empty", "merge-2");
    let mut package = app.json("package.json");
    for (name, version) in [("clsx", "^2.1.1"), ("tailwind-merge", "^2.6.0")] {
        package["dependencies"][name] = json!(version);
    }
    app.write("package.json", &package.to_string());
    assert!(!app.ok(&["init"]).contains("in the app. "), "the older helper is no problem of the app");
    assert_eq!(app.ok(&["sync", "--check"]), "Everything is up to date.\n");
    let said = app.run(&["check", "--json"]).1;
    assert!(app.has("src/lib/trueline.ts") && !said.contains("generated-stale"), "{said}");
}

#[test]
fn a_new_component_gets_the_class_helper_that_it_needs() {
    let app = App::new("empty", "older-helper");
    app.ok(&["init"]);
    app.ok(&["add", "badge"]);
    let (file, usual) = ("src/lib/trueline.ts", app.read("src/lib/trueline.ts"));
    for (own, want) in [(false, usual.clone()), (true, "export const mine = 1;\n".to_string())] {
        app.write(file, "export const mine = 1;\n");
        let mut lock = app.json("design/lock.json");
        if !own {
            lock["generated"][file] = json!(trueline_export::fingerprint("export const mine = 1;\n"));
        }
        app.write("design/lock.json", &lock.to_string());
        app.ok(&["add", "badge", "--overwrite"]);
        assert_eq!(app.read(file), want, "written by hand: {own}");
    }
    assert!(usual.contains("export function cn(") && usual.contains("export const popupHome"));
}

#[test]
fn settings_of_a_font_are_no_fonts() {
    let css = "@theme {\n  --font-display: \"Fraunces\", serif;\n  --font-display--font-variation-settings: \"opsz\" 144;\n}\n\
:root { --font-features: \"rlig\" 1, \"calt\" 1; }\nbody { font-feature-settings: var(--font-features); }\n";
    let app = App::styled("font-settings", css);
    app.ok(&["init"]);
    let own = app.read("src/styles.css");
    assert!(own.contains("--font-features: \"rlig\" 1, \"calt\" 1;") && own.contains("--font-display--font-variation-settings: \"opsz\" 144;"), "{own}");
    assert_eq!(app.differences(css), [""; 0]);
}

#[test]
fn says_that_a_rem_is_not_16_pixels() {
    for (name, css, want) in [
        ("rem-small", "@layer base { html { font-size: 62.5%; } }", Some("a font size of 62.5%, so 1rem is 10px here. New components have their sizes in rem, and come out smaller")),
        ("rem-large", ":root, :host { font-size: 18px; }", Some("a font size of 18px, so 1rem is 18px here. New components have their sizes in rem, and come out larger")),
        ("rem-same", "html { font-size: 100%; }\nbody { font-size: 10px; }\n@media print { html { font-size: 10px; } }", None),
    ] {
        let said = App::styled(name, &format!("@theme {{ --color-brand: #0f766e; }}\n{css}\n")).ok(&["init"]);
        assert!(want.map_or(!said.contains("1rem"), |want| said.contains(want)), "{name}: {said}");
    }
    let app = App::styled("rem-heights", "@theme { --color-brand: #0f766e; }\nhtml { font-size: 62.5%; }\n.btn { height: 4.4rem; background: var(--color-brand); }\n");
    app.write("src/a.tsx", "export const A = () => <button className=\"btn\">Go</button>;");
    let said = app.ok(&["init"]);
    assert!(said.contains("buttons are 44px high") && said.contains("than usual. Correct the text styles in"), "heights of its own are right there: {said}");
}

#[test]
fn an_old_tailwind_4_is_refused_before_it_is_installed_too() {
    let app = App::styled("old-tailwind", "");
    let asks = |version: &str| {
        let mut package: Value = serde_json::from_str(&app.read("package.json")).unwrap();
        package["dependencies"]["tailwindcss"] = json!(version);
        app.write("package.json", &package.to_string());
        app.run(&["init", "--dry-run"])
    };
    let (code, said) = asks("4.0.6");
    assert!(code == 2 && said.contains("this app has Tailwind 4.0, and Trueline needs 4.1 or later"), "{said}");
    // That one can also be a later version.
    assert_eq!(asks("^4.0.6").0, 0);
    app.write("node_modules/tailwindcss/package.json", "{ \"version\": \"4.0.17\" }");
    assert_eq!(asks("^4.0.6").0, 2);
}

#[test]
fn the_guides_fit_a_repository_with_several_apps() {
    let app = App::new("empty", "monorepo");
    let root = app.0.with_extension("repo");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("apps")).unwrap();
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::write(root.join("CLAUDE.md"), "Use bun.\n").unwrap();
    fs::write(root.join("bun.lock"), "").unwrap();
    fs::write(root.join("package.json"), r#"{ "scripts": { "format": "biome format --write ." } }"#).unwrap();
    fs::rename(&app.0, root.join("apps/web")).unwrap();
    let app = App(root.join("apps/web"));
    let said = app.ok(&["init"]);
    assert!(said.contains("bun add --dev @strictnull/trueline") && said.contains("bun run format") && said.contains("in ../.., gives"), "{said}");
    assert_eq!(app.json("design/trueline.json")["command"], "bunx trueline");
    assert!(app.read("CLAUDE.md").contains("@AGENTS.md") && fs::read_to_string(root.join("CLAUDE.md")).unwrap() == "Use bun.\n");
    for guide in ["AGENTS.md", ".claude/skills/trueline/SKILL.md"] {
        assert!(app.read(guide).contains("`bunx trueline check") && !app.read(guide).contains("npx trueline"), "{guide}");
    }
    assert_eq!(app.ok(&["sync", "--check"]), "Everything is up to date.\n");
    fs::remove_dir_all(&root).unwrap();
}

/// An app can give a part of a page colours of its own, such as the one a customer chose. The names of Trueline that point at such
/// a colour follow it there, as the classes of the app do. A line of the app itself keeps the colour of the page, as before.
#[test]
fn a_part_of_a_page_with_colours_of_its_own() {
    let app = App::styled("part", "@theme inline { --color-ink: var(--shop-ink); --color-line: var(--shop-line); --color-paper: var(--shop-paper); }
:root { --shop-ink: #171717; --shop-line: #dddddd; --shop-paper: #ffffff; --side: var(--shop-ink); }
.dark { --shop-ink: #f5f5f5; --shop-line: #333333; --shop-paper: #101010; }
@layer base { .festival { --shop-ink: #2255ff; --shop-line: #ff0000; } }
.festival::before { --shop-ink: red; }
.dark .festival { --shop-ink: #88aaff; }
.quiet { --other: red; }
@media print { :root { --shop-ink: black; } }
body { color: var(--shop-ink); background: var(--shop-paper); }\n");
    app.write("src/page.tsx", "export const Page = () => <main className=\"border border-line\"><p className=\"border border-line\">Shop</p></main>;\n");
    app.write("components.json", "{}");
    let said = app.ok(&["init"]);
    let part = "`.festival` in your stylesheet gives a part of a page colours or sizes of its own. Its rule stays there, and new components follow the selector \
listed in design/trueline.json.\n";
    assert!(said.contains(part) && said.contains("finds what does not follow the design, also in what `shadcn add` brings\n"), "{said}");
    let parts = app.json("design/trueline.json")["targets"][0]["parts"].clone();
    assert_eq!(parts.as_object().unwrap().keys().collect::<Vec<_>>(), [".festival"]);
    let names: Vec<&str> = parts[".festival"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(["--border", "--foreground"].iter().all(|n| names.contains(n)) && !names.contains(&"--side") && !names.contains(&"--background"), "{names:?}");
    let css = app.read("design/trueline.css");
    let again = css.split("\n:where(.festival) {\n").nth(1).unwrap().split('}').next().unwrap();
    // The class `border-line` has `var(--shop-line)`, and `--color-line` is only on the page.
    assert!(again.contains("  --border: var(--shop-line);\n") && again.contains("  --foreground: var(--shop-ink);\n"), "{again}");
    assert_eq!(app.run(&["sync", "--check"]).0, 0);
    app.write("design/trueline.json", &app.read("design/trueline.json").replace("\".festival\"", "\".festival { }\""));
    let (code, said) = app.run(&["sync"]);
    assert!(code == 2 && said.contains("`parts` of the target react-tailwind has `.festival { }`, and it takes a selector"), "{said}");
}

/// `.dark, .inverse` is the dark theme and a part that is always dark. `.hero .panel, .footer .panel` is two parts.
#[test]
fn a_block_for_a_list_of_classes() {
    let light = "--background: #ffffff; --foreground: #171717; --border: #dddddd;";
    let night = "--background: #101010; --foreground: #f5f5f5; --border: #333333;";
    let start = |name: &str, dark: &str, more: &str| {
        let app = App::styled(name, &format!("@custom-variant dark (&:is(.dark *));\n:root {{ {light} }}\n{dark} {{ {night} }}\n{more}
@theme inline {{ --color-background: var(--background); --color-foreground: var(--foreground); --color-border: var(--border); }}\n"));
        app.write("src/page.tsx", "export const Page = () => <main className=\"border border-border bg-background text-foreground\">Shop</main>;\n");
        let before = app.read("src/styles.css");
        app.ok(&["init"]);
        assert_eq!(app.differences(&before), Vec::<String>::new(), "{name}");
        let (parts, theme) = (app.json("design/trueline.json")["targets"][0]["parts"].clone(), app.json("design/tokens.resolver.json")["modifiers"]["theme"].clone());
        let modes: Vec<String> = theme["contexts"].as_object().unwrap().keys().cloned().collect();
        let parts: Vec<String> = parts.as_object().into_iter().flatten().map(|(selector, _)| selector.clone()).collect();
        (app, modes, parts)
    };
    for (name, list) in [("list", ".dark, .inverse"), ("list-turned", ".inverse, .dark")] {
        let (app, modes, parts) = start(name, list, "");
        assert_eq!((modes, parts), (vec!["light".to_string(), "dark".into(), "inverse".into()], vec![]), "{name}");
        // A name that only Trueline has follows it there too, on a light page.
        let css = app.read("design/trueline.css");
        let inverse = css.split("\n.inverse").nth(1).and_then(|block| block.split('}').next()).unwrap_or_default();
        assert!(inverse.contains("--background: #101010;") && inverse.contains("--muted-foreground:"), "{css}");
    }
    let (_, modes, parts) = start("list-part", ".dark, .site .footer", "");
    assert_eq!((modes, parts), (vec!["light".to_string(), "dark".into()], vec![".site .footer".to_string()]));

    let (app, modes, parts) = start("list-parts", ".dark", ".hero .panel, .footer .panel { --background: #1e3a8a; --foreground: #ffffff; }");
    assert_eq!((modes, parts), (vec!["light".to_string(), "dark".into()], vec![".hero .panel, .footer .panel".to_string()]));
    let css = app.read("design/trueline.css");
    assert!(css.contains("\n:where(.hero .panel, .footer .panel) {\n"), "{css}");
    let on_dark = css.lines().find(|line| line.contains(".footer .panel:where(")).unwrap_or_default();
    assert!(on_dark.is_empty() || on_dark.contains(".hero .panel:where("), "what is asked of the page counts for both: {css}");
}

/// A package with components names the folders of the apps, because their code has classes from its stylesheet.
#[test]
fn what_another_app_calls_its_colours_is_no_use_of_a_name() {
    let app = App::new("empty", "neighbors");
    let root = app.0.with_extension("repo");
    let _ = fs::remove_dir_all(&root);
    for folder in ["apps", "packages"] {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    copy(&app.0, &root.join("apps/shop"));
    fs::rename(&app.0, root.join("packages/ui")).unwrap();
    let (shop, ui) = (App(root.join("apps/shop")), App(root.join("packages/ui")));
    shop.write("package.json", r#"{ "name": "shop", "dependencies": { "react": "^19.0.0", "@acme/ui": "workspace:*" } }"#);
    shop.write("src/shop.css", ":root { --accent: #0f766e; }\n");
    shop.write("src/page.tsx", "import \"./shop.css\";\nexport const Page = () => <main className=\"bg-muted\">Shop</main>;\n");
    ui.write("package.json", r#"{ "name": "@acme/ui", "dependencies": { "react": "^19.0.0", "@acme/icons": "workspace:*" } }"#);
    ui.write("src/styles.css", "@import \"tailwindcss\";\n@theme { --color-brand: #0f766e; }\n@source \"../../../{apps,packages}/**/*.{ts,tsx}\";\n");
    shop.ok(&["init"]);
    let said = ui.ok(&["init", "--dry-run"]);
    // `bg-muted` in the code of the shop would come to life. The names of its own design would not.
    assert!(said.contains("`bg-muted`") && !said.contains("--accent") && !said.contains(" more"), "{said}");
    // The line for Tailwind is easily wrong. The shop also says itself which stylesheet it uses.
    let css = ui.read("src/styles.css");
    ui.write("src/styles.css", css.split("@source").next().unwrap());
    assert!(!ui.ok(&["init", "--dry-run"]).contains("`bg-muted`"), "nothing leads to the shop");
    fs::create_dir_all(root.join(".git")).unwrap();
    assert!(!ui.ok(&["init", "--dry-run"]).contains("`bg-muted`"), "the shop has another stylesheet");
    shop.write("src/main.ts", "import \"../../../packages/ui/src/styles.css\";\n");
    let said = ui.ok(&["init", "--dry-run"]);
    assert!(said.contains("`bg-muted` (../../apps/shop/src/page.tsx:2)") && !said.contains("--accent"), "{said}");
    fs::remove_dir_all(root.join(".git")).unwrap();
    ui.write("src/styles.css", &css);
    // The stylesheet of a package that this one uses can be in its pages.
    for folder in ["packages/icons", "packages/other"] {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    fs::write(root.join("packages/icons/package.json"), r#"{ "name": "@acme/icons" }"#).unwrap();
    fs::write(root.join("packages/icons/icons.css"), ".icon { color: var(--primary, red); }\n").unwrap();
    fs::write(root.join("packages/other/package.json"), r#"{ "name": "@acme/other" }"#).unwrap();
    fs::write(root.join("packages/other/other.css"), ".other { color: var(--secondary, red); }\n").unwrap();
    let said = ui.ok(&["init", "--dry-run"]);
    assert!(said.contains("--primary") && said.contains("icons.css:1") && !said.contains("other.css"), "{said}");
    fs::remove_dir_all(&root).unwrap();
}
