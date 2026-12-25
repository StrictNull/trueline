//! The page, its text and its themes.

use super::{THEME, both, in_files, look};
use crate::look::parts::parts_of;
use crate::look::purpose::{BODY, BOX, CARD, CONTROL, GUTTER, LABEL, LINE, MAIN, MUTED, PAGE, Purposes, TEXT, turns_dark};
use trueline_tokens::css::Theme;

#[test]
fn the_page_and_its_text() {
    let p = look(THEME, "");
    assert_eq!((p.tokens[PAGE].as_str(), p.tokens[TEXT].as_str()), ("--color-lime", "--color-ink"));
    assert_eq!(p.said[PAGE], "the page is --color-lime (as in html)");
    let p = look("body { background: #101012; color: rgb(250 250 250); }", "");
    assert_eq!((p.tokens[PAGE].as_str(), p.tokens[TEXT].as_str()), ("#101012", "#fafafa"));
    assert_eq!(look("main { background: #101012; }\nbody { background: url(a.png); }", "").tokens.get(PAGE), None);
}

#[test]
fn lines_in_several_steps_of_one_grey() {
    let line = |classes: &[(&str, usize)]| {
        let theme = "@theme { --color-ash-100: #f1f5f9; --color-ash-200: #e2e8f0; --color-ash-900: #0f172a; --color-plum-200: #e9c3e2; }";
        let code: String = classes.iter().map(|(class, n)| format!("<hr className=\"border-t {class}\"/>").repeat(*n)).collect();
        look(theme, &format!("const A = () => <>{code}</>;")).tokens.get(LINE).cloned().unwrap_or_default()
    };
    assert_eq!(line(&[("border-ash-100", 3), ("border-ash-200", 4)]), "--color-ash-200", "the step that is used most");
    assert_eq!(line(&[("border-ash-100", 3), ("border-ash-200", 3)]), "--color-ash-100", "the quieter one of two");
    assert_eq!(line(&[("border-ash-900", 4), ("border-ash-200", 3)]), "--color-ash-200", "a strong one is no line between things");
    assert_eq!(line(&[("border-ash-200", 4), ("border-plum-200", 4)]), "", "two colours");
    assert_eq!(line(&[("border-white/10", 5), ("border-ash-900", 1)]), "", "nobody sees white on white");
    let night = "const A = () => <main className=\"min-h-screen bg-[#0b0b0d] text-white\"><hr className=\"border-t border-white/10\"/><hr className=\"border-t border-white/10\"/></main>;";
    assert_eq!(look("", night).tokens[LINE], "rgb(255 255 255 / 10%)");
}

