//! Whether components follow their contracts.

use super::{App, BUTTON, CONTRACT, after, copy};
use serde_json::json;
use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn a_correct_project_has_no_findings() {
    let app = App::new("clean");
    let report = app.json(&[]);
    assert_eq!(report["findings"], json!([]));
    assert_eq!(report["phase"], "enforced");
    assert!(report["themePairs"].as_u64().unwrap() > 150, "{}", report["themePairs"]);
    assert_eq!(app.run(&[]).status.code(), Some(0));
}

#[test]
fn says_when_a_plugin_can_add_names() {
    let app = App::new("plugins");
    app.edit("src/orders.tsx", "<main className=\"", "<main className=\"bg-primry ");
    let entry = "src/styles.css";
    let css = app.read(entry);
    let look = |plugin: &str| {
        app.write(entry, &format!("{css}\n{plugin}\n"));
        let report = app.json(&[]);
        (report["findings"].as_array().unwrap().iter().filter(|f| f["rule"] == "unknown-token").count(), report["unchecked"].as_str().unwrap_or_default().to_string())
    };
    assert_eq!(look("@plugin \"@tailwindcss/typography\";"), (1, String::new()));
    assert_eq!(look("@plugin \"daisyui\";"), (0, "Not every class name was looked up, because `@plugin \"daisyui\"` can add names.".into()));
    assert!(String::from_utf8_lossy(&app.run(&[]).stdout).contains("Not every class name was looked up, because `@plugin \"daisyui\"` can add names."));
    assert_eq!(look("@import \"motion-classes\";").1, "Not every class name was looked up, because `motion-classes` cannot be read. Install the packages first.");
}

#[test]
fn every_component_follows_its_contract() {
    let app = App::new("library");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    copy(&root.join("contracts"), &app.0.join("design/contracts"));
    copy(&root.join("adapters/react-tailwind/components"), &app.0.join("src/components/ui"));
    copy(&root.join("adapters/react-tailwind/examples"), &app.0.join("src/examples"));
    assert_eq!(app.findings(&[]), Vec::<String>::new());
}

#[test]
fn options_follow_the_contract() {
    let at = |app: &App, text: &str| app.line(BUTTON, text);
    let app = App::new("props");
    app.edit(BUTTON, "        lg: \"h-control-lg px-inset-lg text-label-lg [&_svg]:size-icon-lg\",\n", "        xl: \"h-control-lg\",\n");
    app.edit(BUTTON, "size: \"md\", iconOnly", "size: \"sm\", iconOnly");
    app.edit(BUTTON, "      iconOnly: { true:", "      tone: { loud: \"underline\" },\n      iconOnly: { true:");
    app.edit(CONTRACT, "  disabled: { type: boolean", "  full-width: { type: boolean, default: false }\n  disabled: { type: boolean");
    let size = at(&app, "      size: {");
    let want = [
        format!("contract-props! {BUTTON}:1 fullWidth"),
        format!("contract-props! {BUTTON}:{size} size default"),
        format!("contract-props! {BUTTON}:{size} size: lg"),
        format!("contract-props! {BUTTON}:{size} size: xl"),
        format!("contract-props! {BUTTON}:{} tone", at(&app, "tone:")),
    ];
    let mut got = app.findings(&["--rule", "contract-props"]);
    got.sort();
    assert_eq!(got, want);
}

#[test]
fn states_and_colours_follow_the_contract() {
    after("states", |a| a.edit(CONTRACT, "disabled, loading]", "disabled, loading, invalid]"), &[&format!("contract-states! {BUTTON}:1 invalid")]);
    after("pressed", |a| {
        let text = a.read(BUTTON).replace(" active:", " hover:").replace("\"active:", "\"hover:");
        a.write(BUTTON, &text);
    }, &[&format!("contract-states! {BUTTON}:1 pressed")]);
    let app = App::new("colours");
    app.edit(BUTTON, "text-primary-foreground hover:bg-primary-hover", "text-primary-foreground hover:bg-success");
    let line = app.line(BUTTON, "hover:bg-success");
    assert_eq!(app.findings(&[]), [
        format!("contract-tokens! {BUTTON}:1 color.action.primary.bg-hover"),
        format!("contract-tokens! {BUTTON}:{line} hover:bg-success"),
    ]);
    let messages = app.json(&[])["findings"].to_string();
    assert!(messages.contains("or add the token to design/contracts/button.yaml if the change is intended"), "{messages}");
}

