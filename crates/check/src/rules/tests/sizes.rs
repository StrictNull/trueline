//! Sizes of text and space.

use super::{CSS, fixes, run};
use crate::finding::By;
#[cfg(feature = "fs")]
use crate::names3::Names3;
use crate::names::Names;
use trueline_tokens::css::Theme;
use trueline_tokens::shadcn;

#[test]
fn follows_the_scale_of_the_project() {
    let with = |css: &str, class: &str| {
        let theme = || Theme::parse(&format!("{CSS}\n{css}"));
        let r = run(&format!("<p className=\"{class}\">x</p>"), |c| {
            c.theme = theme();
            c.modes = c.theme.modes(shadcn::is_theme_color);
        });
        r.findings.iter().find_map(|f| Some((f.rule, f.fix.clone()?.replace?, f.fix.clone()?.by)))
    };
    let same = "@theme inline { --spacing: 0.25rem; }";
    assert_eq!(with(same, "p-[1rem]"), Some(("raw-size", "p-4".into(), By::Trueline)));
    assert_eq!(with("@theme inline { --spacing: 0.3rem; }", "p-[1rem]"), Some(("raw-size", "p-4".into(), By::Agent)));
    // Tailwind's own text sizes are fine until the project has text styles.
    assert_eq!(with(same, "text-sm"), None);
    let styles = "@theme inline { --text-body-sm: 0.875rem; }";
    assert_eq!(with(styles, "hover:text-sm"), Some(("text-size", "hover:text-body-sm".into(), By::Agent)));
    assert_eq!(with(styles, "text-xl"), None);
    assert_eq!(with(styles, "text-[14px]"), Some(("raw-size", "text-body-sm".into(), By::Agent)));
    // Here `text-sm` is a size of the project. It is not Tailwind's any more, and it is not 14px either.
    let own = "@theme { --text-sm: 0.75rem; }";
    assert_eq!(with(&format!("{own} {styles}"), "text-sm"), None);
    assert_eq!(with(&format!("{own} {styles}"), "text-[14px]"), Some(("raw-size", "text-body-sm".into(), By::Agent)));
    assert_eq!(with(&format!("{own} {styles}"), "text-[12px]"), Some(("raw-size", "text-sm".into(), By::Agent)));
    assert_eq!(with(own, "text-[14px]"), None);
    // A size that Tailwind does not have, and a text style that has the size of another one.
    assert_eq!(with("@theme { --text-lead: 1.375rem; }", "text-[22px]"), Some(("raw-size", "text-lead".into(), By::Agent)));
    let larger = "@theme { --text-body-sm: 1rem; --text-body-md: var(--lead); } :root { --lead: 18px }";
    assert_eq!(with(larger, "text-[16px]"), Some(("raw-size", "text-body-sm".into(), By::Agent)));
    assert_eq!(with(larger, "text-[14px]"), Some(("raw-size", "text-body-sm".into(), By::Agent)), "the closest one");
    assert_eq!(with(larger, "text-[18px]"), Some(("raw-size", "text-body-md".into(), By::Agent)));
    // Corners and letter spacing have few names, so the closest one is worth saying.
    let few = "@theme { --radius-card: 0.8rem; --radius-control: calc(var(--r) - 0.5px); --radius-full: 9999px; --tracking-caps: 0.08em; } :root { --r: 7.5px }";
    assert_eq!(with(few, "rounded-t-[12.8px]"), Some(("raw-size", "rounded-t-card".into(), By::Agent)));
    assert_eq!(with(few, "rounded-[7px]"), Some(("raw-size", "rounded-control".into(), By::Agent)));
    assert_eq!(with(few, "rounded-[2px]"), Some(("raw-size", "rounded-xs".into(), By::Agent)));
    assert_eq!(with(few, "tracking-[0.08em]"), Some(("raw-size", "tracking-caps".into(), By::Agent)));
    let says = |class: &str| {
        let r = run(&format!("<p className=\"{class}\">x</p>"), |c| {
            c.theme = Theme::parse(&format!("{CSS}\n{few}"));
            c.modes = c.theme.modes(shadcn::is_theme_color);
        });
        r.findings[0].message.clone()
    };
    assert_eq!(says("p-[1rem]"), "`1rem` has a name on the scale: `p-4`.");
    assert_eq!(says("sm:-mt-[1rem]"), "`1rem` has a name on the scale: `-mt-4`.");
    assert_eq!(says("mt-[-1rem]"), "`-1rem` has a name on the scale: `-mt-4`.");
    assert_eq!(says("tracking-[0.08em]"), "`0.08em` has a name on the scale: `tracking-caps`.");
    assert_eq!(says("rounded-[7.2px]"), "`7.2px` is not on the scale. Use a size token. The closest is `rounded-control` with 7px.");
    assert_eq!(says("tracking-[0.07em]"), "`0.07em` is not on the scale. Use a size token. The closest is `tracking-caps` with 0.08em.");
    assert_eq!(says("tracking-[0.35em]"), "`0.35em` is not on the scale. Use a size token.");
    assert_eq!(says("p-[7.3px]"), "`7.3px` is not on the scale. Use a size token.");
}

