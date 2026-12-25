//! What a person is told to look at.

use super::App;
use std::fs;

#[test]
fn the_look_of_tests_is_not_that_of_the_app() {
    let button = |color: &str, corner: &str| format!("<button className=\"{corner} bg-{color}-600 px-4 py-2 text-white\">Save</button>");
    for folder in ["tests", "e2e", "src/tests", "src/cart/tests", "src/__tests__"] {
        let app = App::new("empty", &format!("look-{}", folder.replace('/', "-")));
        app.write("src/app.tsx", &format!("export const App = () => <main className=\"min-h-screen bg-white text-black\">{}</main>;\n", button("indigo", "rounded-md")));
        app.write(&format!("{folder}/cart.tsx"), &format!("export const Cart = () => <>{}</>;\n", button("fuchsia", "rounded-full").repeat(3)));
        let said = app.ok(&["init"]);
        assert!(said.contains("the main button is --color-indigo-600") && !said.contains("fuchsia"), "{folder}: {said}");
    }
}

#[test]
fn own_instructions_that_say_something_else_are_named() {
    let app = App::new("shop", "instructions");
    let readme = "# Shop\n\nBuilt with shadcn, and with additional pages.\n\n    npx shadcn@latest add button\n\nWe added shadcn in 2023. Start in src/styles.css.\n";
    app.write("README.md", readme);
    let said = app.ok(&["init"]);
    assert!(said.contains("Your own instructions also say something about colours or components: README.md:5. See if"), "{said}");
}

#[test]
fn lines_that_say_where_the_theme_is_are_named() {
    let readme = "# Garden\n\nColours are in `src/styles.css`.\n`--moss` is in styles.css.\nStart in src/styles.css.\nThe file src/print.css has a colour too.\n\nThe shop repeats the palette\nin `src/styles.css`.\n";
    let code = "// Keep in step with --moss in styles.css.\nexport const a = 1;\n/**\n * The colours in src/styles.css, for charts.\n */\nexport const b = 2;
// The spinner turns in styles.css.\n// The page has `.garden-theme` in styles.css for this.\nexport const c = 'the colours in src/styles.css';\n// The theme is in src/styles.css.\nexport const d = 4; // the colours come from styles.css\n";
    let start = |app: App| {
        app.write("README.md", readme);
        app.write("CONTRIBUTING.md", "# How to help\n\nNew colours go into src/styles.css.\nRun the tests first.\n");
        app.write("src/chart.ts", code);
        let said = app.ok(&["init"]);
        let line = |start: &str| said.lines().find(|l| l.starts_with(start)).unwrap_or_default().to_string();
        [line("Your own instructions"), line(COMMENTS)]
    };
    let [instructions, comments] = start(App::styled("speaks", ":root { --moss: #0f766e; }\n.spin { animation: spin 1s }\n"));
    assert!(instructions.contains(": README.md:3, README.md:4, README.md:9, CONTRIBUTING.md:3. See if they still fit."), "{instructions}");
    assert_eq!(comments, format!("{COMMENTS}src/chart.ts:1, src/chart.ts:4, src/chart.ts:10, src/chart.ts:11. See if they still fit."));
    // Nothing moved out of this one, and with Tailwind 3 the variables are still in the stylesheet.
    let [_, comments] = start(App::styled("speaks-new", ".spin { animation: spin 1s }\n"));
    assert_eq!(comments, "");
    let app = App::new("tailwind3", "speaks-3");
    let sheet = "src/index.css";
    assert!(app.has(sheet));
    app.write("src/chart.ts", "// The colours in src/index.css, for charts.\nexport const a = 1;\n");
    let said = app.ok(&["init"]);
    assert!(said.contains("moved to design/tokens") && !said.contains(COMMENTS), "{said}");
}

const COMMENTS: &str = "The theme is in design/tokens now, and some of your comments say that it is somewhere else: ";

