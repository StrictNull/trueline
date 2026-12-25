//! What the guide for agents says about the app.

use super::App;

/// New parts share tokens where the parts of an app can differ, and then the guide may not say that they are the same.
#[test]
fn the_guide_says_what_the_app_draws_its_own_way() {
    let theme = "@theme { --color-moss: #0f766e; --color-line: #d6e4d6; --color-ink: #1c2a1c; --color-sun: #fde68a; }
body { background: #fdfdf8; color: var(--color-ink); }\n";
    let button = "<button className=\"h-10 rounded-md bg-moss px-4 text-white\">Save</button>";
    // The page has two of everything. What comes back is what `init` says, the lines about these tokens and the parts in the guide.
    let start = |name: &str, css: &str, code: &str| {
        let app = App::styled(&format!("drawn-{name}"), &format!("{theme}{css}"));
        app.write("src/page.tsx", &format!("export default function Home() {{ return <main>{code}{code}{button}{button}</main>; }}\n"));
        app.write("src/start.tsx", "import Home from \"./page\";\nrender(<Home/>);\n");
        let said = app.ok(&["init"]);
        app.ok(&["check"]);
        let guide = app.read("DESIGN.md");
        let about = |class: &str| guide.lines().find_map(|l| l.strip_prefix(&format!("- `{class}`"))).unwrap_or_default().trim_start().to_string();
        let lines = ["h-control-md", "rounded-control", "bg-popover", "bg-sidebar", "bg-selection", "rounded-overlay", "text-foreground", "p-inset-card", "p-gutter", "shadow-raised",
            "text-label-md", "text-body-sm", "text-body-md", "bg-background", "bg-card", "text-title-lg", "text-title-md", "border-input", "p-section",
            "text-display-lg", "text-display-md", "font-body", "font-heading"].map(about);
        let part = |name: &str| guide.split(&format!("\"{name}\": {{ ")).nth(1).unwrap().split(" }").next().unwrap().to_string();
        (said, lines, part("field"), part("dialog"))
    };
    let (said, usual, field, dialog) = start("same", "", "<input className=\"h-10 rounded-md border\" />");
    assert!(!said.contains("fields are"), "{said}");
    assert_eq!(usual[..3], ["(2.5rem): Buttons, inputs and selects.", "(0.375rem): Buttons and fields.", "(#fdfdf8): Dialogs, menus and popovers."].map(String::from));
    assert!(field.contains("rounded") && field.contains("height") && dialog.contains("backgroundColor"), "{field} {dialog}");

    let (said, lines, field, _) = start("fields", "", "<input className=\"h-12 rounded-xl border\" />");
    assert!(said.contains("fields are 48px high and 12px round at the corners, but new ones are like buttons"), "{said}");
    assert_eq!(lines[..2], ["(2.5rem): Buttons. Fields in this app are 3rem high.", "(0.375rem): Buttons. Fields in this app have `rounded-xl`."].map(String::from));
    assert!(!field.contains("rounded") && !field.contains("height"), "{field}");

    // New dialogs have the text of the page, so they cannot have this colour. They can have the next one.
    let (_, lines, _, dialog) = start("dark-dialogs", "", "<dialog className=\"bg-ink p-6 text-white\" />");
    assert_eq!(lines[2], "(#fdfdf8): Menus and popovers. Dialogs in this app have `bg-ink`.");
    assert!(!dialog.contains("backgroundColor"), "{dialog}");
    let (said, lines, _, dialog) = start("dialogs", "", "<dialog className=\"bg-line p-6\" />");
    assert!(said.contains("dialogs are --color-line (used 2 times)") && dialog.contains("backgroundColor"), "{said} {dialog}");
    assert_eq!(lines[2], "(#d6e4d6): Dialogs, menus and popovers.");

    // Menus have the same corner, and one of 24px is not for them.
    let (said, lines, _, dialog) = start("round-dialogs", "", "<dialog className=\"rounded-3xl p-6\" />");
    assert!(said.contains("\n  dialogs are 24px round at the corners, but new ones have a corner of 8px\n"), "{said}");
    assert_eq!((lines[5].as_str(), usual[5].as_str()), ("(0.5rem): Menus and popovers. Dialogs in this app have `rounded-3xl`.", "(0.5rem): Dialogs and menus."));
    assert!(!dialog.contains("rounded"), "{dialog}");
    let (said, lines, _, dialog) = start("usual-dialogs", "", "<dialog className=\"rounded-lg p-6\" />");
    assert!(said.contains("\n  corners of dialogs are --radius-lg (as in your own)\n") && !said.contains("new ones are like"), "{said}");
    assert!(lines == usual && dialog.contains("rounded"), "{dialog}");

    let (said, lines, ..) = start("titles", "", "<h2 className=\"text-lg text-moss\">Late</h2>");
    assert!(said.contains("\n  titles are --color-moss, but new ones have the colour of the text\n"), "{said}");
    assert_eq!(lines[6], "(#1c2a1c): Normal text. Titles in this app have `text-moss`.");
    let (said, lines, ..) = start("dark-titles", "", "<h2 className=\"text-lg text-gray-900\">Late</h2>");
    assert!(!said.contains("titles are --") && lines[..14] == usual[..14], "nobody sees the difference: {said}");

    let (_, lines, ..) = start("sidebar", "", "<aside className=\"h-screen bg-line\" />");
    assert_eq!(lines[3], "(#fafaf9): For a new sidebar. The one in this app has `bg-line`.");
    assert_eq!(start("aside", "", "<aside className=\"bg-line\" />").1, usual, "a box beside a text");

    let (_, lines, ..) = start("selection", "::selection { background: var(--color-sun); }\n", "");
    assert_eq!(lines[4], "(#fde68a): Selected text.");
    let (_, lines, ..) = start("mixed", "::selection { background: color-mix(in oklch, var(--color-sun) 40%, transparent); }\n", "");
    assert_eq!(lines[4], format!("{} This app has a colour of its own for it, in `::selection`.", usual[4]));

    // The page has its colour from a rule, and a new value of the token does not change that rule.
    let twice = "It is written out on the page too, so change it in both places.";
    assert_eq!(usual[13], format!("(#fdfdf8): The page itself. {twice}"));
    let (said, lines, ..) = start("written-out", "body { color: #223322; }\n", "");
    assert!(said.contains("\n  text is #223322 (as in body, and it is still written out there, so change it in both places)\n"), "{said}");
    assert_eq!(lines[6], format!("(#223322): Normal text. {twice}"));
    let (said, lines, ..) = start("named", "@theme { --color-paper: #fafaf0; }\nhtml body { background: red; }\nbody { background: var(--color-paper); }\n", "");
    assert!(said.contains("\n  the page is --color-paper (as in body)\n") && lines[13] == "(#fafaf0): The page itself.", "{said} {}", lines[13]);

    // Menus, the space inside dialogs, and the edge of a page.
    let (said, lines, ..) = start("round-menus", "", "<Menu.Popup className=\"absolute rounded-sm border p-1\" />");
    assert!(said.contains("\n  corners of menus are --radius-sm (as in your own)\n") && !said.contains("new ones are like"), "{said}");
    assert_eq!(lines[5], "(0.25rem): Dialogs and menus.");
    let (said, lines, _, dialog) = start("both-round", "", "<Menu.Popup className=\"absolute rounded-sm border p-1\" /><dialog className=\"rounded-3xl p-10\" />");
    assert!(said.contains("\n  dialogs are 24px round at the corners, and menus 4px round at the corners, but new ones share a corner of 8px\n"), "{said}");
    assert!(said.contains("\n  dialogs have 40px of space inside, but new ones are like cards\n"), "{said}");
    assert_eq!(lines[5], "(0.5rem): New dialogs and menus. Dialogs in this app have `rounded-3xl`, and menus have `rounded-sm`.");
    assert_eq!(lines[7], "(1.5rem): Padding inside cards. Dialogs in this app have 2.5rem.");
    assert!(dialog.contains("rounded") && !dialog.contains("padding"), "the corner is for new ones: {dialog}");
    // Text can also be larger than usual, without a word of the page about it.
    let texts = |n: usize| format!("{}<p>Hi</p>", "<p className=\"text-lg\">Hi</p>".repeat(n));
    assert_eq!(start("larger-text", "", &texts(8)).1[12], "(1rem, 400): Normal reading text. Most text in this app is larger, often 1.125rem, as in `text-body-lg`.");
    assert_eq!(start("few-larger-texts", "", &texts(4)).1[12], usual[12]);
    let (said, lines, ..) = start("edge", "", "<div className=\"mx-auto max-w-5xl px-5 sm:px-8\"><p>Hi</p></div>");
    assert!(said.contains("\n  the edge of a page is 20px (yours is 32px on a wide screen)\n"), "{said}");
    assert_eq!(lines[8], "(1.25rem): Page edge on a phone. On a wide screen, pages in this app have 2rem.");
    let (said, lines, ..) = start("two-edges", "", "<div className=\"mx-auto max-w-5xl px-4\" /><div className=\"mx-auto max-w-5xl px-8\" />");
    assert_eq!(lines[8], "(1.5rem): Page edge of a new page.");
    assert!(said.contains("the edge of a page (now 1.5rem)"), "{said}");

    // The shadow of a card, capitals on buttons, and the size of the text.
    let card = |shadow: &str| format!("<div className=\"rounded-xl border bg-white p-6{shadow}\"><p>Hi</p></div>");
    assert_eq!(start("flat-cards", "", &card("")).1[9], ": New cards. Those in this app have no shadow.");
    assert_eq!(start("high-cards", "", &card(" shadow-lg")).1[9], ": New cards. Those in this app have `shadow-lg`.");
    assert_eq!(start("most-cards", "", &(card(" shadow-lg").repeat(4) + &card(""))).1[9], ": New cards. Most of those in this app have `shadow-lg`.");
    // Something with the name of a card that has no shadow says nothing about those that have one, and a dark one nothing about light ones.
    let panel = ".panel-dark { background: #1c2a1c; color: white; }\n";
    let panels = format!("<div className=\"panel-dark rounded-xl p-6\"><p>Hi</p></div>{}", card(" shadow-lg").replace("bg-white", "bg-line").repeat(4));
    let (said, lines, ..) = start("dark-panels", panel, &panels);
    assert!(said.contains("\n  cards are --color-line (used 8 times)\n"), "{said}");
    assert_eq!(lines[9], ": New cards. Those in this app have `shadow-lg`.");
    // The page shows through these, so no colour is theirs.
    let (said, lines, ..) = start("glass", "@utility glass { background: rgb(255 255 255 / 0.56); }\n", &card("").replace("bg-white", "glass").repeat(2));
    assert!(said.contains("nothing clear was found for the colour of cards"), "{said}");
    assert_eq!(lines[14], "(#fdfdf8): Cards and panels. Many in this app have `glass`, which lets the page through.");
    let lines = start("glass-dialogs", "", "<dialog className=\"bg-white/92 p-6\" />").1;
    assert_eq!(lines[2], "(#fdfdf8): Menus and popovers. Dialogs in this app have `bg-white/92`, which lets the page through.");
    let (said, lines, ..) = start("capitals", "button { text-transform: uppercase; letter-spacing: 0.1em; }\n", "");
    assert!(said.contains("\n  your buttons are in capitals with 0.1em between the letters, and new ones are not\n"), "{said}");
    assert!(lines[10].ends_with(": Buttons, fields and tabs. Buttons in this app are in capitals with 0.1em between the letters."), "{}", lines[10]);
    // A paler button would make the text on it too faint, so new ones go the other way.
    let hover = |class: &str| button.replace("text-white", &format!("text-white {class}")).repeat(2);
    assert!(start("paler", "", &hover("hover:bg-moss/80")).0.contains("\n  your main button gets paler under the pointer, and new ones darker, so that their text stays readable\n"));
    assert!(!start("darker", "", &hover("hover:bg-ink")).0.contains("under the pointer"));
    let (said, lines, ..) = start("capital-titles", ".display { text-transform: uppercase; font-weight: 900; }\n", "<h1 className=\"display text-5xl\">Order</h1>");
    assert!(said.contains("\n  titles on pages are in capitals, and new ones are not\n"), "{said}");
    assert_eq!(lines[15], "(3rem, 900): Page title. Those in this app are in capitals.");
    // Dialogs decide about this style, and it still says that it shrinks.
    let both = "<h2 className=\"text-2xl font-semibold sm:text-3xl\">Late</h2>".repeat(4) + "<Dialog><DialogTitle className=\"text-3xl font-semibold\">Go</DialogTitle></Dialog>";
    assert_eq!(start("two-kinds", "", &both).1[16], "(1.875rem, 600): Section title. Shrinks on small screens. Titles of dialogs in this app are 1.875rem with weight 600.");
    let (said, lines, ..) = start("small-text", "body { font-size: 13px; }\n", "");
    assert!(said.contains("\n  text in components is 13px (as on the page)\n"), "{said}");
    assert_eq!(lines[11..13], ["(0.8125rem, 400): Normal text of this app, and supporting text.", "(1rem, 400): Long texts to read. Normal text in this app is 13px, as in `text-body-sm`."].map(String::from));
    let (said, lines, ..) = start("large-text", "body { font-size: 18px; }\n", "");
    assert!(said.contains("\n  normal text is 18px (as on the page)\n") && lines[12] == "(1.125rem, 400): Normal reading text.", "{said} {}", lines[12]);
    let (said, lines, ..) = start("tiny-text", "body { font-size: 10px; }\n", "");
    assert!(said.contains("\n  text in components is 12px (the page has 10px, and that is hard to read)\n"), "{said}");
    assert_eq!(lines[12], "(1rem, 400): Long texts to read. Normal text in this app is 10px, and new parts have `text-body-sm`.");

    // The edge of a field, by the class that the theme has for it.
    let edges = ": Edges of inputs, checkboxes and outline buttons.";
    assert!(usual[17].ends_with(edges) && usual[18].ends_with(": Between sections of a new page."), "{usual:?}");
    for (name, class) in [("pale-fields", "border-line"), ("pale-fields-bracket", "border-[var(--color-line)]")] {
        let lines = start(name, "", &format!("<input className=\"h-10 rounded-md border {class}\" />")).1;
        assert!(lines[17].ends_with(&format!("{edges} Fields in this app have `border-line`, which is paler than the 3:1 that WCAG asks for.")), "{}", lines[17]);
    }
    assert!(start("strong-fields", "", "<input className=\"h-10 rounded-md border border-moss\" />").1[17].ends_with(edges));
    // Pages can agree about their edge on a phone only.
    let (said, lines, ..) = start("edges-apart", "", "<div className=\"mx-auto max-w-5xl px-5 sm:px-8\" /><div className=\"mx-auto max-w-5xl px-5 sm:px-12\" />");
    assert!(said.contains("\n  the edge of a page is 20px (as in your own on a phone)\n"), "{said}");
    assert_eq!(lines[8], "(1.25rem): Page edge on a phone. On a wide screen, pages in this app do not all have the same.");
    // A font without a variable stays in the stylesheet too.
    let fonts = "body { font-family: \"Nunito\", sans-serif; }\n.font-heading { font-family: \"Lora\", serif; }\n";
    let lines = start("two-fonts", fonts, "<h1 className=\"font-heading text-3xl\">Order</h1>").1;
    assert_eq!(lines[21..], [
        "(Nunito): Font of the text. It is written out on the page too, so change it in both places.",
        "(Lora): Font of titles. It is written out in `.font-heading` too, so change it in both places.",
    ].map(String::from));
    let lines = start("theme-font", "@theme { --font-sans: \"Nunito\", sans-serif; }\nbody { font-family: \"Nunito\", sans-serif; }\n", "").1;
    assert_eq!(lines[21], "(Nunito): Font of the text. It is written out on the page too, so change it in both places.", "the font of the theme is there twice too");
    assert_eq!(start("named-font", "@theme { --font-sans: \"Nunito\", sans-serif; }\nbody { font-family: var(--font-sans); }\n", "").1[21], usual[21]);
    // Text of the page that is not as thin as a browser makes it.
    let (said, lines, ..) = start("medium-text", "body { font-weight: 500; }\n", "");
    assert!(said.contains("\n  normal text has a weight of 500 (as on the page)\n"), "{said}");
    assert!(lines[11].starts_with("(0.875rem, 500): ") && lines[12].starts_with("(1rem, 500): ") && usual[12].starts_with("(1rem, 400): "), "{:?}", &lines[11..13]);
    // No text style sets the shape of the letters, so the class of the app for it goes on new titles too.
    let poster = "@utility poster { font-variation-settings: \"SOFT\" 100; }\n.wide { font-stretch: 125%; }\n";
    let titles = |class: &str| format!("<h1 className=\"{class} text-4xl\">Order</h1><h2 className=\"{class} text-2xl\">Lines</h2><h3 className=\"text-lg\">Total</h3>");
    let (said, lines, ..) = start("letters", poster, &titles("poster"));
    assert!(said.contains("\n  titles have .poster, which also sets the shape of the letters, and new ones do not\n"), "{said}");
    assert!(lines[15..17].iter().all(|line| line.ends_with("Titles in this app also have `.poster`, for the shape of their letters.")), "{:?}", &lines[15..17]);
    assert!(start("letters-rule", poster, &titles("wide")).1[15].contains("`.wide`"));
    // Only the titles of pages have it here.
    let pages = "<><main><h1 className=\"poster text-4xl\">Order</h1><section><h2 className=\"text-2xl\">Lines</h2></section></main><main><h1 className=\"poster text-4xl\">Team</h1></main></>";
    let (said, lines, ..) = start("letters-page", poster, pages);
    assert!(said.contains("\n  titles of pages have .poster, which also sets the shape of the letters, and new ones do not\n"), "{said}");
    assert_eq!([15, 16].map(|i| lines[i].contains("`.poster`")), [true, false], "{:?}", &lines[15..17]);
    // Titles that are thinner than the text of the page.
    let (_, lines, ..) = start("thin-titles", "body { font-weight: 500; }\nh1, h2, h3 { font-weight: 400; }\n", "<h1 className=\"text-4xl\">Order</h1><h2 className=\"text-xl\">Lines</h2><h2 className=\"text-xl\">Total</h2>");
    assert!([15, 16, 19, 20].iter().all(|i| lines[*i].contains("rem, 400): ")) && lines[12].contains("rem, 500): "), "{lines:?}");
    assert!(!start("letters-one", poster, "<h1 className=\"poster text-4xl\">Order</h1><h1 className=\"text-4xl\">Team</h1>").1[15].contains("poster"), "one of two");
    // The style for the top of a landing page, and titles without a usual size.
    let lines = start("large-titles", "", "<h1 className=\"text-4xl font-black sm:text-6xl\">Order</h1>").1;
    assert!(lines[19].ends_with(" Those in this app are 3.75rem.") && !lines[20].contains("Those in this app"), "{:?}", &lines[19..21]);
    let lines = start("many-titles", "", &["text-xl", "text-2xl", "text-3xl", "text-4xl"].map(|size| format!("<h1 className=\"{size}\">Order</h1>")).concat()).1;
    assert!(lines[15].ends_with(": Page title. Titles of pages in this app are 1.25rem to 2.25rem, with no usual size."), "{}", lines[15]);
    // The guide asks for sentence case, and says where the capitals come from.
    let app = App::styled("drawn-voice", &format!("{theme}button {{ text-transform: uppercase; }}\n"));
    app.write("src/app.tsx", &format!("export function App() {{ return <main>{button}{button}</main>; }}\n"));
    app.ok(&["init"]);
    let guide = app.read("DESIGN.md");
    let case = guide.lines().find_map(|l| l.strip_prefix("- **Case:** ")).unwrap_or_default();
    assert_eq!(case, "Write every text in sentence case. Buttons in this app get their capitals from a class.");
}
