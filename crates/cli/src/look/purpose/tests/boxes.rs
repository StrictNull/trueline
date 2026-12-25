//! Cards, dialogs and menus.

use super::{THEME, look, tokens};
use crate::look::parts::parts_of;
use crate::look::purpose::{BOX, CARD, LINE, OVERLAY, POPUP, ROOM, SELECTED, SELECTED_TEXT, SHADOW, SIDE, Shown, TEXT, find};

#[test]
fn corners_of_cards_count_as_often_as_the_card_is_used() {
    let card = "function Card(p) { return <div className=\"rounded-2xl border p-6\"/>; }\n";
    let page = "function Page() { return <><Card/><Card/><Card/><Card/><Card/><div className=\"rounded-md bg-lime p-4\"/><div className=\"rounded-md p-4\"/></>; }";
    assert_eq!(tokens(&look(THEME, &format!("{card}{page}"))), [(BOX, "--radius-2xl"), (ROOM, "1.5rem")]);
    // A box of another kind says what it is with its name. Its colour can be written out.
    let pane = "const Pane = (p) => <section className={cx('glass rounded-3xl bg-[#FFFDF9]', p.className)}/>;\n";
    let p = look(THEME, &format!("{pane}{}", page.replace("Card", "Pane")));
    assert_eq!(tokens(&p), [(CARD, "#fffdf9"), (BOX, "--radius-3xl")]);
    let one = look(THEME, &format!("{card}{}", page.replacen("<Card/>", "", 4)));
    assert_eq!(tokens(&one), [(BOX, "--radius-2xl"), (ROOM, "1.5rem")], "one card is all there is to go by");
    // A rule can have the edge, and the classes beside it the room.
    let css = format!("{THEME}.sheet {{ border: 1px solid var(--color-line); border-radius: 14px; background: #fff; }}");
    let p = look(&css, "const A = () => <><section className=\"sheet p-6\"><p/></section><section className=\"sheet p-6\"><p/></section></>;");
    assert_eq!([CARD, BOX, ROOM].map(|path| p.tokens[path].as_str()), ["white", "14px", "1.5rem"]);
}

#[test]
fn what_the_app_calls_a_card_comes_first() {
    let with = |card: &str, n: usize| format!("const Page = () => <>{}{}</>;", card.repeat(5), "<li className=\"rounded-3xl border bg-lime p-8\">x</li>".repeat(n));
    let page = |card: &str| with(card, 12);
    let card = "const Card = () => <div className=\"rounded-lg border border-line bg-white p-4\"/>;\n";
    let want = [(LINE, "--color-line"), (CARD, "white"), (BOX, "--radius-lg"), (ROOM, "1rem")];
    assert_eq!(tokens(&look(THEME, &format!("{card}{}", page("<Card/>")))), want);
    let css = format!("{THEME}.card {{ background: #fff; border: 1px solid var(--color-line); border-radius: 10px; padding: 1.25rem; }}");
    let want = [(LINE, "--color-line"), (CARD, "white"), (BOX, "10px"), (ROOM, "1.25rem")];
    assert_eq!(tokens(&look(&css, &page("<div className=\"card\"/>"))), want);
    let others = [(CARD, "--color-lime"), (BOX, "--radius-3xl"), (ROOM, "2rem")];
    assert_eq!(tokens(&look(THEME, &page("<i/>"))), others, "without one, what looks like a card");
    let p = look(THEME, &format!("{card}{}", with("<Card/>", 20)));
    assert_eq!([CARD, BOX, ROOM].map(|path| p.tokens[path].as_str()), others.map(|(_, value)| value), "nearly every box is another one");
}

