//! What stays in the config.

use super::{App, COLORS, CONFIG, CSS, LINE, PRESET, classes, colored, themed, values};
use std::collections::BTreeSet;
use trueline_check::config::{Config, theme};
use trueline_export::tailwind3::names;
use trueline_tokens::names::namespace;

#[test]
fn a_name_that_something_else_can_give_too_stays() {
    let same = |config: String| (config.clone(), config);
    // `shared` can have a `muted` as well, so the group stays without what is in it.
    let group = COLORS.replace(" DEFAULT: \"hsl(var(--muted))\", foreground: \"hsl(var(--muted-foreground))\"", "");
    let of_plugins = |list: &str| format!("  plugins: [{list}],\n");
    let around = colored("", COLORS, "").replace("= {\n  dark", "= withUI({\n  dark").replace("\n};", "\n});");
    for (i, ((before, after), why)) in [
        ((colored("        ...shared,\n", COLORS, ""), colored("        ...shared,\n", &group, "")), "Code in front can give the same name"),
        ((colored("        [name]: 1,\n", COLORS, ""), colored("        [name]: 1,\n", &group, "")), "Code in front can give the same name"),
        (same(colored("", COLORS, &of_plugins("require(\"@acme/ui\")"))), "`@acme/ui` can give the same name"),
        (same(colored("", COLORS, &of_plugins("ui({ theme })"))), "`ui` can give the same name"),
        (same(colored("", COLORS, &of_plugins("require(\"tailwindcss/plugin\")(() => {}, { theme })"))), "`tailwindcss/plugin` can give the same name"),
        (same(around), "`withUI` can give the same name"),
    ]
    .into_iter()
    .enumerate()
    {
        let app = App::with(&format!("covers-{i}"), CONFIG, &before, "bg-brand text-background bg-muted");
        let said = app.ok(&["init"]);
        assert!(said.contains(why), "{before}\n{said}");
        assert_eq!(app.read(CONFIG).replace(LINE, ""), after);
        // It is no token, because a new value of that would show nowhere.
        assert!(!app.read(CSS).contains("--color-brand:"), "{before}");
        app.ok(&["sync", "--check"]);
    }

    // `shared` can have `colors`, and these are there instead of those.
    let spread = colored("", COLORS, "").replace("      colors", "      ...shared,\n      colors");
    // Plugins without names of their own.
    let known = "require(\"tailwindcss-animate\"), require(\"@tailwindcss/typography\")({}), ({ addBase }) => addBase({}), plugin(() => {}), mine";
    let known = colored("", COLORS, &of_plugins(known)).replace("module", "const plugin = require(\"tailwindcss/plugin\");\nfunction mine() {}\nmodule");
    let theme = &known[known.find("  theme").unwrap()..known.find("  plugins").unwrap()];
    for (i, (before, after)) in [(spread.clone(), spread.replace(COLORS, "")), (known.clone(), known.replace(theme, ""))].into_iter().enumerate() {
        let app = App::with(&format!("covers-nothing-{i}"), CONFIG, &before, "bg-brand");
        assert!(!app.ok(&["init"]).contains("stay"), "{before}");
        assert_eq!(app.read(CONFIG).replace(LINE, ""), after);
        assert!(app.read(CSS).contains("--color-brand:"), "{before}");
    }
}

