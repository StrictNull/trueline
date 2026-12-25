//! The checks in a real browser, and the baseline.

use super::{App, BUTTON, CONTRACT, DARK, SEMANTIC};
use serde_json::{Value, json};
use std::fs;
use std::process::Command;

#[test]
fn new_rules_work_with_exceptions_and_the_baseline() {
    let app = App::new("migrate");
    app.edit("src/orders.tsx", "p-gutter", "p-gutter bg-primry");
    assert_eq!(app.run(&["--write-baseline"]).status.code(), Some(0));
    assert_eq!(app.json(&[])["phase"], "migrating");
    app.edit("src/orders.tsx", "bg-primry", "bg-primry bg-secondry");
    assert_eq!(app.run(&[]).status.code(), Some(1));
    app.edit("src/orders.tsx", "    <main", "    // trueline-allow unknown-token: set by the theme of a partner\n    <main");
    assert_eq!(app.run(&[]).status.code(), Some(0));
    // What nobody could look at this time is not repaired, so it stays known.
    let app = App::new("unseen");
    app.write("src/broken.tsx", "export const A = () => <p className=\"w-[37px] bg-primry\">x</p>;\n");
    app.run(&["--write-baseline"]);
    let known = app.read("design/baseline.json");
    app.write("src/broken.tsx", "export const A = () => <p className=\"w-[37px] bg-primry\">x</p;\n");
    let said = String::from_utf8(app.run(&["--write-baseline"]).stdout).unwrap();
    assert!(app.read("design/baseline.json") == known && said.contains("src/broken.tsx"), "{said}");
    app.write("src/broken.tsx", "export const A = () => <p className=\"w-[37px]\">x</p>;\n");
    app.run(&["--write-baseline"]);
    assert!(!app.read("design/baseline.json").contains("bg-primry"), "now it is repaired");
    // Without the stylesheet of a package that is not installed, nobody knows which classes there are.
    app.write("src/broken.tsx", "export const A = () => <p className=\"bg-primry\">x</p>;\n");
    let _ = fs::remove_file(app.0.join("design/baseline.json"));
    app.run(&["--write-baseline"]);
    let known = app.read("design/baseline.json");
    app.edit("src/styles.css", "@import \"tailwindcss\";", "@import \"tailwindcss\";\n@import \"@acme/not-here/theme.css\";");
    app.run(&["--write-baseline"]);
    assert!(known.contains("bg-primry") && app.read("design/baseline.json") == known, "{known}");
    // Without Tailwind a variable can be one of its own.
    let app = App::new("no-tailwind");
    let install = || app.write("node_modules/tailwindcss/index.css", "@theme { --color-red-500: red; --font-sans: serif; }\n");
    install();
    app.write("src/broken.tsx", "export const A = () => <p className=\"font-(family-name:--font-shop) h-(--bar-h)\">x</p>;\n");
    app.run(&["--write-baseline"]);
    let known = app.read("design/baseline.json");
    fs::remove_dir_all(app.0.join("node_modules")).unwrap();
    let said = String::from_utf8(app.run(&["--write-baseline"]).stdout).unwrap();
    assert!(known.contains("--font-shop") && app.read("design/baseline.json") == known && !said.contains("fixed"), "{said}");
    install();
    app.write("src/broken.tsx", "export const A = () => <p className=\"h-(--bar-h)\">x</p>;\n");
    app.run(&["--write-baseline"]);
    assert!(!app.read("design/baseline.json").contains("--font-shop"), "now it is repaired");
    // A known violation is still known when --fix writes its class in another way.
    let app = App::new("rename");
    app.edit("src/orders.tsx", "p-gutter", "p-gutter bg-[var(--muted)] text-[var(--border)]");
    app.run(&["--write-baseline"]);
    let known = app.findings(&[]);
    app.run(&["--fix"]);
    assert!(known.iter().any(|f| f.ends_with("text-[var(--border)] on bg-[var(--muted)]")), "{known:#?}");
    assert!(app.findings(&[]).iter().any(|f| f.ends_with("text-border on bg-muted")));
    assert_eq!(app.run(&[]).status.code(), Some(0));
}

