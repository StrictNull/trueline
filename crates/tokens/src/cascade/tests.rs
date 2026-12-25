use super::compare::{differs, plain};
use super::layers::{by_layer, layers};
use super::selectors::{Fact, selectors};
use super::{Cascade, selector_of};

#[test]
fn what_a_new_variable_does_in_a_theme_counts_for_those_that_read_it() {
    let before = ":root { --line: #ddd; --page: #fff; } .dark { --page: #111; }";
    let after = ":root { --page: #fff; --edge: #ddd; --line: var(--edge); } .dark { --page: #111;";
    agree(before, &format!("{after} }}"));
    disagree(before, &format!("{after} --edge: #444; }}"), "--line is #ddd and would become var(--edge) with .dark");
}

fn differences(before: &str, after: &str) -> Vec<String> {
    let (before, after) = (Cascade::read(&[before]), Cascade::read(&[after]));
    before.rules.keys().filter_map(|n| differs(&before, &after, n)).collect()
}

fn agree(before: &str, after: &str) {
    assert_eq!(differences(before, after), Vec::<String>::new(), "{before}\n{after}");
}

fn disagree(before: &str, after: &str, want: &str) {
    assert_eq!(differences(before, after), [want], "{before}\n{after}");
}

#[test]
fn a_theme_can_come_on_with_a_variant() {
    let system = "@media (prefers-color-scheme: dark)";
    for (rule, want) in [
        ("", vec![system]), ("@custom-variant dark (@media (prefers-color-scheme: dark));", vec![system]),
        ("@custom-variant dark (&:is(.dark *));", vec![".dark"]), ("@custom-variant dark (&:where(.dark, .dark *));", vec![".dark"]),
        ("@custom-variant dark (&:where([data-theme=dark], [data-theme=dark] *));", vec!["[data-theme=\"dark\"]"]),
        ("@custom-variant dark {\n  &:where(.night, .night *) {\n    @slot;\n  }\n}", vec![".night"]),
        ("@custom-variant dark (&:is(.dark *), &:is(.dim *));", vec![".dark", ".dim"]),
        ("@custom-variant dark (&:not(.light, .light *));", vec![":root:not(.light)"]),
        ("@custom-variant dark { @media (prefers-color-scheme: dark) { &:not(.light *) { @slot; } } &:is(.dark *) { @slot; } }",
            vec![".dark", "@media (prefers-color-scheme: dark) { :root:not(.light) }"]),
        // It depends on the screen, or nobody knows what it asks.
        ("@custom-variant dark (@media (width >= 40rem));", vec![]), ("@custom-variant dark ();", vec![]),
        ("@custom-variant dark ø;", vec![]), ("@custom-variant dark ", vec![]),
    ] {
        assert_eq!(Cascade::read(&[rule]).theme_for("dark"), want, "{rule}");
    }
}

#[test]
fn selectors_say_what_they_ask() {
    let facts = |text: &str| -> Vec<Vec<(Fact, bool)>> { selectors(text).into_iter().map(|c| c.facts.into_iter().collect()).collect() };
    let own = |t: &str| Fact::Own(t.into());
    let around = |t: &str| Fact::Around(t.into());
    assert_eq!(facts(":root, .dark"), [vec![(Fact::Root, true)], vec![(own(".dark"), true)]]);
    assert_eq!(facts("html.dark[data-x='1 2']"), [vec![(Fact::Root, true), (own(".dark"), true), (own("[data-x=12]"), true)]]);
    assert_eq!(facts(".dark .guest"), [vec![(Fact::Root, false), (own(".guest"), true), (around(".dark"), true)]]);
    assert_eq!(facts(":is(.dark *)"), [vec![(Fact::Root, false), (around(".dark"), true)]]);
    for near in [".dark > .guest", ".dark + .guest", ".dark>.guest"] {
        let asks = Fact::Asks(near.replace(' ', ""));
        assert_eq!(facts(near), [vec![(Fact::Root, false), (own(".guest"), true), (around(".dark"), true), (asks, true)]], "{near}");
    }
    assert_eq!(facts("html > body.dark"), facts("html body.dark"));
    assert_eq!(facts("&:where(.dark, .dark *)"), [vec![(own(".dark"), true)], vec![(Fact::Root, false), (around(".dark"), true)]]);
    assert_eq!(facts(":root:not([data-theme=\"light\"])"), [vec![(Fact::Root, true), (own("[data-theme=light]"), false)]]);
    assert_eq!(facts(":not(.a, .b)"), [vec![(own(".a"), false), (own(".b"), false)]]);
    assert_eq!(facts(":not(.a.b)"), [vec![(own(".a"), false)], vec![(own(".b"), false)]]);
    assert_eq!(facts("html:not(:root)"), Vec::<Vec<(Fact, bool)>>::new(), "this is never true");
    assert_eq!(facts(":not(.a, .a.b, .a.c)"), [vec![(own(".a"), false)]], "where `.a` is not, the others are not either");
    assert_eq!(facts(".md\\:a:hover"), [vec![(own(".md\\:a"), true), (own(":hover"), true)]]);
    let weight = |text: &str| selectors(text)[0].weight;
    assert_eq!([":root.dark", ":where(.a) b", ":is(#x, .a)", "html::before", ":not(.a)"].map(weight), [[0, 2, 0], [0, 0, 1], [1, 0, 0], [0, 0, 2], [0, 1, 0]]);
}