#[test]
fn a_value_that_code_needs_as_it_is_stays() {
    let own = "        gray: { 500: \"#6b7a80\", 600: \"#4b5a63\" },\n        blue: { 500: \"#3b83f6\", 600: \"#2563ec\" },\n        ink: \"#1c1917\",\n";
    let app = |name: &str, more: &str| {
        let sizes = "      maxWidth: { page: \"900px\", text: \"600px\" },\n      spacing: { aisle: \"24px\" },\n";
        App::with(name, CONFIG, &colored("", own, more).replace("    extend: {\n", &format!("    extend: {{\n{sizes}")), "bg-ink max-w-page")
    };
    for (i, (more, file, text, stays)) in [
        ("", "", "", "colors.blue.500. Tailwind needs the value itself"),
        ("  plugins: [require(\"@tailwindcss/forms\")],\n", "", "", "colors.gray.500, colors.blue.600. @tailwindcss/forms needs the value itself"),
        ("  plugins: [({ theme }) => theme(\"colors.gray\")[500]],\n", "", "", "colors.gray.500, colors.gray.600. Code in tailwind.config.js needs the value itself"),
        ("  plugins: [({ theme }) => theme(`colors.${name}`)],\n", "", "", "colors.gray.600, colors.blue.600, colors.ink. Code in tailwind.config.js needs the value itself"),
        ("  plugins: [(api) => api.theme(\"padding.aisle\")],\n", "", "", "spacing.aisle. Code in tailwind.config.js needs"),
        ("", "glow.js", "module.exports = ({ theme }) => theme(\"textColor.ink\");", "colors.ink. Code in glow.js needs the value itself"),
        ("", "src/wide.css", "@media (min-width: theme('maxWidth.page')) { a { max-width: theme('maxWidth.text') } }", "maxWidth.page. Code in src/wide.css needs the value itself"),
    ]
    .into_iter()
    .enumerate()
    {
        let app = app(&format!("needed-{i}"), more);
        if !file.is_empty() {
            app.write(file, text);
        }
        let said = app.ok(&["init"]);
        assert!(said.contains(stays), "{more}{text}\n{said}");
        let config = app.read(CONFIG);
        for name in stays.split(". ").next().unwrap().split(", ").filter(|n| n.contains('.')) {
            let variable = name.replace('.', "-").replace("colors-", "--color-").replace("maxWidth-", "--container-").replace("spacing-", "--spacing-");
            assert!(config.contains(&format!("{}: \"", name.rsplit('.').next().unwrap())), "{name}\n{config}");
            assert!(!app.read(CSS).contains(&format!("{variable}:")), "{name} is a token");
        }
        app.ok(&["sync", "--check"]);
    }
    // The class of `background` has the text that it had, so a plugin that reads every colour gets the same.
    let every = colored("", COLORS, "  plugins: [({ theme }) => theme(\"colors\")],\n");
    let app = App::with("needed-all", CONFIG, &every, "bg-background");
    assert!(app.ok(&["init"]).contains("1 name stays in tailwind.config.js: colors.brand. "));
}

#[test]
fn an_app_keeps_its_look_when_all_of_it_stays_in_the_config() {
    let made = themed("    extend: { colors: palette() },\n");
    let spread = colored("        ...shared,\n", "        brand: \"#f97316\",\n", "");
    let plugin = themed("    extend: {},\n").replace("\n};", "\n  plugins: [require(\"@acme/ui\")],\n};");
    for (i, config) in [made, spread, plugin].iter().enumerate() {
        let app = App::with(&format!("look-{i}"), CONFIG, config, "bg-brand");
        app.write(CSS, "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n");
        assert!(!app.ok(&["init"]).contains("no colours of its own"), "{config}");
        assert!(!app.read(CSS).contains("body {"), "{}", app.read(CSS));
        assert_eq!(app.read(CONFIG).replace(LINE, ""), *config);
    }
}