/// An app that had its look already has the sizes of its own titles in the text styles, so their names say little about them.
#[test]
fn large_text_gets_the_style_that_is_closest_in_size() {
    let with = |styles: &str, class: &str| {
        let r = run(&format!("<h1 className=\"{class}\">x</h1>"), |c| {
            c.theme = Theme::parse(&format!("{CSS}\n@theme inline {{ {styles} }}"));
            c.modes = c.theme.modes(shadcn::is_theme_color);
        });
        let f = r.findings.into_iter().next().unwrap();
        let size = f.message.split(". ").find(|s| s.starts_with("`text-")).unwrap_or_default().to_string();
        (f.fix.unwrap().replace.unwrap(), size)
    };
    let own = "--text-body-lg: 1.125rem; --text-heading-md: 0.875rem; --text-title-md: 1.125rem; --text-title-lg: 1.25rem;
--text-display-md: clamp(2.25rem, 1.957rem + 1.304vw, 3rem); --text-display-lg: clamp(2.75rem, 2.0652rem + 3.0435vw, 4.5rem);";
    let usual = own.replace("0.875rem", "1.125rem").replace("--text-title-md: 1.125rem; --text-title-lg: 1.25rem", "--text-title-md: 1.5rem; --text-title-lg: 1.875rem");
    for (styles, class, style, size) in [
        (own, "text-xl", "text-title-lg", ""), (own, "text-2xl", "text-title-lg", "`text-title-lg` has 20px here, and this has 24px."),
        (own, "md:text-5xl", "md:text-display-md", "`text-display-md` has 36px to 48px here, and this has 48px."),
        (own, "text-lg", "text-body-lg", ""),
        (&usual, "text-xl", "text-heading-md", "`text-heading-md` has 18px here, and this has 20px."),
        (&usual, "text-2xl", "text-title-md", ""), (&usual, "text-3xl", "text-title-lg", ""),
        (&usual, "text-4xl", "text-title-lg", "`text-title-lg` has 30px here, and this has 36px."),
        // A size that is written out gets the same words. One in em depends on the text around it.
        (own, "text-[20px]", "text-title-lg", ""), (own, "text-[1.5rem]", "text-title-lg", "`text-title-lg` has 20px here, and this has 24px."),
        (own, "text-[1.5em]", "text-title-lg", ""),
    ] {
        assert_eq!(with(styles, class), (style.to_string(), size.to_string()), "{class} with {styles}");
    }
}

#[test]
fn a_size_with_a_weight_gets_the_style_that_has_both() {
    let styles = "--text-body-sm: 0.875rem; --text-body-sm--font-weight: 400; --text-label-md: 0.875rem; --text-label-md--font-weight: 500;
--text-label-lg: 1rem; --text-label-lg--font-weight: 500; --text-heading-md: 1.125rem; --text-heading-md--font-weight: 600; --text-body-lg: 1.125rem; --text-body-lg--font-weight: 400;";
    let with = |classes: &str| {
        fixes(classes, |c| {
            c.theme = Theme::parse(&format!("{CSS}\n@theme inline {{ {styles} }}"));
            c.modes = c.theme.modes(shadcn::is_theme_color);
        })
    };
    for (classes, style) in [
        ("text-sm", "text-body-sm?"), ("text-sm font-medium", "text-label-md?"), ("font-medium text-base", "text-label-lg?"), ("text-lg font-semibold", "text-body-lg?"),
        // Nothing here is small and bold, and a weight for another width says nothing about this one.
        ("text-sm font-bold", "text-body-sm?"), ("text-sm md:font-medium", "text-body-sm?"), ("md:text-sm md:font-medium", "md:text-label-md?"),
    ] {
        assert_eq!(with(classes), [style], "{classes}");
    }
    // The style of a title is for titles.
    for (element, style) in [("h3", "text-heading-md"), ("CardTitle", "text-heading-md"), ("span", "text-body-lg"), ("button", "text-body-lg")] {
        let found = run(&format!("<{element} className='text-lg font-semibold'>x</{element}>"), |c| {
            c.theme = Theme::parse(&format!("{CSS}\n@theme inline {{ {styles} }}"));
            c.modes = c.theme.modes(shadcn::is_theme_color);
        });
        let fixes: Vec<_> = found.findings.iter().filter(|f| f.rule == "text-size").filter_map(|f| f.fix.as_ref()?.replace.clone()).collect();
        assert_eq!(fixes, [style], "{element}");
    }
}