#[test]
fn contracts_have_to_be_there_and_be_valid() {
    after("missing", |a| fs::remove_file(a.0.join(CONTRACT)).unwrap(), &[&format!("contract-missing {BUTTON}:1 button")]);
    after("term", |a| a.edit(CONTRACT, "radius: radius.control", "radius: 8px"), &[&format!("contract-invalid! {CONTRACT}:32 tokens.root.radius")]);
    after("path", |a| a.edit(CONTRACT, "radius: radius.control", "radius: radius.controls"), &[&format!("contract-invalid! {CONTRACT}:32 tokens.root.radius")]);
    after("name", |a| a.edit(CONTRACT, "name: button", "name: knob"), &[&format!("contract-invalid! {CONTRACT}:2 name")]);
    // Without the code there is nothing to compare, so that is all there is to say.
    after("merge", |a| a.edit(BUTTON, "export ", "<<<<<<< HEAD\nexport "), &[&format!("contract-props! {BUTTON}:1 button")]);

    // The example in the message is one that works, also when the mistake is in the contract of the button.
    let app = App::new("example");
    let summary = app.read(CONTRACT).lines().find(|l| l.starts_with("summary:")).unwrap().to_string() + "\n";
    app.edit(CONTRACT, &summary, "");
    let said = app.json(&[])["findings"][0]["message"].to_string();
    assert!(said.contains("contracts link --json` shows what it looks like"), "{said}");
    let out = Command::new(env!("CARGO_BIN_EXE_trueline")).args(["contracts", "link", "--json"]).current_dir(&app.0).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

/// Many teams name a file after its component, and a contract has small letters.
#[test]
fn a_contract_finds_its_component_in_a_file_with_capitals() {
    let app = App::new("capitals");
    const CAPITAL: &str = "src/components/ui/Button.tsx";
    // By way of another name, because some computers see no difference between the two.
    for (from, to) in [(BUTTON, "src/b.tsx"), ("src/b.tsx", CAPITAL)] {
        fs::rename(app.0.join(from), app.0.join(to)).unwrap();
    }
    assert_eq!(app.findings(&[]), Vec::<String>::new());
    app.git(&["init", "-q"]);
    app.git(&["add", "-A"]);
    app.git(&["commit", "-qm", "x"]);
    app.edit(CONTRACT, "disabled, loading]", "disabled, loading, invalid]");
    for args in [&[][..], &["--changed"]] {
        assert_eq!(app.findings(args), [format!("contract-states! {CAPITAL}:1 invalid")], "{args:?}");
    }
    app.edit(CONTRACT, "disabled, loading, invalid]", "disabled, loading]");
    app.write("src/components/ui/ProductCard.tsx", "export const ProductCard = () => <p className=\"bg-card\">x</p>;\n");
    assert_eq!(app.findings(&[]), ["contract-missing src/components/ui/ProductCard.tsx:1 product-card"]);
    let said = app.json(&[])["findings"][0]["message"].to_string();
    assert!(said.contains("Run `trueline new product-card`, or write design/contracts/product-card.yaml"), "{said}");
}

/// Some teams have a folder for each component, with a file in it that only passes the component on.
#[test]
fn a_contract_is_about_the_component_and_not_about_what_passes_it_on() {
    let app = App::new("folder");
    let (folder, code) = ("src/components/ui/Button", app.read(BUTTON));
    fs::remove_file(app.0.join(BUTTON)).unwrap();
    app.write(&format!("{folder}/Button.tsx"), &code);
    for index in ["index.ts", "index.tsx"] {
        app.write(&format!("{folder}/{index}"), "export { Button } from \"./Button\";\n");
        assert_eq!(app.findings(&[]), Vec::<String>::new(), "{index}");
    }
    app.edit(CONTRACT, "disabled, loading]", "disabled, loading, invalid]");
    assert_eq!(app.findings(&[]), [format!("contract-states! {folder}/Button.tsx:1 invalid")]);
}
