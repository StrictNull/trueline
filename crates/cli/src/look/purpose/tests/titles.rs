//! Titles, fonts and small capitals.

use super::{PARTS, THEME, look, sizes};
use crate::look::paint::INHERIT;
use crate::look::purpose::{BODY, CAPITALS, HEADING, Title};
use std::collections::BTreeMap;

#[test]
fn a_class_for_titles_decides_how_they_look() {
    let p = look(&format!("{THEME}h1 {{ font-family: var(--font-display); }}\n.font-heading {{ font-family: \"Crimson Pro\", serif; font-weight: 500; }}"), "");
    assert_eq!((p.tokens[HEADING].as_str(), p.weight), ("\"Crimson Pro\", serif", Some(500)));
    assert!(p.said[HEADING].starts_with("headings have Crimson Pro (as in .font-heading, "), "{}", p.said[HEADING]);
}

#[test]
fn titles_in_boxes_look_like_the_smaller_ones_of_the_app() {
    let font = |code: &str| look(THEME, &format!("const A = () => <><h1 className=\"font-display\">Hi</h1>{code}</>;")).tokens.get(HEADING).cloned();
    assert_eq!(font("").as_deref(), Some("--font-display"), "there is no other");
    assert_eq!(font("<h2 className=\"font-display\">A</h2><h3>B</h3>").as_deref(), Some("--font-display"));
    assert_eq!(font("<h2 className=\"font-bold\">A</h2><h3 className=\"font-bold\">B</h3>"), None, "only the one on top of the page has it");
}

#[test]
fn the_font_of_the_page() {
    let font = |css: &str, code: &str| look(&format!("{THEME}{css}"), code).tokens.get(BODY).cloned();
    // The last line of the innermost element counts, and the code comes after the stylesheet.
    let css = "html { font-family: Lora; }\nhtml, body { font-family: Arial; font-family: 'Nunito', sans-serif; }\n@media print { body { font-family: serif; } }";
    assert_eq!(font(css, "").as_deref(), Some("'Nunito', sans-serif"));
    assert_eq!(font(css, "const a = <body className=\"font-display antialiased\"/>;").as_deref(), Some("--font-display"));
    assert_eq!(font("body { @apply font-display; }", "").as_deref(), Some("--font-display"));
    assert_eq!(font("p { font-family: Lora; }", ""), None);
    let layout = "import { Inter } from 'next/font/google';\nconst inter = Inter({ subsets: ['latin'] });
const Root = () => <html><body className={inter.className}/></html>;";
    assert_eq!(font("", layout).as_deref(), Some(INHERIT));
    assert_eq!(look("", layout).said[BODY], "text has the font of the page (from Next.js)");
}

#[test]
fn titles_have_the_letter_spacing_of_the_app() {
    let spacing = |css: &str, code: &str| look(css, &format!("const A = () => <>{code}</>;")).spacing;
    let (plain, tight) = ("<h1 className=\"text-4xl\">A</h1>", "<h2 className=\"tracking-tight\">B</h2>");
    assert_eq!(spacing("", plain), Some(0.0), "none of them has any");
    assert_eq!(spacing("", &format!("{plain}{}", tight.repeat(2))), Some(-0.025));
    assert_eq!(spacing("h1, h2 { letter-spacing: -0.01em; }", &plain.repeat(3)), Some(-0.01), "one rule for all of them");
    assert_eq!(spacing("", "<h1 className=\"tracking-[-1px]\">A</h1>"), None, "that depends on the size");
    assert_eq!(spacing("", "<p/>"), None, "there are no titles");
}

#[test]
fn space_between_small_capitals() {
    let caps = |code: &[(&str, usize)]| {
        let code: String = code.iter().map(|(class, n)| format!("<p className=\"{class}\">A</p>").repeat(*n)).collect();
        look("", &format!("const A = () => <>{code}</>;")).tokens.get(CAPITALS).cloned().unwrap_or_default()
    };
    assert_eq!(caps(&[("text-xs uppercase tracking-[0.12em]", 5), ("text-xs uppercase tracking-wider", 2)]), "0.12em");
    assert_eq!(caps(&[("text-xs uppercase tracking-wider", 3), ("text-4xl uppercase", 9)]), "0.05em", "a title in capitals is something else");
    assert_eq!(caps(&[("text-xs uppercase tracking-wider", 2), ("text-xs uppercase", 3)]), "", "most have none");
}

