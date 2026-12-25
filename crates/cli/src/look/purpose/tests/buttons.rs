//! Buttons and fields.

use super::{THEME, both, look, tokens};
use crate::look::purpose::{CONTROL, FIELD, FIELD_EDGE, HEADING, HEIGHTS, HOVER, LABEL, LABEL_HOVER, MAIN};

#[test]
fn a_menu_says_nothing_about_buttons() {
    let code = format!("const buttonVariants = cva(\"rounded-md\", {{ variants: {{
  variant: {{ default: \"bg-plum text-white\" }}, size: {{ default: \"h-9\", sm: \"h-8\", lg: \"h-10\" }} }} }});
const menuButtonVariants = cva(\"rounded-xl\", {{ variants: {{ size: {{ default: \"h-8\", sm: \"h-7\", lg: \"h-12\" }} }} }});
const Button = () => <button className={{buttonVariants()}}/>;
const MenuButton = () => <button className={{menuButtonVariants()}}/>;
const page = <nav><Button/>{}</nav>;", "<MenuButton/>".repeat(9));
    let p = look(THEME, &code);
    let sizes = HEIGHTS.map(|(path, _)| p.tokens[path].as_str());
    assert_eq!((sizes, p.tokens[CONTROL].as_str()), (["2rem", "2.25rem", "2.5rem"], "--radius-md"));
}

#[test]
fn a_stylesheet_with_classes_for_buttons() {
    let css = format!("{THEME}
h1, h2 {{ font-family: var(--font-display); font-weight: 400; }}
:focus-visible {{ outline: 2px solid var(--color-fern); }}
.btn {{ border-radius: 999px; }}
.btn-primary {{ background: var(--color-plum-deep); color: var(--color-lime); }}
.btn-primary:hover {{ background: var(--color-fern); }}
.btn-ghost {{ @apply bg-plum text-white hover:bg-ink; }}
@media print {{ .btn-primary {{ background: var(--color-line); }} }}");
    let code = "const A = () => <p className=\"text-moss border-line\"><a className=\"btn btn-primary\">Book</a><a className=\"btn btn-ghost\">x</a>
<a className=\"btn btn-ghost\">y</a><i className=\"text-moss border-line\"/><i className=\"text-moss border-line\"/><i className=\"text-moss border-line\"/><i className=\"text-moss border-line\"/></p>;";
    let p = look(&css, code);
    let want = [
        ("color.action.primary.bg", "--color-plum-deep"), ("color.action.primary.bg-hover", "--color-fern"), ("color.action.primary.fg", "--color-lime"),
        ("color.border.default", "--color-line"), ("color.focus.ring", "--color-fern"), ("color.text.muted", "--color-moss"),
        ("font.family.heading", "--font-display"),
    ];
    assert_eq!(tokens(&p), want, "a name with primary in it wins from a more common one");
    assert_eq!((p.brand.as_deref(), p.weight, p.pill), (Some("--color-plum-deep"), Some(400), true));
    assert_eq!(p.said[MAIN], "the main button is --color-plum-deep (as in .btn-primary)");
    assert_eq!(p.said["color.text.muted"], "supporting text is --color-moss (used 5 times)");
}

#[test]
fn classes_in_the_code() {
    // The page itself, and rows that can be clicked, are no buttons, however many there are.
    let code = "const A = () => <ul><button className=\"bg-lime text-ink\"/><button className=\"bg-lime\"/><button className=\"bg-lime\"/>
<button className=\"bg-fern text-white rounded-full hover:bg-ink\"/><Link className=\"bg-fern text-white rounded-full\"/><div className=\"bg-plum\"/><div className=\"bg-plum\"/><div className=\"bg-plum\"/>
<button className=\"bg-red-600\"/><button className=\"bg-red-600\"/><button className=\"bg-red-600\"/><h1 className=\"font-display font-black\"/></ul>;";
    let p = look(THEME, code);
    assert_eq!(p.tokens[MAIN], "--color-fern");
    assert_eq!((p.tokens["color.action.primary.fg"].as_str(), p.tokens["color.action.primary.bg-hover"].as_str()), ("white", "--color-ink"));
    assert_eq!((p.tokens[HEADING].as_str(), p.weight, p.pill), ("--font-display", Some(900), true));
}

#[test]
fn a_button_with_variants() {
    // The shared line has the corner, and the word primary or default says which one is the main button.
    let choice = "const buttonClass = ({ variant = 'primary' }) => cx('inline-flex rounded-full', variant === 'primary' && 'bg-plum-deep text-white', variant === 'quiet' && 'bg-fern');
const B = () => <button className=\"bg-fern rounded-md\"/>;";
    let p = look(THEME, choice);
    assert_eq!((p.tokens[MAIN].as_str(), p.pill), ("--color-plum-deep", true));
    let map = "export const buttonVariants = cva(\"inline-flex rounded-lg\", { variants: { variant: { quiet: \"bg-plum\", default: \"bg-fern text-white\" },
size: { xs: \"rounded-sm h-6\", sm: \"rounded-sm h-7\", default: \"px-4 h-9\", \"icon-sm\": \"h-8\", \"icon-lg\": \"h-11\" } } });
export function Button(p) { return <button className={buttonVariants(p)}/>; }
function Page() { return <><Button/><Button/><Button/><a className=\"bg-fern rounded-xl\"/><a className=\"bg-fern rounded-xl\"/></>; }";
    let p = look(THEME, map);
    assert_eq!((p.tokens[MAIN].as_str(), p.tokens[CONTROL].as_str(), p.pill), ("--color-fern", "--radius-lg", false));
    assert_eq!(HEIGHTS.map(|(path, _)| p.tokens[path].as_str()), ["1.75rem", "2.25rem", "2.5rem"], "one more step where the app has none");
    // Next to a button is not a button, and the other side of a choice is not the main one.
    let beside = "const primaryLook = 'text-ink'; const C = () => <div><Button/><div className=\"bg-plum\"/><i className={x === 'primary' ? 'text-white' : 'bg-plum'}/></div>;";
    assert_eq!(tokens(&look(THEME, beside)), []);
}

#[test]
fn a_class_on_links_is_a_button_whatever_its_name() {
    let css = format!("{THEME}.pill {{ border-radius: 999px; }} .pill-fern {{ background: var(--color-fern); color: #fff; }} .box {{ background: var(--color-plum); }}");
    let p = look(&css, "const A = () => <p><a className=\"pill pill-fern\"/><Link className=\"pill pill-fern\"/><i className=\"box\"/><i className=\"box\"/><i className=\"box\"/></p>;");
    assert_eq!((p.tokens[MAIN].as_str(), p.tokens["color.action.primary.fg"].as_str(), p.pill), ("--color-fern", "white", true));
}

#[test]
fn buttons_labels_and_fields_have_one_text_style() {
    let label = |code: &str| look(THEME, &format!("const A = () => <>{code}</>;")).label;
    let button = "<button className=\"bg-fern text-sm font-bold\">Save</button>";
    let field = "<label className=\"text-sm font-bold\">Name</label><input className=\"text-sm\"/>";
    assert_eq!(label(&format!("{button}{field}")), (Some(700), Some("0.875rem".into())));
    assert_eq!(label(&format!("{button}{}", field.replace("sm font-bold", "xs font-medium"))), (None, None), "they do not agree");
    assert_eq!(label(&format!("{button}{}", "<button className=\"bg-fern\">Save</button>".repeat(2))), (None, None), "most say nothing");
}

#[test]
fn the_edge_of_a_field_has_to_be_seen() {
    let edge = |class: &str| {
        let p = look(THEME, &format!("const A = () => <>{}</>;", format!("<input className=\"border {class}\"/>").repeat(3)));
        p.tokens.get(FIELD_EDGE).cloned()
    };
    assert_eq!((edge("border-ink").as_deref(), edge("border-line")), (Some("--color-ink"), None));
}

#[test]
fn square_buttons_with_only_a_line_around_them() {
    let p = look(THEME, &format!("const A = () => <>{}</>;", "<button className=\"border-2 border-ink px-4 py-2 hover:bg-ink hover:text-white\">Go</button>".repeat(3)));
    assert_eq!([MAIN, CONTROL].map(|path| p.tokens[path].as_str()), ["--color-ink", "0px"]);
}

#[test]
fn not_all_that_can_be_pressed_is_a_button() {
    for other in [
        "<button className=\"size-12 rounded-full bg-plum\"><svg/></button>",
        "<button className=\"h-14 w-14 rounded-full bg-plum\">?</button>",
        "<button className=\"w-full bg-plum px-3 text-left\">A line in a menu</button>",
        "<button className=\"bg-plum\"><h3>A card</h3><p>With text</p></button>",
        "<button role=\"tab\" className=\"bg-plum\">One</button>",
        "<button role=\"switch\" className=\"bg-plum\">On</button>",
        "<button className={cx('px-4', isActive && 'bg-plum')}>One</button>",
        "<button className={isActive ? 'bg-plum' : 'border'}>One</button>", "<button className={cx('px-4', { 'bg-plum': isActive })}>One</button>",
    ] {
        let p = look(THEME, &format!("const A = () => <><button className=\"bg-fern h-9 text-white\">Save</button>{}</>;", other.repeat(6)));
        assert_eq!((p.tokens[MAIN].as_str(), p.tokens["size.control.md"].as_str()), ("--color-fern", "2.25rem"), "{other}");
    }
}

#[test]
fn red_can_be_the_colour_of_an_app() {
    let main = |code: String| {
        let p = look(THEME, &format!("const A = () => <>{code}</>;"));
        p.tokens.get(MAIN).cloned()
    };
    let red = "<button className=\"bg-red-600 text-white\">Book</button>";
    let is_red = Some("--color-red-600".to_string());
    assert_eq!(main(red.repeat(3)), is_red);
    assert_eq!(main(red.replace("button", "a")), is_red, "a link takes nothing away");
    assert_eq!(main(red.repeat(2)), None, "two can be for two bad things");
    assert_eq!(main(red.replace("Book", "Delete").repeat(9)), None);
    assert_eq!(main(red.replace("<button", "<button onClick={removeRow}").repeat(9)), None);
    assert_eq!(main(format!("{}<button className=\"bg-fern\">Save</button>", red.repeat(9))).as_deref(), Some("--color-fern"));
}

#[test]
fn the_main_button_can_be_a_gradient_or_a_written_out_colour() {
    for (classes, want) in [
        ("bg-linear-to-r from-plum to-fern", Some("--color-plum")), ("bg-gradient-to-br from-plum via-fern to-ink", Some("--color-plum")),
        ("bg-fern bg-linear-to-t from-ink to-transparent", Some("--color-fern")), ("bg-linear-to-t from-plum to-transparent", None),
        ("bg-linear-to-r from-plum to-fern bg-clip-text text-transparent", None), ("bg-[#FF5A1F] text-white", Some("#ff5a1f")),
        ("bg-plum/50", None), ("border border-line", None),
    ] {
        let p = look(THEME, &format!("const A = () => <button className=\"{classes}\">Go</button>;"));
        assert_eq!(p.tokens.get(MAIN).map(String::as_str), want, "{classes}");
        assert!(want.is_none() || p.brand.as_deref() == want, "links and focus have the same colour: {classes}");
    }
    let css = ".btn { background: linear-gradient(90deg, #7c3aed, #2563eb); }";
    assert_eq!(look(css, "const A = () => <a className=\"btn\">Go</a>;").tokens[MAIN], "#7c3aed");
}

#[test]
fn a_label_stays_readable_under_the_pointer() {
    let under = |class: &str| {
        let p = look(THEME, &format!("const A = () => <a className=\"bg-fern text-white {class}\">Go</a>;"));
        [HOVER, LABEL_HOVER].map(|path| p.tokens.get(path).cloned().unwrap_or_default())
    };
    assert_eq!(under("hover:bg-ink"), ["--color-ink", ""]);
    assert_eq!(under("hover:bg-lime hover:text-ink"), ["--color-lime", "--color-ink"], "the text changes with it");
    assert_eq!(under("hover:bg-lime"), ["", ""], "white on nearly white");
    assert_eq!(under("hover:bg-ink hover:text-white"), ["--color-ink", ""], "text that stays the same needs no token of its own");
}

#[test]
fn a_button_has_its_height_and_corner_however_it_is_written() {
    let (kinds, sizes) = ("{ primary: 'bg-fern text-white', quiet: 'border' }", "{ sm: 'h-9', md: 'h-12', lg: 'h-14' }");
    let maps = format!("const kinds = {kinds};\nconst sizes = {sizes};\n");
    let variants = format!("variants: {{ kind: {kinds}, size: {sizes} }}, defaultVariants: {{ size: 'md' }}");
    let start = "export function Button({ kind = 'primary', size = 'md' }) {\n";
    let component = |list: &str| format!("{start}  return <button className={{{list}}}>Save</button>;\n}}\n");
    let inside = format!("{start}  const base = 'rounded-full';\n  {}", maps.replace('\n', "\n  "));
    for code in [
        format!("{maps}{}", component("cn('rounded-full', kinds[kind], sizes[size])")),
        format!("{maps}const base = 'rounded-full';\n{}", component("`${base} ${kinds[kind]} ${sizes[size]}`")),
        component("[base, kinds[kind], sizes[size]].join(' ')").replace(start, &inside),
        format!("const button = cva('rounded-full', {{ {variants} }});\n{}", component("button({ kind, size })")),
        format!("const button = tv({{ base: 'rounded-full', {variants} }});\n{}", component("button({ kind, size })")),
    ] {
        let p = look(THEME, &code);
        let heights = HEIGHTS.map(|(path, _)| p.tokens.get(path).map(String::as_str).unwrap_or_default());
        assert_eq!(heights, ["2.25rem", "3rem", "3.5rem"], "{code}");
        let corner = p.tokens[CONTROL].as_str();
        assert_eq!((p.tokens[MAIN].as_str(), p.pill, corner), ("--color-fern", true, "1.75rem"), "round is half of the highest: {code}");
        assert_eq!(p.said["size.control.md"], "buttons are 48px high (as in your own)");
    }
    let one = |classes: &str| look(THEME, &format!("const A = () => <button className=\"bg-fern {classes}\">Save</button>;")).tokens;
    for (classes, height, corner) in [
        ("h-[42px] rounded-[10px]", "2.625rem", "10px"), ("px-4 py-2 text-sm rounded-md", "2.25rem", "--radius-md"),
        ("h-11 md:h-9 rounded-none", "2.25rem", "0px"), ("h-9 max-md:h-11 rounded-none", "2.25rem", "0px"), ("h-11 min-[700px]:h-9 rounded-none", "2.25rem", "0px"),
    ] {
        assert_eq!((one(classes)["size.control.md"].as_str(), one(classes)[CONTROL].as_str()), (height, corner), "{classes}");
    }
    // Where 1rem is 10px, something that is written in pixels is more of these.
    for (classes, height, corner) in [
        ("h-[48px] rounded-[10px]", "4.8rem", "10px"), ("h-[4.8rem] rounded-[1rem]", "4.8rem", "1rem"), ("border border-solid py-[1.2rem] h-12 rounded-none", "3rem", "0px"),
    ] {
        let p = look(&format!("{THEME}html {{ font-size: 62.5%; }}"), &format!("const A = () => <button className=\"bg-fern {classes}\">Save</button>;"));
        assert_eq!((p.tokens["size.control.md"].as_str(), p.tokens[CONTROL].as_str()), (height, corner), "{classes}");
    }
    assert_eq!(one("h-5").get("size.control.md"), None, "that one is inside a line of text");
}

#[test]
fn what_a_button_says_itself_comes_before_what_it_shares() {
    let (main, quiet) = ("bg-fern text-white rounded-xl h-11", "border text-moss rounded-md h-9");
    for code in [
        format!("const Button = ({{ primary }}) => <button className={{cx('px-4', primary ? '{main}' : '{quiet}')}}>Go</button>;"),
        format!("const Button = ({{ primary }}) => <button className={{cx('px-4', {{ '{main}': primary, '{quiet}': !primary }})}}>Go</button>;"),
        format!("const Links = () => <><Link className=\"{quiet}\">Log in</Link><Link className=\"{main}\">Sign up</Link></>;"),
        format!("const look = cva('{quiet}', {{ variants: {{ kind: {{ primary: '{main}' }} }} }});\nconst Button = (p) => <button className={{look(p)}}>Go</button>;"),
        format!("const Button = ({{ kind = 'primary' }}) => <button className={{`px-4 ${{kind === 'primary' ? '{main}' : '{quiet}'}}`}}>Go</button>;
const Page = () => <><Button/><Button/><Button kind=\"quiet\"/><Button kind=\"quiet\"/><Button kind=\"quiet\"/></>;"),
    ] {
        let p = look(THEME, &code);
        let found = [MAIN, LABEL, CONTROL, "size.control.md"].map(|path| p.tokens.get(path).map(String::as_str).unwrap_or_default());
        assert_eq!(found, ["--color-fern", "white", "--radius-xl", "2.75rem"], "{code}");
    }
}

#[test]
fn corners_that_no_token_can_hold_are_left_out() {
    let corner = |value: &str| {
        let css = format!("{THEME}.btn {{ background: var(--color-fern); border-radius: {value}; }}");
        look(&css, "const A = () => <a className=\"btn\">Go</a>;").tokens.get(CONTROL).cloned()
    };
    assert_eq!(["0", "0.5em", "50%", "calc(1rem - 6px)"].map(|v| corner(v).unwrap_or_default()), ["0px", "", "", "0.625rem"]);
}

#[test]
fn the_other_main_button_has_a_class() {
    let css = "@theme { --color-moss: #0f766e; --color-plum: #6b2140; }\n.solid { background: var(--color-plum); color: #fff; }\n";
    let page = format!("const A = () => <main>{}{}</main>;", "<Button>Go</Button>".repeat(2), "<Button variant=\"order\">Order</Button>".repeat(5));
    for (class, shown) in [("bg-plum", "bg-plum"), ("solid", ".solid"), ("bg-[var(--color-plum)]", "bg-[var(--color-plum)]")] {
        let own = format!("const button = cva(\"h-10 rounded-md px-4\", {{ variants: {{ variant: {{ default: \"bg-moss text-white\", order: \"{class} text-white\" }} }}, defaultVariants: {{ variant: \"default\" }} }});
const Button = ({{ variant, ...props }}) => <button className={{button({{ variant }})}} {{...props}} />;\n");
        let p = look(css, &format!("{own}{page}"));
        assert_eq!(p.rival, Some([("--color-moss".to_string(), 2), ("--color-plum".to_string(), 5)]), "{class}");
        assert_eq!(p.rival_class.as_deref(), Some(shown));
    }
}

#[test]
fn a_component_between_passes_on_what_a_button_is() {
    let button = "const buttonVariants = cva(\"rounded-lg\", { variants: { variant: { default: \"bg-fern text-white\", outline: \"border\", plum: \"bg-plum text-white\" } } });
const Button = ({ variant = 'default', ...props }) => <button className={buttonVariants({ variant })} {...props}/>;
const Action = ({ variant = 'outline', ...props }) => <Button variant={variant} {...props}/>;\n";
    let of = |page: &str| {
        let plain = if page.contains("<Plain") { "const Plain = (props) => <Button {...props}/>;\n" } else { "" };
        let p = look(THEME, &format!("{button}{plain}const Page = () => <><Button/><Button/>{page}</>;"));
        (p.said[MAIN].clone(), p.rival.map(|both| both.map(|(name, n)| format!("{name} {n}"))))
    };
    let is = |n: usize, rival: Option<[&str; 2]>| (format!("the main button is --color-fern (used {n} times)"), rival.map(|both| both.map(str::to_string)));
    assert_eq!(of(&"<Action/>".repeat(6)), is(2, None), "its own default counts");
    assert_eq!(of(&"<Action variant=\"plum\"/>".repeat(3)), is(2, Some(["--color-fern 2", "--color-plum 3"])));
    assert_eq!(of(&"<Plain/>".repeat(3)), is(5, None));
    assert_eq!(of(&"<Plain variant=\"plum\"/>".repeat(3)), is(2, Some(["--color-fern 2", "--color-plum 3"])), "it takes what it gets");
    assert_eq!(of(&"<Button variant={isOpen ? \"plum\" : \"outline\"}/>".repeat(5)), is(2, None), "nobody knows which one it is");
}

#[test]
fn a_field_in_the_dark_can_let_something_through() {
    let css = ":root { --page: #fff; --ink: #111; --night: #222; } .dark { --page: #111; --ink: #eee; }\n@theme inline { --color-page: var(--page); --color-ink: var(--ink); --color-night: var(--night); }
body { background: var(--page); color: var(--ink); }";
    let field = |clear: usize, solid: usize| {
        let code = [("dark:bg-night/30", clear), ("dark:bg-night", solid)].map(|(dark, n)| format!("<input className=\"h-9 border bg-white {dark}\"/>").repeat(n)).concat();
        both(css, &format!("const A = () => <>{code}</>;")).1.tokens.get(FIELD).cloned()
    };
    assert_eq!((field(1, 4).as_deref(), field(4, 2)), (Some("--color-night"), None), "most of them have no colour of their own");
}

#[test]
fn buttons_in_capitals_and_the_size_of_text_are_noticed() {
    let capitals = |css: &str, class: &str| look(&format!("{THEME}{css}"), &format!("const A = () => <>{}</>;", format!("<button className=\"bg-fern px-4 text-white {class}\">Go</button>").repeat(3))).capitals;
    assert_eq!((capitals("", ""), capitals("", "uppercase").as_deref()), (None, Some("")));
    assert_eq!(capitals("", "uppercase tracking-[0.12em]").as_deref(), Some("0.12em"));
    assert_eq!(capitals("button { text-transform: uppercase; letter-spacing: 0.1em; }", "").as_deref(), Some("0.1em"));
    let text = |css: &str, code: &str| look(css, code).text;
    assert_eq!((text("body { font-size: 13px; }", ""), text("body { color: red; }", "")), (Some(0.8125), None));
    assert_eq!(text("", "const App = () => <body className=\"text-[17px]\"><main/></body>;"), Some(1.0625));
    assert_eq!(text("", "const App = () => <p className=\"text-[17px]\">Hi</p>;"), None, "that is one text");
}

#[test]
fn fields_have_a_height_and_a_corner_of_their_own() {
    let field = |code: &str| look("", &format!("const A = () => <>{code}</>;")).field.map(Option::unwrap_or_default);
    let one = "<input className=\"h-12 rounded-xl border px-3\"/>";
    for (code, want) in [
        (one.repeat(3), ["3rem", "--radius-xl"]), (format!("{}<select className=\"h-12 rounded-xl\"/>", one.repeat(2)), ["3rem", "--radius-xl"]),
        // One of several lines is higher, and what has a box or a dot to press is something else.
        (format!("{}{}", one.repeat(2), "<textarea className=\"h-32 rounded-xl\"/>".repeat(9)), ["3rem", "--radius-xl"]),
        ("<input type=\"checkbox\" className=\"h-12 rounded-xl\"/><input type=\"radio\" className=\"h-12 rounded-xl\"/>".repeat(3), ["", ""]),
        // Space around the text gives a height as well, and one inside a line of text says nothing.
        ("<input className=\"border px-3 py-2 text-base\"/>".repeat(3), ["2.625rem", ""]), ("<input className=\"h-5\"/>".repeat(3), ["", ""]),
        ([one, "<input className=\"h-9\"/>"].concat().repeat(3), ["", ""]),
        // Larger text on a phone, so that it does not zoom in.
        ("<input className=\"border py-2 text-base sm:text-sm\"/>".repeat(3), ["2.375rem", ""]), ("<input className=\"h-11 md:h-9\"/>".repeat(3), ["2.25rem", ""]),
    ] {
        assert_eq!(field(&code), want, "{code}");
    }
    // Nobody says anything about most of these. A component says it for all of its uses, whatever those add.
    assert_eq!(field(&(one.repeat(2) + &"<input className=\"bg-white\"/>".repeat(3))), ["", ""]);
    let input = "const Input = ({ className }) => <input className={cn(\"h-12 rounded-xl border\", className)}/>;";
    let uses = "<Input className=\"bg-white\"/>".repeat(3);
    assert_eq!(look("", &format!("{input}\nconst A = () => <>{uses}</>;")).field, [Some("3rem".into()), Some("--radius-xl".into())]);
    // The classes can be somewhere else.
    let shared = |on: &str| look("", &format!("const control = \"h-10 rounded-lg border\";\nconst A = () => <><{on} className={{control}}/><{on} className={{control}}/></>;")).field;
    assert_eq!((shared("input"), shared("div")), ([Some("2.5rem".into()), Some("--radius-lg".into())], [None, None]));
}

#[test]
fn two_filled_buttons_are_both_named_when_the_other_one_is_used_more() {
    let button = "const buttonVariants = cva(\"rounded-lg\", { variants: { variant: { default: \"bg-fern text-white\", plum: \"bg-plum text-white\", destructive: \"bg-red-600 text-white\" } } });
const Button = ({ variant = 'default' }) => <button className={buttonVariants({ variant })}/>;\n";
    let rival = |usual: usize, kind: &str, n: usize| {
        let page = format!("const Page = () => <>{}{}</>;", "<Button/>".repeat(usual), format!("<Button variant=\"{kind}\"/>").repeat(n));
        let p = look(THEME, &format!("{button}{page}"));
        assert_eq!(p.tokens[MAIN], "--color-fern");
        p.rival.map(|both| both.map(|(name, n)| format!("{name} {n}")))
    };
    assert_eq!(rival(2, "plum", 3), Some(["--color-fern 2".into(), "--color-plum 3".into()]));
    assert_eq!((rival(3, "plum", 3), rival(2, "destructive", 5)), (None, None), "one that takes something away is no main action");
    let elsewhere = format!("{button}const Page = () => <><Button/><Button/>{}</>;", "<button className=\"bg-plum text-white\">x</button>".repeat(3));
    assert_eq!(look(THEME, &elsewhere).rival, None, "that is not a button of the same component");
}
