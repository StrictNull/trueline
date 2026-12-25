//! `trueline check --fix`

use super::{App, BUTTON};
use serde_json::json;
use std::fs;

#[test]
fn fix_applies_only_what_looks_the_same() {
    let app = App::new("fix");
    // The scale of a shadcn project, where `p-[1rem]` and `p-4` are the same.
    fs::remove_dir_all(app.0.join("design")).unwrap();
    app.write("src/styles.css", "@import \"tailwindcss\";\n@theme inline { --color-ink: var(--ink); }\n:root { --ink: #111; }\n");
    fs::remove_dir_all(app.0.join("src/styles")).unwrap();
    fs::remove_file(app.0.join(BUTTON)).unwrap();
    let page = |a: &str, b: &str, c: &str| {
        format!("export const A = () => (\n  <p className=\"{a} text-[14px] ml-2\">\n    p-[1rem] <b className=\"{b} {c}\">x</b>\n  </p>\n);\n")
    };
    app.write("src/orders.tsx", &page("md:!-mt-[1rem]", "hover:text-[var(--ink)]/80", "p-[1rem]"));
    let before = app.findings(&[]);
    app.run(&["--write-baseline"]);
    let out = app.run(&["--fix"]);
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(text.contains("fixed  src/orders.tsx:2  md:!-mt-[1rem] is now md:!-mt-4"), "{text}");
    assert_eq!(app.read("design/baseline.json").matches("[1rem]").count(), 0, "what is fixed cannot come back as known");
    assert!(app.read("design/baseline.json").contains("text-[14px]") && !text.contains("--write-baseline"), "{text}");
    fs::remove_file(app.0.join("design/baseline.json")).unwrap();
    assert_eq!(app.read("src/orders.tsx"), page("md:!-mt-4", "hover:text-ink/80", "p-4"));
    // What is left was there before, and nothing is new.
    let left = app.findings(&[]);
    assert_eq!((before.len(), left.len()), (5, 2), "{before:#?} {left:#?}");
    assert!(left.iter().all(|f| before.contains(f)), "{left:#?}");
    let again = app.json(&["--fix"]);
    assert_eq!(again["fixed"], json!([]));

    // Each of these can win from the other, so one has to wait. One run still replaces both, and tells it in order.
    app.write("src/styles.css", "@import \"tailwindcss\";\n@theme inline { --color-ink: var(--ink); --color-line: var(--line); }\n:root { --ink: #111; --line: #ddd; }\n");
    let pair = |a: &str, b: &str| {
        format!("export const B = (p) => (\n  <p className={{cn(\"border\", p.on\n    ? \"{a}\"\n    : \"{b}\")}} />\n);\n")
    };
    for (one, two) in [("ink", "line"), ("line", "ink")] {
        app.write("src/orders.tsx", &pair(&format!("border-[var(--{one})]"), &format!("border-[var(--{two})]")));
        let fixed = app.json(&["--fix"])["fixed"].clone();
        assert_eq!(app.read("src/orders.tsx"), pair(&format!("border-{one}"), &format!("border-{two}")));
        assert_eq!(fixed.as_array().unwrap().iter().map(|f| f["line"].as_u64().unwrap()).collect::<Vec<_>>(), [3, 4]);
    }
}

/// Half of the files with new classes, or a baseline that knows them all, would be a state that nobody made.
#[cfg(unix)]
#[test]
fn a_fix_changes_every_file_or_none() {
    use std::os::unix::fs::PermissionsExt;
    let app = App::new("fix-closed");
    let page = "export const A = () => <p className=\"p-[1rem]\">x</p>;\n";
    let (files, baseline) = (["src/one.tsx", "src/two.tsx"], "design/baseline.json");
    files.iter().for_each(|file| app.write(file, page));
    app.run(&["--write-baseline"]);
    let before = app.read(baseline);
    for closed in ["src/two.tsx", baseline] {
        let set = |mode: u32| fs::set_permissions(app.0.join(closed), fs::Permissions::from_mode(mode)).unwrap();
        set(0o444);
        let out = app.run(&["--fix"]);
        set(0o644);
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.code() == Some(2) && said.contains(&format!("{closed} cannot be written, because you have no permission for it")), "{said}");
        assert_eq!((files.map(|file| app.read(file)), app.read(baseline)), ([page; 2].map(str::to_string), before.clone()), "{closed}");
    }
    app.run(&["--fix"]);
    assert!(files.iter().all(|file| app.read(file).contains("\"p-4\"")) && !app.read(baseline).contains("[1rem]"));
}