#[test]
fn titles_have_the_size_that_most_of_them_have() {
    let page = |code: &str| format!("const Page = () => <main>{code}</main>;");
    let (h1, h2, h3) = ("<h1 className=\"text-2xl font-semibold\">A</h1>", "<h2 className=\"text-lg font-bold\">B</h2>", "<h3 className=\"text-sm\">C</h3>");
    let plain = format!("{}{}{}", h1.repeat(3), h2.repeat(3), h3.repeat(3));
    let bare = "<h1>A</h1><h1>B</h1><h2>C</h2><h2>D</h2>";
    for (css, code, want) in [
        ("", PARTS.to_string(), vec![("title.md", 18.0, 18.0, 500), ("title.lg", 20.0, 20.0, 600), ("heading.md", 14.0, 14.0, 600)]),
        ("", page(&plain), vec![("title.md", 18.0, 18.0, 700), ("title.lg", 24.0, 24.0, 600), ("heading.sm", 14.0, 14.0, 400), ("heading.md", 14.0, 14.0, 400)]),
        // A rule for the element, and the text around it.
        ("h1 { font-size: 2rem; font-weight: 800; } h2 { font-size: 1.25rem; }", page(bare), vec![("title.md", 20.0, 20.0, 400), ("title.lg", 32.0, 32.0, 800)]),
        ("", page(&"<div className=\"text-xl\"><h1 className=\"font-bold\">A</h1></div>".repeat(2)), vec![("title.lg", 20.0, 20.0, 700)]),
        // One that grows with the screen, with a class or in one sum.
        ("", page(&"<h1 className=\"text-3xl md:text-4xl\">A</h1>".repeat(2)), vec![("title.lg", 30.0, 36.0, 400)]),
        ("", page(&"<h1 className=\"text-[clamp(2rem,6vw,3rem)]\">A</h1>".repeat(2)), vec![("title.lg", 32.0, 48.0, 400)]),
        ("h1 { font-size: clamp(1.5rem, 4vw, 2rem); }", page("<h1>A</h1><h1>B</h1>"), vec![("title.lg", 24.0, 32.0, 400)]),
        // The other way around, and with widths that Tailwind does not have by itself.
        ("", page(&"<h1 className=\"text-4xl max-md:text-2xl\">A</h1>".repeat(2)), vec![("title.lg", 24.0, 36.0, 400)]),
        ("", page(&"<h1 className=\"max-sm:text-xl max-lg:text-2xl text-3xl 2xl:text-4xl\">A</h1>".repeat(2)), vec![("title.lg", 20.0, 36.0, 400)]),
        ("", page(&"<h1 className=\"text-2xl min-md:text-3xl min-[900px]:text-4xl\">A</h1>".repeat(2)), vec![("title.lg", 24.0, 36.0, 400)]),
        ("@theme { --breakpoint-tablet: 40rem; }", page(&"<h1 className=\"text-2xl tablet:text-4xl\">A</h1>".repeat(2)), vec![("title.lg", 24.0, 36.0, 400)]),
        ("", page(&"<h1 className=\"text-3xl max-[300px]:text-sm\">A</h1>".repeat(2)), vec![("title.lg", 30.0, 30.0, 400)]),
        // A word that says that it is a size, and pixels where 1rem is 10 of them.
        (":root { --title: 2.125rem; }", page(&"<h1 className=\"text-[length:var(--title)]\">A</h1>".repeat(2)), vec![("title.lg", 34.0, 34.0, 400)]),
        ("", page(&"<h1 className=\"text-[length:2.125rem]\">A</h1>".repeat(2)), vec![("title.lg", 34.0, 34.0, 400)]),
        ("html { font-size: 62.5%; }", page(&"<h1 className=\"text-[28px]\">A</h1>".repeat(2)), vec![("title.lg", 2.8 * 16.0, 2.8 * 16.0, 400)]),
        // A size that nobody can read, a label in small capitals, one large title, and one small one.
        ("", page(&"<h1 className=\"text-[18vw]\">A</h1>".repeat(3)), vec![]),
        ("", page(&"<h2 className=\"text-xs uppercase\">A</h2>".repeat(3)), vec![]),
        ("", page("<h1 className=\"text-5xl\">A</h1>"), vec![]),
        ("", page("<h3 className=\"text-lg\">A</h3>"), vec![]),
        ("", page("<h1 className=\"text-2xl\">A</h1>"), vec![("title.lg", 24.0, 24.0, 400)]),
        // Without any word about them nobody has thought about their look yet.
        ("", page(bare), vec![]),
    ] {
        assert_eq!(sizes(&look(css, &code)), want, "{css}\n{code}");
    }
}

