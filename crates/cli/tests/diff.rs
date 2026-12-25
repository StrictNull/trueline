//! Compares designs in a real git repository with the real program.

use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct App(PathBuf);

impl App {
    /// An app with Trueline and a button, in its own repository with one commit.
    fn new(name: &str) -> Self {
        let app = Self(std::env::temp_dir().join(format!("trueline-diff-{name}-{}", std::process::id())));
        let _ = fs::remove_dir_all(&app.0);
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/empty"), &app.0);
        app.run(&["init"]);
        app.run(&["add", "button", "card"]);
        app.git(&["init", "-q"]);
        app.commit("one");
        app
    }

    fn git(&self, args: &[&str]) {
        let own = ["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"];
        let out = Command::new("git").args(own).args(args).current_dir(&self.0).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    fn commit(&self, name: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", name]);
        self.git(&["tag", name]);
    }

    fn run(&self, args: &[&str]) -> (i32, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_trueline")).args(args).current_dir(&self.0).output().unwrap();
        (out.status.code().unwrap(), String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).to_string())
    }

    fn json(&self) -> Value {
        serde_json::from_str(&self.run(&["diff", "--json"]).1).unwrap()
    }

    /// Changes a file. The old text must be there.
    fn replace(&self, file: &str, old: &str, new: &str) {
        let text = fs::read_to_string(self.0.join(file)).unwrap();
        assert!(text.contains(old), "{old} is not in {file}");
        fs::write(self.0.join(file), text.replacen(old, new, 1)).unwrap();
    }

