use super::kinds::{fills_screen, height_of_text};
use super::selectors::{When, selectors};
use super::{Part, parts_of};
use crate::look::paint::with;
use crate::look::paint::{INHERIT, PILL, Slot, WHOLE};

#[test]
fn text_and_the_space_around_it_give_a_height() {
    let theme = |css: &str| format!(":root {{ --leading-tight: 1.25; {css} }}");
    let high = |css: &str, list: &str, line: Option<&str>| with(&theme(css), |own| height_of_text(list, line, own));
    for (list, want) in [
        ("px-4 py-2 text-sm", Some(2.25)), ("border px-4 py-2 text-sm", Some(2.375)), ("p-3 text-base", Some(3.0)),
        ("py-2 text-sm/6", Some(2.5)), ("py-2 text-base leading-tight", Some(2.25)), ("py-2 text-base leading-5", Some(2.25)),
        ("py-2 text-sm leading-none", Some(1.875)), ("px-4 text-sm", None), ("py-2 font-medium", None), ("py-2 hover:text-sm", None),
        ("py-2 text-base md:text-sm", Some(2.25)), ("py-2 md:text-sm", Some(2.25)), ("py-2 sm:py-1.5 text-base sm:text-sm/6", Some(2.25)),
    ] {
        assert_eq!(high("", list, None), want, "{list}");
    }
    assert_eq!(high("", "py-3 text-sm", Some("1")), Some(2.375), "a rule for the lines wins from the class");
    assert_eq!(high("--text-sm: 1rem; --text-sm--line-height: 1.5;", "py-2 text-sm", None), Some(2.5), "an app can have sizes of its own");
}

#[test]
fn a_line_of_a_stylesheet_is_about_an_element_in_a_theme() {
    let of = |context: &[&str]| selectors(&context.iter().map(|c| c.to_string()).collect::<Vec<_>>());
    let one = |name: &str, when: When| vec![(name.to_string(), when)];
    assert_eq!(of(&["@layer base", "html, body"]), [one("html", When::Always), one("body", When::Always)].concat());
    // An older browser gets something else, and nobody looks at that one.
    assert_eq!(of(&["@supports not (backdrop-filter: blur(1px))", ".card"]), []);
    assert_eq!(of(&["@supports (backdrop-filter: blur(1px))", ".card"]), one(".card", When::Always));
    for dark in [".dark .card", "[data-theme=\"dark\"] .card", "html.dark .card"] {
        assert_eq!(of(&[dark]), one(".card", When::Dark), "{dark}");
    }
    for (inside, when) in [
        ("@media (prefers-color-scheme: dark)", When::Dark), ("@variant dark", When::Dark), ("@media (prefers-color-scheme:light)", When::Light),
    ] {
        assert_eq!(of(&[".card", inside]), one(".card", when), "{inside}");
    }
    assert_eq!((of(&[".dark"]), of(&["html[data-theme='dark']"])), (one(":root", When::Dark), one("html", When::Dark)));
    assert_eq!((of(&["@utility btn", "&:hover"]), of(&[".btn", "&.big"])), (one(".btn:hover", When::Always), one(".btn.big", When::Always)));
    assert_eq!(of(&["@media (width >= 40rem)", ".card"]), [], "it depends on the screen");
}

#[test]
fn lists_belong_to_the_button_that_names_them() {
    let looks = "export const kinds = { primary: \"bg-fern\", quiet: \"border\" };\nexport const sizes = { sm: \"h-8\", md: \"h-11\", lg: \"h-14\" };\n";
    let button = "import { kinds, sizes } from './looks';\nexport function Button({ kind = 'primary', size = 'md' }) {\n  const base = 'rounded-full';
  return <button className={`${base} ${kinds[kind]} ${sizes[size]}`}>Save</button>;\n}\n";
    let avatar = "const sizes = { sm: 'size-8', md: 'size-12' };\nexport const Avatar = ({ size }) => <img className={sizes[size]} />;
const Page = () => <><Button/><Button/><Avatar/></>;\n";
    let parts = parts_of("@theme { --color-fern: #0f766e; }", &[("looks.ts", looks), ("button.tsx", button), ("page.tsx", avatar)], "");
    let mine: Vec<&Part> = parts.lists.iter().filter(|p| p.home.is_some()).collect();
    assert!(mine.iter().all(|p| p.home == mine[0].home && p.is_button), "all of one button: {mine:#?}");
    let of = |size| mine.iter().filter(|p| p.size == size).filter_map(|p| Some((p.get(Slot::Height, false, false)?, p.is_usual))).collect::<Vec<_>>();
    assert_eq!((of(Some("sm")), of(None), of(Some("lg"))), (vec![("2rem", false)], vec![("2.75rem", true)], vec![("3.5rem", false)]));
    assert!(mine.iter().any(|p| p.is_usual && p.uses == 2 && p.get(Slot::Corner, false, false) == Some(PILL)), "what is in `base` is there always");
}