/// A program can write code that is nested deeper than anything can read. That file is named, and the others are checked.
#[test]
fn code_that_is_very_deep_stops_nothing() {
    let app = App::new("deep");
    let page = |levels: usize| format!("export const Page = () => {}<p className=\"p-[3px]\" />{};\n", "<b>".repeat(levels), "</b>".repeat(levels));
    app.write("src/made/less.tsx", &page(2000));
    app.write("src/made/more.tsx", &page(100_000));
    assert_eq!(app.findings(&[]), ["raw-size! src/made/less.tsx:1 p-[3px]"]);
    assert_eq!(app.json(&[])["unreadable"], json!(["src/made/more.tsx"]));
    let said = String::from_utf8(app.run(&[]).stdout).unwrap();
    assert!(said.contains("could not read: src/made/more.tsx"), "{said}");
}

/// Each of these looks like something that Tailwind has a class for, and is something else in this app.
#[test]
fn fix_leaves_what_can_be_different() {
    let app = App::new("fix-not");
    for folder in ["design", "src/styles", "src/components"] {
        fs::remove_dir_all(app.0.join(folder)).unwrap();
    }
    let theme = |more: &str| format!("@import \"tailwindcss\";\n@theme {{ --color-ink: var(--ink); }}\n:root {{ --ink: #111; }}\n{more}\n");
    let page = |classes: &str, more: &str| format!("export const A = ({{ size, tint }}) => <main className=\"{classes}\">{{size}}</main>;\n{more}\n");
    let raw = "p-[1rem] text-[var(--ink)]";
    let fixed = |css: &str, more: &str| {
        app.write("src/styles.css", &theme(css));
        app.write("src/orders.tsx", &page(raw, more));
        app.run(&["--fix"]);
        app.read("src/orders.tsx")
    };
    assert_eq!(fixed("", ""), page("p-4 text-ink", ""));
    // Another size for the step, and another value for a part of the page: in the theme, in code and in a stylesheet of its own.
    assert_eq!(fixed("@theme { --spacing-4: 1.5rem; --spacing-gutter: 1rem; }", ""), page("p-[1rem] text-ink", ""));
    assert_eq!(fixed(".night { --ink: #eee; }", ""), page("p-4 text-[var(--ink)]", ""));
    // A plugin can bring sizes and colours that nobody read.
    assert_eq!(fixed("@plugin \"./theme.js\";", ""), page(raw, ""));
    let tinted = "export const B = ({ tint }) => <b style={{ \"--ink\": tint, \"--spacing\": 0 }} />;";
    assert_eq!(fixed("", tinted), page(raw, tinted));
    app.write("src/night.css", ".night { --ink: #eee; }\n");
    assert_eq!(fixed("", ""), page("p-4 text-[var(--ink)]", ""));
    // What code compares, or keeps to do something else with.
    let code = "export const is = (name) => name === \"p-[1rem]\" || name.includes(\"p-[1rem]\");\nexport const sizes = { \"large\": \"p-[1rem]\" };";
    assert_eq!(fixed("", code), page("p-4 text-[var(--ink)]", code));
    // `text-ink` has the colour of the page at night, so nobody is asked to write it.
    assert_eq!(app.findings(&[]), ["raw-size! src/orders.tsx:3 p-[1rem]"]);
}
