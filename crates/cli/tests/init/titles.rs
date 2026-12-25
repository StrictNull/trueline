//! Fonts, and the size of titles.

use super::App;
use serde_json::json;

#[test]
fn a_font_that_only_next_knows_is_the_font_of_the_page() {
    let app = App::styled("inter", "body { background: #fffdf8; }\n");
    app.write("src/layout.tsx", "import { Inter } from \"next/font/google\";\nconst inter = Inter({ subsets: [\"latin\"] });
export default function Layout({ children }) { return <html><body className={inter.className}>{children}</body></html>; }\n");
    let said = app.ok(&["init"]);
    assert!(said.contains("text has the font of the page (from Next.js)"), "{said}");
    let family = app.json("design/tokens/semantic.json")["font"]["family"].clone();
    assert_eq!((&family["body"]["$value"], &family["heading"]["$value"]), (&json!(["inherit"]), &json!("{font.family.body}")));
    assert!(app.read("design/trueline.css").contains("--font-body: inherit;"));
    app.ok(&["add", "button"]);
    let found = app.ok(&["check"]);
    assert!(!found.contains("inherit"), "that is no font to load: {found}");
    for format in ["expo", "swiftui", "compose", "flutter", "javafx", "swing"] {
        let code = app.ok(&["export", format]);
        assert!(!["\"inherit\"", "'inherit'"].iter().any(|font| code.contains(font)), "{format} has no page to take a font from");
    }
}

/// `next/font` puts a font in a variable while the app runs, so nothing on the disk has its value.
#[test]
fn titles_can_have_a_font_that_only_next_knows() {
    let layout = "import { Inter, Lora } from \"next/font/google\";\nconst inter = Inter({ variable: \"--font-inter\" });
const lora = Lora({ variable: \"--font-lora\" });
export default function Layout({ children }) { return <html className={`${inter.variable} ${lora.variable}`}><body>{children}</body></html>; }\n";
    let local = layout.replace("{ Inter, Lora } from \"next/font/google\"", "localFont from \"next/font/local\"").replace("Inter({", "localFont({").replace("Lora({", "localFont({");
    let page = "export const Page = () => <main><h1 className=\"font-display text-3xl\">Sail</h1><h1 className=\"font-display text-3xl\">Row</h1></main>;\n";
    let own = "@theme inline { --font-sans: var(--font-inter); --font-display: var(--font-lora); }\n";
    let rules = "body { font-family: var(--font-inter), sans-serif; }\nh1, h2 { font-family: var(--font-lora), serif; }\n";
    let start = |name: &str, css: &str, layout: &str, page: &str| {
        let app = App::styled(name, css);
        app.write("src/layout.tsx", layout);
        app.write("src/page.tsx", page);
        let said = app.ok(&["init"]);
        let tokens = app.json("design/tokens/semantic.json");
        let family = ["body", "heading"].map(|name| tokens["font"]["family"][name]["$value"].clone());
        let own = tokens["custom"].as_object().into_iter().flatten().map(|(name, t)| format!("{name} {}", t["$value"][0].as_str().unwrap_or_default())).collect::<Vec<_>>();
        app.ok(&["check"]);
        (said, family, own, app.keep(), app.read("design/trueline.css"))
    };
    // The app has a variable for it, which stays, and what is new points at that one.
    let (said, family, tokens, keep, css) = start("next-own", own, layout, page);
    assert!(said.contains("headings have --font-display (as in h1)"), "{said}");
    assert_eq!((family, tokens), (["{font.family.sans}", "{custom.font-display}"].map(|v| json!(v)), vec!["font-display Lora".to_string()]));
    assert_eq!(keep, ["--font-display", "--font-sans"]);
    assert!(css.contains("--font-heading: var(--font-display);") && !css.contains("--font-display:"), "{css}");
    // Only a rule has it. Tailwind may not make a class of a name that the app has none for.
    let (_, family, tokens, keep, css) = start("next-rule", rules, layout, &page.replace("font-display ", ""));
    assert_eq!((family, tokens), (["{custom.font-inter}", "{custom.font-lora}"].map(|v| json!(v)), vec!["font-inter Inter".to_string(), "font-lora Lora".to_string()]));
    assert_eq!(keep, ["--font-inter", "--font-lora"]);
    assert!(css.contains("--font-body: var(--font-inter);") && css.contains("--font-heading: var(--font-lora);") && !css.contains("--font-lora:"), "{css}");
    // A font from a file has no name that people know, and its variable shows it all the same.
    let (said, family, tokens, _, css) = start("next-local", rules, &local, &page.replace("font-display ", ""));
    assert!(said.contains("headings have --font-lora (as in h1)") && css.contains("--font-heading: var(--font-lora);"), "{said}\n{css}");
    assert_eq!((family, tokens), (["{custom.font-inter}", "{custom.font-lora}"].map(|v| json!(v)), vec!["font-inter inherit".to_string(), "font-lora inherit".to_string()]));
    // The app can use the names that Trueline has for these fonts, and then there is nothing to point at.
    let same = own.replace("--font-display", "--font-heading");
    let title = page.replace("font-display", "font-heading");
    let (said, family, tokens, keep, css) = start("next-same", &same, layout, &title);
    assert!(!said.contains("headings have") && tokens.is_empty() && !css.contains("--font-heading:"), "{said}\n{css}");
    assert_eq!((family, keep), ([json!("{font.family.sans}"), json!(["Lora"])], vec!["--font-heading".to_string(), "--font-sans".into()]));
    let (_, family, ..) = start("next-same-body", &same.replace("--font-sans", "--font-body"), layout, &title);
    assert_eq!(family, [json!(["Inter"]), json!(["Lora"])]);
    let direct = "body { font-family: var(--font-body); }\nh1 { font-family: var(--font-heading); }\n";
    let (_, family, ..) = start("next-same-rule", direct, &layout.replace("--font-inter", "--font-body").replace("--font-lora", "--font-heading"), &page.replace("font-display ", ""));
    assert_eq!(family, [json!(["Inter"]), json!(["Lora"])]);
    // The page has the font of the titles.
    let (_, family, ..) = start("next-same-page", &format!("{same}body {{ font-family: var(--font-heading); }}\n"), layout, &title);
    assert_eq!(family, [json!("{font.family.heading}"), json!(["Lora"])]);
    let (_, family, ..) = start("next-same-file", &same, &local, &title);
    assert_eq!(family, [json!("{font.family.sans}"), json!(["inherit"])]);
    // Without a font the browser skips the line, and people see the font of the text.
    let none = "export const a = 1;\n";
    let (said, family, tokens, ..) = start("next-none", rules, none, &page.replace("font-display ", ""));
    let words = "  text has Tailwind's own font, because your line with --font-inter needs a variable that no file here sets\n  headings have the font of the text, \
because your line with --font-lora needs a variable that no file here sets\n";
    assert!(said.contains(words), "{said}");
    assert_eq!((family, tokens.len()), (["{font.family.sans}", "{font.family.body}"].map(|v| json!(v)), 0));
    let (said, ..) = start("next-one", &rules.replace("--font-lora", "--font-inter"), none, &page.replace("font-display ", ""));
    assert!(!said.contains("headings have"), "titles have the font of the text there too: {said}");
}

/// The tokens are on `<html>`, and a browser gives no variable of `<body>` to them.
#[test]
fn a_font_on_the_body_is_too_low_for_the_tokens() {
    let start = |name: &str, html: &str, body: &str, css: &str| {
        let app = App::styled(name, css);
        app.write("src/layout.tsx", &format!("import {{ Inter, Lora }} from \"next/font/google\";\nconst inter = Inter({{ variable: \"--font-inter\" }});
const lora = Lora({{ variable: \"--font-lora\" }});\nexport default function Layout({{ children }}) {{ return <html {html}><body {body}>{{children}}</body></html>; }}\n"));
        let class = if css.contains("--font-heading") { "font-heading" } else { "font-display" };
        app.write("src/page.tsx", &format!("export const Page = () => <main><h1 className=\"{class} text-3xl\">Sail</h1><h1 className=\"{class} text-3xl\">Row</h1></main>;\n"));
        app.ok(&["init"]).lines().find(|l| l.starts_with("New titles do not get")).unwrap_or_default().to_string()
    };
    let (both, own) = ("className={`${inter.variable} ${lora.variable}`}", "@theme inline { --font-sans: var(--font-inter); --font-display: var(--font-lora); }\n");
    assert_eq!(start("low", "", both, own), "New titles do not get --font-lora yet: `lora.variable` is on `<body>`, and the tokens are on `<html>`. Put it on `<html>`.");
    assert_eq!(start("high", both, "", own), "");
    let same = own.replace("--font-display", "--font-heading");
    assert_eq!(start("low-same", "", both, &same), start("low", "", both, own));
    assert_eq!(start("low-text", "", both, &own.replace("var(--font-lora)", "var(--font-inter)")), "", "titles have the font of the text, and get that from the page");
}

#[test]
fn new_titles_have_the_size_of_the_ones_that_are_there() {
    let title = |element: &str, class: &str| format!("<{element} className=\"{class}\">Order</{element}>").repeat(3);
    // The size, line height and weight of each style, and what `init` says about titles.
    let of = |name: &str, code: String| {
        let app = App::styled(name, ":root { --line: #ddd; }\n");
        app.write("src/page.tsx", &format!("export const Page = () => <main>{code}</main>;\n"));
        let said = app.ok(&["init"]);
        app.ok(&["check"]);
        let tokens = app.json("design/tokens/semantic.json");
        let style = |path: &str| {
            let t = &tokens.pointer(&format!("/type/{path}")).unwrap();
            let small = t["$extensions"]["dev.strictnull.trueline"]["fluid"]["min"]["value"].as_f64().map(|rem| format!("{rem}-")).unwrap_or_default();
            let weight = t["$value"]["fontWeight"].to_string().replace(['"', '{', '}'], "").replace("font.weight.", "");
            format!("{small}{} {} {weight}", t["$value"]["fontSize"]["value"], t["$value"]["lineHeight"])
        };
        let words = said.split("where it is wrong:\n  ").nth(1).unwrap_or_else(|| panic!("{said}")).split("\n  no button").next().unwrap().to_string();
        let words = if words.contains("title") { words } else { String::new() };
        (["title/lg", "title/md", "heading/md", "heading/sm"].map(style), words, tokens["type"].clone())
    };
    let own = |sizes: [&str; 4]| sizes.map(str::to_string);
    let usual = ["1.875 1.2 semibold", "1.5 1.25 semibold", "1.125 1.35 semibold", "1 1.4 semibold"];

    let (sizes, words, _) = of("titles", [title("h1", "text-xl font-bold"), title("h2", "text-lg"), title("CardTitle", "text-sm font-medium")].concat());
    assert_eq!(sizes, own(["1.25 1.35 bold", "1.125 1.35 regular", "0.875 1.4 medium", "0.875 1.4 medium"]), "nothing below a card is larger");
    assert_eq!(words, "titles are 20px on pages, 18px above sections and 14px on cards (as in your own)");

    // Sizes that grow with the screen do that here too, between the same two.
    let (sizes, words, style) = of("titles-fluid", title("h1", "text-3xl font-black md:text-5xl"));
    assert_eq!((sizes[0].as_str(), words.as_str()), ("1.875-3 1.1 900", "titles are 30px to 48px on pages (as in your own)"));
    assert_eq!(style["title"]["lg"]["$description"], "Page title. Shrinks on small screens.");

    // One style is for dialogs and sections, so it says which it has.
    let (sizes, words, style) = of("titles-shared", [title("DialogTitle", "text-lg font-medium"), title("h2", "text-2xl font-bold")].concat());
    assert_eq!((sizes[1].as_str(), words.as_str()), ("1.125 1.35 medium", "titles are 18px in dialogs (as in your own)"));
    assert_eq!(style["title"]["md"]["$description"], "Dialog title. Titles of sections in this app are 1.5rem with weight 700.");

    // A part of a page has no larger title than the page. The size that the app uses most decides.
    let (page, part) = (title("h1", "text-base"), title("h2", "text-xl"));
    let (sizes, words, _) = of("titles-order", [part.repeat(2), page.clone()].concat());
    assert_eq!(sizes[..2], own(["1.25 1.35 regular", "1.25 1.35 regular", "", ""])[..2]);
    assert!(words.ends_with("\n  titles are 20px on pages, so that no part of a page has a larger one (yours are 16px)"), "{words}");
    let (sizes, words, _) = of("titles-order", [part, page.repeat(2)].concat());
    assert_eq!(sizes[..2], own(["1 1.4 regular", "1 1.4 regular", "", ""])[..2]);
    assert!(words.ends_with("\n  titles are 16px above sections, so that no part of a page has a larger one (yours are 20px)"), "{words}");

    // The text in new components has a size of its own, and no title is smaller than that.
    let (sizes, words, _) = of("titles-small", [title("h1", "text-lg"), title("h2", "text-[13px]"), title("CardTitle", "text-xs")].concat());
    assert_eq!(sizes, own(["1.125 1.35 regular", "0.875 1.4 regular", "0.875 1.4 regular", "0.875 1.4 regular"]));
    let small = "titles are 14px above sections and on cards, so that the text under them is not larger (yours are 13px and 12px)";
    assert_eq!(words, format!("titles are 18px on pages (as in your own)\n  {small}"));

    // When each has another size, or none, nothing is made up.
    let (sizes, words, _) = of("titles-many", ["text-xl", "text-2xl", "text-3xl", "text-4xl"].map(|size| title("h1", size)).concat());
    assert_eq!((sizes, words.as_str()), (own(usual), "no clear size was found for titles on pages (yours are 20px to 36px), so new ones have Trueline's own 30px"));
    // One large title is the top of a landing page.
    let (sizes, words, _) = of("titles-one", "<h1 className=\"text-5xl\">Order</h1>".into());
    assert_eq!((sizes, words.as_str()), (own(usual), "no clear size was found for titles on pages (the only one is 48px), so new ones have Trueline's own 30px"));
    let (sizes, words, _) = of("titles-none", "<h1>Order</h1>".into());
    assert_eq!((sizes, words.as_str()), (own(usual), ""));
}

/// The page can be too dark for the colour of an error. A field shows that colour too, as text and as an icon.
#[test]
fn a_new_component_is_not_to_blame_for_a_faint_design() {
    let app = App::styled("faint", "body { background: #0069a8; color: #ffffff; }\n");
    assert!(app.ok(&["init"]).contains("problems in the app. They are recorded in design/baseline.json"));
    app.ok(&["add", "field"]);
    let said = app.ok(&["check"]);
    assert!(said.contains("contrast-text  color.status.danger.fg on color.surface.page") && !said.contains("The contract of field"), "{said}");
}

/// A title is no smaller than the text under it.
#[test]
fn titles_grow_with_the_text_of_the_page() {
    let sizes = |name: &str, css: &str| {
        let app = App::styled(name, css);
        app.ok(&["init"]);
        let tokens = app.json("design/tokens/semantic.json");
        ["body.md", "body.lg", "heading.sm", "heading.md", "title.md", "title.lg"].map(|style| {
            let (group, name) = style.split_once('.').unwrap();
            tokens["type"][group][name]["$value"]["fontSize"]["value"].as_f64().unwrap()
        })
    };
    assert_eq!(sizes("text-usual", "body { color: #111; }\n"), [1.0, 1.125, 1.0, 1.125, 1.5, 1.875]);
    assert_eq!(sizes("text-17", "body { font-size: 17px; }\n"), [1.0625, 1.1875, 1.0625, 1.1875, 1.5, 1.875]);
    assert_eq!(sizes("text-18", "body { font-size: 18px; }\n"), [1.125, 1.25, 1.125, 1.25, 1.5, 1.875]);
    assert_eq!(sizes("text-20", "body { font-size: 20px; }\n"), [1.25, 1.4375, 1.25, 1.4375, 1.5625, 1.875]);
    assert_eq!(sizes("text-24", "body { font-size: 24px; }\n"), [1.5, 1.6875, 1.5, 1.6875, 1.875, 2.25]);
}

#[test]
fn titles_on_landing_pages_can_have_a_font_of_their_own() {
    let own = "<h1 className=\"font-display text-6xl font-normal tracking-tight\">Plants</h1>";
    let start = |name: &str, large: &str| {
        let app = App::styled(name, "@theme { --font-display: Lora, serif; }\n");
        let page = "<h1 className=\"text-2xl font-semibold\">Orders</h1>".repeat(5);
        app.write("src/page.tsx", &format!("export default function Home() {{ return <main>{page}{large}</main>; }}\n"));
        app.write("src/start.tsx", "import Home from \"./page\";\nrender(<Home/>);\n");
        let said = app.ok(&["init"]);
        app.ok(&["check"]);
        (said, app.json("design/tokens/semantic.json")["type"].clone())
    };
    let (said, style) = start("landing", &own.repeat(2));
    assert!(said.contains("  titles are 24px on pages (as in your own)\n  titles on landing pages have --font-display\n"), "{said}");
    for size in ["lg", "md"] {
        let look = &style["display"][size]["$value"];
        assert_eq!((&look["fontFamily"], &look["fontWeight"]), (&json!("{custom.font-display}"), &json!("{font.weight.regular}")));
        let em = look["letterSpacing"]["value"].as_f64().unwrap() / look["fontSize"]["value"].as_f64().unwrap();
        assert!((em + 0.025).abs() < 1e-4, "`tracking-tight` in a size of its own: {em}");
    }
    assert_eq!(style["title"]["lg"]["$value"]["fontFamily"], "{font.family.heading}");
    // Two that differ say nothing.
    let (said, style) = start("landings", &format!("{own}<h1 className=\"text-6xl font-black\">Tools</h1>"));
    assert!(!said.contains("landing pages"), "{said}");
    assert_eq!(style["display"]["lg"]["$value"]["fontFamily"], "{font.family.heading}");
}