#[test]
fn titles_without_a_usual_size_say_which_they_have() {
    let title = |class: &str, n: usize| format!("<section><h2 className=\"{class}\">A</h2></section>").repeat(n);
    let of = |code: String| look("", &format!("const Page = () => <main>{code}</main>;"));
    let p = of([title("text-base", 2), title("text-xl", 2), title("text-3xl", 2)].concat());
    assert_eq!((p.titles.get("title.md"), &p.unclear), (None, &vec![("title.md", "sections", vec![1.0, 1.25, 1.875])]));
    let p = of([title("text-base", 2), title("text-xl", 2), title("text-xl md:text-4xl", 1), title("text-3xl", 2)].concat());
    assert_eq!(p.unclear, [("title.md", "sections", vec![1.0, 1.25, 1.875, 2.25])], "with those on a wide screen");
    // The one in the middle is a good answer when most of them have it.
    let p = of([title("text-base", 3), title("text-xl", 5), title("text-3xl", 4)].concat());
    assert_eq!((sizes(&p), p.unclear.len()), (vec![("title.md", 20.0, 20.0, 400)], 0));
}

#[test]
fn dialogs_and_sections_share_a_text_style() {
    let section = |n: usize| format!("const Home = () => <main>{}</main>;", "<section><h2 className=\"text-2xl font-bold\">A</h2></section>".repeat(n));
    let p = look("", &format!("{PARTS}{}", section(3)));
    let others = p.others.unwrap();
    assert_eq!((p.titles["title.md"].of, others.of, others.size, others.weight), ("dialogs", "sections", [1.5; 2], Some(700)));
    let p = look("", &format!("{PARTS}{}", section(8)));
    assert_eq!((p.titles["title.md"].of, p.others.unwrap().of), ("sections", "dialogs"), "nearly all of them are sections");
    assert_eq!(look("", &format!("{PARTS}{}", section(1))).others, None, "one can be anything");
    assert_eq!(look("", &format!("{PARTS}{}", section(3).replace("text-2xl font-bold", "text-lg font-medium"))).others, None, "they look the same");
}

#[test]
fn titles_can_have_a_font_and_a_weight_of_their_own() {
    let large = "<h2 className=\"font-display text-3xl font-semibold tracking-tight md:text-5xl\">A</h2>";
    let page = |code: &str| look(THEME, &format!("{PARTS}const Landing = () => <main>{code}</main>;"));
    let p = page(&large.repeat(3));
    let of = |t: &Title| (t.font.clone().unwrap_or("?".into()), t.weight, t.spacing);
    assert_eq!(p.large.as_ref().map(of), Some(("--font-display".into(), Some(600), Some(-0.025))));
    assert_eq!(of(&p.titles["title.lg"]), (String::new(), Some(600), Some(0.0)), "the pages of the app have the font of the text");
    // They do not agree about all of it, and nothing that large says nothing.
    let p = page(&[large, &large.replace("font-semibold", "font-bold"), &large.replace("font-display", ""), large].concat().repeat(2));
    assert_eq!(p.large.as_ref().map(of), Some(("--font-display".into(), Some(600), Some(-0.025))));
    let p = page(&[large, &large.replace("font-semibold", "font-bold").replace("font-display", "")].concat().repeat(2));
    assert_eq!(p.large.as_ref().map(of), Some(("?".into(), None, Some(-0.025))));
    assert_eq!(page(&large.replace("md:text-5xl", "").repeat(3)).large, None);
    // Where the titles of pages are larger than that, those of sections say nothing about the largest text.
    let with = |size: &str| {
        let parts = PARTS.replace("text-xl font-semibold", &format!("{size} font-black"));
        look(THEME, &format!("{parts}const Landing = () => <main>{}</main>;", large.repeat(9))).large.map(|t| t.weight)
    };
    assert_eq!([with("text-6xl"), with("text-4xl")], [Some(Some(900)), Some(Some(600))]);
}

