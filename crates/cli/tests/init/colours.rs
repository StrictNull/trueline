//! Colours that belong together, and what was made from them.

use super::{App, shown};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use trueline_tokens::color::Color;
use trueline_tokens::contrast::ratio;
use trueline_tokens::css::Theme;

/// A template has a name for the main button and one for the text. The pages can have names of their own for the same colours. One
/// change of the token reaches both, and in the browser each name keeps its own value, because something else can change only one.
#[test]
fn two_names_for_one_colour_change_together() {
    let theme = "@theme { --color-primary: #0f766e; --color-moss: #0f766e; --color-foreground: #1c2a1c; --color-ink: #1c2a1c; }\nbody { background: #fdfdf8; color: var(--color-ink); }\n";
    let page = "export const Page = () => <main><button className=\"bg-moss text-white\">Save</button><button className=\"bg-moss text-white\">Send</button></main>;\n";
    for (name, css, code) in [
        ("same", "", "export const Late = () => <p style={{ color: \"var(--color-moss)\" }}>Late</p>;\n"),
        ("script", "", "export const paint = (color) => document.documentElement.style.setProperty(\"--color-moss\", color);\n"),
        ("part", ".garden { --color-moss: #14532d; }\n", "export const Garden = () => <section className=\"garden\"><p>Hi</p></section>;\n"),
    ] {
        let app = App::styled(&format!("twins-{name}"), &format!("{theme}{css}"));
        app.write("src/page.tsx", &format!("{page}{code}"));
        let said = app.ok(&["init"]);
        for words in ["your main button has --color-moss, so the token of --color-primary points at that one now", "your text has --color-ink, so the token of --color-foreground points at that one now"] {
            assert!(said.contains(&format!("\n  {words}\n")), "{name}: {said}");
        }
        assert!(app.keep().is_empty(), "no variable stays behind: {said}");
        app.ok(&["sync", "--check"]);
        let lines = || {
            let css = app.read("design/trueline.css");
            ["--color-primary", "--color-moss", "--color-foreground", "--color-ink"].map(|name| css.lines().filter_map(|l| Some(l.trim().strip_prefix(name)?.strip_prefix(": ")?.trim_end_matches(';').to_string())).collect::<Vec<_>>().join(" "))
        };
        assert_eq!(lines(), ["#0f766e", "#0f766e", "#1c2a1c", "#1c2a1c"], "{name}");
        let mut tokens = app.json("design/tokens/semantic.json");
        tokens["custom"]["color-moss"]["$value"] = json!({ "colorSpace": "srgb", "components": [0, 0, 0], "hex": "#000000" });
        app.write("design/tokens/semantic.json", &tokens.to_string());
        app.ok(&["sync"]);
        assert_eq!(lines()[..2], ["#000000", "#000000"], "{name}");
    }
}