/// A pair of colours that is too faint in the tokens shows again in every component that has it. The browser tests are played
/// by a script that prints what they would say.
#[cfg(unix)]
#[test]
fn the_browser_knows_what_the_baseline_knows() {
    let app = App::new("browser");
    // Too faint for text on every background, which is one finding with the worst of them.
    let grey = r##"{ "colorSpace": "srgb", "components": [0.5412, 0.5412, 0.5412], "hex": "#8a8a8a" }"##;
    app.edit("design/tokens/semantic.json", "\"$value\": \"{primitive.neutral.600}\",\n        \"$description\": \"Supporting text.\"", &format!("\"$value\": {grey}, \"$description\": \"Supporting text.\""));
    app.sync();
    let seen = |rule: &str, found: &str, colors: Value| {
        json!({ "rule": rule, "level": "block", "file": BUTTON, "line": 3, "column": 1, "found": found, "message": "Too faint.", "wcag": "1.4.3 AA", "fix": { "by": "person" }, "colors": colors })
    };
    let answer = json!({ "seconds": 1, "tested": [{ "name": "button", "checks": { "contrast": 5 } }], "findings": [
        // White is not the worst background, and a screen rounds.
        seen("contrast-text", "hint", json!([["#8a8a8a", "#ffffff"]])),
        seen("contrast-text", "both", json!([["#8a8a8a", "#ffffff"], ["#8b8a89", "#fefefe"]])),
        seen("contrast-text", "other", json!([["#8a8a8a", "#ffffff"], ["#aaaaaa", "#ffffff"]])),
        // An icon in a colour that is too faint for text is the same problem, and the same colour in the tokens repairs it.
        seen("contrast-ui", "mark", json!([["#8a8a8a", "#ffffff"]])),
        seen("focus-visible", "silent", Value::Null),
    ] });
    app.write("answer.sh", &format!("cat <<'END'\n{answer}\nEND\n"));
    let check = |args: &[&str]| {
        let mut run = Command::new(env!("CARGO_BIN_EXE_trueline"));
        run.args(["check", "--render"]).args(args).current_dir(&app.0).env("TRUELINE_RUNTIME", "sh").env("TRUELINE_RENDER", app.0.join("answer.sh"));
        let out = run.output().unwrap();
        (out.status.code(), String::from_utf8(out.stdout).unwrap() + &String::from_utf8_lossy(&out.stderr))
    };
    app.write("design/examples/button.tsx", "export default () => null;\n");
    let found = |text: &str| ["hint", "both", "other", "mark", "silent"].into_iter().filter(|w| text.contains(&format!("  {w}\n"))).collect::<Vec<_>>();
    // Without a baseline everything has to be corrected.
    let (code, text) = check(&[]);
    assert_eq!((code, found(&text)), (Some(1), vec!["hint", "both", "other", "mark", "silent"]), "{text}");

    app.run(&["--write-baseline"]);
    let (code, text) = check(&[]);
    assert_eq!((code, found(&text)), (Some(1), vec!["other", "silent"]), "{text}");
    assert!(text.contains("  known from the tokens: color.text.muted on color.surface.page, seen in 3 places\n"), "{text}");
    let (_, text) = check(&["--json"]);
    let known = serde_json::from_str::<Value>(&text).unwrap()["apps"][0]["browser"]["known"].take();
    assert_eq!((known.as_array().unwrap().len(), &known[0]["pair"], &known[0]["finding"]["found"]), (3, &json!("color.text.muted on color.surface.page"), &json!("hint")));
    let (code, text) = check(&["--rule", "focus-inside"]);
    assert!(code == Some(0) && !text.contains("known from the tokens"), "{text}");
}

