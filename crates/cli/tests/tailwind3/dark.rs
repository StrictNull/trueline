//! Dark themes, and apps without a theme.

use super::{App, CONFIG, CSS, LINE, PRESET, values};
use serde_json::{Value, json};
use std::fs;

#[test]
fn an_app_that_starts_dark() {
    let app = App::new("starts-dark");
    let css = app.read(CSS);
    let (start, dark) = (css.find("  :root {").unwrap(), css.find("  .dark {").unwrap());
    let end = dark + css[dark..].find("  }\n").unwrap() + 4;
    // Dark is what the page has, and light goes on top.
    let (light, night) = (&css[start..dark], &css[dark..end]);
    let page = light.replace("  }\n", "") + night.split_once('\n').unwrap().1;
    app.write(CSS, &format!("{}{page}\n{}{}", &css[..start], light.replace(":root", ".light"), &css[end..]));
    app.write("src/theme.ts", "export const setTheme = (name: string) => document.documentElement.classList.toggle(\"light\", name === \"light\");\n");
    app.ok(&["init"]);
}

/// Tailwind leaves out a rule in a layer when nothing mentions its class. The tokens would bring it back where the same theme
/// has another selector.
#[test]
fn a_theme_can_be_there_because_of_the_safelist() {
    for (i, (list, works)) in [
        ("", false), ("[\"theme-party\"]", true), ("[{ pattern: /bg-muted/ }, \"theme-party\"]", true), ("[\"flex theme-party\"]", true), ("kept", true),
        // A pattern is for the classes that Tailwind makes itself.
        ("[{ pattern: /theme-party/ }]", false),
    ].into_iter().enumerate() {
        let list = if list.is_empty() { String::new() } else { format!("safelist: {list}, ") };
        let app = App::new(&format!("safelist-{i}"));
        app.edit(CSS, "  .dark {", "  .theme-party {\n    --primary: 330 81% 60%;\n  }\n\n  .dark {");
        app.write(CSS, &(app.read(CSS) + "\n[data-theme=\"party\"] {\n  --primary: 330 81% 60%;\n}\n"));
        app.edit(CONFIG, "content: [", &format!("{list}content: ["));
        app.write(CONFIG, &format!("const kept = [\"theme-party\"];\n{}", app.read(CONFIG)));
        let (code, said) = app.run(&["init"]);
        let is_left_out = said.contains("Tailwind leaves `.theme-party` out of the CSS today") && said.contains("Add the class to `safelist` in tailwind.config.js");
        assert_eq!((code == 0, is_left_out, app.has("design")), (works, !works, works), "{list}: {said}");
    }
}