    fn edit(&self, change: impl Fn(&mut Value)) {
        let file = self.0.join(SEMANTIC);
        let mut doc = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        change(&mut doc);
        fs::write(file, doc.to_string()).unwrap();
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().flatten().filter(|e| e.file_name() != "node_modules") {
        let target = to.join(e.file_name());
        if e.path().is_dir() { copy(&e.path(), &target) } else { fs::copy(e.path(), target).map(|_| ()).unwrap() }
    }
}

const SEMANTIC: &str = "design/tokens/semantic.json";

fn gray(lightness: f64) -> Value {
    json!({ "colorSpace": "oklch", "components": [lightness, 0, 0] })
}

#[test]
fn nothing_changed() {
    let app = App::new("same");
    // Another way to write the same value is no change.
    app.edit(|d| d["radius"]["full"]["$value"]["value"] = json!(9999.0));
    let (code, said) = app.run(&["diff"]);
    assert!(code == 0 && said.contains("The design is the same as in HEAD") && said.lines().count() == 1, "{said}");
}

#[test]
fn values_are_grouped_by_mode_and_put_in_words() {
    let app = App::new("values");
    app.edit(|d| {
        d["radius"]["xl"]["$value"] = json!({ "value": 7, "unit": "px" });
        d["color"]["border"]["default"]["$value"] = gray(0.7);
        d["space"]["inset"]["card"]["$value"]["value"] = json!(3);
    });
    let report = app.json();
    let find = |token: &str| {
        let all = report["changed"].as_array().unwrap();
        all.iter().find(|c| c["tokens"].as_array().unwrap().contains(&json!(token))).unwrap_or_else(|| panic!("{token} is not in {report}"))
    };
    assert_eq!(find("radius.card")["tokens"], json!(["radius.card", "radius.xl"]));
    assert_eq!(find("radius.xl")["values"], json!([{ "mode": "", "before": "0.875rem", "after": "7px", "what": "50% smaller" }]));
    // Dark mode, more contrast and compact mode have values of their own.
    let line = &find("color.border.default")["values"][0];
    assert_eq!((&line["mode"], &line["what"]), (&json!("light"), &json!("darker")));
    assert_eq!(find("space.inset.card")["values"][0]["mode"], "comfortable density");
    assert!(report["components"]["card"].as_array().unwrap().contains(&json!("space.inset.card")));
    assert!(report["components"].get("button").is_none(), "{}", report["components"]);
}

#[test]
fn names_that_come_go_and_change() {
    let app = App::new("names");
    app.edit(|d| {
        let old = d["layer"].as_object_mut().unwrap().shift_remove("toast").unwrap();
        d["layer"]["message"] = old;
        d["color"]["promo"] = json!({ "$value": gray(0.5) });
        d["breakpoint"].as_object_mut().unwrap().shift_remove("2xl");
    });
    let report = app.json();
    assert_eq!(report["renamed"], json!({ "layer.toast": "layer.message" }));
    assert_eq!(report["added"], json!({ "color.promo": "#636363" }));
    assert_eq!(report["removed"], json!({ "breakpoint.2xl": "96rem" }));
}

#[test]
fn contrast_decides_the_exit_code() {
    let app = App::new("contrast");
    app.edit(|d| d["color"]["text"]["muted"]["$value"] = gray(0.53));
    let (code, said) = app.run(&["diff"]);
    assert!(code == 0 && said.contains("came close to its minimum") && said.contains("Every pair of colours has enough contrast"), "{said}");
    app.edit(|d| d["color"]["text"]["muted"]["$value"] = gray(0.7));
    let (code, said) = app.run(&["diff"]);
    assert!(code == 1 && said.contains("Contrast that is too low") && said.contains("Some contrast is too low"), "{said}");
    assert!(!said.contains("not measured any more"), "{said}");
    // A mistake in a rule is no way out unseen either.
    let good = app.json();
    assert_eq!(good["mistakes"], json!([]));
    app.edit(|d| {
        d["color"]["text"]["muted"]["$value"] = gray(0.53);
        d["color"]["text"]["muted"]["$extensions"]["dev.strictnull.trueline"]["contrast"][0]["min"] = json!("4.5");
    });
    let (code, said) = app.run(&["diff"]);
    assert!(code == 1 && said.contains("Contrast that cannot be measured") && said.contains("Some contrast cannot be measured."), "{said}");
    // Without its rules the text is not measured, and that is no way out unseen.
    app.edit(|d| _ = d["color"]["text"]["muted"].as_object_mut().unwrap().shift_remove("$extensions"));
    assert!(app.run(&["diff"]).1.contains("color.text.muted on color.surface.page is not measured any more"));

    app.commit("two");
    app.edit(|d| d["color"]["text"]["muted"]["$value"] = gray(0.4));
    assert_eq!(app.json()["since"].as_str().unwrap().split(' ').next(), Some("HEAD"));
    assert!(app.run(&["diff", "one"]).1.contains("Design changes since one ("));
}

/// An app can have brought colours that are hard to read. Another change is not about those, and it did not cause them.
#[test]
fn contrast_that_was_too_low_before_is_only_counted() {
    let app = App::new("known-pairs");
    let muted = |lightness: f64| app.edit(|d| d["color"]["text"]["muted"]["$value"] = gray(lightness));
    let known = "pairs of colours had too little contrast before, and still have.";
    muted(0.7);
    app.commit("two");
    let (code, said) = app.run(&["diff"]);
    assert!(code == 0 && said.starts_with("The design is the same as in HEAD") && said.contains(known) && said.lines().count() == 1, "{said}");
    app.edit(|d| d["radius"]["control"]["$value"] = json!({ "value": 3, "unit": "px" }));
    let (code, said) = app.run(&["diff"]);
    assert!(code == 0 && said.contains("1 token changed.") && said.contains(known) && !said.contains("Contrast that") && !said.contains("Every pair"), "{said}");
    assert_eq!(app.run(&["diff", "--markdown"]).1.matches("### ").count(), 2, "the size, and the components that use it");
    let all = app.json();
    assert!(all["valid"] == true && all["contrast"].as_array().unwrap().iter().all(|m| m["kind"] == "known"), "{}", all["contrast"]);
    // Better, and still too low. Then worse than it was.
    muted(0.66);
    let (code, said) = app.run(&["diff"]);
    assert!(code == 0 && said.contains(known) && !said.contains("Contrast that is too low"), "{said}");
    muted(0.76);
    let (code, said) = app.run(&["diff"]);
    assert!(code == 1 && said.contains("Contrast that is too low") && said.contains("Some contrast is too low."), "{said}");
    // With another name it is the same pair, unless it also gets worse.
    muted(0.7);
    app.run(&["sync"]);
    app.commit("three");
    let rename = |file: &str| {
        let text = fs::read_to_string(app.0.join(file)).unwrap();
        fs::write(app.0.join(file), text.replace("color.text.muted", "color.text.quiet").replace("color.surface.sunken", "color.surface.deep")).unwrap();
    };
    app.edit(|d| {
        for (group, old, new) in [("text", "muted", "quiet"), ("surface", "sunken", "deep")] {
            let token = d["color"][group].as_object_mut().unwrap().shift_remove(old).unwrap();
            d["color"][group][new] = token;
        }
    });
    rename(SEMANTIC);
    for file in fs::read_dir(app.0.join("design/tokens/modes")).unwrap().flatten() {
        let mut doc: Value = serde_json::from_str(&fs::read_to_string(file.path()).unwrap()).unwrap();
        for (group, old, new) in [("text", "muted", "quiet"), ("surface", "sunken", "deep")] {
            if let Some(token) = doc.get_mut("color").and_then(|color| color.get_mut(group)).and_then(Value::as_object_mut).and_then(|group| group.shift_remove(old)) {
                doc["color"][group][new] = token;
            }
        }
        fs::write(file.path(), doc.to_string().replace("color.text.muted", "color.text.quiet").replace("color.surface.sunken", "color.surface.deep")).unwrap();
    }
    for file in fs::read_dir(app.0.join("design/contracts")).unwrap().flatten() {
        rename(&format!("design/contracts/{}", file.file_name().to_string_lossy()));
    }
    let (code, said) = app.run(&["diff"]);
    assert!(code == 0 && said.contains("2 tokens renamed.") && said.contains(known) && !said.contains("Contrast that"), "{said}");
}

#[test]
fn contracts_and_modes_are_compared() {
    let app = App::new("contracts");
    let size = "size: { values: [sm, md], default: sm }\n  wide: { type: boolean, default: false }";
    app.replace("design/contracts/button.yaml", "size: { values: [sm, md, lg], default: md }", size);
    fs::remove_file(app.0.join("design/contracts/card.yaml")).unwrap();
    let dim = r#""light": [], "dim": [{ "color": { "surface": { "page": { "$value": "{primitive.neutral.50}" } } } }]"#;
    app.replace("design/tokens.resolver.json", "\"light\": []", dim);
    let (_, said) = app.run(&["diff"]);
    for part in ["new prop: wide", "removed size value: lg", "default of size: md to sm", "card    removed", "dim theme  new"] {
        assert!(said.contains(part), "{part} is not in {said}");
    }
}

/// Whoever changes only the colour of a button leaves the old one under the pointer.
#[test]
fn colours_that_were_left_behind_are_named() {
    let app = App::new("behind");
    let teal = || json!({ "colorSpace": "oklch", "components": [0.5, 0.1, 180], "hex": "#00756d" });
    app.edit(|d| d["color"]["action"]["primary"]["bg"]["$value"] = teal());
    let said = app.run(&["diff", "--markdown"]).1;
    let row = said.lines().find(|l| l.starts_with("| `color.action.primary.bg` | `")).unwrap_or_else(|| panic!("{said}"));
    assert!(said.contains("Colours that did not change along") && row.contains("`color.action.primary.bg-hover`") && row.contains("`color.action.primary.bg-pressed`"), "{said}");
    app.edit(|d| for state in ["bg-hover", "bg-pressed"] { d["color"]["action"]["primary"][state]["$value"] = json!("{color.action.primary.bg}") });
    assert!(!app.run(&["diff", "--markdown"]).1.contains("| `color.action.primary.bg` | `color.action.primary.bg-hover`"));
    // The edge of the button belongs to it when it was made from its colour. Another one is there on purpose.
    let edge = |name: &str, about: &str| {
        app.edit(|d| {
            let edge = &mut d["color"]["action"]["primary"]["border"];
            edge["$value"] = json!({ "colorSpace": "oklch", "components": [0.4, 0.1, 30] });
            edge["$description"] = json!(format!("Edge of the main button.{about}"));
        });
        app.commit(name);
        app.edit(|d| d["color"]["action"]["primary"]["bg"]["$value"] = json!({ "colorSpace": "oklch", "components": [0.5, 0.1, 260] }));
        let (code, said) = app.run(&["diff", "--markdown"]);
        assert_eq!(code, 0, "{said}");
        app.git(&["checkout", "-q", "--", "design"]);
        said.lines().any(|l| l.starts_with("| `color.action.primary.bg` |") && l.contains("`color.action.primary.border`"))
    };
    assert!(edge("made", " Made from the colour of the button, so change both together.") && !edge("chosen", ""));
}

#[test]
fn a_new_design_makes_tables_for_a_merge_request() {
    let app = App::new("tables");
    assert_eq!(app.run(&["restyle", "poster"]).0, 0);
    let (code, said) = app.run(&["diff", "--markdown"]);
    assert_eq!(code, 0, "{said}");
    assert!(said.starts_with("## Design changes since HEAD (") && said.contains("<details>") && said.contains("| `button` |"), "{said}");
    assert!(said.contains("| `color.action.primary.bg`"), "{said}");
    for table in said.split("\n\n").filter(|t| t.starts_with('|')) {
        let columns: Vec<usize> = table.lines().filter(|l| l.starts_with('|')).map(|l| l.matches(" | ").count()).collect();
        assert!(columns.windows(2).all(|w| w[0] == w[1]), "{table}");
    }
}

#[test]
fn says_what_is_missing() {
    let app = App::new("missing");
    let (code, said) = app.run(&["diff", "nope"]);
    assert!(code == 2 && said.contains("called `nope`") && said.contains("git fetch"), "{said}");
    app.git(&["checkout", "-q", "--orphan", "bare"]);
    app.git(&["rm", "-rq", "--cached", "design"]);
    app.git(&["commit", "-q", "-m", "bare"]);
    assert!(app.run(&["diff"]).1.contains("nothing to compare with"));
    app.git(&["checkout", "-q", "--orphan", "new"]);
    assert!(app.run(&["diff"]).1.contains("there is no commit here yet. Commit once, and `trueline diff` compares with that"));
}

#[test]
fn a_corner_that_is_round_in_full_has_no_percentage() {
    let app = App::new("round");
    app.edit(|d| {
        let full = d["radius"]["full"]["$value"].clone();
        d["radius"]["xl"]["$value"] = full;
        d["radius"]["full"]["$value"] = json!({ "value": 8, "unit": "px" });
        // A large number of another kind is only a large number.
        d["layer"]["toast"]["$value"] = json!(12000);
    });
    let said = app.run(&["diff"]).1;
    assert!(said.contains("fully round now") && said.contains("not fully round any more") && !said.contains("% larger"), "{said}");
    assert!(said.contains("layer.toast\n    all  400  12000  2900% higher\n"), "{said}");
}