/// The edge of a field only warns in the tokens, so a field that shows it does not block, in a new app as well.
#[cfg(unix)]
#[test]
fn a_faint_edge_does_not_block_in_the_browser() {
    let app = App::new("edge");
    let set = |file: &str, path: &str, grey: f64, alpha: f64| {
        let mut doc: Value = serde_json::from_str(&app.read(file)).unwrap();
        doc.pointer_mut(path).unwrap()["$value"] = json!({ "colorSpace": "srgb", "components": [grey, grey, grey], "alpha": alpha });
        app.write(file, &doc.to_string());
    };
    set(SEMANTIC, "/color/border/control", 0.898, 1.0);
    // See-through, on a field that is lighter than the page.
    set(DARK, "/color/border/control", 1.0, 0.15);
    set(DARK, "/color/surface/page", 0.0392, 1.0);
    set(DARK, "/color/surface/field", 0.0902, 1.0);
    app.sync();
    let seen = |rule: &str, found: &str, ink: &str, on: &str| {
        json!({ "rule": rule, "level": "block", "file": BUTTON, "line": 3, "column": 1, "found": found, "message": "Too faint.", "wcag": "1.4.11 AA", "fix": { "by": "person" }, "colors": [[ink, on]] })
    };
    let answer = json!({ "seconds": 1, "tested": [{ "name": "button", "checks": { "contrast": 5 } }], "findings": [
        seen("contrast-ui", "field", "#e5e5e5", "#ffffff"), seen("contrast-ui", "dark-field", "#3a3a3a", "#0a0a0a"), seen("contrast-ui", "dark-page", "#2f2f2f", "#0a0a0a"),
        // Nobody can read text with that colour.
        seen("contrast-text", "words", "#e5e5e5", "#ffffff"), seen("contrast-ui", "other", "#4f4f4f", "#0a0a0a"),
    ] });
    // The settings of an app can print something in front of the answer.
    app.write("answer.sh", &format!("cat <<'END'\n{{ Setting up your project }}\n\n{answer}\nEND\n"));
    app.write("design/examples/button.tsx", "export default () => null;\n");
    let mut run = Command::new(env!("CARGO_BIN_EXE_trueline"));
    run.args(["check", "--render"]).current_dir(&app.0).env("TRUELINE_RUNTIME", "sh").env("TRUELINE_RENDER", app.0.join("answer.sh"));
    let out = run.output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap() + &String::from_utf8_lossy(&out.stderr);
    let found = ["field", "dark-field", "dark-page", "words", "other"].into_iter().filter(|w| text.contains(&format!("  {w}\n"))).collect::<Vec<_>>();
    assert_eq!((out.status.code(), found), (Some(1), vec!["words", "other"]), "{text}");
    assert!(text.contains("  known from the tokens: color.border.control on color.surface.page, seen in 3 places\n"), "{text}");
}

/// Nothing found and nothing opened are not the same, so the answer says what was not opened, and why.
#[cfg(unix)]
#[test]
fn says_what_the_browser_did_not_open() {
    let app = App::new("unopened");
    let answer = json!({ "findings": [], "tested": [{ "name": "button", "checks": { "axe": 3 } }], "seconds": 1 });
    app.write("answer.sh", &format!("cp \"$1\" seen.json\necho '{answer}'\n"));
    let check = |args: &[&str]| {
        let mut run = Command::new(env!("CARGO_BIN_EXE_trueline"));
        run.arg("check").args(args).current_dir(&app.0).env("TRUELINE_RUNTIME", "sh").env("TRUELINE_RENDER", app.0.join("answer.sh"));
        let out = run.output().unwrap();
        String::from_utf8(out.stdout).unwrap() + &String::from_utf8_lossy(&out.stderr)
    };
    let text = check(&["--render"]);
    assert!(text.contains("  in a browser: nothing was opened\n  not tested: button, because design/examples/button.tsx is not there\n"), "{text}");
    app.write("design/examples/button.tsx", "export default () => null;\n");
    app.write("design/contracts/card.yaml", &app.read(CONTRACT).replace("name: button", "name: card"));
    app.write("src/components/ui/card.tsx", "export const Card = () => null;\n");
    let text = check(&["--render"]);
    assert!(text.contains("  in a browser: 1 opened, 3 things measured in 1 s\n  not tested: card, because design/examples/card.tsx is not there\n"), "{text}");
    let tested = serde_json::from_str::<Value>(&check(&["--render", "--json"])).unwrap()["apps"][0]["browser"]["tested"].take();
    assert_eq!(tested[1], json!({ "name": "card", "checks": {}, "skipped": [{ "check": "everything", "reason": "design/examples/card.tsx is not there" }] }));

    for file in ["design/contracts/card.yaml", CONTRACT] {
        fs::remove_file(app.0.join(file)).unwrap();
    }
    let text = check(&["--render"]);
    assert!(text.contains("nothing was opened. No component here has a contract and an example. `trueline check --url <address>` opens a page that is running"), "{text}");

    // The session goes along as a full path, because the tests run in another folder.
    app.write("sub/session.json", "{}");
    check(&["--url", "http://localhost:1/", "--session", "sub/session.json"]);
    let session = serde_json::from_str::<Value>(&app.read("seen.json")).unwrap()["session"].take();
    assert_eq!(session, json!(app.0.join("sub/session.json").canonicalize().unwrap()));
    assert!(check(&["--url", "http://localhost:1/", "--session", "nothing.json"]).contains("nothing.json: "));
    assert!(check(&["--session", "sub/session.json"]).contains("--url"));
}

