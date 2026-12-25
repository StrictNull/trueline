use super::imports::{around, declarations_inside, imports, inside};
use super::theme::Theme;
use super::{comments, declarations, has_global_focus_style, without_comments, without_strings};

#[test]
fn words_in_quotes_say_nothing() {
    for (value, want) in [
        ("var(--a) \"var(--b)\" var(--c)", "var(--a) \"        \" var(--c)"), ("'#fff'", "'    '"), ("'it\\'s #fff' #000", "'          ' #000"),
        ("\"\"", "\"\""), ("'ø' x", "'  ' x"), ("it's #fff", "it's #fff"), ("'a' it's", "' ' it's"), ("#fff", "#fff"),
    ] {
        assert_eq!(without_strings(value), want, "{value}");
        assert_eq!(without_strings(value).len(), value.len());
    }
}

#[test]
fn an_import_can_ask_something_of_its_file() {
    for (behind, want) in [
        ("", vec![]), (" ", vec![]), ("layer(base)", vec!["@layer base"]), ("layer", vec!["@layer"]), ("print", vec!["@media print"]),
        ("screen and (min-width: 2000px)", vec!["@media screen and (min-width: 2000px)"]), ("print, (width >= 40rem)", vec!["@media print, (width >= 40rem)"]),
        ("supports(display: grid)", vec!["@supports (display: grid)"]), ("supports((a: b) and (c: d))", vec!["@supports (a: b) and (c: d)"]),
        ("layer(kit.base) supports(display: grid) print", vec!["@supports (display: grid)", "@media print", "@layer kit.base"]),
        ("source(none)", vec![]), ("layer(theme) theme(static) prefix(tw) important", vec!["@layer theme"]),
    ] {
        assert_eq!(around(behind), want, "{behind}");
    }
    let blocks = around("layer(base) print");
    let own = declarations_inside(&blocks, ":root { --a: 1 }");
    assert_eq!((own[0].context.clone(), own[0].offset), (vec!["@media print".into(), "@layer base".into(), ":root".into()], 8));
    let read = declarations(&inside(&blocks, ":root { --a: 1 } /* end */"));
    assert_eq!((read.len(), &read[0].context), (1, &own[0].context), "as text it says the same");
    assert_eq!(inside(&[], "a {}"), "a {}");
    // Windows editors put a mark in front of a file, and it is no part of a selector.
    assert_eq!(inside(&["@layer base".into()], "\u{feff}a {}"), inside(&["@layer base".into()], "a {}"));
}