#[test]
fn components_without_an_element_of_their_own() {
    let page = "const App = () => <main><Tile/><Tile/><PlumButton>Go</PlumButton></main>;";
    let code = format!("const Tile = tw.section`rounded-2xl border bg-white p-6`;
const base = 'rounded-lg px-4';\nconst PlumButton = styled('button', `${{base}} bg-plum text-white`);\n{page}");
    let p = look(THEME, &code);
    assert_eq!([MAIN, CONTROL, CARD, BOX].map(|path| p.tokens[path].as_str()), ["--color-plum", "--radius-lg", "white", "--radius-2xl"]);
}

#[test]
fn what_the_whole_app_is_in_is_the_page() {
    for code in ["function App() { return <div className=\"bg-fern font-display text-white\"><p>Hi</p></div>; }", "const Shell = () => <div className=\"min-h-full bg-fern font-display text-white\"><p>Hi</p></div>;"] {
        let p = look("@theme { --color-fern: #22573a; --font-display: Young, serif; }", code);
        assert_eq!([PAGE, TEXT, BODY].map(|path| p.tokens.get(path).map(String::as_str)), [Some("--color-fern"), Some("white"), Some("--font-display")], "{code}");
    }
}

#[test]
fn the_page_wherever_it_is_set() {
    let night = "@theme { --color-coal: #0b0b0d; --color-ink: #1e2620; }\n";
    let page = |css: &str, code: &str| {
        let p = look(&format!("{night}{css}"), code);
        (p.tokens.get(PAGE).cloned(), p.tokens.get(TEXT).cloned())
    };
    for (css, code) in [
        ("body { background: var(--color-coal); color: #fff; }", ""),
        (":root { background-color: var(--color-coal); color: white; }", ""),
        ("@layer base { body { @apply bg-coal text-white; } }", ""),
        // A template adds the second one, and a browser takes the first, because that is in no layer.
        ("body { background: var(--color-coal); color: #fff; }\n@layer base { body { @apply bg-ink text-coal; } }", ""),
        ("", "const Root = () => <html><body className=\"bg-coal text-white\"/></html>;"),
        ("", "const Root = () => <html className=\"bg-coal text-white\"><body className=\"antialiased\"/></html>;"),
        ("", "const App = () => <div className=\"min-h-dvh bg-coal text-white\"><p>Hi</p></div>;"),
        ("", "const App = () => <main className=\"flex h-screen bg-coal text-white\"/>;"),
        ("", "const App = () => <main className=\"min-h-[calc(100vh-4rem)] bg-coal text-white\"/>;"),
        ("#root { min-height: 100vh; background: var(--color-coal); color: #fff; }", ""),
        (".app { min-height: 100dvh; background: var(--color-coal); color: #fff; }", "const App = () => <div className=\"app\"><p>Hi</p></div>;"),
    ] {
        assert_eq!(page(css, code), (Some("--color-coal".into()), Some("white".into())), "{css}{code}");
    }
    for not in [
        "const A = () => <main><section className=\"min-h-screen bg-coal text-white\"/><p/></main>;",
        "const A = () => <div className=\"fixed inset-0 h-screen bg-coal text-white\"/>;",
        "const A = () => <div className=\"min-h-screen bg-coal text-white\"/>;\nconst B = () => <div className=\"min-h-screen bg-white\"/>;",
        "const A = () => <><div className=\"min-h-screen bg-coal\"/><p className=\"text-ink\"/></>;",
    ] {
        assert_eq!(page("", not).0, None, "a first section, a dialog, two pages, or a page that nothing can be read on: {not}");
    }
}

#[test]
fn each_theme_has_the_colour_of_its_own_class() {
    let css = "@theme { --color-ink: #1c1917; --color-coal: #0b0b0d; --color-slate: #1a1b20; --color-ash: #6b6b70; --color-haze: #a1a1aa;
--color-line: #e4e4e7; --color-edge: #2e2e35; --color-fern: #0f766e; --color-foam: #5eead4; }";
    let card = "<div className=\"rounded-xl border border-line bg-white p-6 dark:border-edge dark:bg-slate\">
<p className=\"text-ash dark:text-haze\">x</p></div>";
    let button = "<button className=\"bg-fern text-white dark:bg-foam dark:text-ink\">Save</button>";
    let page = "const App = () => <div className=\"min-h-screen bg-white text-ink dark:bg-coal dark:text-white\">";
    let code = format!("{page}{}{button}</div>;", card.repeat(5));
    let of = |p: &Purposes| [PAGE, TEXT, CARD, LINE, MUTED, MAIN, LABEL].map(|path| p.tokens.get(path).cloned().unwrap_or_default());
    let (light, dark) = both(css, &code);
    assert_eq!(of(&light), ["white", "--color-ink", "white", "--color-line", "--color-ash", "--color-fern", "white"]);
    assert_eq!(of(&dark), ["--color-coal", "white", "--color-slate", "--color-edge", "--color-haze", "--color-foam", "--color-ink"]);
    assert_eq!(dark.said[CARD], "cards are --color-slate", "it was counted for the first theme");

    // Without a class for the dark theme, a colour stays only where it can be seen and belongs.
    let classes = ["dark:border-edge ", " dark:bg-slate", " dark:text-haze", " dark:bg-foam dark:text-ink"];
    let code = classes.iter().fold(code, |code, class| code.replace(class, ""));
    let kept = |code: &str| [CARD, LINE, MUTED, MAIN, LABEL].map(|path| both(css, code).1.tokens.get(path).cloned().unwrap_or_default());
    assert_eq!(kept(&code), ["", "", "", "--color-fern", "white"], "a white card and a grey for paper do not belong on black");
    assert_eq!(kept(&code.replace("bg-fern", "bg-ink")), ["", "", "", "", ""], "nobody sees this button");
}

#[test]
fn a_page_can_turn_dark_with_classes() {
    let turns = |css: &str, code: &str| {
        let theme = Theme::parse(css);
        turns_dark(&parts_of(css, &[("app.tsx", code)], ""), &|name| theme.color(&theme.modes(|_| true)[0], name))
    };
    assert!(turns("", "const App = () => <body className=\"bg-white dark:bg-[#0b0b0d]\"/>;"));
    assert!(turns("body { background: #fff; }\n@media (prefers-color-scheme: dark) { body { background: #111; } }", ""));
    assert!(turns(":root { background: #242424; }\n@media (prefers-color-scheme: light) { :root { background: #fff; } }", ""));
    assert!(!turns("", "const App = () => <body className=\"bg-white\"><p className=\"dark:bg-black\"/></body>;"), "one part of a page is not enough");
    assert!(!turns("body { background: #111; }", ""), "it is dark already");
}

#[test]
fn supporting_text_is_weaker_than_the_rest() {
    let muted = |code: &[(&str, usize)]| {
        let code: String = code.iter().map(|(element, n)| format!("<{element}\"/>").repeat(*n)).collect();
        look(&format!("{THEME}@theme {{ --color-bark: #50463c; }}"), &format!("const A = () => <>{code}</>;")).tokens.get(MUTED).cloned()
    };
    let (strong, weak) = ("p className=\"text-bark", "p className=\"text-moss");
    assert_eq!(muted(&[(strong, 9), (weak, 6)]).as_deref(), Some("--color-moss"), "the stronger one is for long texts");
    assert_eq!(muted(&[(strong, 13), (weak, 6)]).as_deref(), Some("--color-bark"), "the other one is rare");
    assert_eq!(muted(&[("h2 className=\"text-bark", 7), (strong, 9)]), None, "that is the colour of headings");
    assert_eq!((muted(&[(weak, 1)]), muted(&[(weak, 2)]).as_deref()), (None, Some("--color-moss")), "once can be anything");
    let badge = ("span className=\"rounded-full bg-fern px-2 text-bark", 20);
    assert_eq!(muted(&[badge, (weak, 6)]).as_deref(), Some("--color-moss"), "the word in a badge goes with its colour");
    assert_eq!(muted(&[badge]), None);
}

#[test]
fn pages_have_the_same_edge_as_the_others() {
    let edge = |css: &str, code: &str| {
        let p = look(css, &format!("const A = () => <main>{code}</main>;"));
        (p.tokens.get(GUTTER).cloned().unwrap_or_default(), p.said.get(GUTTER).cloned().unwrap_or_default(), p.mixed.contains(GUTTER))
    };
    let page = |room: &str| format!("<div className=\"mx-auto max-w-5xl {room}\"><p>Hi</p></div>");
    let is = |size: &str, words: &str| (size.to_string(), format!("the edge of a page is {words})"), false);
    assert_eq!(edge("", &page("px-4 py-8").repeat(3)), is("1rem", "16px (as in your own"));
    assert_eq!(edge("", &page("p-8 px-5 sm:px-8").repeat(3)), is("1.25rem", "20px (yours is 32px on a wide screen"));
    assert_eq!(edge("", &page("px-[18px] md:px-[18px]").repeat(2)), is("1.125rem", "18px (as in your own"));
    // The order of the classes says nothing, and `max-sm` is for a phone.
    for room in ["lg:px-8 px-4 sm:px-6", "xl:px-8 px-4", "px-8 max-sm:px-4", "max-sm:px-4 max-lg:px-6 px-8"] {
        assert_eq!(edge("", &page(room).repeat(3)), is("1rem", "16px (yours is 32px on a wide screen"), "{room}");
    }
    assert_eq!(edge("", &"<div role=\"dialog\" className=\"mx-auto max-w-md px-3\"><p>Hi</p></div>".repeat(3)).0, "");
    for room in ["px-8 max-[600px]:px-4", "px-4 min-md:px-8", "px-4 min-[900px]:px-8", "px-8 max-[300px]:px-2 max-md:px-4"] {
        assert_eq!(edge("", &page(room).repeat(3)), is("1rem", "16px (yours is 32px on a wide screen"), "{room}");
    }
    let own = "@theme { --breakpoint-desktop: 70rem; --breakpoint-tablet: 40rem; }";
    assert_eq!(edge(own, &page("px-4 desktop:px-10 tablet:px-6").repeat(3)), is("1rem", "16px (yours is 40px on a wide screen"));
    assert_eq!(edge("html { font-size: 20px; }", &page("px-4").repeat(2)), is("1rem", "20px (as in your own"));
    assert_eq!(edge("html { font-size: 62.5%; }", &page("px-[24px]").repeat(2)), is("2.4rem", "24px (as in your own"));
    // Most pages say it, and some have more room on a wide screen.
    assert_eq!(edge("", &(page("px-6").repeat(5) + &page("px-6 md:px-10").repeat(5))), is("1.5rem", "24px (as in your own on a phone"));
    assert_eq!(edge("", &(page("px-6").repeat(9) + &page("px-6 md:px-10"))), is("1.5rem", "24px (as in your own"));
    assert_eq!(edge("", &(page("px-6").repeat(3) + &page("px-4").repeat(3))), (String::new(), String::new(), true));
    // A card in the middle of a page, a label in the middle of a line, a button, and a page without any room.
    for other in ["mx-auto max-w-md rounded-xl border bg-white p-3\" role=\"alertdialog", "mx-auto max-w-md rounded-xl border bg-white p-3", "mx-auto block w-fit px-2", "mx-auto max-w-md", "max-w-5xl px-4"] {
        assert_eq!(edge("", &format!("<div className=\"{other}\"><p>Hi</p></div>").repeat(3)).0, "", "{other}");
    }
    assert_eq!(edge("", &"<button className=\"mx-auto w-full px-2\">Go</button>".repeat(3)).0, "");
}

#[test]
fn a_page_is_known_by_its_place() {
    let edge = |files: &[(&str, &str)]| in_files("", files).0.tokens.get(GUTTER).cloned();
    let of = |name: &str, start: &str| format!("{start}function {name}() {{ return <div className=\"p-8\"><h1>A</h1><div className=\"px-3\"><p>Hi</p></div></div>; }}");
    let route = format!("export const Route = createFileRoute(\"/orders\")({{ component: RouteComponent }});\n{}", of("RouteComponent", ""));
    let inline = "export const Route = createFileRoute(\"/\")({ component: () => <div className=\"p-8\"><p>Hi</p></div> });";
    let next = of("Orders", "export default ");
    for (path, code) in [
        ("src/routes/orders.tsx", &route), ("src/routes/index.tsx", &inline.to_string()), ("app/orders/page.tsx", &next), ("src/pages/orders.tsx", &next), ("app/routes/orders.tsx", &next),
    ] {
        assert_eq!(edge(&[(path, code)]).as_deref(), Some("2rem"), "{path}");
    }
    for path in ["app/orders/orders.tsx", "src/pages/components/orders.tsx", "src/pages/_app.tsx", "src/orders.tsx"] {
        assert_eq!(edge(&[(path, &next)]), None, "{path}");
    }
    let layout = format!("export const Route = createFileRoute(\"/_app\")({{ component: Shell }});\n{}", "function Shell() { return <div><header className=\"px-3\"><p>A</p></header><Outlet /></div>; }");
    assert_eq!(edge(&[("src/routes/_app.tsx", &layout)]), None, "the header of a layout is no page");
}

#[test]
fn every_page_has_one_voice_about_its_edge() {
    let edge = |files: &[(&str, &str)]| {
        let p = in_files("", files).0;
        (p.tokens.get(GUTTER).cloned().unwrap_or_default(), p.wide_edge, p.layout)
    };
    let is = |size: &str, wide: Option<f64>, layout: Option<[f64; 2]>| (size.to_string(), wide.map(Some), layout.map(|[phone, wide]| (phone, Some(wide))));
    let page = |name: &str, room: &str| format!("export default function {name}Page() {{ return <div className=\"flex\"><header className=\"border-b {room}\"><h1>A</h1></header></div>; }}");
    let [a, b, c] = ["Home", "Team", "Bill"].map(|name| page(name, "px-4"));
    let landing = format!("export default function StartPage() {{ return <>{}</>; }}", "<section className=\"mx-auto max-w-5xl px-8\"><p>Hi</p></section>".repeat(9));
    assert_eq!(edge(&[("a.tsx", &a), ("b.tsx", &b), ("c.tsx", &c), ("start.tsx", &landing)]), is("1rem", None, None));
    // A frame is on all pages that use it, also with another component between them. The page for errors says nothing.
    let shell = "function Frame({ children }) { return <main className=\"mx-auto max-w-5xl px-5 md:px-8\">{children}</main>; }
export function Shell(props) { return <Frame>{props.children}</Frame>; }";
    let inside = "import { Shell } from \"./shell\";\nexport default () => <Shell><p>Hi</p></Shell>;";
    for error in [
        "export function ErrorBoundary() { return <main className=\"container mx-auto p-8 pt-16\"><h1>Oops</h1></main>; }",
        "export class ErrorBoundary extends Component {\n  render() { return this.state.error ? <main className=\"container mx-auto p-8 pt-16\"><h1>Oops</h1></main> : this.props.children; }\n}",
    ] {
        let files = [("shell.tsx", shell), ("a.tsx", inside), ("b.tsx", inside), ("c.tsx", inside), ("d.tsx", &a), ("root.tsx", error)];
        assert_eq!((edge(&files), edge(&files[1..])), (is("1.25rem", Some(2.0), None), is("1rem", None, None)), "{error}");
    }
    // What an address fills has a word of its own.
    for layout in [
        "export default () => <main className=\"px-5 md:px-14\"><Outlet /></main>;", "export default function Layout({ children }) { return <main className=\"px-5 md:px-14\">{children}</main>; }",
        "const Scroll = ({ children }) => <div className=\"flex-1 px-5 md:px-14\">{children}</div>;\nexport default () => <Scroll><Outlet /></Scroll>;",
    ] {
        assert_eq!(edge(&[("layout.tsx", layout), ("a.tsx", &a), ("b.tsx", &b)]), is("1rem", None, Some([1.25, 3.5])), "{layout}");
        assert_eq!(edge(&[("layout.tsx", layout)]), is("1.25rem", Some(3.5), Some([1.25, 3.5])), "there is no other one: {layout}");
    }
    // One in the middle of the screen gives its pages an edge too, and an old one that nothing uses gives none.
    let middle = "export default () => <main className=\"mx-auto max-w-5xl px-4\"><Outlet /></main>;";
    assert_eq!(edge(&[("layout.tsx", middle), ("a.tsx", &a)]), is("1rem", None, Some([1.0; 2])));
    let main = "import Shell from \"@/shell\";\nrender(<Shell/>);";
    let old = middle.replace("px-4", "px-10");
    assert_eq!(edge(&[("main.tsx", main), ("shell/index.tsx", middle), ("old/shell-v1.tsx", &old), ("a.tsx", &a.replace("export default", "export"))]).2, Some((1.0, Some(1.0))));
    // They can agree on a phone, and not on a wide screen.
    let [d, e] = [("Shop", "px-4 md:px-6"), ("Cart", "px-4 md:px-10")].map(|(name, room)| page(name, room));
    assert_eq!(edge(&[("d.tsx", &d), ("e.tsx", &e)]), ("1rem".into(), Some(None), None));
    assert_eq!(edge(&[("a.tsx", &a), ("d.tsx", &d)]), ("1rem".into(), Some(None), None));
    assert_eq!(edge(&[("d.tsx", &d), ("f.tsx", &d.replace("Shop", "Till"))]), is("1rem", Some(1.5), None));
    let other = middle.replace("max-w-5xl px-4", "max-w-5xl px-4 md:px-12");
    assert_eq!(edge(&[("one/layout.tsx", middle), ("two/layout.tsx", &other), ("a.tsx", &a)]), ("1rem".into(), None, Some((1.0, None))));
    // Small space is that of something on the page, and so is what comes after the first part of it.
    let small = page("Home", "px-2").replace("</div>", "<div className=\"px-6\"><p>Hi</p></div></div>");
    assert_eq!((edge(&[("a.tsx", &small)]), edge(&[("a.tsx", &small.replace("px-2", "px-4"))])), (is("1.5rem", None, None), is("1rem", None, None)));
}

#[test]
fn most_text_can_be_smaller_than_the_page_says() {
    let small = |css: &str, small: usize, plain: usize| {
        let code = format!("{}{}", "<ul className=\"text-sm\"><li>A</li></ul>".repeat(small), "<p>Hi</p>".repeat(plain));
        look(css, &format!("const A = () => <main>{code}</main>;")).small
    };
    assert_eq!((small("", 12, 3), small("", 12, 8), small("", 6, 0)), (Some(0.875), None, None));
    assert_eq!(small("body { font-size: 15px; }", 12, 3), None, "the page says it");
}