#[test]
fn colours_that_are_whole_stay_whole() {
    let theme = "    colors: { background: \"var(--background)\", primary: \"var(--primary)\", white: \"#fff\" },\n    extend: {},\n";
    let app = App::with("whole", CONFIG, &themed(theme), "bg-background text-primary");
    let colors = ":root { --background: oklch(1 0 0); --primary: #f97316; }\n.dark { --background: oklch(0.145 0 0); }\n";
    app.write(CSS, &format!("@tailwind base;\n@tailwind utilities;\n{colors}"));
    app.ok(&["init"]);
    // Without this group, Tailwind's own colours would come back.
    assert_eq!(app.read(CONFIG), themed("    colors: { white: \"#fff\" },\n    extend: {},\n").replace("  darkMode", &format!("{LINE}  darkMode")));
    for (name, want) in [("background", "var(--background)"), ("primary.DEFAULT", "var(--primary)"), ("destructive.DEFAULT", "var(--destructive)")] {
        assert_eq!(app.class("colors", name).as_deref(), Some(want), "{name}");
    }
    let css = app.read(CSS);
    // There is no `@layer` around the variables, because there was none.
    assert!(css.starts_with("@tailwind base;\n@tailwind utilities;\n/* trueline:start */\n"), "{css}");
    assert!(css.contains("\n  --background: oklch(1 0 0);\n") && css.contains("\n  --primary: #f97316;\n"), "{css}");
    let words = app.read("AGENTS.md");
    assert!(words.contains("a colour is `var(--primary)`") && !words.contains("hsl("), "{words}");
}

#[test]
fn a_colour_with_an_opacity_of_its_own_goes_on_without_another_one() {
    // Tailwind has no `--tw-bg-opacity` in the class of such a colour, so `bg-opacity-50` does nothing to it.
    let colors = "        sea: \"rgb(14 165 233 / 100%)\",\n        old: \"hsla(24, 95%, 53%, 1)\",\n        leaf: \"#22c55eff\",\n        sun: \"#facc15\",\n";
    let app = App::with("opacity", CONFIG, &colored("", colors, ""), "bg-sea bg-old bg-leaf bg-sun bg-opacity-50");
    assert!(app.ok(&["init"]).contains("4 names from tailwind.config.js"));
    for name in ["sea", "old", "leaf"] {
        assert_eq!(app.class("colors", name), Some(format!("hsl(var(--color-{name}))")));
    }
    assert_eq!(app.class("colors", "sun").as_deref(), Some("hsl(var(--color-sun) / <alpha-value>)"));
}

#[test]
fn a_class_that_the_config_decides_belongs_to_no_token() {
    let brand = "        brand: \"#f97316\",\n";
    let own = |colors: &str| format!("const colors = require(\"tailwindcss/colors\");\n{}", colored("", colors, ""));
    // The config, words that would be wrong, and some that are right.
    for (i, (config, wrong, right)) in [
        // A text or a function in the place of a group leaves nothing of that group.
        (colored("", "        accent: \"#f9731680\",\n", ""), &["text-accent-foreground", "bg-accent-pressed"][..], &["text-ui-accent-foreground", "bg-primary-hover"][..]),
        (colored("", "        primary: withOpacity(\"--primary\"),\n", ""), &["bg-primary", "bg-primary-hover"], &["bg-ui-primary", "bg-ui-primary-hover", "bg-secondary"]),
        // Nobody knows the names in these without running them.
        (colored("        ...shared,\n", brand, ""), &["bg-primary", "bg-success"], &["bg-ui-primary", "bg-ui-success"]),
        (themed("    extend: { colors: palette() },\n"), &["bg-primary", "bg-success"], &["bg-ui-primary", "bg-ui-success"]),
        (colored("", brand, "  plugins: [require(\"@acme/ui\")],\n"), &["bg-primary", "bg-success"], &["bg-ui-primary", "bg-ui-success", "rounded-full"]),
        // Tailwind has this corner itself, and not in an app that has its own list of them.
        (themed("    borderRadius: { none: \"0\", lg: \"0.75rem\" },\n"), &["rounded-full"], &["rounded-ui-full", "rounded-lg", "bg-primary"]),
        // What Tailwind has itself is known.
        (own("        ...colors,\n        brand: \"#f97316\",\n"), &["bg-ui-primary"], &["bg-primary", "bg-success", "bg-brand"]),
    ]
    .into_iter()
    .enumerate()
    {
        let app = App::with(&format!("decides-{i}"), CONFIG, &config, "p-4");
        app.write(CSS, "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n");
        let said = app.ok(&["init"]);
        let words = classes(&app.read("AGENTS.md"));
        for class in wrong {
            assert!(!words.contains(*class), "{class} in {config}");
        }
        for class in right {
            assert!(words.contains(*class), "{class} in {config}");
        }
        // Every word in the table is a class that Tailwind makes.
        let [own, preset] = [CONFIG, PRESET].map(|file| Config::read(&app.read(file)).unwrap());
        let theme = names(&theme(&[&own, &preset]));
        let known: BTreeSet<&str> = theme.iter().filter_map(|n| namespace(&n.variable)).map(|(_, name)| name).collect();
        for class in words.iter().filter(|c| !c.starts_with("transition-")) {
            let name = class.trim_start_matches("max-").trim_start_matches("min-").split_once('-').unwrap().1;
            assert!(known.contains(name), "{class} in {config}");
        }
        assert_eq!(said.contains("for tailwind.config.js and its plugins to decide"), right[0].contains("-ui-") || right[1].contains("-ui-"), "{said}");
        app.ok(&["sync", "--check"]);
    }

    // Code that uses a class of the plugin is no code with a class that means nothing.
    let app = App::with("decides-in-code", CONFIG, &colored("", brand, "  plugins: [require(\"@acme/ui\")],\n"), "bg-primary");
    let said = app.ok(&["init"]);
    assert!(said.contains("its plugins to decide") && !said.contains("does not set"), "{said}");
    assert!(classes(&app.read("AGENTS.md")).contains("bg-ui-primary"));
}

