//! The other commands in a project that builds on a shared design.

use super::{DARK, LOCK, RESOLVER, SEMANTIC, SETTINGS, Work, gray, rem};
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

#[test]
fn a_diff_across_the_commit_that_started_it() {
    let work = Work::shop("diff");
    work.edit(&format!("shop/{SEMANTIC}"), |d| d["radius"]["control"]["$value"] = rem(0.75));
    work.ok("shop", &["sync"]);
    work.commit("shop", "before");
    work.ok("shop", &["extend", "../brand"]);
    let same = "The design is the same as in";
    assert!(work.ok("shop", &["diff", "before"]).contains(same));
    work.commit("shop", "after");
    assert!(work.ok("shop", &["diff", "before"]).contains(same));
    work.edit(&format!("brand/{SEMANTIC}"), |d| {
        d["radius"]["control"]["$value"] = rem(0.125);
        d["radius"]["card"]["$value"] = rem(3.0);
    });
    work.ok("shop", &["sync"]);
    for since in ["before", "after"] {
        let report: Value = serde_json::from_str(&work.ok("shop", &["diff", since, "--json"])).unwrap();
        let changed = report["changed"].as_array().unwrap();
        assert_eq!((changed.len(), &changed[0]["tokens"]), (1, &json!(["radius.card"])), "an own value does not follow: {report}");
    }
    // Back to a commit in which the copy was not there yet, from one in which the app has its own design again.
    work.commit("shop", "newer");
    work.git("shop", &["checkout", "-q", "before"]);
    let report: Value = serde_json::from_str(&work.ok("shop", &["diff", "newer", "--json"])).unwrap();
    assert_eq!(report["changed"][0]["tokens"], json!(["radius.card"]));
}

fn ask(at: &Path, tool: &str, arguments: Value) -> Value {
    let mut server = Command::new(env!("CARGO_BIN_EXE_trueline"))
        .arg("mcp").current_dir(at).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let start = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {} });
    let call = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": arguments } });
    server.stdin.take().unwrap().write_all(format!("{start}\n{call}\n").as_bytes()).unwrap();
    let out = String::from_utf8(server.wait_with_output().unwrap().stdout).unwrap();
    let mut answer: Value = serde_json::from_str(out.lines().last().unwrap()).unwrap();
    answer["result"].take()
}

#[test]
fn every_command_works_without_a_token_of_its_own() {
    let work = Work::shop("commands");
    let export = work.ok("shop", &["export", "swiftui", "--out", "out"]);
    let (exported, tokens) = (work.files("shop/out"), work.ok("shop", &["tokens", RESOLVER]));
    fs::remove_dir_all(work.0.join("shop/out")).unwrap();
    work.ok("shop", &["extend", "../brand"]);
    // The app has no resolver file and no tokens at all now, only the settings and the copy.
    fs::remove_dir_all(work.0.join("shop/design/tokens")).unwrap();
    fs::remove_file(work.0.join("shop").join(RESOLVER)).unwrap();
    work.ok("shop", &["sync", "--check"]);
    assert_eq!(work.ok("shop", &["tokens", RESOLVER]), tokens);
    assert_eq!(work.ok("shop", &["export", "swiftui", "--out", "out"]), export);
    assert_eq!(work.files("shop/out"), exported);
    fs::remove_dir_all(work.0.join("shop/out")).unwrap();
    assert!(work.ok("shop", &["add", "button"]).contains("Added: button"));
    let brief = work.ok("shop", &["new", "gauge"]);
    assert!(brief.contains("`color.action.primary.bg` `bg-primary`"), "{brief}");
    fs::remove_file(work.0.join("shop/design/contracts/gauge.yaml")).unwrap();
    work.ok("shop", &["check"]);
    assert_eq!(work.json(&format!("shop/{LOCK}"))["shared"]["brand"]["source"], "../brand", "`add` keeps the record of the copy");

    let root = work.0.join("shop");
    let text = |tool: &str, arguments: Value| {
        let answer = ask(&root, tool, arguments);
        assert_eq!(answer["isError"], false, "{tool}: {answer}");
        answer["content"][0]["text"].as_str().unwrap().to_string()
    };
    assert!(text("guide", json!({})).contains("| Action | `bg-{"));
    assert!(text("list_components", json!({})).contains("In the project:\n- button"));
    assert!(text("get_component", json!({ "name": "button" })).contains("import { Button"));
    assert!(text("find_token", json!({ "query": "color.text.muted" })).starts_with("text-muted-foreground"));
    assert!(text("check_contrast", json!({ "foreground": "text-foreground", "background": "bg-background" })).contains("Passes for"));
    let bad = json!({ "code": "export const A = () => <p className=\"text-red-500\">Hello</p>;", "file": "src/a.tsx" });
    assert!(text("check_code", bad).contains("1 blocking"));

    // An empty design folder with only settings and a source is enough to start from.
    work.write(&format!("fresh/{SETTINGS}"), &json!({ "name": "fresh", "extends": ["../brand"], "targets": [] }).to_string());
    work.ok("fresh", &["sync"]);
    work.ok("fresh", &["check"]);
    assert!(ask(&work.0.join("fresh"), "guide", json!({}))["content"][0]["text"].as_str().unwrap().contains("this project is not one"));
    work.write("fresh/src/a.tsx", "");
    let said = ask(&work.0.join("fresh"), "check_code", json!({ "paths": ["src"] }));
    assert!(said["isError"] == true && said["content"][0]["text"].as_str().unwrap().contains("src was not checked"), "{said}");
}