/// The browser gets the stylesheet that has the tokens, and both themes. What it only finds in one that nobody sees is a warning.
#[cfg(unix)]
#[test]
fn the_browser_shows_what_people_see() {
    let app = App::new("seen");
    app.write("design/examples/button.tsx", "export default () => null;\n");
    // Another one with Tailwind, which is the first by its name.
    app.write("src/print.css", "@import \"tailwindcss\";\n");
    app.write("src/paper.css", "@import \"./styles.css\";\n");
    let seen = |found: &str, modes: Value| json!({ "rule": "contrast-ui", "level": "block", "file": BUTTON, "line": 1, "found": found, "message": "Too faint.", "fix": { "by": "person" }, "modes": modes, "colors": [["#eeeeee", "#ffffff"]] });
    let answer = json!({ "seconds": 1, "tested": [], "findings": [
        seen("night", json!(["dark"])), seen("both", json!(["light", "dark"])), seen("more", json!(["dark", "more-contrast"])), seen("other", json!(["light-theme"])), seen("none", json!([])),
        // A ring that is only missing there has no colours to compare.
        json!({ "rule": "focus-visible", "level": "block", "file": BUTTON, "line": 1, "found": "ring", "message": "Nothing changes.", "fix": { "by": "agent" }, "modes": ["dark"] }),
        json!({ "rule": "focus-visible", "level": "block", "file": BUTTON, "line": 1, "found": "day", "message": "Nothing changes.", "fix": { "by": "agent" }, "modes": ["light", "more-contrast"] }),
        // The system chooses these colours, whatever the theme is.
        seen("forced", json!(["forced-colors"])),
        // Settings on top of the first theme.
        seen("first", json!(["light", "more-contrast", "compact", "right-to-left"])),
        // Another theme, and its dark side.
        seen("party", json!(["theme-party-dark"])), seen("parties", json!(["theme-party", "theme-party-dark"])),
        // Keys are tested in one theme and count for the others too.
        json!({ "rule": "contract-keys", "level": "block", "file": BUTTON, "line": 1, "found": "button", "message": "Pressing Space does nothing.", "fix": { "by": "agent" }, "modes": ["dark"] }),
    ] });
    app.write("answer.sh", &format!("cp \"$1\" seen.json\ncat <<'END'\n{answer}\nEND\n"));
    let look = || {
        let mut run = Command::new(env!("CARGO_BIN_EXE_trueline"));
        run.args(["check", "--render", "--json"]).current_dir(&app.0).env("TRUELINE_RUNTIME", "sh").env("TRUELINE_RENDER", app.0.join("answer.sh"));
        let report: Value = serde_json::from_slice(&run.output().unwrap().stdout).unwrap();
        let all = report["apps"][0]["findings"].as_array().unwrap().clone();
        assert!(all.iter().any(|f| f["rule"] == "contract-keys" && f["level"] == "block"), "{all:#?}");
        let warned = all.iter().filter(|f| f["level"] == "warn").map(|f| format!("{}:{}", f["found"].as_str().unwrap(), f["message"].as_str().unwrap()));
        (serde_json::from_str::<Value>(&app.read("seen.json")).unwrap(), warned.collect::<Vec<_>>())
    };
    let (input, warned) = look();
    assert_eq!(input["css"], json!(app.0.join("src/styles.css").canonicalize().unwrap()));
    assert_eq!((&input["modes"][0], &input["modes"][1], warned), (&json!("light"), &json!("dark"), vec![]));
    fs::remove_file(app.0.join("src/theme.ts")).unwrap();
    let hint = |theme: &str| format!("Nothing in this app turns on {theme} mode, so this is only a warning.");
    assert_eq!(look().1, [format!("night:Too faint. {}", hint("dark")), format!("ring:Nothing changes. {}", hint("dark"))]);
    // Nobody sees the dark side of another theme either.
    let resolver = app.read("design/tokens.resolver.json");
    let mut doc: Value = serde_json::from_str(&resolver).unwrap();
    let theme = &mut doc["modifiers"]["theme"];
    app.write("design/tokens/modes/party.json", &json!({ "color": { "$type": "color", "marker": { "$value": "{primitive.neutral.500}" } } }).to_string());
    let party = json!({ "$ref": "tokens/modes/party.json" });
    theme["contexts"]["theme-party-dark"] = json!([theme["contexts"]["dark"][0], party]);
    theme["contexts"]["theme-party"] = json!([party]);
    theme["$extensions"] = json!({ "dev.strictnull.trueline": { "selectors": { "theme-party": ".theme-party", "theme-party-dark": ".dark .theme-party" } } });
    app.write("design/tokens.resolver.json", &doc.to_string());
    app.sync();
    let (input, warned) = look();
    assert!(input["modes"].as_array().unwrap().contains(&json!({ "name": "theme-party-dark", "selector": ".dark .theme-party" })), "{}", input["modes"]);
    assert_eq!(warned.last(), Some(&format!("party:Too faint. {}", hint("theme-party-dark"))), "{warned:?}");
    app.write("design/tokens.resolver.json", &resolver);
    app.sync();
    // A page that is always dark.
    app.edit("index.html", "<html lang=\"en\">", "<html lang=\"en\" class=\"dark\">");
    assert_eq!(look().1, ["other:Too faint.", "day:Nothing changes.", "first:Too faint."].map(|said| format!("{said} {}", hint("light"))));
    app.edit("index.html", " class=\"dark\"", "");

    // A design that starts dark. The page as it is has that theme then, and the light one has a name of its own.
    let dark = "\"dark\": [{ \"$ref\": \"tokens/modes/dark.json\" }]\n      },\n      \"default\": \"light\"";
    app.edit("design/tokens.resolver.json", dark, &dark.replace("default\": \"light", "default\": \"dark"));
    app.sync();
    let (input, warned) = look();
    assert_eq!((&input["modes"][0], &input["modes"][1]), (&json!("light"), &json!({ "name": "light-theme", "selector": ".light" })));
    assert_eq!(warned, [format!("other:Too faint. {}", hint("light"))]);
    // One that follows the system is there from the start, so the dark one needs a switch.
    let system = "\"default\": \"dark\", \"$extensions\": { \"dev.strictnull.trueline\": { \"selectors\": { \"light\": \"@media (prefers-color-scheme: light)\" } } }";
    app.edit("design/tokens.resolver.json", "\"default\": \"dark\"", system);
    app.sync();
    let (input, warned) = look();
    assert_eq!((&input["modes"][0], &input["modes"][1], warned), (&json!("light"), &json!("dark"), vec![]));
}