#[test]
fn two_boxes_side_by_side_do_not_hide_each_other() {
    let code = "const Pair = () => <><div className=\"rounded-lg border p-4\"><p/></div><div className=\"rounded-3xl border p-8\"><p/></div></>;
const Page = () => <><Pair/><Pair/><Pair/></>;";
    let parts = parts_of("", &[("app.tsx", code)], "");
    let shown = |class| parts.lists.iter().find(|p| p.text.contains(class)).map(|p| p.shows(Slot::Corner, false));
    assert_eq!((shown("rounded-lg"), shown("rounded-3xl")), (Some(3), Some(3)));
}

#[test]
fn what_fills_the_screen_and_is_no_dialog() {
    for (list, want) in [
        ("min-h-screen bg-white", true), ("flex h-dvh", true), ("min-h-[100vh]", true), ("min-h-[calc(100dvh-4rem)]", true), ("lg:min-h-screen", false),
        ("h-full", false), ("h-[80vh]", false), ("fixed inset-0 h-screen bg-black", false), ("absolute min-h-screen", false),
    ] {
        assert_eq!(fills_screen(list), want, "{list}");
    }
    // The stylesheet can say the same.
    let css = "#root { min-height: 100dvh; } .app { min-height: calc(100vh - 4rem); color: red; } .hero h1 { height: 100vh; }
.veil { position: fixed; height: 100vh; color: red; }";
    let code = "const A = () => <main className=\"app flex\"><i className=\"veil flex\"/></main>;";
    let parts = parts_of(css, &[("app.tsx", code)], "");
    let of = |list: &[Part]| list.iter().filter(|p| p.is_screen).map(|p| p.on.clone()).collect::<Vec<_>>();
    assert_eq!((of(&parts.rules), of(&parts.lists)), (vec!["#root".into(), ".app".into()], vec!["main".into()]));
}

#[test]
fn classes_on_the_page_in_html_and_a_font_from_next() {
    let layout = "import { Inter } from 'next/font/google';\nconst inter = Inter({ subsets: ['latin'] });
export default () => <html><body className={`${inter.className} antialiased`}/></html>;";
    let css = "@theme { --color-coal: #0b0b0d; }";
    let html = "<!doctype html><html lang=\"en\"><body id=\"a\" class=\"bg-coal text-white\"><div id=\"root\"></div>";
    let parts = parts_of(css, &[("app/layout.tsx", layout)], html);
    let of = |slot| parts.lists.iter().filter(|p| WHOLE.contains(&p.on.as_str())).find_map(|p| p.get(slot, false, false));
    assert_eq!((of(Slot::Background), of(Slot::Text), of(Slot::Font)), (Some("--color-coal"), Some("white"), Some(INHERIT)));
    let own = layout.replace("next/font/google", "./fonts");
    assert_eq!(parts_of(css, &[("app/layout.tsx", &own)], "").lists.iter().find_map(|p| p.get(Slot::Font, false, false)), None);
}

#[test]
fn a_line_for_the_light_theme_leaves_the_others_to_the_dark_one() {
    let css = ":root { background: #242424; color: #fff; } @media (prefers-color-scheme: light) { :root { background: #fafafa; } a { color: #14532d; } }";
    let parts = parts_of(css, &[], "");
    let of = |on: &str, slot| [false, true].map(|dark| parts.rules.iter().find(|p| p.on == on).unwrap().get(slot, false, dark));
    assert_eq!((of(":root", Slot::Background), of(":root", Slot::Text)), ([Some("#fafafa"), Some("#242424")], [Some("white"); 2]));
    assert_eq!(of("a", Slot::Text), [Some("#14532d"), None], "nobody says what it is in dark");
}

#[test]
fn a_plain_colour_wins_from_a_picture_over_it() {
    let css = ".btn { background-color: #0f766e; background-image: linear-gradient(#fff, #000); }
.cta { background-image: linear-gradient(#7c3aed, #2563eb); }";
    let parts = parts_of(css, &[], "");
    let of = |on: &str| parts.rules.iter().find(|p| p.on == on).and_then(|p| p.get(Slot::Background, false, false));
    assert_eq!((of(".btn"), of(".cta")), (Some("#0f766e"), Some("#7c3aed")));
    assert!(parts.have_looks());
    assert!(!parts_of("* { box-sizing: border-box; margin: 0; }", &[], "").have_looks(), "a reset says nothing about looks");
}
