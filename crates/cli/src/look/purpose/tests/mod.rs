//! What an app uses its colours, fonts and corners for. A theme with names such as `--color-plum` says nothing
//! about buttons, but the code does: `.btn-primary { background: var(--color-plum) }`. Without this, a new
//! component would come in Trueline's colours, and look like it belongs to another app.

mod boxes;
mod buttons;
mod pages;
mod titles;

use crate::look::parts::parts_of;
use crate::look::purpose::{BOX, CONTROL, GUTTER, HOVER, LABEL, MAIN, PAGE, Purposes, ROOM, Shown, TEXT, find};
use trueline_tokens::css::Theme;

/// What is found in the light theme, and in the dark one.
fn both(css: &str, code: &str) -> (Purposes, Purposes) {
    in_files(css, &[("app.tsx", code)])
}

fn in_files(css: &str, code: &[(&str, &str)]) -> (Purposes, Purposes) {
    let mut theme = Theme::parse(css);
    theme.add_dark();
    let modes = theme.modes(|_| true);
    let color = |mode: usize, name: &str| theme.color(&modes[mode], theme.raw(&modes[mode], name).unwrap_or(name));
    let (light, dark) = (|name: &str| color(0, name), |name: &str| color(1, name));
    let themes = [Shown { is_dark: false, color: &light }, Shown { is_dark: true, color: &dark }];
    let mut found = find(&parts_of(css, code, ""), &themes).into_iter();
    (found.next().unwrap(), found.next().unwrap())
}

fn look(css: &str, code: &str) -> Purposes {
    both(css, code).0
}

const THEME: &str = "@theme { --font-display: Young, serif; --color-lime: #f1f5ee; --color-plum: #ad589d; --color-plum-deep: #7b2f63;
--color-fern: #22573a; --color-ink: #1e2620; --color-moss: #586556; --color-line: #cdd8c8; --color-red-600: #dc2626; }
html { background: var(--color-lime); color: var(--color-ink); }
";

/// Without the page and its text, which are the same in every test with this theme.
fn tokens(p: &Purposes) -> Vec<(&str, &str)> {
    p.tokens.iter().map(|(k, v)| (*k, v.as_str())).filter(|(k, _)| ![PAGE, TEXT].contains(k)).collect()
}

#[test]
fn a_utility_is_a_rule_for_its_class() {
    let rule = "@utility btn-primary { background: var(--color-fern); color: #fff; border-radius: 10px; &:hover { background: var(--color-ink); } }";
    let p = look(&format!("{THEME}{rule}"), "const A = () => <a className=\"btn-primary\">Go</a>;");
    assert_eq!([MAIN, LABEL, HOVER, CONTROL].map(|path| p.tokens[path].as_str()), ["--color-fern", "white", "--color-ink", "10px"]);
    assert_eq!(p.said[MAIN], "the main button is --color-fern (as in .btn-primary)");
}

/// A small app with a component for each kind of title, as shadcn has them.
const PARTS: &str = "function PageHeader({ title }) { return <header><h1 className=\"text-xl font-semibold\">{title}</h1></header>; }
function DialogTitle(props) { return <Base.Title className=\"text-lg font-medium\" {...props} />; }
function CardTitle(props) { return <h3 className=\"text-sm font-semibold tracking-tight\" {...props} />; }
const A = () => <><PageHeader/><PageHeader/><DialogTitle/><DialogTitle/><CardTitle/><CardTitle/></>;\n";

/// Text styles with the size of titles on a phone and on a wide screen in pixels, and their weight.
fn sizes(p: &Purposes) -> Vec<(&str, f64, f64, u16)> {
    let mut all: Vec<_> = p.titles.iter().map(|(style, t)| (*style, t.size[0] * 16.0, t.size[1] * 16.0, t.weight.unwrap_or_default())).collect();
    all.sort_by_key(|(style, ..)| std::cmp::Reverse(*style));
    all
}

#[test]
fn a_list_with_a_name_counts_on_the_elements_that_have_it() {
    let card = "const Card = ({ className }) => <div className={cn(\"rounded-md border bg-white p-4 shadow-sm\", className)}><p>Hi</p></div>;\n";
    for list in ["const surface = \"rounded-3xl p-8 shadow-xl\";\nconst Page = () => {", "const Page = () => {\n  const surface = cn(\"rounded-3xl p-8 shadow-xl\");"] {
        let p = look("", &format!("{card}{list}\n  return <>{}<Card/></>;\n}};", "<Card className={surface}/>".repeat(4)));
        assert_eq!((p.tokens[BOX].as_str(), p.tokens[ROOM].as_str(), p.shadow.as_ref().map(|(class, _)| class.as_str())), ("--radius-3xl", "2rem", Some("shadow-xl")), "{list}");
    }
    // One in the middle of a page with its width in another text, and one that nothing has.
    let p = look("", "const wrap = \"mx-auto max-w-5xl px-5\";\nconst A = () => <><div className={wrap}/><div className={wrap}/></>;");
    assert_eq!(p.tokens.get(GUTTER).map(String::as_str), Some("1.25rem"));
}

#[test]
fn nothing_is_made_up() {
    let p = look(THEME, "const A = () => <p className=\"text-plum border-line bg-lime\">x</p>;");
    assert_eq!((tokens(&p), p.brand.as_deref(), p.weight, p.pill), (vec![], None, None, false), "a colour on one label is not that of the app");
    assert_eq!(look("", ""), Purposes::default());
}