#[test]
fn boxes_have_corners_room_and_a_shadow_of_their_own() {
    let menu = |code: &str| look("", &format!("{code}\nconst Page = () => <><Pick/><Pick/></>;")).menu;
    for code in [
        "const Pick = () => <Menu.Popup className=\"absolute rounded-md border p-1\"/>;", "const Pick = () => <PopoverContent className=\"z-50 rounded-md border p-4 shadow-md\"/>;",
        "import * as S from \"x\";\nconst SelectContent = () => <S.Box className=\"fixed rounded-md border\"/>;\nconst Pick = () => <SelectContent/>;",
    ] {
        assert_eq!(menu(code).as_deref(), Some("--radius-md"), "{code}");
    }
    assert_eq!(menu("const Pick = () => <ul role=\"menu\" className=\"absolute rounded-md border p-1\"/>;").as_deref(), Some("--radius-md"), "by its role");
    // The field that opens it, what holds the two, and a list that is always there.
    for code in [
        "const Pick = () => <SelectTrigger className=\"absolute rounded-md border\"/>;", "const Pick = () => <DropdownMenu className=\"relative rounded-md border\"/>;",
        "const Pick = () => <MenuContent className=\"rounded-md border p-1\"/>;",
    ] {
        assert_eq!(menu(code), None, "{code}");
    }
    assert_eq!(look("", "const A = () => <><dialog className=\"rounded-xl p-6\"/><dialog className=\"rounded-xl p-6\"/></>;").room.as_deref(), Some("1.5rem"));

    let shadow = |css: &str, cards: &[(&str, usize)]| {
        let code: String = cards.iter().map(|(class, n)| format!("<div className=\"rounded-lg border bg-white p-4 {class}\"><p>Hi</p></div>").repeat(*n)).collect();
        let p = look(&format!("{THEME}@theme {{ --shadow-soft: 0 1px 2px #0002; }}\n{css}"), &format!("const A = () => <main>{code}</main>;"));
        (p.shadow, p.mixed.contains(SHADOW))
    };
    let is = |class: &str| (Some((class.to_string(), true)), false);
    let most = |class: &str| (Some((class.to_string(), false)), false);
    assert_eq!((shadow("", &[("", 3)]), shadow("", &[("shadow-soft", 3)])), (is(""), is("shadow-soft")));
    assert_eq!((shadow("", &[("shadow-lg", 9), ("", 2)]), shadow("", &[("shadow-lg shadow-black/5 hover:shadow-soft", 3)])), (most("shadow-lg"), is("shadow-lg")));
    assert_eq!((shadow("", &[("shadow-soft", 3), ("", 3)]), shadow("", &[("shadow-soft shadow-none", 2)])), ((None, true), is("")));
    assert_eq!(shadow(".tile { box-shadow: 0 0 9px red; }", &[("tile", 3)]), (None, true), "no class says that");
    // Lists for the parts of a card, and dialogs, say nothing about it.
    let parts = "const Card = (props) => <div className=\"rounded-xl border bg-white shadow-md\" {...props}/>;
const CardHeader = (props) => <div className=\"border-b p-6\" {...props}/>;\nconst CardContent = (props) => <div className=\"p-6\" {...props}/>;
const Modal = () => <div className=\"fixed inset-0\"><div className=\"rounded-xl border bg-white p-6 shadow-2xl\"><p>Hi</p></div></div>;\n";
    let page = |card: &str, n: usize| look("", &format!("{parts}const A = () => <>{}<Modal/><Modal/><Modal/><Modal/></>;", card.repeat(n)));
    assert_eq!(page("<Card><CardHeader/><CardContent/></Card>", 3).shadow, Some(("shadow-md".into(), true)));
    assert_eq!(page("<Card className=\"shadow-xl\"><CardHeader/></Card>", 3).shadow, Some(("shadow-xl".into(), true)), "what a use says itself wins");
}