#[test]
fn the_words_come_from_the_shared_design_too() {
    let work = Work::shop("words");
    work.write("shop/src/order.tsx", "export const Order = () => <p>Shipping costs are Bananas today</p>;\n");
    work.write("brand/design/voice.yaml", "avoid:\n  bananas: Say high.\nlevel: block\n");
    assert!(!work.ok("shop", &["check"]).contains("Bananas"));
    let said = work.ok("shop", &["extend", "../brand"]);
    assert!(said.contains("The words come from ../brand too, so design/voice.yaml is not needed any more."), "{said}");
    assert!(work.fails("shop", &["check"]).contains("Bananas"));
    // An own file counts as a whole.
    work.write("shop/design/voice.yaml", "case: any\n");
    work.ok("shop", &["check"]);
    // A mistake in the shared one names the file to change.
    fs::remove_file(work.0.join("shop/design/voice.yaml")).unwrap();
    work.write("brand/design/voice.yaml", "case: upper\n");
    work.ok("shop", &["sync"]);
    assert!(work.fails("shop", &["check"]).contains("design/voice.yaml of ../brand"));

    let work = Work::shop("own-words");
    // The same words, as git writes them on Windows.
    work.write("shop/design/voice.yaml", &work.read("brand/design/voice.yaml").replace('\n', "\r\n"));
    assert!(work.ok("shop", &["extend", "../brand", "--dry-run"]).contains("The words come from ../brand too"));
    work.write("shop/design/voice.yaml", "case: title\n");
    assert!(work.ok("shop", &["extend", "../brand"]).contains("design/voice.yaml stays, because this project has words of its own."));
    assert_eq!(work.read("shop/design/voice.yaml"), "case: title\n");
}

#[test]
fn the_check_says_where_a_value_has_to_change() {
    let work = Work::shop("where");
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["color"]["text"]["muted"]["$value"] = gray(0.8));
    work.ok("shop", &["extend", "../brand", "--replace"]);
    let said = work.fails("shop", &["check"]);
    assert!(said.contains("design/shared/brand/tokens/semantic.json:"), "{said}");
    assert!(said.contains("The value comes from the shared design ../brand. Change it there, or give this app its own value in design/tokens"), "{said}");
    // The shared design has the same problem, and there it is its own.
    let said = work.fails("brand", &["check"]);
    assert!(said.contains("contrast-text") && !said.contains("comes from the shared design"), "{said}");
    assert!(work.fails("shop", &["restyle", "poster"]).contains("Run `trueline restyle poster` there. After that, run `trueline sync` here"));
    let button = work.shows("shop", "--primary");
    work.ok("brand", &["restyle", "poster"]);
    work.ok("shop", &["sync"]);
    work.ok("shop", &["check"]);
    assert_ne!(work.shows("shop", "--primary"), button);
}

#[test]
fn contrast_that_nobody_measured_before_is_known() {
    let work = Work::shop("measured");
    let without_rules = |d: &mut Value| {
        d["color"]["text"]["muted"]["$value"] = gray(0.8);
        d["color"]["text"]["muted"].as_object_mut().unwrap().shift_remove("$extensions");
    };
    work.edit(&format!("shop/{SEMANTIC}"), without_rules);
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["color"]["text"]["muted"]["$value"] = gray(0.8));
    work.edit(&format!("shop/{DARK}"), |d| _ = d["color"]["text"].as_object_mut().unwrap().shift_remove("muted"));
    work.edit(&format!("brand/{DARK}"), |d| _ = d["color"]["text"].as_object_mut().unwrap().shift_remove("muted"));
    work.ok("shop", &["sync"]);
    work.ok("shop", &["check"]);
    let said = work.ok("shop", &["extend", "../brand"]);
    assert!(said.contains("that this project never did, and they are too hard to read. No colour changed"), "{said}");
    let said = work.ok("shop", &["check"]);
    assert!(said.contains("0 blocking") && said.contains("known from before: contrast-text"), "{said}");
}