#[test]
fn a_dark_that_follows_something_else_stays() {
    let app = App::new("dark");
    app.edit(CONFIG, "  darkMode: [\"class\"],\n", "");
    app.ok(&["init"]);
    // The dark colours follow a class here, and `dark:` the system. Both go on doing that.
    let settings: Value = serde_json::from_str(&app.read("design/trueline.json")).unwrap();
    assert_eq!(settings["targets"][0]["keep"], json!(["darkMode"]));
    assert!(!app.read(PRESET).contains("darkMode") && !app.read(CONFIG).contains("darkMode"));
    app.ok(&["sync", "--check"]);

    // A section with dark colours is no switch for `dark:`, whatever its class is.
    let config = "module.exports = { content: ['./src/**/*.tsx'], theme: { extend: { colors: { paper: 'var(--paper)', ink: 'var(--ink)' } } } };\n";
    let app = App::with("dark-section", CONFIG, config, "");
    app.write(CSS, "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n:root { --paper: #ffffff; --ink: #1c1917; }
.hero { --paper: #0c0a09; --ink: #fafaf9; }\nbody { background: var(--paper); color: var(--ink); }\n");
    app.write("src/page.tsx", "export const Page = () => <section className=\"hero\"><p className=\"bg-paper text-ink dark:text-red-500\">Shop</p></section>;\n");
    app.ok(&["init"]);
    assert!(!app.read(PRESET).contains("darkMode"), "{}", app.read(PRESET));
    let settings: Value = serde_json::from_str(&app.read("design/trueline.json")).unwrap();
    assert_eq!(settings["targets"][0]["keep"], json!(["darkMode"]));
    app.ok(&["sync", "--check"]);
}

#[test]
fn classes_for_the_dark_theme_give_it_tokens() {
    let card = "<div className=\"rounded-lg border border-line bg-white p-6 dark:bg-coal\"><p className=\"text-ash dark:text-haze\">Open</p></div>";
    let page = format!("export const Page = () => <main className=\"min-h-screen bg-paper text-ink dark:bg-black dark:text-white\">
{}<button className=\"rounded-lg bg-fern px-4 py-2 text-sm text-white dark:bg-foam dark:text-ink\">Save</button></main>;\n", card.repeat(5));
    let css = "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n\n@layer base {\n  :root {\n    --line: 220 13% 91%;\n  }\n}\n";
    let colors = "paper: '#fafaf9', ink: '#1c1917', coal: '#18181b', ash: '#6b6b70', haze: '#a1a1aa', fern: '#0f766e', foam: '#5eead4', line: 'hsl(var(--line))'";
    for (name, dark, switch) in [
        ("system", "", "@media (prefers-color-scheme: dark) {"), ("class", "darkMode: 'class', ", ".dark {"),
        ("mode", "darkMode: ['selector', '[data-mode=\"dark\"]'], ", "[data-mode=\"dark\"] {"),
    ] {
        let config = format!("module.exports = {{ {dark}content: ['./src/**/*.tsx'], theme: {{ extend: {{ colors: {{ {colors} }} }} }} }};\n");
        let app = App::with(&format!("dark-{name}"), CONFIG, &config, "");
        app.write("src/page.tsx", &page);
        // In the layer Tailwind would leave a block for `.dark` out, because no file has that word on its own.
        fs::remove_file(app.0.join("src/theme.ts")).unwrap();
        app.write(CSS, css);
        let said = app.ok(&["init"]);
        assert!(said.contains("the main button is --color-fern (used once)") && said.contains("buttons are 36px high"), "{said}");
        assert!(said.contains("in dark the main button is --color-foam, the page is --color-black"), "{said}");
        let css = app.read(CSS);
        assert!(css.lines().any(|l| l.trim() == switch), "the tokens turn dark when the classes do: {css}");
        assert_eq!(css.contains("@layer base"), name != "class", "{css}");
        let all = values(&css, "a { --primary: 1; --color-fern: 1; --color-foam: 1 }");
        let value = |mode: &str, name: &str| &all[&(mode.to_string(), name.to_string())];
        assert_eq!((value("light", "--primary"), value("dark", "--primary")), (value("light", "--color-fern"), value("light", "--color-foam")));
        assert!(app.ok(&["check"]).contains("0 blocking"));
    }
    // Only running the config tells, so nothing is said about dark.
    let app = App::with("dark-code", CONFIG, &format!("module.exports = {{ darkMode: process.env.DARK, content: ['./src/**/*.tsx'], theme: {{ extend: {{ colors: {{ {colors} }} }} }} }};\n"), "");
    app.write("src/page.tsx", &page);
    app.write(CSS, css);
    let said = app.ok(&["init"]);
    assert!(said.contains("the main button is --color-fern") && !said.contains("dark"), "{said}");
}

#[test]
fn an_app_without_a_theme_gets_everything() {
    let config = "module.exports = {\n  content: [\"./src/**/*.tsx\"],\n  theme: {\n    extend: {},\n  },\n  plugins: [],\n};\n";
    let app = App::with("plain", CONFIG, config, "flex p-4 dark:hidden");
    app.write(CSS, "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n");
    let said = app.ok(&["init"]);
    assert!(!said.contains("moved to design/tokens"), "{said}");
    assert_eq!(app.read(CONFIG), config.replace("  content", &format!("{LINE}  content")));
    let css = app.read(CSS);
    assert!(css.starts_with("@tailwind base;\n@tailwind components;\n@tailwind utilities;\n\n/* trueline:start */\n"), "{css}");
    assert!(css.contains("@apply bg-background text-foreground text-body-md;") && css.contains("  --background: 0 0% 100%;\n"), "{css}");
    // The page uses `dark:`, which follows the system here, so the dark colours do too.
    assert!(app.read(PRESET).contains("  darkMode: \"media\",\n") && css.contains("@media (prefers-color-scheme: dark) {\n  :root {\n"), "{css}");
    app.ok(&["sync", "--check"]);
    assert!(app.ok(&["check"]).contains("0 blocking"));
}