/// The stylesheets that `init` changes can say it as well, and a comment beside a variable comes along to its token.
#[test]
fn comments_in_the_stylesheets_that_no_longer_fit_are_named() {
    let app = App::new("empty", "comments");
    let package = "node_modules/@garden/tokens";
    app.write(&format!("{package}/package.json"), "{ \"name\": \"@garden/tokens\", \"version\": \"1.0.0\" }");
    app.write(&format!("{package}/tokens.css"), ":root {\n  --moss: #0f766e;\n}\n");
    let head = "/*\n * The tokens are in @garden/tokens, and the @theme below gives them names.\n */\n@import \"tailwindcss\";\n";
    let rest = "\n/* Links are quiet. */\na { color: inherit; }\n";
    let said = |css: &str| {
        app.write("src/styles.css", css);
        let said = app.ok(&["init", "--dry-run"]);
        said.lines().find_map(|l| Some(l.strip_prefix(COMMENTS)?.split(". See").next()?.to_string())).unwrap_or_default()
    };
    let theme = "\n@theme {\n  --color-moss: #0f766e;\n}\n";
    assert_eq!(said(&format!("{head}{theme}{rest}")), "src/styles.css:1", "that block is gone");
    // What stays in it is still below.
    assert_eq!(said(&format!("{head}{theme}@theme {{ --animate-sway: sway 1s; }}\n@keyframes sway {{ to {{ rotate: 1deg }} }}\n{rest}")), "");
    assert_eq!(said(&format!("@import \"tailwindcss\";\n{theme}{rest}")), "");
    // The colours of a block go, and what stands above it stays with the rest.
    let block = |words: &str| format!("@import \"tailwindcss\";\n\n/* {words} */\n@theme {{\n  --color-moss: #0f766e;\n  --animate-sway: sway 1s;\n}}\n@keyframes sway {{ to {{ rotate: 1deg }} }}\n");
    assert_eq!(["The palette of our mobile app.", "What moves in the garden."].map(|words| said(&block(words))), ["src/styles.css:3", ""]);
}

/// The line of the app stays, because no token has a font that nothing here sets. A new value of the token would not reach the page.
#[test]
fn a_font_that_stays_in_the_stylesheet_is_named() {
    let app = App::styled("font-outside", "@theme inline { --font-mono: var(--font-garden-mono); --font-serif: \"Lora\", serif; }\n");
    app.ok(&["init"]);
    let fonts = &app.json("design/tokens/semantic.json")["font"]["family"];
    assert_eq!(fonts["mono"]["$description"], "The stylesheet of the app sets `--font-mono` itself, to `var(--font-garden-mono)`. The class has that font, so change it there.");
    assert!(fonts["serif"]["$description"].is_null() && app.read("DESIGN.md").contains("- `font-mono` (ui-monospace): The stylesheet of the app sets"), "{fonts}");
    let css = app.read("design/trueline.css");
    assert!(css.contains("font-family: var(--text-code-md--font-family, ui-monospace, ") && css.contains("font-family: var(--text-body-md--font-family);"), "{css}");
}