#[test]
fn a_block_in_another_one() {
    let of = |context: &[&str]| selector_of(&context.iter().map(|c| c.to_string()).collect::<Vec<_>>());
    assert_eq!(of(&["@layer base", ".a, .b"]).unwrap(), ".a, .b");
    assert_eq!(of(&[".a, .b", "@media print", "&:hover, .c"]).unwrap(), ":is(.a, .b):hover, :is(.a, .b) .c");
    assert_eq!(of(&["@utility card", "& > p"]).unwrap(), ":is(.card) > p");
    assert_eq!(of(&["@theme inline"]), None);
    disagree(".a { &.x, .b { --ink: red } }", ".a { &.x, .c { --ink: red } }", "--ink is red and would become nothing on the body and with .b and inside .a");
}

/// Tailwind writes an `inline` name on the page only when a class or a text has it, and a `static` one always.
#[test]
fn a_name_that_only_code_puts_together_stays_on_the_page() {
    let theme = |how: &str| Cascade::read(&[&format!(":root {{ --chart-1: red }} @theme {how} {{ --color-chart-1: var(--chart-1) }}")]);
    let of = |before: &str, after: &str| differs(&theme(before), &theme(after), "--color-chart-1");
    assert_eq!(of("inline static", "inline").as_deref(), Some("--color-chart-1 would only be there for classes"));
    assert_eq!(of("inline static", "static inline"), None);
    assert_eq!(of("inline", "inline"), None);
    assert_eq!(of("inline", "inline static"), None);
}

#[test]
fn the_same_in_another_form() {
    agree(":root { --a: #FFF; --b: .5rem; --font-x: 'Open Sans', serif }", ":root { --font-x: Open Sans,serif; --b: 0.50rem; --a: oklch(1 0 0) }");
    agree(":root { --a: 1 } .dark { --a: 2 }", ".dark { --a: 2 } :root { --a: 1 } .dark { --a: 2 }");
    agree(":root { &.dark { --a: 2 } --a: 1 }", ":root { --a: 1 } html.dark { --a: 2 } @media print { .x { --b: 1 } }");
    agree(":root { --a: calc( var(--r)  - 2px ); --b: calc(var(--r)*2) }", ":root { --a: calc(var(--r) - 2px); --b: calc(var(--r) * 2) }");
    agree("@theme inline { --color-a: #123456 }", "@theme static { --color-a: #123456 }");
    // `.light` is new, so nothing in the app has it.
    agree(":root { --a: 1 } .dark { --a: 2 }", ":root, .light { --a: 1 } .dark { --a: 2 }");
}

#[test]
fn declarations_with_the_weakest_first() {
    let css = ["a { top: 1px } @layer base { a { top: 2px } a { left: 2px !important } } @utility a { top: 3px } b { top: 4px !important }",
        "@layer own.part { a { top: 5px } } @layer components { a { top: 6px } } a { top: 7px }"];
    let all: Vec<String> = by_layer(&css).into_iter().map(|d| d.value).collect();
    assert_eq!(all, ["2px", "6px", "3px", "5px", "1px", "7px", "4px", "2px"]);
}

