//! Names that mean something else, or that only classes know.

use super::{App, shown};
use serde_json::{Value, json};
use trueline_tokens::css::Theme;

#[test]
fn a_main_colour_can_be_called_accent() {
    // In shadcn that is the pale background of a menu item under the pointer.
    let css = ":root { --background: #fff; --foreground: #111; --accent: #4338ca; }\n@theme inline { --color-accent: var(--accent); }\n";
    let app = App::styled("accent", css);
    app.write("src/page.tsx", "export const Page = () => <button className=\"bg-accent text-white\">Save</button>;\n");
    app.ok(&["init"]);
    let action = app.json("design/tokens/semantic.json")["color"]["action"].clone();
    assert_eq!((&action["primary"]["bg"]["$value"], &action["primary"]["border"]["$value"]), (&json!("{custom.accent}"), &json!("{color.action.primary.bg}")));
    assert_ne!(action["ghost"]["bg-hover"]["$value"]["hex"], "#4338ca");
    let css = app.read("design/trueline.css");
    assert!(css.contains("--accent: #4338ca") && css.contains("--ui-accent: "), "{css}");

    // The theme and the code can each have a name for it.
    let app = App::styled("two-names", "@theme { --color-primary: #b91c1c; --color-brand: #b91c1c; --color-deep: #7f1d1d; }
.pill { background: var(--color-brand); color: #fff; }\n.pill:hover { background: var(--color-deep); }\n");
    app.write("src/page.tsx", "export const Page = () => <a className=\"pill\">Save</a>;\n");
    app.ok(&["init"]);
    let primary = app.json("design/tokens/semantic.json")["color"]["action"]["primary"].clone();
    assert_eq!((&primary["bg"]["$value"], &primary["bg-hover"]["$value"]), (&json!("{custom.color-brand}"), &json!("{custom.color-deep}")));
}

#[test]
fn new_components_bring_no_new_problems() {
    // The grey is too light on the muted surface, and only white can be read on the accent.
    let names = ["background", "foreground", "muted", "muted-foreground", "accent", "accent-foreground", "primary", "primary-foreground", "ring"];
    let values = ["#fff", "#18181b", "#f4f4f5", "#71717a", "#0f766e", "#fff", "#18181b", "#fafafa", "#a1a1aa"];
    let list = |form: fn(&str, &str) -> String| names.iter().zip(values).map(|(n, v)| form(n, v)).collect::<String>();
    let css = format!(":root {{ {} }}\n@theme inline {{ {} }}\n", list(|n, v| format!("--{n}: {v}; ")), list(|n, _| format!("--color-{n}: var(--{n}); ")));
    let known = |app: &App| app.json("design/baseline.json")["files"]["design/tokens"].clone();
    // Alone, and next to parts that the project had already.
    for (name, own) in [("all-components", &[][..]), ("all-beside", &["Button", "Input", "Sheet"])] {
        let app = App::styled(name, &css);
        app.write("src/button.tsx", "export const Go = () => <button className=\"h-9 rounded-md bg-primary px-4 text-primary-foreground\">Go</button>;\n");
        for part in own {
            let code = format!("export const {part} = () => <div className=\"p-4\">Hi</div>;\n");
            app.write(&format!("src/components/ui/{}.tsx", part.to_lowercase()), &code);
        }
        assert!(app.ok(&["init"]).contains("problem"));
        let before = known(&app);
        assert_eq!(before["contrast-text"], json!({ "color.text.muted on color.surface.sunken (default), 4.39:1": 1 }));
        let (code, said) = app.run(&["add", "--all"]);
        let line = "Beside your own button, input and sheet, in src/components/ui/trueline, because the new components need";
        assert_eq!((code == 0, said.contains(line)), (own.is_empty(), !own.is_empty()), "{said}");
        let (code, said) = app.run(&["check"]);
        assert!(code == 0 && !said.contains("trueline/"), "{said}");
        app.ok(&["check", "--write-baseline"]);
        assert_eq!(known(&app), before);
    }

    // White on this orange is hard to read, and the app had another colour called primary. The tokens say so, and a new button does not.
    let app = App::styled("own-primary", ":root { --primary: #18181b; --primary-foreground: #fafafa; --brand: #f97316; }
@theme inline { --color-primary: var(--primary); --color-primary-foreground: var(--primary-foreground); --color-brand: var(--brand); }\n");
    let buy = "<button className=\"bg-brand text-white\">Buy</button>";
    app.write("src/page.tsx", &format!("export const Page = () => <main>{}</main>;\n", buy.repeat(5)));
    app.ok(&["init"]);
    assert!(known(&app)["contrast-text"].to_string().contains("color.action.primary.fg on color.action.primary.bg (default)"));
    app.ok(&["add", "button"]);
    assert!(app.read("src/components/ui/button.tsx").contains("bg-ui-primary text-ui-primary-foreground"));
    app.write("src/other.tsx", "export const Other = () => <button className=\"bg-ui-primary text-ui-primary-foreground\">Buy</button>;\n");
    let (code, said) = app.run(&["check"]);
    assert_eq!(code, 0, "{said}");
    // On another background nobody has measured it.
    app.write("src/other.tsx", "export const Other = () => <button className=\"bg-ui-primary text-background\">Buy</button>;\n");
    assert!(app.run(&["check"]).1.contains("text-background on bg-ui-primary"));
}

#[test]
fn classes_for_the_dark_theme_give_it_tokens() {
    let card = "<div className=\"rounded-lg bg-white p-6 dark:bg-gray-900\"><p className=\"text-gray-500 dark:text-gray-400\">Open</p></div>";
    let page = format!("export const Page = () => <main className=\"min-h-screen bg-gray-50 text-gray-900 dark:bg-gray-950 dark:text-white\">
{}<button className=\"rounded-lg bg-teal-700 px-4 py-2 text-sm text-white dark:bg-teal-400 dark:text-gray-950\">Save</button></main>;\n", card.repeat(5));
    let by_class = "@custom-variant dark (&:where(.dark, .dark *));\n";
    for (name, variant, switch) in [("system", "", "@media (prefers-color-scheme: dark) {"), ("class", by_class, "\n.dark {")] {
        let app = App::styled(&format!("dark-{name}"), variant);
        app.write("node_modules/tailwindcss/package.json", "{ \"version\": \"4.3.5\" }");
        app.write("node_modules/tailwindcss/theme.css", "@theme default { --font-sans: system-ui; --spacing: 0.25rem; --radius-lg: 0.5rem;
--text-sm: 0.875rem; --text-sm--line-height: 1.25rem; --color-teal-400: #00d5be; --color-teal-700: #00786f;
--color-gray-50: #f9fafb; --color-gray-400: #99a1af; --color-gray-500: #6a7282; --color-gray-900: #101828; --color-gray-950: #030712; }");
        app.write("src/page.tsx", &page);
        let said = app.ok(&["init"]);
        assert!(said.contains("the page is --color-gray-50 (as in what fills the screen, and it is still written out there, so change it in both places)"), "{said}");
        assert!(said.contains("buttons are 36px high"), "{said}");
        assert!(said.contains("in dark the main button is --color-teal-400, the page is --color-gray-950"), "{said}");
        let colors = |file: &str| {
            let tokens = app.json(&format!("design/tokens/{file}.json"));
            let hex = |path: &str| tokens.pointer(&format!("/color/{path}/$value/hex")).and_then(Value::as_str).unwrap_or_default().to_string();
            ["surface/page", "surface/raised", "text/muted", "action/primary/bg", "action/primary/fg"].map(hex)
        };
        assert_eq!(colors("semantic"), ["#f9fafb", "#ffffff", "#6a7282", "#00786f", "#ffffff"]);
        assert_eq!(colors("modes/dark"), ["#030712", "#101828", "#99a1af", "#00d5be", "#030712"]);
        assert!(app.read("design/trueline.css").contains(switch), "the tokens turn dark when the classes do: {name}");
        app.ok(&["add", "button", "card", "field", "input", "badge", "callout"]);
        let found = app.ok(&["check"]);
        assert!(found.contains("0 blocking") && !found.contains("contrast-text") && !app.read("design/baseline.json").contains("contrast"), "{found}");
    }
}

/// What Tailwind brings itself, in a few lines.
const TAILWIND: &str = "@theme default { --font-sans: ui-sans-serif, system-ui; --font-mono: ui-monospace, monospace; --spacing: 0.25rem;
--breakpoint-sm: 40rem; --breakpoint-md: 48rem; --breakpoint-lg: 64rem; --text-sm: 0.875rem; --text-sm--line-height: 1.25rem; --radius-md: 0.375rem; }";

#[test]
fn a_theme_without_the_usual_names_keeps_its_look() {
    let app = |name: &str, css: &str, class: &str| {
        let app = App::styled(name, css);
        app.write("node_modules/tailwindcss/package.json", "{ \"version\": \"4.3.5\" }");
        app.write("node_modules/tailwindcss/theme.css", TAILWIND);
        app.write("src/page.tsx", &format!("export const Page = () => <main className=\"{class}\">Shop</main>;\n"));
        app
    };
    // The page has this font without a variable too, so the text styles can name it.
    let fonts = app("no-fonts", "@theme { --font-*: initial; --color-brand: #0f766e; }\n", "text-brand");
    fonts.ok(&["init"]);
    assert!(shown(&fonts, "--font-sans").starts_with("ui-sans-serif, system-ui"), "{}", shown(&fonts, "--font-sans"));

    // `md:` does nothing here. With a breakpoint of that name, this page would look different.
    let widths = "@theme { --breakpoint-*: initial; --breakpoint-tablet: 50rem; }\n";
    let has = |app: &App, name: &str| app.read("design/trueline.css").contains(&format!("--breakpoint-{name}:"));
    let wide = app("widths", widths, "tablet:p-4 md:p-8");
    let said = wide.ok(&["init"]);
    assert!(said.contains("Your theme has no breakpoint md. With it, `md:` (src/page.tsx:1)") && said.contains("would look different"), "{said}");
    assert_eq!(["sm", "md", "lg"].map(|n| has(&wide, n)), [true, false, true]);
    // The class `container` gets a width at every one of them.
    let boxed = app("widths-container", widths, "container p-4");
    let said = boxed.ok(&["init"]);
    assert_eq!(["sm", "md", "lg"].map(|n| has(&boxed, n)), [false; 3], "{said}");
    let free = app("widths-free", widths, "tablet:p-4");
    free.ok(&["init"]);
    assert_eq!(["sm", "md", "lg"].map(|n| has(&free, n)), [true; 3]);

    // Without `--spacing`, `p-4` does nothing. The components need it.
    let steps = "@theme { --spacing-*: initial; --spacing: initial; --spacing-gutter: 1.5rem; }\n";
    let (code, said) = app("steps", steps, "p-gutter mt-4 leading-6").run(&["init"]);
    assert_eq!(code, 2);
    assert!(said.contains("`leading-6` (src/page.tsx:1) and 1 more would start to work") && said.contains("no `--spacing`"), "{said}");
    let free = app("steps-free", steps, "p-gutter");
    free.ok(&["init"]);
    assert_eq!(shown(&free, "--spacing"), "0.25rem");
}

#[test]
fn names_that_only_classes_know_stay_in_the_stylesheet() {
    // The page sets the value of one of them itself. The other one points at its own name, and gets its value from `:root`.
    let css = "@theme reference { --color-brand: var(--brand, #0f766e); }\n@theme { --color-page: var(--color-page); }\n:root { --color-page: #fffdf8; }\n";
    let app = App::styled("reference", css);
    app.write("src/page.tsx", "export const Page = () => <main className=\"bg-page text-brand\" style={{ \"--brand\": \"#9a3412\" }}>Shop</main>;\n");
    app.ok(&["init"]);
    assert!(app.read("src/styles.css").contains("@theme reference {"), "{}", app.read("src/styles.css"));
    assert_eq!(shown(&app, "--color-page"), "#fffdf8", "{}", app.read("design/trueline.css"));
    assert_eq!(app.run(&["sync", "--check"]).0, 0);
}

#[test]
fn a_theme_can_have_the_name_of_a_mode() {
    let css = "@theme inline { --color-background: var(--background); }\n:root { --background: #ffffff; }\n.more-contrast { --background: #ffff00; }\n.compact { --background: #fafafa; }\n";
    let app = App::styled("mode-names", css);
    app.write("src/page.tsx", "export const Page = () => <main className=\"bg-background\">Shop</main>;\n");
    app.ok(&["init"]);
    let modifiers = app.json("design/tokens.resolver.json")["modifiers"].clone();
    for (theme, setting, name) in [("more-contrast", "contrast", "more"), ("compact", "density", "compact")] {
        let (own, ours) = (&modifiers["theme"]["contexts"][theme][0]["$ref"], &modifiers[setting]["contexts"][name][0]["$ref"]);
        assert_eq!((own.as_str().unwrap(), ours.as_str().unwrap()), (format!("tokens/modes/theme-{theme}.json").as_str(), format!("tokens/modes/{theme}.json").as_str()));
        assert!(!app.read(&format!("design/tokens/modes/{theme}.json")).contains("color.surface.page"));
    }
    assert_eq!(app.run(&["sync", "--check"]).0, 0);
}

#[test]
fn an_app_with_rules_of_its_own_keeps_its_look() {
    let page = "export const Page = () => <a className=\"btn\">Book a table</a>;\n";
    let app = App::styled("ruled", "body { background: #fffdf8; }\n.btn { background: #9a3412; color: #fff; border-radius: 4px; }\n");
    app.write("src/page.tsx", page);
    let said = app.ok(&["init"]);
    assert!(said.contains("Nothing looks different") && said.contains("the main button is #9a3412 (as in .btn)"), "{said}");
    assert!(!app.read("src/styles.css").contains("bg-background"), "the page keeps its colours");
    // A reset is no look, and a page with a colour is one. So is a stylesheet of a component, and a colour in the code itself.
    let reset = "*, *::before { box-sizing: border-box; margin: 0; }\n";
    let styled = |style: &str| page.replace("className=\"btn\"", &format!("style={{{{ {style} }}}}"));
    for (name, page, file, is_new) in [
        ("reset", page.to_string(), "", true), ("paged", format!("const A = () => <body className=\"bg-[#101418]\"/>;\n{page}"), "", false),
        ("module", page.to_string(), "src/page.module.css", false), ("module-sass", page.to_string(), "src/page.module.scss", false),
        ("inline", styled("color: \"#9a3412\""), "", false), ("inline-size", styled("width: 40"), "", true),
    ] {
        let app = App::styled(&format!("look-{name}"), reset);
        app.write("src/page.tsx", &page);
        if !file.is_empty() {
            app.write(file, ".title { color: #9a3412; }\n");
        }
        let said = app.ok(&["init"]);
        assert_eq!(app.read("src/styles.css").contains("bg-background text-foreground"), is_new, "{name}");
        assert_eq!(said.contains("Every page gets its background, text colour and font."), is_new, "{name}: {said}");
    }
}

/// Tailwind leaves a name of `@theme inline` out when no class has it. Code that puts one together needs it on the page.
#[test]
fn a_name_that_is_always_on_the_page_stays_there() {
    let app = App::styled("always", "@theme inline static { --color-chart-1: var(--chart-1); --color-chart-2: var(--chart-2); }
:root { --chart-1: #0f766e; --chart-2: #9a3412; }\n");
    app.write("src/chart.tsx", "export const Bar = ({ i }: { i: number }) => <rect fill={`var(--color-chart-${i})`} />;\n");
    app.ok(&["init"]);
    let (all, mode) = (Theme::parse(&app.styles()), Theme::parse("a { --a: 1 }").modes(|_| true)[0].clone());
    for (name, value) in [("--color-chart-1", "#0f766e"), ("--color-chart-2", "#9a3412")] {
        assert_eq!(all.raw(&mode, &name.replace("color-", "")), Some(value), "{}", app.styles());
        let entry = app.styles();
        let block = entry.split("@theme").find(|block| block.contains(&format!("{name}:"))).unwrap_or_default();
        assert!(block.split('{').next().unwrap().contains("static"), "{name} is only there for classes: {entry}");
    }
}

#[test]
fn a_strong_accent_is_not_behind_quiet_buttons() {
    // In shadcn this is the pale background of a menu item under the pointer, with dark text on it.
    let app = App::styled("loud", ":root { --background: #fff; --foreground: #171717; --primary: #1e3a8a; --accent: #7c3aed; }
@theme inline { --color-primary: var(--primary); --color-accent: var(--accent); }\n");
    app.write("src/page.tsx", "export const Page = () => <p className=\"bg-accent text-white\">New</p>;\n");
    app.ok(&["init"]);
    assert_ne!(app.json("design/tokens/semantic.json")["color"]["action"]["ghost"]["bg-hover"]["$value"], "{custom.accent}");
    assert!(app.read("design/trueline.css").contains("--accent: #7c3aed"), "the class of the app stays as it is");
    app.ok(&["add", "button", "menu"]);
    assert!(app.ok(&["check"]).contains("0 blocking"));
}

#[test]
fn a_corner_that_no_token_can_hold_stops_nothing() {
    let control = |name: &str, corner: &str| {
        let app = App::styled(name, &format!("body {{ background: #fff; }}\n.btn {{ background: #9a3412; color: #fff; {corner} }}\n"));
        app.write("src/page.tsx", "export const Page = () => <a className=\"btn\">Book a table</a>;\n");
        app.ok(&["init"]);
        app.json("design/tokens/semantic.json")["radius"]["control"]["$value"].clone()
    };
    assert_eq!(control("corner-0", "border-radius: 0;"), json!({ "value": 0, "unit": "px" }));
    let usual = control("corner", "");
    for (name, corner) in [("corner-em", "0.5em"), ("corner-percent", "50%"), ("corner-screen", "1vw"), ("corner-four", "8px 8px 0 0")] {
        assert_eq!(control(name, &format!("border-radius: {corner};")), usual, "{corner}");
    }
}