#[test]
fn names_that_are_in_use_go_around() {
    const CART: &str = "src/components/cart.tsx";
    // The file, what is changed in it, the name that the app has for something else, and the one that the token gets.
    for (i, (file, from, to, old, new)) in [
        // A variable that nothing sets, in the config and in code.
        (CONFIG, "\"hsl(var(--border))\"", "\"hsl(var(--link))\"", "--link", "--ui-link"),
        (CART, "font-code", "font-code w-[var(--spacing-gutter)]", "--spacing-gutter", "--spacing-ui-gutter"),
        // A font that code sets, and that no class has.
        ("src/theme.ts", "export", "const inter = Inter({ variable: \"--font-serif\" });\nexport", "--font-serif", "--font-ui-serif"),
        // A class that does nothing.
        (CART, "font-code", "font-code bg-popover", "--popover", "--ui-popover"),
        (CART, "font-code", "font-code rounded-card", "--radius-card", "--radius-ui-card"),
    ]
    .into_iter()
    .enumerate()
    {
        let app = App::new(&format!("around-{i}"));
        app.edit(file, from, to);
        let css = app.read(CSS);
        let said = app.ok(&["init"]);
        let after = app.read(CSS);
        assert_eq!(values(&css, &css), values(&after, &css), "{to}");
        assert!(!after.contains(&format!("  {old}:")) && after.contains(&format!("  {new}:")), "{to}: {after}");
        assert!(said.contains("Your code uses names that your theme does not set"), "{said}");
        app.ok(&["sync", "--check"]);
    }
}

#[test]
fn what_code_reads_out_of_the_config_stays_there() {
    let app = App::new("reader");
    app.edit("src/theme.ts", "export", "import config from \"../tailwind.config.js\";\nexport const brand = config.theme.extend.colors.brand;\nexport");
    app.edit(CONFIG, "export default {", "module.exports = {");
    let config = app.read(CONFIG);
    let said = app.ok(&["init"]);
    assert_eq!(app.read(CONFIG), config.replace("module.exports = {\n", &format!("module.exports = {{\n{LINE}")));
    assert!(said.contains("stay in tailwind.config.js: ") && said.contains("src/theme.ts reads them there."), "{said}");
    app.ok(&["sync", "--check"]);
}
