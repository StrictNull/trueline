//! Files that cannot be read, are closed, or were generated.

use super::{App, CSS, DARK, HELPER, after};
use serde_json::{Value, json};
use std::fs;
use std::process::Command;

#[test]
fn a_file_that_cannot_be_read_gives_one_finding() {
    let app = App::new("unreadable");
    // Two groups with one name. The first would be gone without a word.
    app.edit("design/tokens/semantic.json", "\"radius\": {", "\"radius\": { \"badge\": { \"$type\": \"dimension\", \"$value\": { \"value\": 1, \"unit\": \"rem\" } } },\n  \"radius\": {");
    let line = app.line("design/tokens/semantic.json", "\"radius\": {") + 1;
    let report = app.json(&[]);
    let findings = report["findings"].as_array().unwrap();
    assert!(findings.len() == 1 && findings[0]["rule"] == "token-invalid", "{findings:#?}");
    let want = format!("has `radius` twice in one group, the second time on line {line}. Only the last one would count, so put the two together");
    assert!(findings[0]["message"].as_str().unwrap().contains(&want), "{findings:#?}");
    // Also when the finding itself is not asked for.
    for args in [&[][..], &["--rule", "contrast-text"]] {
        let said = String::from_utf8(app.run(args).stdout).unwrap();
        assert!(said.contains("Theme contrast was not measured, because a token cannot be used. See token-invalid."), "{said}");
    }
    // Every command says the same.
    let says = |args: &[&str], want: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_trueline")).args(args).current_dir(&app.0).output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.code() == Some(2) && said.contains(want), "{args:?}: {said}");
    };
    says(&["sync"], &want);
    says(&["tokens", "design/tokens.resolver.json"], &format!("design/tokens/semantic.json {want}"));
    let app = App::new("settings-twice");
    app.edit("design/trueline.json", "{", "{\n  \"name\": \"other\",");
    for args in [&["check"][..], &["sync"], &["sync", "--check"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_trueline")).args(args).current_dir(&app.0).output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.code() == Some(2) && said.contains("design/trueline.json has `name` twice in one group"), "{args:?}: {said}");
    }
}

/// Browsers and bundlers read such a file with some wrong letters. Nobody could put the right ones back.
#[test]
fn a_file_in_another_encoding_is_checked_and_not_written() {
    let app = App::new("latin");
    for folder in ["design", "src"] {
        fs::remove_dir_all(app.0.join(folder)).unwrap();
    }
    app.write("src/styles.css", "@import \"tailwindcss\";\n@import \"./brand.css\";\n");
    let latin = |file: &str, text: &str| fs::write(app.0.join(file), text.chars().map(|c| c as u8).collect::<Vec<u8>>()).unwrap();
    latin("src/brand.css", "/* Gr\u{fc}\u{df}e */\n:root { --ink: #111; }\n.a { color: var(--gone); }\n");
    let page = "// Gr\u{fc}\u{df}e\nexport const A = () => <p className=\"p-[1rem] text-(--ink)\">1</p>;\n";
    latin("src/latin.tsx", page);
    app.write("src/plain.tsx", page);
    // This letter stands for one that could not be read, and it can be in a file that is fine.
    app.write("src/mark.tsx", &page.replace('\u{fc}', "\u{fffd}"));
    let mut found = app.findings(&["--rule", "raw-size", "--rule", "unknown-token"]);
    found.sort();
    let size = |name: &str| format!("raw-size! src/{name}.tsx:2 p-[1rem]");
    assert_eq!(found, [size("latin"), size("mark"), size("plain"), "unknown-token! src/brand.css:3 --gone".into()]);

    let before = fs::read(app.0.join("src/latin.tsx")).unwrap();
    let said = String::from_utf8(app.run(&["--fix"]).stdout).unwrap();
    assert!(said.contains("This file is not saved as UTF-8, so `--fix` leaves it. Save it that way first."), "{said}");
    assert_eq!(said.matches("p-[1rem] is now p-4").count(), 2, "{said}");
    assert!(fs::read(app.0.join("src/latin.tsx")).unwrap() == before && app.read("src/plain.tsx") == page.replace("p-[1rem]", "p-4"));
}