#[test]
fn layers_from_weak_to_strong() {
    let of = |sheets: &[&str]| layers(sheets).join(" ");
    let usual = "theme base components utilities";
    for (sheets, want) in [
        (vec!["a {}"], usual), (vec!["@import \"tailwindcss\"; @layer own { a { top: 1px } }"], "theme base components utilities own"),
        (vec!["@layer old, theme, base; @import 'tailwindcss';"], "old theme base components utilities"),
        (vec!["@import url(\"./old.css\") layer(old); @import \"tailwindcss\" source(none);"], "old theme base components utilities"),
        // What stands behind the first rule comes too late for that.
        (vec!["@import \"tailwindcss\"; a {} @layer old, theme;"], "theme base components utilities old"),
        // The one that imports is the last of the list, and what it says at its top still comes first.
        (vec!["@layer own { a {} }", "@layer old, own; @import \"tailwindcss\"; @import \"./own.css\";"], "old own theme base components utilities"),
        // A layer wins from those inside it.
        (vec!["@layer base { a {} @layer theme { a {} } @layer x.y; }"], "theme base.theme base.x.y base.x base components utilities"),
        (vec!["@import \"tailwindcss\" layer(tw);"], "tw.theme tw.base tw.components tw.utilities tw theme base components utilities"),
    ] {
        assert_eq!(of(&sheets), want, "{sheets:?}");
    }
    let old = "@layer old, theme, base; @import \"tailwindcss\";";
    agree(&format!("{old} @layer old {{ :root {{ --h: 1 }} }} @layer base {{ :root {{ --h: 2 }} }}"), "@layer base { :root { --h: 2 } }");
    agree("@layer base { html { --h: 1 } @layer theme { :root { --h: 2 } } }", "@layer base { html { --h: 1 } }");
    agree(&format!("{old} @layer old {{ :root {{ --h: 1 }} }} @theme {{ --h: 2 }}"), "@theme { --h: 2 }");
}

#[test]
fn another_layer_or_order() {
    let base = "@layer base { :root { --h: 1 } @media (min-width: 768px) { :root { --h: 2 } } }";
    disagree(base, &format!("{base} :root {{ --h: 1 }}"), "--h is 2 and would become 1 with (min-width:768px)");
    agree(base, "@layer base { :root { --h: 1 } } @layer base { @media (min-width:768px) { :root { --h: 2 } } }");
    disagree(":root { --h: 1 } html { --h: 2 }", "html { --h: 2 }", "--h is 1 and would become 2");
    disagree(".blue { --h: 2 } .dark { --h: 3 }", ".dark { --h: 3 } .blue { --h: 2 }", "--h is 3 and would become 2 with .blue and with .dark");
    disagree(":root { --h: 1 !important } .dark { --h: 2 }", ":root { --h: 1 } .dark { --h: 2 }", "--h is 1 and would become 2 with .dark");
}

#[test]
fn parts_of_a_page() {
    // Set on the page, this has the main colour of the page everywhere.
    let ring = ":root { --p: red; --ring: var(--p) } .guest { --p: blue }";
    disagree(ring, &format!("{ring} .guest {{ --ring: var(--p) }}"), "--ring is nothing and would become var(--p) on the body and with .guest");
    disagree("body { --a: 1 }", ":root { --a: 1 }", "--a is nothing and would become 1");
    // A new name for the same value, in every place where it is set.
    agree(":root { --a: 1 } .dark { --a: 2 }", ":root { --new: 1; --a: var(--new) } .dark { --new: 2; --a: var(--new) }");
    disagree(":root { --a: 1 } .dark { --a: 2 }", ":root { --new: 1; --a: var(--new) } .dark { --new: 2 }", "--a is 2 and would become nothing on the body and with .dark");
    // The class can be on the body, or on a part of the page.
    disagree(":root.dark { --a: 2 }", ".dark { --a: 2 }", "--a is nothing and would become 2 on the body and with .dark");
}

/// Every class for a colour of a gradient sets the same variable in Tailwind 3.
#[test]
fn hundreds_of_classes_can_set_one_variable() {
    let many: String = (0..300).map(|i| format!(".c{i} {{ --a: {i}px }}\n")).collect();
    let css = |page: &str, last: &str| format!(":root {{ {page} }} .dark {{ --a: 2px }}\n{many}.c1.c2.c3.c4 {{ --a: {last} }}");
    agree(&css("--a: 1px", "5px"), &css("--new: 1px; --a: var(--new)", "5px"));
    disagree(&css("--a: 1px", "5px"), &css("--a: 1px", "6px"), "--a is 5px and would become 6px with .c1 and with .c2 and with .c3 and with .c4");
    disagree(&css("--a: 1px", "5px"), &css("--a: 3px", "5px"), "--a is 1px and would become 3px");
}