/// The main button has the name of the text here, and the text has the one of the main button.
#[test]
fn two_names_can_each_stand_for_the_other_one() {
    let theme = ":root { --background: #ffffff; --foreground: #111111; --primary: #111111; --muted-foreground: #666666; }
.dark { --background: #111111; --foreground: #ffffff; --primary: #ffffff; --muted-foreground: #999999; }
@theme inline { --color-background: var(--background); --color-foreground: var(--foreground); --color-primary: var(--primary); --color-muted-foreground: var(--muted-foreground); }\n";
    let app = App::styled("both-ways", theme);
    app.write("src/page.tsx", "export const Page = () => <main className=\"min-h-screen bg-background text-primary\"><button className=\"bg-foreground text-background\">Save</button><button className=\"bg-foreground text-background\">Send</button></main>;\n");
    let said = app.ok(&["init"]);
    assert!(said.contains("your main button has --foreground, so the token of --primary points at that one now") && !said.contains("your text has --primary"), "{said}");
    assert_eq!(app.differences(theme), [""; 0]);
    // The same with other names between the two.
    let long: String = (2..12).map(|n| format!(" --color-s{n}: var(--color-s{});", n - 1)).collect();
    let app = App::styled("a-long-way", &format!("@theme {{ --color-primary: #0f766e; --color-s1: var(--color-primary);{long} --color-moss: var(--color-s11); }}\n"));
    app.write("src/page.tsx", "export const Page = () => <main><button className=\"bg-moss text-white\">Save</button><button className=\"bg-moss text-white\">Send</button></main>;\n");
    let said = app.ok(&["init"]);
    assert!(!said.contains("points at that one now"), "{said}");
}

/// Links in new components change along with the main button, when they have its colour and the app has no name of its own for them.
#[test]
fn links_in_the_colour_of_the_main_button_follow_it() {
    let page = "export const Page = () => <main><button className=\"bg-moss text-white\">Save</button><button className=\"bg-moss text-white\">Send</button></main>;\n";
    for (name, more, want) in [("same", "", json!("{color.action.primary.bg}")), ("own", " --color-link: #1d4ed8;", Value::Null)] {
        let app = App::styled(&format!("links-{name}"), &format!("@theme {{ --color-moss: #0f766e;{more} }}\n"));
        app.write("src/page.tsx", page);
        app.ok(&["init"]);
        let link = app.json("design/tokens/semantic.json")["color"]["text"]["link"]["$value"].clone();
        assert!(if want.is_null() { link["hex"] == "#1d4ed8" } else { link == want }, "{name}: {link}");
        app.ok(&["check"]);
    }
}

/// In a template of shadcn the words on a red button had the red of the button, because that name was for red text on a page.
#[test]
fn words_on_a_red_button_can_be_seen() {
    let app = App::styled("one-red", ":root { --background: #ffffff; --foreground: #0a0a0a; --destructive: #c81e1e; --destructive-foreground: #c81e1e; }\n\
@theme inline { --color-background: var(--background); --color-foreground: var(--foreground); --color-destructive: var(--destructive); --color-destructive-foreground: var(--destructive-foreground); }\n");
    app.write("src/page.tsx", "export const Page = () => <main><p className=\"text-destructive-foreground\">Too late</p><button className=\"bg-destructive text-white\">Delete</button></main>;\n");
    let before = app.read("src/styles.css");
    app.ok(&["init"]);
    assert_eq!(app.differences(&before), [""; 0]);
    app.ok(&["add", "button"]);
    let (button, guide) = (app.read("src/components/ui/button.tsx"), app.read("DESIGN.md"));
    assert!(button.contains("bg-destructive") && button.contains("text-ui-destructive-foreground"), "{button}");
    assert!(guide.contains("\"destructive\": \"#c81e1e\"") && guide.contains("\"ui-destructive-foreground\": \"#ffffff\""), "{guide}");
    // Nothing that cannot be read is written down as known.
    assert!(!app.has("design/baseline.json"));
    app.ok(&["check"]);
}

/// A rule for every button, outside a layer, wins from the classes of a new one.
#[test]
fn rules_that_win_from_new_components_are_named() {
    let said = |name: &str, css: &str| {
        let app = App::styled(&format!("wins-{name}"), &format!("@theme {{ --color-moss: #0f766e; }}\n{css}\n"));
        app.write("src/page.tsx", "export const Page = () => <main><button className=\"bg-moss text-white\">Save</button></main>;\n");
        let said = app.ok(&["init"]);
        said.lines().find(|l| l.contains("outside `@layer`, so")).unwrap_or_default().trim().to_string()
    };
    let end = "Put it in `@layer base`, and look at your own pages after that.";
    assert_eq!(said("focus", "*:focus { outline: none; }"),
        format!("A rule of yours stands outside `@layer`, so new components cannot change what it sets: `*:focus` sets the ring around what has the focus (src/styles.css:3). {end}"));
    assert_eq!(said("reset", "button, input { border: none; background: none; font: inherit; }\na { color: inherit; }"),
        "Some rules of yours stand outside `@layer`, so new components cannot change what they set: `button` sets the edge and the background (src/styles.css:3), `a` sets the colour of the text (src/styles.css:4). Put them in `@layer base`, and look at your own pages after that.");
    for (name, css) in [
        ("layer", "@layer base { button { background: none; } }"), ("class", ".btn { background: none; }\n.box a { color: inherit; }"),
        ("box", "*, *::before { box-sizing: border-box; margin: 0; }"), ("paper", "@media print { a { color: black; } }"), ("clear", ":focus-visible { outline: 2px solid transparent; }"),
    ] {
        assert_eq!(said(name, css), "", "{css}");
    }
}

/// An accent only changes the button. It can lie over a light page and over a dark one, and links have to be readable on both.
#[test]
fn links_do_not_follow_an_accent_that_nobody_can_read() {
    let css = ":root { --background: #ffffff; --foreground: #0a0a0a; --primary: #1d4ed8; --primary-foreground: #ffffff; }\n\
@theme inline { --color-background: var(--background); --color-foreground: var(--foreground); --color-primary: var(--primary); --color-primary-foreground: var(--primary-foreground); }\n";
    let page = "const root = document.documentElement;\nexport const dark = () => root.classList.toggle(\"dark\");\nexport const accent = (name: string) => { root.dataset.accent = name; };\n\
export const Page = () => <main><button className=\"bg-primary text-primary-foreground\">Save</button><button className=\"bg-primary text-primary-foreground\">Send</button></main>;\n";
    let main = json!("{color.action.primary.bg}");
    let night = ".dark { --background: #0a0a0a; --foreground: #fafafa; }\n";
    for (name, accent, night, follows) in [("violet", "#5b21b6", night, false), ("yellow", "#facc15", "", false), ("green", "#166534", "", true)] {
        let app = App::styled(&format!("accent-{name}"), &format!("{css}{night}[data-accent=\"{name}\"] {{ --primary: {accent}; }}\n"));
        app.write("src/page.tsx", page);
        app.ok(&["init"]);
        let link = |file: &str| app.json(file)["color"]["text"]["link"]["$value"].clone();
        let all = [link("design/tokens/semantic.json"), link(&format!("design/tokens/modes/accent-{name}.json"))];
        assert_eq!(all.contains(&main), follows, "{name}: {all:?}");
    }
}

/// Tailwind's hex for a colour is only what a common screen can show of it.
#[test]
fn a_wide_colour_is_not_the_hex_beside_it() {
    let page = "export const Page = () => <main><button className=\"bg-moss text-white\">Save</button><button className=\"bg-moss text-white\">Send</button></main>;\n";
    for (name, primary, moss, is_one) in [
        ("wide", "oklch(0.723 0.219 149.579)", "#00c950", false), ("wide-both", "oklch(0.723 0.219 149.579)", "oklch(72.3% 0.219 149.579)", true),
        ("narrow", "rgb(15 118 110)", "#0f766e", true),
    ] {
        let app = App::styled(&format!("hex-{name}"), &format!("@theme {{ --color-primary: {primary}; --color-moss: {moss}; }}\n"));
        app.write("src/page.tsx", page);
        let said = app.ok(&["init"]);
        assert_eq!(said.contains("points at that one now"), is_one, "{name}: {said}");
    }
}

/// `@utility text-*` takes every class that starts like that, so no other name would help.
#[test]
fn a_utility_of_the_app_for_every_name() {
    for utility in ["@utility text-* { color: --value(--color-*); }", "@utility text-shadow-* { text-shadow: 0 1px 2px --value(--color-*); }", "@utility rounded-* { border-radius: --value(integer); }"] {
        let app = App::styled("open-utility", &format!("@theme {{ --color-moss: #0f766e; }}\n{utility}\n"));
        app.write("src/page.tsx", "export const Page = () => <main className=\"text-moss rounded-3 text-shadow-moss\"><button className=\"bg-moss text-white\">Save</button></main>;\n");
        let said = app.ok(&["init"]);
        assert!(app.styles().contains(utility.split_once('{').unwrap().0), "{said}");
        app.ok(&["sync", "--check"]);
    }
}

/// Tokens have no word for `!important`, and a style on the page would win from the variable without it.
#[test]
fn a_variable_that_always_wins_stays_in_the_stylesheet() {
    let css = "@theme { --color-moss: #0f766e; --color-fern: #4d7c0f; }\n:root { --color-moss: #0f766e !important; }\n";
    let app = App::styled("forced", css);
    app.write("src/page.tsx", "export const Page = () => <main><button className=\"bg-moss text-white\">Save</button><i className=\"bg-fern\" /></main>;\n");
    let said = app.ok(&["init"]);
    let own = app.read("src/styles.css");
    assert!(own.contains("--color-moss: #0f766e !important") && !own.contains("--color-fern"), "{said}\n{own}");
    assert_eq!(app.differences(css), [""; 0]);
}

/// In the dark theme of shadcn the lightest grey for a chosen row is the colour of a card, and nobody would see the row there.
#[test]
fn a_chosen_row_shows_on_a_card() {
    let app = App::new("empty", "chosen");
    let css = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/looks/shadcn/src/index.css")).unwrap();
    app.write("src/styles.css", &css.replace("@import \"tw-animate-css\";\n", ""));
    app.ok(&["init"]);
    let theme = Theme::parse(&app.styles());
    for mode in theme.modes(|_| true) {
        let [row, page, card, menu] = ["selected", "background", "card", "popover"].map(|name| theme.utility_color(&mode, name).unwrap_or_else(|| panic!("{name} in {}", mode.name)));
        assert!([page, card, menu].iter().all(|on| (row.oklch()[0] - on.oklch()[0]).abs() > 0.02), "{}: {} on {} and {}", mode.name, row.hex(), page.hex(), card.hex());
    }
}

/// Trueline says how the parts of an app differ from a token, and what the app says about it stays beside that.
#[test]
fn a_comment_stays_beside_the_words_of_trueline() {
    let css = "@theme {\n  --color-brand: #0f766e;\n  /* The edge of a page, agreed with the printers. */\n  --spacing-gutter: 1rem;\n  --radius-overlay: 8px; /* Ours too. */\n}\n";
    let app = App::styled("kept-comment", css);
    app.write("src/page.tsx", "const Card = () => <dialog className=\"rounded-3xl p-6\"><p>Hi</p></dialog>;
export const Page = () => <div className=\"mx-auto max-w-5xl px-4 md:px-10\"><Card /><Card /><div role=\"menu\" className=\"absolute rounded-none border\" /></div>;\n");
    app.ok(&["init"]);
    let guide = app.read("DESIGN.md");
    for words in ["On a wide screen, pages in this app have 2.5rem. The edge of a page, agreed with the printers.", ". Ours too."] {
        assert!(guide.contains(words), "{words} is not in {guide}");
    }
}

/// A variable and the name that `@theme` has for it can both have a comment, and only the token is left.
#[test]
fn two_comments_about_one_colour_both_stay() {
    let css = ":root {\n  --ink: #1f2937; /* Not black: easier on the eyes. */\n  --moss: #0f766e; /* The brand. */\n}\n@theme inline {\n  --color-ink: var(--ink); /* Text. */\n  --color-moss: var(--moss); /* The brand. */\n}\n";
    let app = App::styled("two-comments", css);
    app.ok(&["init"]);
    let all = ["tokens/semantic.json", "tokens/primitive.json"].map(|file| app.read(&format!("design/{file}"))).concat() + &app.styles();
    for words in ["Not black: easier on the eyes.", "Text."] {
        assert!(all.contains(words), "{words} is lost");
    }
    assert!(!all.contains("The brand. The brand."), "one that says the same twice comes once");
}

/// When the quiet text of an app is weak, only a black sidebar would make it readable on a white page.
#[test]
fn a_surface_stays_on_the_side_of_the_page() {
    let theme = |quiet: &str, dark: &str| format!(":root {{ --background: #ffffff; --foreground: #111111; --muted-foreground: {quiet}; }}
.dark {{ --background: #111111; --foreground: #eeeeee; --muted-foreground: {dark}; }}
@theme inline {{ --color-background: var(--background); --color-foreground: var(--foreground); --color-muted-foreground: var(--muted-foreground); }}\n");
    for (name, quiet, dark) in [("weak", "#9ca3af", "#6b7280"), ("enough", "#6b7280", "#a1a1aa")] {
        let app = App::styled(&format!("side-{name}"), &theme(quiet, dark));
        app.ok(&["init"]);
        let theme = Theme::parse(&app.read("design/trueline.css"));
        for mode in theme.modes(|_| true) {
            let lightness = |name: &str| theme.color(&mode, &format!("var({name})")).unwrap().oklch()[0];
            let [page, side, card, text] = ["--background", "--sidebar", "--card", "--sidebar-foreground"].map(lightness);
            assert!((page - side).abs() < 0.2 && (page - card).abs() < 0.2 && (page - text).abs() > 0.3, "{name} {}: {page} {side} {card} {text}", mode.name);
        }
        app.ok(&["check"]);
    }
}

/// The code does not say which one is for the main action, so a person hears about both.
#[test]
fn two_strong_buttons_are_named_with_their_numbers() {
    let button = "import { cva } from \"class-variance-authority\";
const buttonVariants = cva(\"h-10 rounded-md\", { variants: { variant: { default: \"bg-moss text-white\", plum: \"bg-plum text-white\" } }, defaultVariants: { variant: \"default\" } });
export function Button({ variant, ...props }) { return <button className={buttonVariants({ variant })} {...props} />; }\n";
    let start = |name: &str, plum: usize| {
        let app = App::styled(name, "@theme { --color-moss: #0f766e; --color-plum: #6b2140; }\n");
        app.write("src/button.tsx", button);
        let page = "<Button>Save</Button>".repeat(2) + &"<Button variant=\"plum\">Order</Button>".repeat(plum);
        app.write("src/page.tsx", &format!("import {{ Button }} from \"./button\";\nexport default function Home() {{ return <main>{page}</main>; }}\n"));
        app.write("src/start.tsx", "import Home from \"./page\";\nrender(<Home/>);\n");
        (app.ok(&["init"]), app.json("design/tokens/semantic.json")["color"]["action"]["primary"]["bg"]["$value"].clone())
    };
    let (said, main) = start("two-buttons", 3);
    assert!(said.contains("the main button is --color-moss (on 2 of yours), but 3 of yours are --color-plum"), "{said}");
    let (usual, same) = start("two-buttons-usual", 1);
    assert!(usual.contains("the main button is --color-moss (used 2 times)") && !usual.contains("of yours are"), "{usual}");
    assert_eq!(main, same);
}

/// The app chooses the colour under the pointer, and nobody could tell that a button is pressed when that has nearly the same one.
/// A press goes on in the same direction, as far as the text can be read there.
#[test]
fn a_pressed_button_is_another_colour_than_the_one_under_the_pointer() {
    let theme = "@theme { --color-paper: #ffffff; --color-moss: #0f766e; --color-moss-pale: #3f918b; --color-moss-deep: #0d6a63; --color-cloud: #f4f4f2; --color-fog: #dcdcda; --color-ink: #1c1c1c;
--color-lake: #1447e6; --color-lake-deep: #193cb8; --color-secondary: #dbeafe; --color-secondary-hover: #bfdbfe; --color-secondary-foreground: #1d4ed8; }
body { background: var(--color-paper); color: var(--color-ink); }\n";
    let apart = |a: Color, b: Color| {
        let [a, b] = [a, b].map(|c| c.oklch()).map(|[l, c, h]| [l, c * h.to_radians().cos(), c * h.to_radians().sin()]);
        (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
    };
    for (name, class, goes_on) in [
        ("near", "bg-moss text-white hover:bg-moss-deep", true), ("far", "bg-moss text-white hover:bg-moss-pale", false), ("pale", "bg-cloud text-ink hover:bg-fog", true),
        ("text", "bg-moss text-white hover:bg-moss-pale hover:text-ink", true), ("deep", "bg-lake text-white hover:bg-lake-deep", true),
        ("little-room", "bg-secondary text-secondary-foreground hover:bg-secondary-hover", false), ("hardly-any", "bg-secondary text-secondary-foreground hover:bg-secondary-hover", false),
    ] {
        let (least, theme) = match name {
            "hardly-any" => (0.015, theme.replace("#dbeafe", "#f7fee7").replace("#bfdbfe", "#ecfcca").replace("#1d4ed8", "#497d00")),
            _ => (0.02, theme.to_string()),
        };
        let app = App::styled(&format!("pressed-{name}"), &theme);
        app.write("src/page.tsx", &format!("export const Page = () => <p>{}</p>;\n", format!("<button className=\"rounded-md px-4 {class}\">Save</button>").repeat(3)));
        app.ok(&["init"]);
        let first = if class.contains("secondary") { "--color-secondary" } else { "--color-primary" };
        let color = |end: &str| Color::parse_css(&shown(&app, &format!("{first}{end}"))).unwrap();
        let [usual, hover, pressed] = ["", "-hover", "-pressed"].map(color);
        let all = format!("{name}: {} {} {}", usual.hex(), hover.hex(), pressed.hex());
        assert!(apart(hover, pressed) >= least && apart(usual, pressed) >= least, "{all}");
        let [usual, now, then] = [usual, hover, pressed].map(|c| c.oklch()[0]);
        assert_eq!((then - now) * (now - usual) > 0.0, goes_on, "{all}");
        let text = color("-hover-foreground");
        assert!(ratio(&text, &pressed) >= ratio(&text, &hover).min(4.5), "{all}");
        app.ok(&["check"]);
    }
}

/// On a white button there is little room between a colour that shows and one on which its text cannot be read. The text goes along.
#[test]
fn a_pale_button_shows_that_it_is_pressed_and_can_be_read() {
    let names = ["page", "ink", "secondary", "secondary-foreground"].map(|name| format!("--color-{name}: var(--{name}); ")).concat();
    let theme = |bg: &str, text: &str, more: &str| format!(":root {{ --page: #ffffff; --ink: #111111; --secondary: {bg}; --secondary-foreground: {text}; {more}}}
.dark {{ --page: #111111; --ink: #f5f5f5; --secondary: #1f2937; --secondary-foreground: #f9fafb; }}\n@theme inline {{ {names}}}\nbody {{ background: var(--page); color: var(--ink); }}\n");
    let apart = |a: Color, b: Color| (a.oklch()[0] - b.oklch()[0]).abs();
    let start = |name: &str, css: &str, class: &str| {
        let app = App::styled(&format!("pale-{name}"), css);
        app.write("src/page.tsx", &format!("export const Page = () => <p>{}</p>;\n", format!("<button className=\"bg-secondary px-4 text-secondary-foreground {class}\">Save</button>").repeat(3)));
        app.ok(&["init"]);
        app.ok(&["check"]);
        let tokens = app.json("design/tokens/semantic.json")["color"]["action"]["secondary"].clone();
        let [usual, hover, pressed, text, own] = ["", "-hover", "-pressed", "-hover-foreground", "-foreground"].map(|end| Color::parse_css(&shown(&app, &format!("--color-secondary{end}"))).unwrap());
        let all = format!("{name}: {} {} {} with {}", usual.hex(), hover.hex(), pressed.hex(), text.hex());
        assert!(apart(usual, hover) >= 0.01 && apart(hover, pressed) >= 0.01, "{all}");
        ((app, tokens), [ratio(&text, &hover).min(ratio(&text, &pressed)), ratio(&own, &usual), ratio(&own, &pressed)], text == own, all)
    };
    for (name, bg, text, stays) in [
        ("blue", "#ffffff", "#3b82f6", false), ("orange", "#ffffff", "#ea580c", false), ("faint", "#ffffff", "#9ca3af", false), ("gray", "#ffffff", "#6b7280", false),
        ("little", "#ffffff", "#737373", false), ("limit", "#ffffff", "#767676", false), ("tinted", "#f3f4f6", "#6b7280", false), ("strong", "#ffffff", "#111827", true),
    ] {
        let ((app, tokens), [reads, ..], is_same, all) = start(name, &theme(bg, text, ""), "");
        assert!(reads >= 4.5 && is_same == stays, "{all}: {reads}");
        // The dark theme has another button, and its text says nothing about this one.
        let dark = &app.json("design/tokens/modes/dark.json")["color"]["action"]["secondary"]["fg-hover"]["$value"];
        assert_eq!((dark == "{color.action.secondary.fg}", tokens["fg-hover"]["$value"] == "{color.action.secondary.fg}"), (!stays, stays), "{all}");
        assert_eq!(tokens["fg-hover"]["$description"].as_str().unwrap().contains("Made from the text of the button"), !stays, "{all}");
    }
    // The app chose the colour under the pointer itself, and the text on it.
    let own = theme("#f3f4f6", "#6b7280", "--secondary-hover: #ffffff; ") + "@theme inline { --color-secondary-hover: var(--secondary-hover); }\n";
    let (_, [_, usual, pressed], is_same, all) = start("own", &own, "hover:bg-secondary-hover");
    assert!(is_same && pressed >= usual.min(4.5), "{all}: {pressed}");
}

#[test]
fn a_colour_says_what_it_was_made_from() {
    let start = |name: &str, hover: &str| {
        let app = App::styled(name, "@theme { --color-moss: #0f766e; --color-pine: #134e4a; }\n");
        app.write("src/page.tsx", &format!("export const Page = () => <p>{}</p>;\n", format!("<button className=\"bg-moss px-4 text-white {hover}\">Save</button>").repeat(2)));
        app.ok(&["init"]);
        let (ranges, tokens) = (app.json("design/tokens/primitive.json"), app.json("design/tokens/semantic.json"));
        (["bg-hover", "bg-pressed"].map(|slot| tokens["color"]["action"]["primary"][slot]["$description"].clone()), ranges["primitive"]["$description"].as_str().unwrap().to_string())
    };
    let pressed = "While it is pressed. Made from the colour of the button, so change both together.";
    let (made, ranges) = start("made", "");
    assert_eq!(made, ["Under the pointer. Made from the colour of the button, so change both together.", pressed]);
    assert!(ranges.ends_with("Its own colours are in semantic.json, and a change here does not reach them."), "{ranges}");
    let (own, _) = start("own-hover", "hover:bg-pine");
    assert_eq!(own, ["Under the pointer.", pressed], "the app chose this one itself");
    // In a new app every colour comes from the ranges.
    let app = App::new("empty", "ranges");
    app.ok(&["init"]);
    assert!(!app.read("design/tokens/primitive.json").contains("does not reach them"));
}

#[test]
fn what_the_app_says_about_a_theme_goes_along() {
    let dark = "/* At night the page is nearly black, so that the photos stand out. */\n.dark {\n  --moss: #5eead4;\n}\n";
    let app = App::styled("about", &format!("/* Colours of the garden.\n   Ask before you change one. */\n:root {{\n  --moss: #0f766e; /* The brand. */\n}}\n\n{dark}"));
    app.ok(&["init"]);
    let about = |file: &str| app.json(&format!("design/tokens/{file}.json"))["$description"].clone();
    assert_eq!([about("semantic"), about("modes/dark")], ["Colours of the garden. Ask before you change one.", "At night the page is nearly black, so that the photos stand out."]);
    assert_eq!(app.json("design/tokens/semantic.json")["custom"]["moss"]["$description"], "The brand.");
    assert!(!app.read("src/styles.css").contains("/*"), "{}", app.read("src/styles.css"));
    // With a rule left in the block, the words stay above it.
    let app = App::styled("about-more", &format!(":root {{ --moss: #0f766e; }}\n{}", dark.replace("}\n", "  color: red;\n}\n")));
    app.ok(&["init"]);
    assert!(app.read("src/styles.css").contains("stand out. */\n.dark {\n  color: red;\n}"), "{}", app.read("src/styles.css"));
    assert!(app.json("design/tokens/modes/dark.json")["$description"].is_null());
}

/// The line under a chosen tab has the colour of the main button, as long as that can be seen on the page.
#[test]
fn a_mark_is_like_the_main_button_where_it_shows() {
    for (name, main, text, is_like) in [("strong", "#7b2f63", "white", true), ("pale", "#fde68a", "black", false)] {
        let app = App::styled(&format!("mark-{name}"), &format!("@theme {{ --color-own: {main}; }}\n"));
        app.write("src/page.tsx", &format!("export const Page = () => <p>{}</p>;\n", format!("<button className=\"h-10 rounded-md bg-own px-4 text-{text}\">Save</button>").repeat(3)));
        app.ok(&["init"]);
        let marker = &app.json("design/tokens/semantic.json")["color"]["marker"]["$value"];
        assert_eq!(marker == "{color.action.primary.bg}", is_like, "{name}: {marker}");
        assert!(app.ok(&["check"]).contains("0 blocking"));
    }
}