#[test]
fn every_way_to_import_a_file() {
    let css = "\u{feff}/* @import \"no.css\"; */
@charset \"utf-8\";
@layer theme, base;
@import \"tailwindcss\" /* @import 'no.css'; */;
@import './one.css' layer(base) /* wide; */ print;
@import url(\"./two.css\") screen;
@import url( three.css?a;b ) ;
@import\"four.css\";@import /* here */ URL('five.css') layer;
@import url(https://x.com/a:wght@400;500&b);
@custom-variant dark (&:is(.dark *));
@theme { --a: \"} @import 'no.css';\"; .b { @import \"no.css\"; } }
@import url(\"late-url.css\");
@import \"late.css\" layer(base);
.a { content: \"{\"; } /* @import \"no.css\"; */
@import 'last.css'";
    let of = |tailwind: u32| imports(css, tailwind).into_iter().map(|i| format!("{} {}{}", i.name, i.around.join(" "), if i.is_late { " late" } else { "" })).collect::<Vec<_>>();
    let first = ["tailwindcss ", "./one.css @media print @layer base", "./two.css @media screen", "three.css?a;b ", "four.css ", "five.css @layer", "https://x.com/a:wght@400;500&b "];
    assert_eq!(of(4), [&first[..], &["late.css @layer base late", "last.css  late"]].concat());
    assert_eq!(of(3), [&first[..], &["late-url.css  late", "late.css @layer base late", "last.css  late"]].concat());
    let places: Vec<&str> = imports(css, 4).into_iter().map(|i| &css[i.place]).collect();
    assert_eq!((places[1], places[4], places[8]), ("@import './one.css' layer(base) /* wide; */ print;", "@import\"four.css\";", "@import 'last.css'"));
    for none in ["", "@import", "@import;", "@import \"\";", "@important \"a.css\";", "/* @import \"a.css\";", "a { @import \"a.css\"; }", "@import \"a.css\" {}"] {
        assert_eq!(imports(none, 4), [], "{none}");
    }
    // Without its other half a quote ends with the line, and a block with the file.
    assert_eq!(imports("a { content: \"x; }\n}\n@import \"b.css\";", 4)[0].name, "b.css");
    assert_eq!(imports("a { @media print { }\n@import \"b.css\";", 4), []);
}

#[test]
fn a_comment_in_quotes_is_text() {
    let css = "@source \"../packages/*/src\"; /* it's */ a { --x: '/* no */'; --y: \"a\\\"/*b\"; }\nb { --z: ' /* yes */\n} /* open";
    let found: Vec<&str> = comments(css).into_iter().map(|place| &css[place]).collect();
    assert_eq!(found, ["/* it's */", "/* open"], "a quote that stays open ends with its line");
    let plain = without_comments(css);
    assert_eq!((plain.len(), plain.matches('\n').count()), (css.len(), 2));
    assert_eq!(plain.replace("          ", ""), css.replace("/* it's */", "").replace("/* open", "       "));
    let names: Vec<String> = declarations("@source \"../*/src\";\n:root { --a: 1; }\n/* end */").into_iter().map(|d| d.name).collect();
    assert_eq!(names, ["--a"]);
}

const CSS: &str = r#"
@import "tailwindcss";
/* :root { --ghost: red; } */
@theme inline { --color-primary: var(--primary); --color-ink: var(--shop-ink); --color-lost: var(--nope, #123456); }
:root { --primary: oklch(0.6 0.12 150); --icon: url("data:a;b}c"); --radius: 0.5rem }
.dark { --primary: oklch(0.72 0.12 47) !important; }
.party { --primary: #ff0000; }
.dark .party { --primary: #00ff00; }
.card { --pad: 4px; }
@media print { :root { --primary: black; } }
@layer base { :root { --shop-ink: #222; } }
@layer base { [data-theme="dark"] { --shop-ink: #eee; --primary: #000; } }
"#;

fn theme() -> Theme {
    Theme::parse(CSS)
}

#[test]
fn a_line_that_clears_a_part_of_the_theme() {
    let t = Theme::parse("@theme { --color-red-500: red; --radius-md: 6px; --color-*: initial; --color-ink: #111; }");
    assert_eq!(t.everywhere().into_iter().collect::<Vec<_>>(), ["--color-ink", "--radius-md"]);
    assert_eq!(t.utilities["--color-*"], "initial");
    assert_eq!(Theme::parse(".x { --a: 1 } .dark { --b: 1 } :root { --c: 1 }").everywhere().into_iter().collect::<Vec<_>>(), ["--b", "--c"]);
}

#[test]
fn scanner_survives_strings_and_comments() {
    let d = declarations(CSS);
    assert!(d.iter().all(|d| d.name != "--ghost"));
    assert_eq!(d.iter().find(|d| d.name == "--icon").unwrap().value, r#"url("data:a;b}c")"#);
    assert_eq!(d.iter().find(|d| d.name == "--radius").unwrap().value, "0.5rem");
    let p = d.iter().find(|d| d.name == "--primary").unwrap();
    assert!(CSS[p.offset..].starts_with("--primary: oklch(0.6 "));
}

#[test]
fn global_focus_styles() {
    assert!(has_global_focus_style(":focus-visible { outline: none; box-shadow: var(--ring); }"));
    assert!(has_global_focus_style("*:focus-visible { outline: 2px solid red; }"));
    assert!(!has_global_focus_style("@layer base { :focus-visible { outline: 2px solid red; } }"));
    assert!(!has_global_focus_style(":focus-visible { outline: none; }"));
    assert!(!has_global_focus_style(".input:focus-visible { box-shadow: 0 0 0 2px red; }"));
}

#[test]
fn finds_modes_and_ignores_component_variables() {
    let t = theme();
    let names: Vec<String> = t.modes(|v| v == "--primary").into_iter().map(|m| m.name).collect();
    assert_eq!(names, ["light", "dark", "party", "party-dark"]);
    // The way back to the default, for one part of a page.
    let t = Theme::parse(":root { --a: red; } [data-contrast=\"more\"] { --a: blue; } [data-contrast=\"standard\"] { --a: red; }");
    let names: Vec<String> = t.modes(|_| true).into_iter().map(|m| m.name).collect();
    assert_eq!(names, ["default", "contrast-more"]);
}

#[test]
fn colours_follow_the_mode() {
    let t = theme();
    let hex: Vec<String> = t
        .modes(|v| v == "--primary")
        .iter()
        .map(|m| t.utility_color(m, "primary").unwrap().hex())
        .collect();
    assert_eq!(hex, ["#439458", "#e28c61", "#ff0000", "#00ff00"]);
    let m = &t.modes(|_| false)[1];
    assert_eq!(t.utility_color(m, "ink").unwrap().hex(), "#eeeeee");
    assert_eq!(t.utility_color(m, "lost").unwrap().hex(), "#123456");
    assert!(t.utility_color(m, "unknown").is_none());
}

#[test]
fn dark_in_other_words() {
    let night = |css: &str| -> Vec<(String, String)> {
        let t = Theme::parse(css);
        t.modes(|_| true).iter().map(|m| (m.name.clone(), t.raw(m, "--a").unwrap_or("nothing").to_string())).collect()
    };
    let both = [("light".to_string(), "1".to_string()), ("dark".into(), "2".into())];
    for css in [
        ":root { --a: 1 } @media (prefers-color-scheme:dark) { :root { --a: 2 } }",
        ":root { --a: 1; @variant dark { --a: 2 } }",
        "@custom-variant dark (&:is(.dark *, .dark)); :root { --a: 1; @variant dark { --a: 2 } }",
        ":root { --a: 1; &.dark { --a: 2 } }",
        ":root { --a: 1 } @media (prefers-color-scheme: dark) { :root:not([data-theme=\"light\"]) { --a: 2 } } :root[data-theme=\"dark\"] { --a: 2 }",
        ":root { --a: 1; @variant md { --a: 3 } } .dark { --a: 2 } @supports not (color: lab(0 0 0)) { :root { --a: 4 } }",
    ] {
        assert_eq!(night(css), both, "{css}");
    }
    let light = ":root { --a: 2 } @media (prefers-color-scheme: light) { :root { --a: 1 } }";
    assert_eq!(night(light), [both[1].clone(), both[0].clone()], "dark is the default here");
    // The same class on the same element, and one of them in a layer.
    assert_eq!(night(":root { --a: 1 } @layer base { .dark { --a: 2 } }")[1].1, "1");
}

#[test]
fn a_dark_mode_with_a_name_of_its_own() {
    let names = |t: &Theme| t.modes(|v| v == "--background").into_iter().map(|m| m.name).collect::<Vec<_>>();
    let css = ":root { --background: white; } .dusk { --background: black; }";
    let mut t = Theme::parse(css);
    assert_eq!(names(&t), ["default", "dusk"]);
    let dusk = t.modes(|v| v == "--background").remove(1);
    t.make_dark(&dusk);
    assert_eq!(names(&t), ["light", "dark"]);
    assert_eq!(t.raw(&t.modes(|_| true)[1], "--background"), Some("black"));
    let variant = Theme::parse(&format!("@custom-variant dark (&:where(.dusk, .dusk *));\n{css}"));
    assert_eq!(names(&variant), ["light", "dark"], "the variant says what it is");
}

#[test]
fn a_light_block_that_repeats_the_root_is_no_theme_of_its_own() {
    let t = Theme::parse(":root { --background: white } .light { --background: white } .dark { --background: black }");
    let names: Vec<_> = t.modes(|_| true).into_iter().map(|m| (m.name, m.is_default)).collect();
    assert_eq!(names, [("light".into(), true), ("dark".into(), false)]);
    // Colours with names of their own count too.
    let t = Theme::parse(":root { --ink: white } .light { --ink: black }");
    let names: Vec<_> = t.modes(|_| false).into_iter().map(|m| (m.name, m.is_default)).collect();
    assert_eq!(names, [("dark".into(), true), ("light".into(), false)]);
}

/// A part that stays light on a dark page is light on a light page too, so what follows its colours is as well.
#[test]
fn a_part_that_repeats_the_light_colours() {
    let names = |css: &str| Theme::parse(&format!(":root {{ --background: white; --ink: black }} .dark {{ --background: black; --ink: white }} {css}"))
        .modes(|_| true).into_iter().map(|m| m.name).collect::<Vec<_>>();
    assert_eq!(names(".receipt { --background: white; --ink: black }"), ["light", "dark", "receipt", "receipt-dark"]);
    assert_eq!(names(".inverse { --background: black; --ink: white }"), ["light", "dark", "inverse"]);
    assert_eq!(names(".receipt { --background: red }"), ["light", "dark", "receipt", "receipt-dark"]);
}

#[test]
fn a_dark_mode_that_only_classes_have() {
    let mut t = Theme::parse(":root { --background: white }");
    t.add_dark();
    let modes = t.modes(|_| true);
    assert_eq!(modes.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["light", "dark"]);
    assert_eq!(t.raw(&modes[1], "--background"), Some("white"), "no variable changes in it");
}

#[test]
fn dark_first_themes() {
    let t = Theme::parse("@theme { --color-ink: #111 } .light { --color-ink: #111 } .dark { --color-ink: #eee }");
    assert_eq!(t.modes(|_| true)[0].name, "light", "the theme is on the page too");
    for css in [
        ":root { --background: #000 } [data-theme='light'] { --background: #fff }",
        ":root { --background: #123 } .dark { --background: #000 } .light { --background: #fff }",
    ] {
        let t = Theme::parse(css);
        let got: Vec<_> = t.modes(|_| true).iter().map(|m| (m.name.clone(), t.utility_color(m, "background").unwrap().hex())).collect();
        assert_eq!(got, [("dark".into(), "#000000".into()), ("light".into(), "#ffffff".into())], "{css}");
    }
    for css in [
        ":root, .light { --background: #fff } .dark { --background: #000 }",
        // One of them is set again later, by hand or by another tool.
        ":root, .light { --background: #fff; --ink: #000 } .dark { --background: #000; --ink: #fff } :root { --background: #eee }",
        // The system can also change what has nothing to do with the dark theme.
        ":root { --background: #fff } .dark { --background: #000 } @media (prefers-color-scheme: light) { :root { --shade: #0001 } }",
    ] {
        assert_eq!(Theme::parse(css).modes(|_| true)[0].name, "light", "{css}");
    }
    // The page always has one of the two classes here.
    let t = Theme::parse(":root { --line: 1px } .light { --background: #fff } .dark { --background: #000; --line: 2px }");
    let got: Vec<_> = t.modes(|_| true).iter().map(|m| (m.name.clone(), t.raw(m, "--background").map(str::to_string))).collect();
    assert_eq!(got, [("light".into(), Some("#fff".into())), ("dark".into(), Some("#000".into()))]);
    assert_eq!(t.overrides(&t.modes(|_| true)[0]).get("--background"), Some(&"#fff"));
}

#[test]
fn a_brand_in_light_and_dark() {
    // The dark theme is on the page itself, and nothing says `.dark`.
    let t = Theme::parse(":root { --background: #000 } .light { --background: #fff } [data-brand=\"festival\"] { --ink: #abc }");
    assert_eq!(t.modes(|_| true).iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["dark", "light", "brand-festival", "brand-festival-dark"]);
}

/// A setting goes on top of the theme that a page starts with, and on top of the other one. Another theme takes their place.
#[test]
fn settings_on_top_of_a_design_that_starts_dark() {
    let t = Theme::parse(":root, .dark { --background: #000 } .light { --background: #fff } [data-season=\"festival\"] { --ink: #abc } .party { --ink: #cba }");
    let modes = t.modes(|_| true);
    let got: Vec<_> = modes.iter().map(|m| (m.name.as_str(), m.is_dark(), m.is_setting(), t.raw(m, "--background").unwrap_or_default())).collect();
    assert_eq!(got[..2], [("dark", true, false, "#000"), ("light", false, false, "#fff")]);
    assert_eq!(got[2..4], [("party", true, false, "#000"), ("party-dark", true, false, "#000")]);
    assert_eq!(got[4..], [("season-festival", true, true, "#000"), ("season-festival-dark", true, true, "#000")]);
    let light = modes[4].over(&modes[1]);
    assert_eq!((light.name.as_str(), light.is_dark(), t.raw(&light, "--background"), t.raw(&light, "--ink")), ("season-festival", false, Some("#fff"), Some("#abc")));
}

#[test]
fn tailwind_3_triples_and_loops() {
    let t = Theme::parse(":root{--primary: 24.6 95% 53.1%; --a: var(--b); --b: var(--a); --c: hsl(var(--primary) / 0.5)}");
    let m = &t.modes(|_| false)[0];
    assert_eq!(m.name, "default");
    assert_eq!(t.utility_color(m, "primary").unwrap().hex(), "#f97316");
    assert_eq!(t.color(m, "var(--c)").unwrap().hex(), "#f9731680");
    assert!(t.color(m, "var(--a)").is_none());
}