/// A package can be called `ui`, and that is also a part of `build` and of the path of an import.
#[cfg(unix)]
#[test]
fn a_package_is_only_named_where_a_comment_says_that_the_theme_is_there() {
    for (at, name, link) in [("word", "ui", "../packages/ui"), ("scope", "@garden/ui", "../../packages/ui")] {
        let app = App::new("empty", &format!("package-{at}"));
        app.write("packages/ui/package.json", &format!("{{ \"name\": \"{name}\" }}"));
        app.write("packages/ui/tokens.css", ":root {\n  --moss: #0f766e;\n}\n");
        let package = app.0.join("node_modules").join(name);
        fs::create_dir_all(package.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(link, package).unwrap();
        app.write("src/styles.css", &format!("@import \"tailwindcss\";\n@import \"{name}/tokens.css\";\n/* Names for the build of this page. */\n@theme inline {{\n  --color-moss: var(--moss);\n}}\n"));
        let lines = [
            format!("import {{ Button }} from \"{name}/button\"; // in the colour of the page"), "// Run the build again after a new colour.".into(), format!("// The colours come from {name}."),
            format!("// The buttons of {name} are here."), format!("export const moss = \"#0f766e\"; // a token of `{name}`"), format!("export const a = \"the theme of {name}\";"), format!("// The colour of {name}/button.")];
        app.write("src/chart.ts", &format!("{}\n", lines.join("\n")));
        let said = app.ok(&["init"]);
        assert!(said.contains(&format!("{COMMENTS}src/chart.ts:3, src/chart.ts:5. See")), "{name}: {said}");
    }
}

/// A shadow for the focus stays beside the outline of a new component.
#[test]
fn a_ring_from_the_app_is_named_when_a_new_component_would_have_two() {
    let theme = "@theme {\n  --color-moss: #0f766e;\n}\n";
    let said = |name: &str, css: &str| {
        let said = App::styled(name, &format!("{theme}{css}")).ok(&["init"]);
        said.lines().find_map(|l| Some(l.split_once("Your rule for the focus (")?.1.split_once(')')?.0.to_string()))
    };
    let shadow = "box-shadow: 0 0 0 2px var(--color-moss);";
    for (name, css) in [
        ("layer", format!("@layer base {{\n  :focus-visible {{ outline: none; {shadow} }}\n}}\n")), ("alone", format!(":focus-visible {{ {shadow} }}\n")),
        ("tags", format!("a:focus-visible, button:focus-visible {{ {shadow} }}\n")), ("where", format!(":where(a, button):focus-visible {{ {shadow} }}\n")),
        ("weak", format!("@layer base {{ * {{ outline: none; }} }}\n:focus {{ {shadow} }}\n")), ("other", format!(".search {{ outline: none; }}\n:focus-visible {{ {shadow} }}\n")),
        ("enabled", format!("button:focus-visible:not(:disabled) {{ {shadow} }}\n")), ("enabled-first", format!("button:not(:disabled, [aria-disabled=\"true\"]):focus-visible {{ {shadow} }}\n")),
        ("nested", format!("button {{\n  color: inherit;\n  &:focus-visible {{ {shadow} }}\n}}\n")), ("nested-all", format!("* {{ &:focus-visible {{ {shadow} }} }}\n")),
        ("page", format!("body :focus-visible {{ {shadow} }}\n")), ("apply", "button:focus-visible { @apply ring-2 ring-moss; }\n".into()),
        ("apply-inside", "@layer base {\n  button { @apply focus-visible:ring-[3px] focus-visible:ring-moss/50; }\n}\n".into()),
        ("paper", format!(":focus-visible {{ {shadow} }}\n@media print {{ * {{ outline: none; }} }}\n")), ("list", format!(":is(button:not(:disabled), a[href]):focus-visible {{ {shadow} }}\n")),
    ] {
        let place = said(&format!("ring-{name}"), &css);
        assert!(place.as_ref().is_some_and(|place| place.starts_with("src/styles.css:")), "{name}: {place:?}");
    }
    // Outside a layer these take the outline away from every component. A rule with both is what the app wants.
    for (name, css) in [
        ("only", format!(":focus-visible {{ outline: none; {shadow} }}\n")), ("before", format!(":focus {{ outline: none; }}\n:focus-visible {{ {shadow} }}\n")),
        ("all", format!("* {{ outline: none; }}\n:focus-visible {{ {shadow} }}\n")), ("style", format!(":focus-visible {{ outline-style: none; {shadow} }}\n")),
        ("clear", format!(":focus-visible {{ outline: 2px solid transparent; {shadow} }}\n")), ("both", format!("@layer base {{ :focus-visible {{ outline: 2px solid var(--color-moss); {shadow} }} }}\n")),
        ("outline", "@layer base {\n  :focus-visible { outline: 2px solid var(--color-moss); }\n}\n".into()),
        ("field", format!("@layer base {{\n  .search:focus-visible {{ {shadow} }}\n}}\n")), ("shadow", format!("button {{ {shadow} }}\n")),
        ("print", format!("@media print {{ :focus-visible {{ {shadow} }} }}\n")), ("apply-none", "button:focus-visible { @apply outline-none ring-2 ring-moss; }\n".into()),
        ("apply-both", "@layer base { button { @apply focus-visible:outline-2 focus-visible:ring-2; } }\n".into()), ("apply-shadow", "button { @apply ring-1 ring-moss; }\n".into()),
        ("nested-none", format!("button {{ &:focus-visible {{ outline: none; {shadow} }} }}\n")), ("part", format!("nav button:focus-visible {{ {shadow} }}\n")),
    ] {
        assert_eq!(said(&format!("ring-{name}"), &css), None, "{name}");
    }
}

/// A run that writes nothing names the lines of the files as they are.
#[test]
fn a_dry_run_names_the_lines_that_are_there() {
    let css = "@theme inline {\n  --color-background: var(--background);\n  --color-brand: var(--brand);\n}\n:root {\n  /* New colours go here and in @theme inline above. */\n  --background: #ffffff;
  --brand: #0f766e; /* also in @theme above */\n}\n/* The names in @theme become classes. */\nmain { margin: 0; }\n:focus-visible { box-shadow: 0 0 0 3px red; }\n";
    let app = App::styled("dry-lines", css);
    let sheet = || app.read("src/styles.css");
    let named = |said: &str| said.lines().filter_map(|l| l.strip_prefix(COMMENTS).or_else(|| l.strip_prefix("Your rule for the focus (")).map(str::to_string)).collect::<Vec<_>>();
    let line = |text: &str, words: &str| format!("src/styles.css:{}", text.lines().position(|l| l.contains(words)).unwrap() + 1);
    // Two of the comments go to the tokens, which say themselves that the words are old.
    for (args, is_dry) in [(&["init", "--dry-run"][..], true), (&["init"], false)] {
        let (before, said) = (sheet(), named(&app.ok(args)));
        let text = if is_dry { before } else { sheet() };
        assert!(said[0].starts_with(&format!("{}. See", line(&text, "The names in"))), "{said:?}");
        assert!(said[1].starts_with(&format!("{})", line(&text, ":focus-visible"))), "{said:?}");
    }
    let tokens = app.read("design/tokens/semantic.json");
    for words in ["New colours go here and in @theme inline above.", "also in @theme above."] {
        assert!(tokens.contains(&format!("{words} Written before the theme moved to design/tokens.\"")), "{words}\n{tokens}");
    }
    // The guide has these words too, and it is made from the tokens as they are.
    assert!(app.read("DESIGN.md").contains("also in @theme above. Written before the theme moved to design/tokens."));
    app.ok(&["sync", "--check"]);
}