#[test]
fn a_dark_poster_is_no_card() {
    let theme = "@theme { --color-paper: #fdfdf8; --color-ink: #1c2a1c; --color-line: #e3efe3; }\nbody { background: var(--color-paper); color: var(--color-ink); }\n";
    let card = |classes: &str| format!("<div className=\"rounded-lg border p-5 {classes}\"><p>Hi</p></div>");
    let of = |css: &str, code: String| {
        let p = look(&format!("{theme}{css}"), &format!("const A = () => <main>{code}</main>;"));
        (p.tokens.get(CARD).cloned(), p.shadow)
    };
    let light = card("bg-line shadow-md").repeat(3);
    let want = (Some("--color-line".to_string()), Some(("shadow-md".to_string(), true)));
    assert_eq!(of("", light.clone()), want);
    // Five posters with a colour, a gradient or a picture, and white text on them.
    for poster in ["bg-ink text-white", "bg-gradient-to-br from-ink to-black text-white", "bg-[url(/night.jpg)] text-white", "poster"] {
        let css = ".poster { background: linear-gradient(#1c2a1c, #000); color: #fff; }\n";
        assert_eq!(of(css, card(poster).repeat(5) + &light), want, "{poster}");
    }
    // A pale gradient is a card like the others, and where nearly all are dark, new ones are too.
    assert_ne!(of("", card("bg-gradient-to-br from-line to-white").repeat(9) + &card("bg-line shadow-md")).1, want.1);
    assert_eq!(of("", card("bg-ink text-white shadow-xl").repeat(30) + &card("bg-line")).1, Some(("shadow-xl".to_string(), false)));
}

#[test]
fn dialogs_and_menus_share_a_corner() {
    let corner = |dialog: &str, menu: &str| {
        let code = format!("const Modal = () => <div className=\"fixed {dialog} border p-6 shadow-lg\"/>;\nconst MenuContent = () => <ul className=\"absolute {menu} border p-1\"/>;");
        let p = look("", &format!("{code}\nconst Page = () => <><Modal/><Modal/><MenuContent/><MenuContent/></>;"));
        (p.tokens.get(POPUP).cloned().unwrap_or_default(), p.said.get(POPUP).cloned().unwrap_or_default())
    };
    let is = |name: &str, what: &str| (name.to_string(), format!("corners of {what} are {name} (as in your own)"));
    assert_eq!(corner("rounded-xl", "rounded-xl"), is("--radius-xl", "dialogs and menus"));
    assert_eq!((corner("rounded-xl", ""), corner("", "rounded-md")), (is("--radius-xl", "dialogs"), is("--radius-md", "menus")));
    // On a phone it fills the screen.
    assert_eq!(corner("sm:rounded-lg", ""), is("--radius-lg", "dialogs"));
    assert_eq!((corner("rounded-xl", "rounded-md"), corner("rounded-[2rem]", "")), Default::default(), "they do not agree, and a menu would look like an egg");
}

#[test]
fn a_card_can_have_its_room_inside() {
    let room = |card: &str| {
        let p = look("", &format!("const A = () => <main>{}</main>;", card.repeat(3)));
        p.tokens.get(ROOM).cloned().unwrap_or_default()
    };
    assert_eq!(room("<div className=\"rounded-lg border px-5 py-4\"><p>Hi</p></div>"), "1.25rem", "text begins at the side");
    let list = "<section className=\"overflow-hidden rounded-lg border\"><button className=\"px-6\">Go</button><header className=\"border-b px-3 py-2\"/><div className=\"p-4\"/></section>";
    assert_eq!(room(list), "0.75rem", "that of the first thing in it that nobody presses");
    assert_eq!(room("<div className=\"overflow-hidden rounded-lg border\"><div className=\"rounded-md bg-white p-4\"/></div>"), "", "a box in a box");
}

#[test]
fn a_card_that_nothing_uses_says_nothing_about_the_others() {
    let page = "export default function App() { return <main><div className=\"rounded-3xl border p-6\"><h3>A</h3></div></main>; }";
    let card = "export function Card(props) { return <div className=\"rounded-sm border p-6\" {...props}/>; }";
    let corner = |code: &[(&str, &str)]| {
        let theme = Shown { is_dark: false, color: &|_: &str| None };
        find(&parts_of("", code, ""), &[theme])[0].tokens.get(BOX).cloned()
    };
    assert_eq!(corner(&[("app.tsx", page), ("card.tsx", card)]).as_deref(), Some("--radius-3xl"));
    assert_eq!(corner(&[("card.tsx", card)]).as_deref(), Some("--radius-sm"), "there is no other one");
    let uses = page.replace("<main>", "<main><Card/>");
    assert_eq!(corner(&[("app.tsx", &format!("import {{ Card }} from \"./card\";\n{uses}")), ("card.tsx", card)]).as_deref(), Some("--radius-sm"));
}