#[test]
fn dark_in_every_way_it_is_written() {
    let light = ":root { --a: 1 }";
    let media = "@media (prefers-color-scheme: dark) { :root { --a: 2 } }";
    agree(&format!("{light} @media (prefers-color-scheme:dark) {{ :root {{ --a: 2 }} }}"), &format!("{light} {media}"));
    agree(&format!("{light} {media}"), ":root { --a: 1; @variant dark { --a: 2 } }");
    agree(&format!("{light} {media}"), ":root { --a: 2 } @media (prefers-color-scheme: light) { :root { --a: 1 } }");
    for variant in ["(&:where(.dark, .dark *));", "{ &:where(.dark, .dark *) { @slot; } }", "{ .dark & { @slot; } &.dark { @slot; } }"] {
        agree(&format!("@custom-variant dark {variant} :root {{ --a: 1; @variant dark {{ --a: 2 }} }}"), &format!("{light} :root.dark {{ --a: 2 }}"));
    }
    let chosen = "@media (prefers-color-scheme: dark) { :root:not([data-theme=light]) { --a: 2 } }";
    let want = "--a is 1 and would become 2 with [data-theme=light] and when the system is dark";
    disagree(&format!("{light} {chosen}"), &format!("{light} {media}"), want);
}

#[test]
fn classes_read_the_same_place() {
    disagree(":root { --spacing-md: 16px }", "@theme static { --spacing-md: 16px }", "--spacing-md would become a class");
    disagree("@theme { --radius: 1px }", ":root { --radius: 1px }", "--radius would no longer be a class");
    disagree("@theme { --color-a: var(--a) }", "@theme inline { --color-a: var(--a) }", "--color-a would be read in another place");
    disagree("@theme inline { --radius-md: calc(var(--radius) - 2px) }", "@theme inline { --radius-md: 0.5rem }",
        "--radius-md is calc(var(--radius) - 2px) and would become 0.5rem");
    // A name that points to itself is the variable in both.
    agree(":root { --color-a: red } @theme inline { --color-a: var(--color-a) }", "@theme { --color-a: red }");
    disagree(":root { --color-a: red } @theme inline { --color-a: var(--color-a) }", "@theme inline { --color-a: red }", "--color-a would be read in another place");
    // The class has the one value, and the variable the other.
    let two = ":root { --color-a: red } @theme inline { --color-a: blue }";
    agree(two, &format!("{two} .new {{ --color-a: blue }}"));
    disagree(two, ":root { --color-a: red } @theme inline { --color-a: red }", "--color-a would be read in another place");
    disagree(two, "@theme static { --color-a: red }", "--color-a would be read in another place");
    agree("@theme inline { --color-*: initial; --color-a: var(--a) }", "@theme { --color-*: initial } @theme inline { --color-a: var(--a) }");
    let names = |css: &str| Cascade::read(&["@theme default { --spacing: 1px; --spacing-4: 4px; --text-sm: 1px; --text-shadow-sm: none; --font-sans: a; --font-weight-bold: 700 }", css])
        .theme.into_keys().filter(|n| !n.ends_with('*')).collect::<Vec<_>>().join(" ");
    assert_eq!(names("@theme { --spacing-*: initial; --text-*: initial }"), "--font-sans --font-weight-bold --text-shadow-sm");
    assert_eq!(names("@theme { --font-*: initial; --spacing: initial; --text-sm: initial }"), "--font-weight-bold --spacing-4 --text-shadow-sm");
    let cleared = "@theme default { --color-red: red } @theme { --color-*: initial; --color-ink: #111 }";
    agree(cleared, "@theme { --color-*: initial } @theme static { --color-ink: #111 }");
    disagree(cleared, "@theme static { --color-ink: #111 } @theme { --color-*: initial }", "--color-ink is #111 and would become nothing");
    agree("@theme default { --font-sans: a } @theme { --font-sans: b }", "@theme { --font-sans: b } @theme default { --font-sans: a }");
}

#[test]
fn quotes_that_matter() {
    assert_eq!(plain("--font-sans", "'Inter Tight' , serif"), "Inter Tight,serif");
    assert_eq!(plain("--font-serif", "\"Source Serif 4\", serif"), "\"Source Serif 4\",serif");
    assert_ne!(plain("--font-serif", "Source Serif 4, serif"), plain("--font-serif", "\"Source Serif 4\", serif"));
    assert_eq!(plain("--default-font-feature-settings", "'cv11' , \"ss01\""), "\"cv11\",\"ss01\"");
    assert_eq!(plain("--shadow-x", "0 1px 2px  rgb(0 0 0 / 0.5), 0 .5px #ABC"), "0 1px 2px #00000080,0 0.5px #aabbcc");
    assert_eq!(plain("--x", "calc(1rem - 2px)"), "calc(1rem - 2px)");
    assert_eq!(plain("--x", "24.60 95%  53%"), "24.6 95% 53%");
}

#[test]
fn a_variant_with_a_mistake_is_read_as_far_as_it_goes() {
    for css in ["@custom-variant dark é;", "@custom-variant dark", "@custom-variant dark { é", "@custom-variant é (&:is(.a *));"] {
        Cascade::read(&[css]);
    }
}