#[test]
fn one_style_takes_the_place_of_two_sizes() {
    let styles = "--text-title-md: clamp(1.875rem, 1.6rem + 1vw, 2.25rem); --text-title-md--font-weight: 700; --text-title-lg: clamp(2.25rem, 1.663rem + 2.6087vw, 3.75rem); --text-title-lg--font-weight: 900;";
    let found = |classes: &str, styles: &str| -> Vec<(String, Option<String>)> {
        let of = run(&format!("<h1 className='{classes}'>x</h1>"), |c| {
            c.theme = Theme::parse(&format!("{CSS}\n@theme inline {{ {styles} }}"));
            c.modes = c.theme.modes(shadcn::is_theme_color);
        });
        of.findings.into_iter().filter(|f| f.rule == "text-size").map(|f| (f.found, f.fix.and_then(|fix| fix.replace))).collect()
    };
    let one = |found: &str, style: &str| vec![(found.to_string(), Some(style.to_string()))];
    assert_eq!(found("text-4xl font-black sm:text-6xl", styles), one("text-4xl", "text-title-lg"));
    assert_eq!(found("!text-4xl font-black sm:!text-6xl", styles), one("!text-4xl", "!text-title-lg"));
    assert_eq!(found("text-4xl sm:text-5xl lg:text-6xl", styles), one("text-4xl", "text-title-lg"));
    assert_eq!(found("text-3xl md:text-4xl", styles), one("text-3xl", "text-title-md"));
    // No style goes that far, and a size for the dark theme says nothing about the width.
    for classes in ["text-4xl sm:text-9xl", "text-4xl dark:text-6xl"] {
        assert_eq!(found(classes, styles)[0], one("text-4xl", "text-title-md")[0], "{classes}");
    }
    let own = found("text-4xl sm:text-6xl", &format!("{styles} --text-4xl: 2.5rem;"));
    assert!(own.iter().all(|(found, _)| found == "sm:text-6xl"), "the other one is a size of this app: {own:?}");
}

#[test]
fn a_step_of_the_project_can_have_another_size() {
    let with = |css: &str, classes: &str| {
        fixes(classes, |c| {
            c.theme = Theme::parse(&format!("{CSS}\n{css}"));
            c.modes = c.theme.modes(shadcn::is_theme_color);
        }).join(" ")
    };
    let own = "@theme { --spacing-4: 1.5rem; --spacing-gutter: 1rem; --padding-2: 0.75rem; --inset-3: 1px; --spacing-6: 1.5rem; --spacing-13\\.5: 3rem; }";
    for (class, want) in [
        // The project calls 1rem something else, or has no name for this size.
        ("p-[1rem]", "p-gutter?"), ("-mt-[1rem]", "-mt-gutter?"), ("w-[1rem]", "w-gutter?"), ("p-[0.5rem]", "-?"), ("top-[0.75rem]", "-?"), ("p-[3.375rem]", "-?"),
        // These are as large as in Tailwind itself.
        ("m-[0.5rem]", "m-2"), ("p-[1.25rem]", "p-5"), ("m-[0.75rem]", "m-3"), ("p-[1.5rem]", "p-6"),
    ] {
        assert_eq!(with(own, class), want, "{class}");
    }
    // Another size for a part of the page, in one theme, or for nothing but the names of the project.
    assert_eq!(with("@theme { --spacing-4: 1rem; } .dense { --spacing-4: 0.5rem; }", "p-[1rem]"), "p-4?");
    assert_eq!(with(".dense { --spacing: 0.2rem; }", "p-[1rem]"), "p-4?");
    assert_eq!(with("@theme { --spacing-4: 1rem; } @media (width > 40rem) { :root { --spacing-4: 2rem; } }", "p-[1rem] m-[2rem]"), "p-4? m-8");
    assert_eq!(with("@theme { --spacing-*: initial; --spacing-gap: 2rem; }", "p-[1rem] m-[2rem]"), "-? m-gap?");
    assert_eq!(with("@theme { --spacing: initial; --spacing-gap: 2rem; }", "p-[1rem] m-[2rem]"), "-? m-gap?");
    assert_eq!(with("@theme { --spacing-*: initial; --spacing: 0.25rem; }", "p-[1rem]"), "p-4");
    assert_eq!(with("@theme { --spacing-4: 2rem; --spacing-4: initial; }", "p-[1rem]"), "p-4", "and then it is a step like the others");
    // What nobody read can set it too.
    assert_eq!(fixes("p-[1rem]", |c| c.is_part = true), ["p-4?"]);
    assert_eq!(fixes("p-[1rem]", |c| c.set_apart = ["--spacing".to_string()].into()), ["p-4?"]);
    assert_eq!(fixes("p-[1rem] m-[1rem]", |c| c.names = Some(Names::new([("--padding-4", "2rem")], []))), ["-?", "m-4"]);
}