/// What is in it can be known problems, and the place that sets a variable.
#[cfg(unix)]
#[test]
fn a_file_that_is_closed_is_named() {
    use std::os::unix::fs::PermissionsExt;
    let app = App::new("closed");
    app.write("src/a.tsx", "export const A = () => <p className=\"bg-primry text-(--ink)\">1</p>;\n");
    app.write("src/b.tsx", "export const B = () => <p className=\"h-(--gone)\">1</p>;\n");
    app.write("src/ink.css", ":root { --ink: #111; }\n.a { top: var(--top); }\n");
    app.run(&["--write-baseline"]);
    let known = app.read("design/baseline.json");
    assert!(["bg-primry", "--gone", "--top"].iter().all(|name| known.contains(name)) && !known.contains("--ink"), "{known}");
    let set = |file: &str, mode: u32| fs::set_permissions(app.0.join(file), fs::Permissions::from_mode(mode)).unwrap();
    for (file, unchecked) in [("src/a.tsx", None), ("src/ink.css", Some("Not every class name was looked up, because `src/ink.css` cannot be opened."))] {
        set(file, 0o000);
        if fs::read(app.0.join(file)).is_ok() {
            return; // Nothing is closed to the administrator of a computer.
        }
        let report = app.json(&[]);
        assert_eq!((&report["unreadable"], &report["unchecked"]), (&json!([file]), &json!(unchecked)));
        assert_eq!(app.findings(&["--rule", "unknown-token"]), Vec::<String>::new(), "nobody knows what {file} sets");
        assert!(String::from_utf8(app.run(&[]).stdout).unwrap().contains(&format!("could not read: {file}")));
        app.run(&["--write-baseline"]);
        set(file, 0o644);
        assert_eq!(app.read("design/baseline.json"), known, "{file}: nothing is repaired");
    }
}

#[test]
fn a_broken_token_is_a_finding_and_a_broken_file_an_error() {
    let app = App::new("broken");
    app.edit("design/tokens/semantic.json", "\"{radius.md}\"", "\"{radius.mdd}\"");
    let got = app.findings(&["--rule", "token-invalid"]);
    // The line with the name of the token, which is above its value.
    assert_eq!(got, [format!("token-invalid! design/tokens/semantic.json:{} radius.control", app.line("design/tokens/semantic.json", "{radius.mdd}") - 1)]);
    // One mistake is one finding, however many tokens use the value, and it is in the file where the mistake is.
    let app = App::new("broken-dark");
    app.edit(DARK, "\"page\": {\n        \"$value\": \"{primitive.neutral.950}\"", "\"page\": {\n        \"$value\": \"{primitive.neutral.951}\"");
    assert_eq!(app.findings(&["--rule", "token-invalid"]), [format!("token-invalid! {DARK}:{} color.surface.page", app.line(DARK, "{primitive.neutral.951}") - 1)]);
    let sync = Command::new(env!("CARGO_BIN_EXE_trueline")).arg("sync").current_dir(&app.0).output().unwrap();
    let said = String::from_utf8_lossy(&sync.stderr).into_owned();
    assert!(said.contains("color.surface.page (dark): points to primitive.neutral.951, which does not exist"), "{said}");
    // Only the numbers count. Somebody who changes the other one would see no change.
    let app = App::new("two-colors");
    let raw = "design/tokens/primitive.json";
    app.edit(raw, "\"components\": [0.556, 0, 0]", "\"components\": [0.556, 0, 0], \"hex\": \"#2563eb\"");
    let line = app.line(raw, "#2563eb");
    let found = &app.json(&[])["findings"][0];
    assert_eq!((&found["file"], &found["found"]), (&json!(raw), &json!("primitive.neutral.500")), "line {line}");
    let want = "`hex` is #2563eb, but `components` are #737373, and only those count. For #2563eb write `\"components\": [0.546, 0.215, 262.88]`.";
    assert!(found["message"].as_str().unwrap().contains(want), "{found}");
    app.write("design/trueline.json", "{");
    let out = app.run(&[]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("design/trueline.json is not valid JSON"));
}

#[test]
fn generated_files_are_left_alone() {
    after("edited", |a| a.edit(CSS, "--radius-full: 9999px", "--radius-full: 99px"), &[&format!("generated-edited! {CSS}:1 {CSS}")]);
    after("stale", |a| a.edit("design/tokens/semantic.json", "\"{radius.xl}\"", "\"{radius.lg}\""), &[
        "generated-stale! DESIGN.md:1 DESIGN.md", &format!("generated-stale! {CSS}:1 {CSS}"),
    ]);
    after("gone", |a| fs::remove_file(a.0.join(HELPER)).unwrap(), &[&format!("generated-stale! {HELPER}:1 {HELPER}")]);
    let forget = |a: &App, file: &str| {
        let mut lock: Value = serde_json::from_str(&a.read("design/lock.json")).unwrap();
        lock["generated"].as_object_mut().unwrap().remove(file);
        a.write("design/lock.json", &lock.to_string());
        fs::remove_file(a.0.join(file)).unwrap();
    };
    // Somebody added an output to the settings and did not run `sync` yet. The class helper comes with the first component.
    after("never", |a| forget(a, "DESIGN.md"), &["generated-stale! DESIGN.md:1 DESIGN.md"]);
    after("no-helper", |a| forget(a, HELPER), &[]);
    // `sync` does not write over a file of somebody else, so it would be no use to ask for it.
    let app = App::new("theirs");
    forget(&app, HELPER);
    app.write(HELPER, "export const mine = 1;\n");
    let all = app.json(&[])["findings"].take();
    let said = all[0]["message"].as_str().unwrap();
    assert!(all.as_array().unwrap().len() == 1 && all[0]["rule"] == "generated-stale" && said.contains("somebody else wrote this one. Rename it"), "{all:#?}");
}