#[test]
fn dialogs_a_sidebar_titles_and_selected_text_can_have_their_own_colour() {
    let drawn = |css: &str, code: &str| look(&format!("{THEME}{css}"), code).drawn;
    let own = |name: &str, class: &str| Some((Some(name.to_string()), class.to_string()));
    let twice = |name: &str| format!("const Page = () => <><{name}/><{name}/></>;");
    for (code, name) in [
        ("const DialogContent = () => <Popup className=\"fixed rounded-xl bg-line p-6\"/>;", "DialogContent"), ("const A = () => <dialog className=\"bg-line p-6\"/>;", "A"),
        ("const Modal = () => <div className=\"fixed inset-0\"><div className=\"bg-line p-6 shadow-xl\"><p className=\"bg-moss shadow\"/></div></div>;", "Modal"),
    ] {
        let p = look(THEME, &format!("{code}\n{}", twice(name)));
        assert_eq!((p.drawn.get(OVERLAY).cloned(), p.tokens[OVERLAY].as_str()), (own("--color-line", "bg-line"), "--color-line"), "{code}");
        // New ones have the text of the page, and nobody could read it here.
        let p = look(THEME, &format!("{}\n{}", code.replace("bg-line", "bg-ink text-white"), twice(name)));
        assert_eq!((p.drawn.get(OVERLAY).cloned(), p.tokens.get(OVERLAY)), (own("--color-ink", "bg-ink"), None), "{code}");
    }
    // What covers the page behind it, and a button that opens it, are no dialogs.
    for (code, name) in [
        ("const DialogOverlay = () => <div className=\"fixed inset-0 bg-moss\"/>;", "DialogOverlay"),
        ("const DialogTrigger = () => <button className=\"bg-moss shadow\"/>;", "DialogTrigger"),
    ] {
        assert_eq!(drawn("", &format!("{code}\n{}", twice(name))).get(OVERLAY), None, "{code}");
    }
    let rule = "nav.night { background: var(--color-ink); }\n.night { background: var(--color-ink); }";
    for (css, code, class) in [
        ("", "const AppSidebar = () => <div className=\"w-60 bg-ink text-white dark:bg-fern\"/>;", "bg-ink dark:bg-fern"),
        ("", "const Shell = () => <aside className=\"h-screen bg-ink\"/>;", "bg-ink"), (rule, "const SideNav = () => <div className=\"night w-60\"/>;", ".night"),
    ] {
        assert_eq!(drawn(css, code).get(SIDE).cloned(), own("--color-ink", class), "{code}");
    }
    assert_eq!(drawn("", "const Shell = () => <aside className=\"bg-ink p-4\"/>;").get(SIDE), None, "a box beside a text");
    let titles = |css: &str, plum: usize, plain: usize| {
        let code = format!("{}{}", "<h2 className=\"text-lg text-plum\">A</h2>".repeat(plum), "<h2 className=\"text-lg\">B</h2>".repeat(plain));
        drawn(css, &format!("const Page = () => <main>{code}</main>;")).get(TEXT).cloned()
    };
    assert_eq!((titles("", 3, 2), titles("", 2, 2)), (own("--color-plum", "text-plum"), None), "the others have the colour of the text");
    assert_eq!(titles("", 1, 0), None, "one can be on a picture");
    assert_eq!(titles("h2 { color: var(--color-moss); }", 3, 2), None, "new ones get that colour too");
    // One colour goes into the token, and a sum of several has no name.
    let p = look(&format!("{THEME}::selection {{ background: var(--color-plum); color: #fff; }}"), "");
    assert_eq!([SELECTED, SELECTED_TEXT].map(|path| p.tokens[path].as_str()), ["--color-plum", "white"]);
    let mixed = "::selection { background: color-mix(in oklch, var(--color-plum) 30%, transparent); }";
    assert_eq!(drawn(mixed, "").get(SELECTED).cloned(), Some((None, "::selection".to_string())));
}