#[test]
fn no_class_that_the_theme_took_away() {
    let with = |css: &str| {
        fixes("text-[14px] tracking-[0.05em]", |c| {
            c.theme = Theme::parse(&format!("{CSS}\n{css}"));
            c.names = Some(Names::new(c.theme.names(), []));
        }).join(" ")
    };
    assert_eq!(with(""), "text-sm? tracking-wider?");
    assert_eq!(with("@theme { --text-*: initial; --text-lead: 1.5rem; --tracking-wider: initial; }"), "-? -?");
    assert_eq!(with("@theme { --*: initial; }"), "-? -?");
    assert_eq!(with("@theme { --text-*: initial; --text-tiny: 0.875rem; }"), "text-tiny? tracking-wider?");
}

#[cfg(feature = "fs")]
#[test]
fn a_step_in_a_config_can_have_another_size() {
    let with = |theme: &str, classes: &str| {
        let configs = [crate::config::Config::read(&format!("export default {{ content: [], theme: {theme} }}")).unwrap()];
        fixes(classes, |c| {
            c.tailwind = 3;
            c.names3 = Some(Names3::new(&configs, []));
        }).join(" ")
    };
    let own = "{ extend: { spacing: { 4: '1.5rem', gutter: '1rem' }, padding: { 2: '0.75rem' }, margin: { 6: '1.5rem' } } }";
    for (class, want) in [("p-[1rem]", "p-gutter?"), ("w-[1rem]", "w-gutter?"), ("p-[0.5rem]", "-?"), ("m-[0.5rem]", "m-2"), ("m-[1.5rem]", "m-6"), ("p-[1.25rem]", "p-5")] {
        assert_eq!(with(own, class), want, "{class}");
    }
    assert_eq!(with("{ spacing: { gutter: '1rem', wide: '2rem' } }", "p-[1rem] m-[0.5rem]"), "p-gutter? -?");
    assert_eq!(with("{ extend: { spacing: { ...steps } } }", "p-[1rem]"), "p-4?", "only running the config tells");
    assert_eq!(with("{ extend: { colors: { ink: '#111' } } }", "p-[1rem]"), "p-4");
}

/// WCAG asks 3:1 from 24px, and from 18.66px in bold. This grey has 3.54:1.
#[test]
fn large_text_can_be_fainter() {
    let fails = |classes: &str| {
        let own = "--text-title-lg: 1.875rem; --text-title-md: 1.25rem; --text-title-md--font-weight: 700; --text-title-sm: clamp(1rem, 4vw, 3rem); --text-3xl: 1rem;";
        let r = run(&format!("<p className='bg-white text-[#888] {classes}'>x</p>"), |c| {
            c.theme = Theme::parse(&format!("{CSS}\n@theme {{ {own} }}"));
            c.modes = c.theme.modes(shadcn::is_theme_color);
        });
        r.findings.iter().any(|f| f.rule == "contrast-text")
    };
    for classes in ["text-2xl", "text-title-lg", "text-[30px]", "text-[1.5rem]", "text-xl font-bold", "text-title-md", "text-[19px] font-black"] {
        assert!(!fails(classes), "{classes}");
    }
    for classes in ["", "text-xl", "text-xl font-semibold", "text-title-md font-normal", "text-title-sm", "text-[18px] font-bold", "text-[2em]", "text-3xl", "md:text-2xl"] {
        assert!(fails(classes), "{classes}");
    }
}
