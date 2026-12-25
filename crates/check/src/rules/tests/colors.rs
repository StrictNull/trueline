//! Colours and contrast.

use super::{CSS, fired, fixes, marks, run, run_file, says};
use crate::finding::Finding;
use crate::names::Names;
use crate::rules::colors::raw_color;
use crate::rules::context::Context;
use crate::rules::palette::palette_of;
use std::collections::BTreeSet;
use trueline_tokens::css::Theme;
use trueline_tokens::shadcn;

#[test]
fn gray_text_gets_the_name_that_it_looks_like() {
    let css = "@theme inline { --color-foreground: var(--foreground); --color-muted-foreground: var(--soft); }
:root { --background: #fff; --foreground: #111; --soft: #666; } .dark { --background: #111; --foreground: #eee; --soft: #999; }";
    let with = |classes: &str| {
        fixes(classes, |c| {
            c.theme = Theme::parse(css);
            c.modes = c.theme.modes(shadcn::is_theme_color);
        })
    };
    for (class, name) in [
        ("text-gray-500", "text-muted-foreground?"), ("text-zinc-600", "text-muted-foreground?"), ("text-gray-900", "text-foreground?"), ("text-slate-800", "text-foreground?"),
        ("dark:text-gray-400", "dark:text-muted-foreground?"),
    ] {
        assert_eq!(with(class), [name], "{class}");
    }
}

#[test]
fn a_variable_that_the_code_sets_has_no_known_colour() {
    let of = |set: &[&str]| {
        let r = run("<p className='bg-[var(--shop-soft)] text-(--shop-ink)'>x</p>", |c| {
            c.theme = Theme::parse(&CSS.replace("--shop-soft: #555", "--shop-soft: #333"));
            c.modes = c.theme.modes(shadcn::is_theme_color);
            c.set_apart = set.iter().map(|name| name.to_string()).collect();
        });
        r.findings.iter().any(|f| f.rule == "contrast-text")
    };
    assert!(of(&[]));
    assert!(!of(&["--shop-soft"]) && !of(&["--shop-ink"]));
    // Tailwind makes a space of `_`, and not in the name of a variable.
    let r = run("<p className='bg-[var(--shop_soft)] text-[rgb(0_0_0)]'>x</p>", |c| {
        c.theme = Theme::parse(&CSS.replace("--shop-soft: #555", "--shop_soft: #333"));
        c.modes = c.theme.modes(shadcn::is_theme_color);
    });
    assert!(r.findings.iter().any(|f| f.rule == "contrast-text"));
}

#[test]
fn a_colour_of_tailwind_that_the_app_has_itself() {
    let fixes = |classes: &str, tailwind: u32, css: &str| {
        let found = run(&format!("<p className='{classes}'>x</p>"), |c| {
            c.theme = Theme::parse(&format!("{CSS}\n{css}"));
            c.modes = c.theme.modes(shadcn::is_theme_color);
            c.tailwind = tailwind;
        });
        let is_colour = |f: &&Finding| matches!(f.rule, "palette-class" | "raw-color");
        found.findings.iter().filter(is_colour).map(|f| (f.fix.as_ref().and_then(|fix| fix.replace.clone()).unwrap_or_default(), f.message.clone())).collect::<Vec<_>>()
    };
    let first = |classes: &str, tailwind: u32, css: &str| fixes(classes, tailwind, css).remove(0);
    // The main button of this app is `orange-500` of Tailwind 3.
    assert_eq!(first("bg-orange-500", 3, "").0, "bg-primary");
    assert_eq!(first("bg-[#f97316]", 3, "").0, "bg-primary");
    assert_eq!(first("md:border-[#F97316]", 4, "").0, "md:border-primary");
    assert!(first("bg-[#f97317]", 3, "").1.contains("Use a colour token."));
    let (name, words) = first("text-orange-500", 3, "");
    assert!(name.is_empty() && words.contains("`primary` has the same colour here, but as text it is too faint on the page."), "{words}");
    // The one of Tailwind 4 is only close to it.
    let (name, words) = first("bg-orange-500", 4, "");
    assert!(name.is_empty() && words.contains("This app has its own orange, and `primary` is the closest."), "{words}");
    // A tint of it is something else, in both directions.
    assert!(first("bg-[rgb(249_115_22/0.1)]", 3, "").1.contains("Use a colour token."));
    let tint = CSS.replace("--primary: #f97316;", "--primary: rgb(249 115 22 / 0.1);");
    let r = run("<p className='bg-orange-500'>x</p>", |c| {
        c.theme = Theme::parse(&tint);
        c.modes = c.theme.modes(shadcn::is_theme_color);
        c.tailwind = 3;
    });
    assert!(r.findings.iter().all(|f| !f.message.contains("the same colour")), "{:?}", r.findings);
    // At night it is not, unless nobody sees that, or the class is for the day only.
    let night = ".dark { --primary: #fdba74; }";
    for (class, words) in [("bg-orange-500", "`primary` has the same colour in light mode."), ("bg-[#f97316]", "`primary` has the same colour in light mode."), ("dark:bg-[#fdba74]", "`primary` has the same colour here.")] {
        assert!(first(class, 3, night).1.contains(words), "{class}: {}", first(class, 3, night).1);
    }
    // Under the pointer it is another one, when the theme has that.
    let hover = "@theme inline { --color-primary-hover: var(--primary-hover); --color-primary-pressed: var(--primary-pressed); } :root { --primary-hover: #dd5f0a; --primary-pressed: #b94d05; }";
    let both = fixes("bg-orange-500 hover:bg-orange-600 active:bg-orange-700", 3, hover);
    assert_eq!(both.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["bg-primary", "hover:bg-primary-hover", "active:bg-primary-pressed"]);
    assert_eq!(first("hover:bg-orange-600", 3, "").0, "");
    // A status stays one, and says that it is not the button.
    let warning = "@theme { --color-warning: #facc15; --color-warning-foreground: #111; }";
    let (name, words) = first("bg-orange-500", 3, warning);
    assert!(name == "bg-primary" && words.ends_with("Use the `warning` token only if that is what it means."), "{words}");
    assert_eq!(first("bg-yellow-400", 3, warning).0, "bg-warning");
}

#[test]
fn the_names_of_this_design_come_first() {
    let css = ":root { --ui-border: #ccc; --ui-foreground: #222; --ui-muted-foreground: #555; --ui-background: #000; --muted-foreground: #777; --border: #eee; }
@theme inline { --color-ui-border: var(--ui-border); --color-ui-foreground: var(--ui-foreground); --color-ui-muted-foreground: var(--ui-muted-foreground);
--color-border: var(--border); --color-foreground: var(--foreground); --color-muted-foreground: var(--muted-foreground); }";
    let with = |classes: &str, css: &str| {
        fixes(classes, |c| {
            c.theme = Theme::parse(&format!("{CSS}\n{css}"));
            c.modes = c.theme.modes(shadcn::is_theme_color).into_iter().take(1).collect();
        })
    };
    for (class, usual, own) in [
        ("border-gray-200", "border-border?", "border-ui-border?"), ("text-gray-900", "text-foreground?", "text-ui-foreground?"),
        ("text-gray-500", "text-muted-foreground?", "text-ui-muted-foreground?"),
    ] {
        assert_eq!(with(class, css), [own], "{class}");
        assert_eq!(with(class, &css.replace("--color-ui-", "--color-other-")), [usual], "{class}");
    }
    // The page has such a name too, and it is dark in this app. Green text can be read there, and not on white.
    let dark = "@theme inline { --color-ui-background: var(--ui-background); } @theme { --color-success: #4ade80; }";
    assert_eq!(with("text-green-500", &css.replace("--ui-background: #000;", "")), ["text-success?"]);
    assert_eq!(with("text-green-500", &format!("{css} {dark}")), ["text-success?"]);
    assert_eq!(with("text-green-500", "@theme { --color-success: #4ade80; }"), ["-?"]);
}

#[test]
fn tailwind_3_has_colours_of_its_own() {
    let ratio = |classes: &str, tailwind: u32| {
        let r = run(&format!("<p className='{classes}'>x</p>"), |c| c.tailwind = tailwind);
        let words = r.findings.into_iter().find(|f| f.rule == "contrast-text").map(|f| f.message).unwrap_or_default();
        words.split_once(" is ").and_then(|(_, rest)| rest.split_once(":1")).map(|(ratio, _)| ratio.to_string()).unwrap_or_default()
    };
    assert_eq!([3, 4].map(|v| ratio("bg-orange-500 text-white", v)), ["2.80", "2.89"]);
    assert_eq!([3, 4].map(|v| ratio("bg-black text-gray-700", v).is_empty()), [false; 2]);
    // This one is a little paler there, and just too faint.
    assert_eq!([3, 4].map(|v| ratio("bg-white text-indigo-500", v)), ["4.46", ""]);
    for name in ["white", "black", "slate-50", "rose-950"] {
        assert!([3, 4].iter().all(|v| palette_of(*v).contains_key(name)), "{name}");
    }
    let names = |v: u32| palette_of(v).keys().cloned().collect::<BTreeSet<_>>();
    assert!(names(3).is_subset(&names(4)), "{:?}", names(3).difference(&names(4)).collect::<Vec<_>>());
}

#[test]
fn a_name_with_a_dot() {
    let theme = |c: &mut Context| {
        c.theme = Theme::parse(&format!("{CSS}\n@theme inline {{ --color-brand-0\\.5: #fed7aa; --color-brand-1_5: var(--my_color); }} :root {{ --my_color: #fff; }}"));
        c.modes = c.theme.modes(shadcn::is_theme_color);
        c.variables.insert("--my_color".into());
        c.names = Some(Names::new(c.theme.utilities.iter().map(|(k, v)| (k.as_str(), v.as_str())), []));
    };
    assert_eq!(fixes("text-ink bg-brand-0.5 border-brand-1.5", theme), [""; 0]);
    assert_eq!(fixes("bg-brand-0.6", theme), ["bg-brand-0.5?"]);
    let measured = run("<p className='bg-brand-0.5 text-white'>x</p>", theme);
    assert!(measured.findings.iter().any(|f| f.rule == "contrast-text"), "the colour behind it is known");
    assert!(run("<p className='w-[var(--my_color)]'>x</p>", theme).findings.is_empty(), "an underscore belongs to the name");
}

#[test]
fn a_status_colour_that_can_be_read() {
    let statuses = |names: &[&str]| -> String {
        let of = |n: &&str| format!("--color-{n}: #111; ");
        format!("{CSS}\n@theme {{ {} }}", names.iter().map(of).collect::<String>())
    };
    let all = statuses(&["destructive", "destructive-hover", "danger", "danger-foreground", "danger-subtle", "danger-subtle-foreground", "danger-border",
        "warning", "warning-subtle", "warning-subtle-foreground"]);
    let suggested = |css: &str, jsx: &str| {
        let r = run(jsx, |c| {
            c.theme = Theme::parse(css);
            c.modes = c.theme.modes(shadcn::is_theme_color);
        });
        let of = |f: Finding| (f.rule == "palette-class").then(|| f.fix.unwrap().replace.unwrap_or_default());
        r.findings.into_iter().filter_map(of).collect::<Vec<_>>().join(" ")
    };
    let p = |class: &str| suggested(&all, &format!("<p className=\"{class}\">x</p>"));
    for (class, want) in [
        ("text-red-600", "text-danger-subtle-foreground"), ("dark:text-red-200", "dark:text-danger-subtle-foreground"), ("text-red-50", "text-danger-foreground"),
        ("bg-red-50", "bg-danger-subtle"), ("dark:bg-red-950", "dark:bg-danger-subtle"), ("bg-red-500/10", "bg-danger-subtle"), ("bg-red-500", "bg-danger"),
        ("border-s-red-300", "border-s-danger-border"), ("ring-amber-500", "ring-warning"), ("fill-red-500", "fill-danger"),
        // The page shows through a light one, and a background goes with the text on it.
        ("bg-red-300/40", "bg-danger-subtle"), ("bg-red-500/40", "bg-danger"), ("bg-red-300 text-red-900", "bg-danger-subtle text-danger-subtle-foreground"),
        ("bg-red-500/40 text-red-700", "bg-danger-subtle text-danger-subtle-foreground"), ("bg-red-500 text-red-50", "bg-danger text-danger-foreground"),
        ("dark:bg-red-800 dark:text-red-200", "dark:bg-danger-subtle dark:text-danger-subtle-foreground"),
    ] {
        assert_eq!(p(class), want, "{class}");
    }
    // A button that deletes something has colours of its own.
    assert_eq!(suggested(&all, "<button className='bg-red-600 hover:bg-red-700'>x</button>"), "bg-destructive hover:bg-destructive-hover");
    assert_eq!(suggested(&all, "<button className='bg-amber-500'>x</button>"), "bg-warning");
    // A theme from shadcn only has one name for it. As text that one is often too faint.
    let shadcn = |red: &str| format!("{CSS}\n@theme inline {{ --color-destructive: var(--destructive); }} :root {{ --destructive: {red}; }}");
    assert_eq!(suggested(&shadcn("#b91c1c"), "<p className='text-red-600'>x</p>"), "");
    assert_eq!(suggested(&shadcn("#b91c1c"), "<p className='bg-red-600'>x</p>"), "bg-destructive");
    assert_eq!(suggested(&shadcn("#b91c1c"), "<p className='bg-red-300/40'>x</p>"), "bg-destructive/10");
    let both = format!("{} .dark {{ --destructive: #fca5a5; }}", shadcn("#b91c1c"));
    assert_eq!(suggested(&both, "<p className='text-red-600'>x</p>"), "text-destructive");
    assert_eq!(suggested(&shadcn("#fca5a5"), "<p className='text-red-600 dark:text-red-300'>x</p>"), " dark:text-destructive");
}

#[test]
fn a_file_without_the_stylesheet_has_literal_values() {
    let found = |import: &str| {
        let r = run_file(&format!("{import}\nexport const A = () => <p style={{{{ color: '#fff' }}}} className='ml-4 p-[13px] text-red-500'>x</p>;"), |_| {});
        marks(&r)
    };
    for import in [
        "import { Html } from '@react-email/components';", "import { Html } from 'jsx-email';", "import { ImageResponse } from 'next/og';",
        "import { ImageResponse } from '@vercel/og';", "import satori from 'satori';", "import { Page, StyleSheet } from '@react-pdf/renderer';",
        "import * as Pdf from '@react-pdf/renderer';", "import { renderToBuffer, Document } from '@react-pdf/renderer';",
    ] {
        assert_eq!(found(import), [""; 0], "{import}");
    }
    // Nor does it have the names and the text styles of the app.
    let names = |c: &mut Context| {
        c.theme = Theme::parse("@theme { --text-body-sm: 0.875rem; }");
        c.names = Some(Names::new([("--color-ink", "#111")], []));
    };
    let named = |import: &str| marks(&run_file(&format!("{import}\nexport const A = () => <p className='bg-shop text-sm'>x</p>;"), names));
    assert_eq!(named("import { Tailwind } from '@react-email/components';"), [""; 0]);
    assert_eq!(named("import Image from 'next/image';"), ["unknown-token!", "text-size"]);
    // These stand on a page of the app.
    for import in ["import { PDFDownloadLink } from '@react-pdf/renderer';", "import type { Style } from '@react-pdf/renderer';", "import Image from 'next/image';"] {
        assert_eq!(found(import), ["raw-color!", "physical-direction", "raw-size!", "palette-class!"], "{import}");
    }
}

#[test]
fn contrast_where_wcag_asks_for_none() {
    let faint = |jsx: &str| jsx.replace("CLASS", "className='bg-white text-[#ccc]'");
    for (jsx, want) in [
        ("<button disabled CLASS>x</button>", ""),
        ("<Button disabled CLASS>x</Button>", ""),
        ("<button aria-disabled='true' CLASS>x</button>", ""),
        ("<fieldset disabled><button><b CLASS>x</b></button></fieldset>", ""),
        ("<button disabled={busy} CLASS>x</button>", "!"),
        ("<button aria-disabled='false' CLASS>x</button>", "!"),
        // Screen readers skip it, and everybody else sees it.
        ("<p aria-hidden='true' CLASS>x</p>", "!"),
        ("<div aria-hidden><p CLASS>x</p></div>", "!"),
        // Only a control can be off.
        ("<p disabled CLASS>x</p>", "!"),
    ] {
        says("contrast-text", &[("", &faint(jsx), want)]);
        assert!(fired(&faint(jsx)).contains(&"raw-color!".to_string()), "the raw colour in {jsx}");
    }
}

#[test]
fn nobody_sees_the_colour_of_a_mask() {
    says("raw-color", &[
        ("", "<svg><mask id='m'><g><rect fill='#fff' /></g></mask></svg>", ""),
        ("", "<svg><clipPath id='m'><rect fill='#fff' /></clipPath></svg>", ""),
        ("", "<p style={{ maskImage: 'linear-gradient(#000, #0000)', WebkitMaskImage: on ? 'linear-gradient(#000, #0000)' : 'none' }}>x</p>", ""),
        ("", "<p style={{ mask: 'linear-gradient(#000 0 0)', '--fade-mask': 'linear-gradient(#000, #0000)' }}>x</p>", ""),
        ("", "<p className='mask-[linear-gradient(#000,#0000)] mask-b-from-[#000] [mask-image:linear-gradient(#000,#0000)]'>x</p>", ""),
        ("", "<svg><mask id='m' /><rect fill='#fff' mask='url(#m)' /></svg>", "!"),
        ("", "<p style={{ backgroundImage: 'linear-gradient(#000, #0000)' }}>x</p>", "!"),
        ("", "<p className='bg-[linear-gradient(#000,#0000)]'>x</p>", "!"),
        ("const map = { maskColor: '#f00' };", "", "?"),
        // WebGL knows no stylesheet.
        ("", "<mesh><meshStandardMaterial color='#f00' /><pointLight color='#fff' /></mesh>", ""),
        ("", "<svg><linearGradient color='#f00' /><feFlood color='#f00' /></svg>", "!!"),
    ]);
    // A variable that nothing sets is a mistake there too.
    assert_eq!(fired("<p style={{ maskImage: 'linear-gradient(var(--nope), transparent)' }}>x</p>"), ["unknown-token!"]);
}

#[test]
fn contrast_reads_the_whole_class_list() {
    let contrast = |jsx: &str| fired(jsx).iter().any(|r| r.starts_with("contrast"));
    assert!(!contrast("<p className='bg-white dark:text-orange-300 dark:bg-[#111]'>x</p>"));
    assert!(contrast("<p className='bg-white dark:text-orange-300'>x</p>"));
    assert!(!contrast("<p className='bg-emerald-600 text-white text-3xl'>x</p>"));
    // The page behind a transparent background is unknown, so only certain failures count.
    assert!(!contrast("<p className='bg-white/10 text-white'>x</p>"));
    assert!(!contrast("<p className='text-[13px] text-black bg-white'>x</p>"));
    // Measured once, on the theme itself.
    assert!(!contrast("<p className='bg-primary text-primary-foreground'>x</p>"));
    assert!(contrast("<p className='bg-primary text-white'>x</p>"));
}

#[test]
fn logos_may_have_fixed_colours() {
    let logo = "<svg><path fill='#ea4335' /><path fill='#4285f4' /><path fill='#34a853' /></svg>";
    assert!(fired(logo).iter().all(|r| r == "raw-color"));
    assert!(fired("<svg><path fill='#ea4335' /></svg>").iter().any(|r| r == "raw-color!"));
}

#[test]
fn literal_colours() {
    assert_eq!(raw_color("linear-gradient(90deg, #fff 0%, red)").as_deref(), Some("#fff"));
    assert_eq!(raw_color("0_1px_2px_rgba(0,0,0,0.1)").as_deref(), Some("rgba(0,0,0,0.1)"));
    for ok in ["hsl(var(--primary))", "var(--x)", "'#fff'", "\"rgb(0,0,0)\"", "#main", "/page#abc", "#12", "url(#abc)", "oklch(from var(--x) l c h)", "&#123;"] {
        assert_eq!(raw_color(ok), None, "{ok}");
    }
}