#[test]
fn the_sizes_of_large_titles() {
    let of = |code: &str| {
        let p = look("", &format!("const A = () => <main>{code}</main>;"));
        (p.titles.get("title.lg").map(|title| title.size), p.large_sizes)
    };
    let title = |size: &str| format!("<h1 className=\"{size}\">Order</h1>");
    // Most are 60px on a wide screen, and that one has a style. The words are about the larger ones.
    let usual = title("text-4xl sm:text-6xl").repeat(4);
    assert_eq!(of(&usual), (Some([2.25, 3.75]), [vec![3.75], vec![]]));
    assert_eq!(of(&(usual.clone() + &title("text-4xl"))), (Some([2.25, 3.75]), [vec![3.75], vec![]]), "a smaller one is no top of a landing page");
    assert_eq!(of(&(usual.clone() + &title("text-7xl") + &title("text-5xl sm:text-8xl"))), (Some([2.25, 3.75]), [vec![4.5, 6.0], vec![]]));
    // Titles of sections can be large too, and small ones never are.
    let part = "<section><h2 className=\"text-5xl\">Late</h2></section>";
    assert_eq!(of(&(usual + part)).1, [vec![3.75], vec![3.0]]);
    assert_eq!(of(&title("text-2xl").repeat(3)), (Some([1.5, 1.5]), [vec![], vec![]]));
}

#[test]
fn a_font_can_be_written_out_in_two_places() {
    let of = |css: &str, code: &str| look(css, &format!("const A = () => <main>{code}</main>;")).in_both;
    let css = "body { font-family: \"Nunito\", sans-serif; }\n.font-heading { font-family: \"Lora\", serif; }\n";
    let titles = "<h1 className=\"font-heading text-3xl\">Order</h1>".repeat(3);
    assert_eq!(of(css, &titles), [(BODY, "on the page".to_string()), (HEADING, "in `.font-heading`".to_string())].into());
    let named = "@theme { --font-body: \"Nunito\", sans-serif; --font-title: \"Lora\", serif; }\nbody { font-family: var(--font-body); }\nh1 { font-family: var(--font-title); }\n";
    assert_eq!(of(named, "<h1 className=\"text-3xl\">Order</h1>"), BTreeMap::new(), "a new value of the variable reaches both");
}

#[test]
fn sections_can_have_small_capitals_above_them() {
    let page = |labels: usize, titles: usize| {
        let [label, title] = ["text-xs font-semibold uppercase", "text-2xl font-bold"].map(|class| format!("<section><h2 className=\"{class}\">A</h2></section>"));
        look("", &format!("const Page = () => <main>{}{}</main>;", label.repeat(labels), title.repeat(titles)))
    };
    let p = page(5, 2);
    let others = p.others.unwrap();
    assert_eq!((others.capitals, others.of, others.size, others.weight, others.uses), (true, "sections", [0.75; 2], Some(600), 5));
    assert_eq!(p.titles.get("title.md"), None, "the two others are not how sections look here");
    let p = page(3, 4);
    assert_eq!((p.others, p.titles["title.md"].size), (None, [1.5; 2]));
}

#[test]
fn a_font_that_is_written_out_is_in_two_places_from_now_on() {
    let said = |css: &str, path: &str| look(&format!("{THEME}{css}"), "").said[path].clone();
    let twice = "and it is still written out there, so change it in both places)";
    assert_eq!(said(".font-heading { font-family: \"Crimson Pro\", serif; }", HEADING), format!("headings have Crimson Pro (as in .font-heading, {twice}"));
    assert_eq!(said("h1, h2, h3 { font-family: \"Crimson Pro\", serif; }", HEADING), format!("headings have Crimson Pro (as in h1, {twice}"));
    assert_eq!(look("h1 { font-family: inherit; }", "").tokens.get(HEADING), None, "that is the font of the text");
    assert_eq!(said("body { font-family: Nunito, serif; }", BODY), format!("text has Nunito (as on the page, {twice}"));
    assert_eq!(said(".font-heading { font-family: var(--font-display); }", HEADING), "headings have --font-display (as in .font-heading)");
    assert_eq!(said("body { font-family: var(--font-display); }", BODY), "text has --font-display (as on the page)");
    assert_eq!(said("body { font-family: Nunito, var(--font-geist); }", BODY), "text has Nunito (as on the page)", "new text has the font of the page");
}