/// A component is opened again when it changed, and also when its example or its contract did.
#[cfg(unix)]
#[test]
fn the_browser_opens_what_changed() {
    let app = App::new("opens");
    let example = "design/examples/button.tsx";
    app.write(example, "export default () => null;\n");
    let seen = json!({ "rule": "focus-visible", "level": "warn", "file": BUTTON, "line": 1, "found": "button", "message": "The ring is thin.", "fix": { "by": "agent" } });
    let answer = json!({ "findings": [seen], "tested": [], "seconds": 0 });
    app.write("answer.sh", &format!("cp \"$1\" seen.json\necho '{answer}'\n"));
    app.write(".gitignore", "seen.json\n");
    app.git(&["init", "-q"]);
    app.git(&["add", "."]);
    app.git(&["commit", "-qm", "first"]);
    let opened = || {
        let _ = fs::remove_file(app.0.join("seen.json"));
        let mut run = Command::new(env!("CARGO_BIN_EXE_trueline"));
        run.args(["check", "--render", "--changed"]).current_dir(&app.0).env("TRUELINE_RUNTIME", "sh").env("TRUELINE_RENDER", app.0.join("answer.sh"));
        let said = String::from_utf8(run.output().unwrap().stdout).unwrap();
        let name = app.0.join("seen.json").is_file().then(|| serde_json::from_str::<Value>(&app.read("seen.json")).unwrap()["components"][0]["name"].take());
        // What the browser finds counts, whichever of the three files changed.
        assert_eq!(said.contains("1 warning: focus-visible 1"), name.is_some(), "{said}");
        name
    };
    assert_eq!(opened(), None);
    for file in [BUTTON, example, CONTRACT] {
        let text = app.read(file);
        let mark = if file == CONTRACT { "#" } else { "//" };
        app.write(file, &format!("{text}{mark} changed\n"));
        assert_eq!(opened(), Some(json!("button")), "{file}");
        app.write(file, &text);
    }
}
