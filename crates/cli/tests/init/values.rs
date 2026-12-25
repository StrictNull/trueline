//! Values that Tailwind or the project decides, and the theme switch.

use super::App;
use serde_json::Value;

#[test]
fn a_dark_part_keeps_what_the_app_says_there() {
    let app = App::styled("repeat", ":root { --background: #fff; --foreground: #111; --primary: #c2410c; }
.dark { --background: #111; --foreground: #eee; --primary: #c2410c; }\n.guest { --primary: #133a26; }\n");
    app.ok(&["init"]);
    let sheet = app.read("design/trueline.css");
    let rules = |start: &str| sheet.split(start).skip(1).filter_map(|s| s.split('}').next()).collect::<String>();
    let dark = rules("\n.dark {") + &rules("\n:where(.dark) {");
    assert!(dark.contains("--primary: #c2410c"), "a dark part inside .guest would have the colour of the guest otherwise: {dark}");
    assert!(dark.contains("--sidebar-primary: var(--primary)"), "what follows a colour has that of the page around it otherwise: {dark}");
    assert_eq!(app.json("design/tokens/modes/dark.json")["color"]["action"]["primary"]["bg"]["$value"]["hex"], "#c2410c");
}

#[test]
fn the_installed_tailwind_decides_the_default_font() {
    let app = App::styled("font", ":root { --background: #fff; }\n");
    app.write("node_modules/tailwindcss/package.json", "{ \"version\": \"4.1.18\" }");
    app.write("node_modules/tailwindcss/theme.css", "@theme default { --font-sans: ui-sans-serif, system-ui; --radius-md: 0.375rem; }");
    let said = app.ok(&["init"]);
    assert!(!said.contains("not installed"), "{said}");
    assert!(app.read("design/trueline.css").contains("  --font-sans: ui-sans-serif, system-ui;\n"));
}

#[test]
fn the_font_people_see_is_in_the_tokens() {
    let css = |body: &str| format!("@theme inline {{ --font-sans: var(--font-geist-sans); }}\n:root {{ --background: #fff; }}\nbody {{ {body} }}\n");
    let layout = "import { Geist } from \"next/font/google\";\nconst sans = Geist({ variable: \"--font-geist-sans\" });\n";
    let fonts = |name: &str, body: &str, layout: &str| {
        let app = App::styled(name, &css(body));
        app.write("src/layout.tsx", layout);
        let said = app.ok(&["init"]);
        let is_skipped = said.contains("text has Tailwind's own font, because your line with Rubik needs a variable that no file here sets");
        assert_eq!(is_skipped, name == "no-font", "{said}");
        assert!(app.read("src/styles.css").contains("--font-sans: var(--font-geist-sans)"), "the app loads this font itself");
        app.ok(&["check"]);
        let family = app.json("design/tokens/semantic.json")["font"]["family"].clone();
        ["sans", "body", "heading"].map(|n| match &family[n]["$value"] {
            serde_json::Value::Array(list) => list[0].as_str().unwrap().to_string(),
            one => one.as_str().unwrap().to_string(),
        })
    };
    assert_eq!(fonts("next", "font-family: 'Nunito', sans-serif;", layout), ["Geist", "Nunito", "{font.family.body}"]);
    // Nothing sets the variable, so the browser ignores both lines and shows what Tailwind has.
    let broken = "font-family: 'Rubik', var(--font-geist-sans), sans-serif;";
    assert_eq!(fonts("no-font", broken, "export const a = 1;\n"), ["-apple-system", "{font.family.sans}", "{font.family.body}"]);
}

#[test]
fn a_line_that_replaces_a_token_is_found() {
    let app = App::styled("override", ":root { --background: #fff; --primary: #1d4ed8; }\n");
    app.ok(&["init"]);
    app.ok(&["check"]);
    app.write("src/styles.css", &format!("{}\n:root {{ --primary: #b91c1c; }}\n.guest {{ --primary: #0f766e; }}\n", app.read("src/styles.css")));
    let (code, said) = app.run(&["check"]);
    assert!(code == 1 && said.contains("token-override") && said.contains("1 blocking"), "{said}");
}

#[test]
fn colours_in_three_numbers_stay_numbers() {
    let css = "@import \"tailwindcss\";
:root { --background: 0 0% 100%; --foreground: 240 10% 3.9%; --primary: 24.6 95% 53.1%; --ring: var(--primary); --glow: 24, 95%, 53%; }
.dark { --background: 240 10% 3.9%; --foreground: 0 0% 98%; --primary: 24 95% 60% / 0.9; }
@theme inline { --color-background: hsl(var(--background)); --color-primary: hsl(var(--primary)); --color-ring: hsl(var(--ring)); }
.card { color: hsl(var(--primary) / 0.5); box-shadow: 0 0 9px hsla(var(--glow), 0.4); }\n";
    let app = App::new("empty", "triple");
    app.write("src/styles.css", css);
    app.ok(&["init"]);
    assert_eq!(app.differences(css), [""; 0]);
    let ours = app.read("design/trueline.css");
    for line in ["  --primary: 24.6 95% 53.1%;", "  --primary: 24 95% 60% / 0.9;", "  --color-primary: hsl(var(--primary));", "  --ring: var(--primary);"] {
        assert!(ours.contains(line), "missing: {line}\n{ours}");
    }
    assert!(!ours.contains("hsl(hsl("), "{ours}");
    assert!(app.keep().is_empty() && app.read("src/styles.css").contains("--glow: 24, 95%, 53%;"), "commas are another form");
    assert!(app.ok(&["check"]).contains("0 blocking"));

    // Without `hsl()` such a colour is broken. That is for the app to repair, not for init.
    let css = "@import \"tailwindcss\";\n:root { --primary: 24.6 95% 53.1%; }\n@theme inline { --color-primary: var(--primary); }\n";
    let app = App::new("empty", "triple-broken");
    app.write("src/styles.css", css);
    app.ok(&["init"]);
    assert_eq!((app.differences(css), app.keep()), (vec![], vec!["--color-primary".to_string()]));
}

#[test]
fn what_would_change_stays_where_it_is() {
    // Fonts that only a class reads, a size that is no class, a sum, two switches for dark, and one more on a part.
    let css = "@import \"tailwindcss\";
@custom-variant dark (&:is(.dark *));
@theme { --color-muted: #5b5672; --font-sans: \"Sora\", sans-serif; }
@theme inline { --font-display: var(--font-face); --radius-lg: var(--radius); --radius-sm: calc(var(--radius) - 4px); --shadow-frost: 0 1px 2px #0001; }
:root { --font-face: \"Archivo\", serif; --background: #fff; --foreground: #111; --radius: 0.625rem; --radius-full: 99px; --text-quiet: #666; --sum: calc(1px + 2 * 3px); }
.dark, [data-theme=\"dark\"] { --background: #111; --foreground: #eee; --text-quiet: #999; }
@media (min-width: 60rem) { :root { --radius: 1rem; } }
.checkout { --background: #fafafa; }\n";
    let app = App::new("empty", "keep");
    app.write("src/styles.css", css);
    app.write("src/page.tsx", "export const Page = () => <main className=\"dark:p-4 light\"><p className=\"rounded-full bg-muted\">Hi</p></main>;\n");
    let said = app.ok(&["init"]);
    assert_eq!(app.differences(css), [""; 0], "{said}");
    let (own, ours) = (app.read("src/styles.css"), app.read("design/trueline.css"));
    for line in ["--shadow-frost: 0 1px 2px #0001;", "--sum: calc(1px + 2 * 3px);", "--radius: 1rem;", "@custom-variant dark (&:is(.dark *));"] {
        assert!(own.contains(line), "missing: {line}\n{own}");
    }
    for line in ["  --radius-lg: var(--radius);", "  --radius-sm: calc(var(--radius) - 4px);", "  --text-quiet: #999999;", "\n.dark, [data-theme=\"dark\"] {", "\n.checkout {", "@custom-variant ui-dark ("] {
        assert!(ours.contains(line), "missing: {line}\n{ours}");
    }
    assert!(!ours.contains("\n.light {"), "the code has a part with that class, and it does nothing there");
    assert!(app.keep().contains(&"@custom-variant dark".to_string()), "{:?}", app.keep());
    app.ok(&["sync", "--check"]);
    // Our own component asks for the theme of the tokens, and not for what the app calls dark.
    app.ok(&["add", "theme-switch"]);
    let code = app.read("src/components/ui/theme-switch.tsx");
    assert!(code.contains("ui-dark:hidden") && !code.contains(" dark:"), "{code}");
}

/// `--text-quiet` in the theme of Tailwind would be a size, and `--color-text-quiet` is a colour.
#[test]
fn a_colour_with_the_name_of_a_size_keeps_its_class() {
    let css = |theme: &str| format!("@import \"tailwindcss\";\n:root {{ --text-quiet: #666; }}\n.dark {{ --text-quiet: #999; }}\n{theme}");
    let start = |name: &str, theme: &str| {
        let app = App::new("empty", name);
        app.write("src/styles.css", &css(theme));
        app.write("src/page.tsx", "export const Page = () => <p className=\"text-text-quiet\">Hi</p>;\n");
        let said = app.ok(&["init"]);
        assert_eq!(app.differences(&css(theme)), [""; 0], "{said}");
        app
    };
    let app = start("size-name", "@theme inline { --color-text-quiet: var(--text-quiet); }\n");
    let ours = app.read("design/trueline.css");
    assert!(ours.contains("  --color-text-quiet: var(--text-quiet);") && !app.read("src/styles.css").contains("@theme"), "{ours}");
    assert!(app.keep().is_empty() && app.read("AGENTS.md").contains("`bg-text-quiet`"), "{:?}", app.keep());
    app.ok(&["check"]);
    // Without that line there is no such class, and there was none before.
    let app = start("size-name-only", "");
    assert!(!app.read("design/trueline.css").contains("--color-text-quiet") && app.read("DESIGN.md").contains("- `var(--text-quiet)` (#666666"));
    assert!(app.read("design/baseline.json").contains("text-text-quiet"), "and it is known that the code asks for it");
}

#[test]
fn the_theme_switch_sets_the_attribute_of_the_app() {
    for (name, on, attribute) in [
        ("class", ".dark", None), ("attribute", "[data-theme=\"dark\"]", Some("data-theme")), ("mode", "html[data-mode=dark]", Some("data-mode")),
    ] {
        let colors = format!(":root {{ --page: #fff; }}\n{on} {{ --page: #111; }}\nbody {{ background: var(--page); }}\n");
        let app = App::styled(&format!("switch-{name}"), &format!("@theme inline {{ --color-page: var(--page); }}\n{colors}"));
        app.ok(&["init"]);
        app.ok(&["add", "theme-switch"]);
        let code = app.read("src/components/ui/theme-switch.tsx");
        assert_eq!(code.matches("classList").count(), if attribute.is_some() { 0 } else { 5 }, "{on}: {code}");
        let sets = |attribute: &str| [format!("e.setAttribute(\"{attribute}\",d?\"dark\":\"light\")"), format!(".setAttribute(\"{attribute}\", theme);")];
        assert!(attribute.into_iter().flat_map(sets).all(|line| code.contains(&line)), "{on}: {code}");
        assert!(app.ok(&["add", "theme-switch"]).contains("Already here: theme-switch"));
        app.ok(&["check"]);
    }
}

/// Another name would forget what everyone chose.
#[test]
fn the_theme_switch_remembers_the_theme_as_the_app_does() {
    let css = ":root { --page: #fff; }\n.dark { --page: #111; }\n@theme inline { --color-page: var(--page); }\n";
    let start = |name: &str, file: &str, code: &str| {
        let app = App::styled(&format!("key-{name}"), css);
        app.write(file, code);
        app.ok(&["init"]);
        let said = app.ok(&["add", "theme-switch"]);
        let code = app.read("src/components/ui/theme-switch.tsx");
        assert!(app.ok(&["add", "theme-switch"]).contains("Already here: theme-switch"), "{name}");
        let own = |mark: &str| code.split_once(mark).unwrap().1.split('"').next().unwrap().to_string();
        let [key, script] = [own("const KEY = \""), own("localStorage.getItem(\"")];
        assert_eq!(key, script, "{name}");
        (key, said.lines().any(|l| l == format!("theme-switch keeps the choice of a visitor as `{}`, as your own code does.", own("const KEY = \""))))
    };
    for (name, file, code, want) in [
        ("constant", "src/lib/theme.ts", "export const THEME_STORAGE_KEY = 'garden:theme';\n", "garden:theme"),
        ("short", "src/theme.ts", "const KEY = \"garden-theme\";\nexport const read = () => localStorage.getItem(KEY);\n", "garden-theme"),
        ("script", "index.html", "<script>const t = localStorage.getItem('garden_theme');</script>\n", "garden_theme"),
        ("provider", "src/app.tsx", "export const App = () => <ThemeProvider storageKey=\"garden-ui-theme\"><main /></ThemeProvider>;\n", "garden-ui-theme"),
        ("inline", "src/root.tsx", "const script = `(()=>{localStorage.getItem(\"garden.theme\")})()`;\nexport const Root = () => <script>{script}</script>;\n", "garden.theme"),
        ("typed", "src/theme.ts", "const STORAGE_KEY: string = \"gardenTheme\";\nconst saved = localStorage.getItem(STORAGE_KEY);\nexport const isDark = saved === \"dark\";\n", "gardenTheme"),
        ("lines", "src/theme.ts", "// localStorage.setItem(\"old-theme\", mode);\nexport const keep = (mode: string) =>\n  window.localStorage.setItem(\n    \"new-theme\",\n    mode,\n  );\n", "new-theme"),
        ("bracket", "src/theme.ts", "export const mode = localStorage[\"garden-theme-mode\"];\n", "garden-theme-mode"),
        ("beside", "src/theme.ts", "const KEY = \"garden-theme\";\nlocalStorage.setItem(KEY, mode);\nlocalStorage.setItem(\"open\", \"1\");\nlocalStorage.setItem(\"cart\", JSON.stringify([]));\n", "garden-theme"),
    ] {
        assert_eq!(start(name, file, code), (want.to_string(), true), "{name}");
    }
    for (name, file, code) in [
        ("none", "src/app.tsx", "export const App = () => <main />;\n"), ("same", "src/theme.ts", "localStorage.setItem(\"theme\", \"dark\");\n"),
        ("other", "src/cart.ts", "localStorage.getItem(\"garden-cart\");\nexport const title = \"garden-theme\";\n"), ("query", "src/api.ts", "export const QUERY_KEY = \"garden-theme\";\n"), ("test", "src/theme.test.ts", "localStorage.getItem(\"test-theme\");\n"),
        // The switch would write `dark` over these, and the code of the app could not read that.
        ("banner", "src/banner.tsx", "localStorage.setItem(\"theme-banner-closed\", \"1\");\n"), ("columns", "src/table.tsx", "export const T = () => <Table storageKey=\"table-theme-columns\" />;\n"),
        ("json", "src/theme.ts", "const raw = localStorage.getItem(\"garden-theme\");\nexport const theme = raw ? JSON.parse(raw) : {};\n"),
        ("json-set", "src/theme.ts", "const KEY = \"garden-theme\";\nlocalStorage.setItem(KEY, JSON.stringify({ mode }));\n"),
        ("hook", "src/theme.ts", "export const useGarden = () => useLocalStorage<Mode>(\"garden-theme\", \"dark\");\nexport const KEY = \"garden-theme\";\n"),
        ("answer", "src/theme.ts", "export const isDark = localStorage.getItem(\"garden-theme\") === \"true\";\n"), ("dark", "src/theme.ts", "localStorage.setItem(\"dark-theme\", value);\n"),
    ] {
        assert_eq!(start(name, file, code), ("theme".to_string(), false), "{name}");
    }
    // Under the usual name as well, so the switch takes another one.
    for (name, code) in [
        ("hook", "export const useMode = () => useLocalStorage(\"theme\", \"dark\");\n"),
        ("store", "export const useMode = create(persist((set) => ({ mode: \"dark\", set }), {\n  name: \"theme\",\n}));\n"),
    ] {
        let app = App::styled(&format!("key-taken-{name}"), css);
        app.write("src/theme.ts", code);
        app.ok(&["init"]);
        let said = app.ok(&["add", "theme-switch"]);
        assert!(said.contains("\ntheme-switch keeps the choice of a visitor as `ui-theme`, because your code has something else under `theme`.\n"), "{name}: {said}");
        assert!(app.read("src/components/ui/theme-switch.tsx").contains("localStorage.getItem(\"ui-theme\")"), "{name}");
        assert!(app.ok(&["add", "theme-switch"]).contains("Already here: theme-switch"), "{name}");
        app.ok(&["sync", "--check"]);
    }
}

/// An app with one theme gets a dark one with what `sync` says, word for word.
#[test]
fn a_first_dark_theme_is_a_file_and_two_lines() {
    let app = App::styled("first-dark", ":root { --page: #fff; --ink: #111; }\nbody { background: var(--page); color: var(--ink); }\n");
    app.ok(&["init"]);
    let said = app.ok(&["add", "theme-switch"]);
    assert!(said.contains("The colours of a dark one go in design/tokens/modes/dark.json, and `trueline sync` says how to turn it on."), "{said}");
    app.write("design/tokens/modes/dark.json", "{ \"color\": { \"$type\": \"color\", \"surface\": { \"page\": { \"$value\": \"{primitive.neutral.950}\" } } } }");
    app.write("design/tokens/old/extra.json", "{}");
    let said = app.ok(&["sync"]);
    assert_eq!(said, app.ok(&["sync", "--check"]));
    let why = "does nothing, because design/tokens.resolver.json does not name it.";
    assert!(said.contains(&format!("design/tokens/old/extra.json {why} Name it in a set under `sets` there, and that set in `resolutionOrder`, or delete it.\n")), "{said}");
    let line = said.lines().find(|l| l.starts_with(&format!("design/tokens/modes/dark.json {why} Add `"))).unwrap_or_else(|| panic!("{said}"));
    let parts: Vec<&str> = line.split('`').collect();
    let (theme, order): (Value, Value) = (serde_json::from_str(&format!("{{ {} }}", parts[1])).unwrap(), serde_json::from_str(parts[5]).unwrap());
    let mut doc = app.json("design/tokens.resolver.json");
    doc["modifiers"]["theme"] = theme["theme"].clone();
    doc["resolutionOrder"].as_array_mut().unwrap().insert(2, order);
    app.write("design/tokens.resolver.json", &doc.to_string());
    let said = app.ok(&["sync"]);
    assert!(!said.contains("dark.json does nothing"), "{said}");
    assert!(app.styles().contains("\n.dark {") && app.ok(&["check"]).contains("dark"), "{}", app.styles());
    app.ok(&["sync", "--check"]);
}
