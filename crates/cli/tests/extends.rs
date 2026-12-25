//! Several projects that build on one design, with the real program.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use trueline_tokens::cascade::{Cascade, differs};

/// A folder with projects next to each other.
struct Work(PathBuf);

const SEMANTIC: &str = "design/tokens/semantic.json";
const DARK: &str = "design/tokens/modes/dark.json";
const MORE: &str = "design/tokens/modes/more-contrast.json";
const RESOLVER: &str = "design/tokens.resolver.json";
const SETTINGS: &str = "design/trueline.json";
const LOCK: &str = "design/lock.json";

impl Work {
    fn new(name: &str) -> Self {
        let work = Self(std::env::temp_dir().join(format!("trueline-extends-{name}-{}", std::process::id())));
        let _ = fs::remove_dir_all(&work.0);
        fs::create_dir_all(&work.0).unwrap();
        work
    }

    /// An app with Trueline and nothing in it, and a shared design made from it.
    fn shop(name: &str) -> Self {
        let work = Self::new(name);
        work.app("shop");
        work.ok("shop", &["share", "../brand"]);
        work
    }

    fn app(&self, name: &str) {
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/empty"), &self.0.join(name));
        self.ok(name, &["init"]);
    }

    fn run(&self, at: &str, args: &[&str]) -> (i32, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_trueline")).args(args).current_dir(self.0.join(at)).output().unwrap();
        (out.status.code().unwrap(), String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).to_string())
    }

    fn ok(&self, at: &str, args: &[&str]) -> String {
        let (code, said) = self.run(at, args);
        assert_eq!(code, 0, "{args:?}: {said}");
        said
    }

    /// The message of something that must not work, and that must not change anything either.
    fn fails(&self, at: &str, args: &[&str]) -> String {
        let before = self.files(at);
        let (code, said) = self.run(at, args);
        assert!(code != 0, "{args:?} worked: {said}");
        assert_eq!(self.files(at), before, "{args:?} changed something");
        said
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.0.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    fn json(&self, path: &str) -> Value {
        serde_json::from_str(&self.read(path)).unwrap()
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn edit(&self, path: &str, change: impl Fn(&mut Value)) {
        let mut doc = self.json(path);
        change(&mut doc);
        self.write(path, &doc.to_string());
    }

    fn there(&self, path: &str) -> bool {
        self.0.join(path).exists()
    }

    /// Every file below a folder with its text, without what git keeps.
    fn files(&self, at: &str) -> BTreeMap<String, String> {
        fn add(root: &Path, folder: &Path, out: &mut BTreeMap<String, String>) {
            for e in fs::read_dir(folder).unwrap().flatten().filter(|e| e.file_name() != ".git") {
                let path = e.path();
                if path.is_dir() {
                    add(root, &path, out);
                } else {
                    out.insert(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), fs::read_to_string(&path).unwrap_or_default());
                }
            }
        }
        let (root, mut out) = (self.0.join(at), BTreeMap::new());
        add(&root, &root, &mut out);
        out
    }

    fn names(&self, at: &str) -> Vec<String> {
        self.files(at).into_keys().collect()
    }

    fn git(&self, at: &str, args: &[&str]) -> String {
        let own = ["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"];
        let out = Command::new("git").args(own).args(args).current_dir(self.0.join(at)).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn commit(&self, at: &str, tag: &str) -> String {
        if !self.there(&format!("{at}/.git")) {
            self.git(at, &["init", "-q", "-b", "main"]);
        }
        self.git(at, &["add", "-A"]);
        self.git(at, &["commit", "-q", "-m", tag]);
        self.git(at, &["tag", tag]);
        self.git(at, &["rev-parse", "HEAD"])
    }

    /// The address of a repository in this folder.
    fn address(&self, at: &str, tag: &str) -> String {
        format!("file://{}#{tag}", self.0.join(at).canonicalize().unwrap().display())
    }

    /// The generated stylesheet of an app, which its settings give a place.
    fn css(&self, app: &str) -> String {
        let settings = self.json(&format!("{app}/{SETTINGS}"));
        self.read(&format!("{app}/{}", settings["targets"][0]["css"].as_str().unwrap()))
    }

    /// A line in the generated stylesheet of an app that sets a variable, by the block it is in.
    fn shows(&self, app: &str, name: &str) -> Vec<String> {
        let css = self.css(app);
        let line = |l: &&str| l.trim().starts_with(&format!("{name}:"));
        css.lines().filter(line).map(|l| l.trim().trim_start_matches(&format!("{name}: ")).trim_end_matches(';').to_string()).collect()
    }
}

impl Drop for Work {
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

fn gray(lightness: f64) -> Value {
    json!({ "colorSpace": "oklch", "components": [lightness, 0, 0] })
}

fn rem(n: f64) -> Value {
    json!({ "value": n, "unit": "rem" })
}

#[test]
fn an_app_with_the_same_design_has_nothing_of_its_own_left() {
    let work = Work::new("same");
    work.app("shop");
    let before = work.files("shop");
    let said = work.ok("shop", &["share", "../brand"]);
    assert_eq!(work.files("shop"), before, "the app that shares its design does not change");
    assert!(said.contains("Put ../brand in git") && said.contains("`trueline extend ../brand` in every project"), "{said}");
    assert!(said.contains("`trueline extend https://git.acme.com/brand.git#v1.0.0`"), "{said}");
    assert_eq!(work.json(&format!("brand/{SETTINGS}")), json!({ "name": "brand", "targets": [] }));
    assert!(work.fails("shop", &["share", "../brand"]).contains("../brand has a design already"));
    assert!(work.ok("brand", &["check"]).contains("0 blocking"));

    let checked = work.ok("shop", &["check"]);
    let dry = work.ok("shop", &["extend", "../brand", "--dry-run"]);
    assert_eq!(work.files("shop"), before);
    let said = work.ok("shop", &["extend", "../brand"]);
    for text in ["come from ../brand.\n", "Every value is the same as before, in all 16 combinations of modes.", "The words come from ../brand too"] {
        assert!(said.contains(text) && dry.contains(text), "{text} is not in {said}");
    }
    let after = work.files("shop");
    let own: Vec<&str> = after.keys().filter(|f| !before.contains_key(*f)).map(String::as_str).collect();
    let copied: Vec<String> = work.names("brand").iter().filter_map(|f| f.strip_prefix("design/")).filter(|f| !f.ends_with("trueline.json") && *f != "lock.json")
        .map(|f| format!("design/shared/brand/{f}")).collect();
    assert_eq!(own, copied);
    let gone: Vec<&str> = before.keys().filter(|f| !after.contains_key(*f)).map(String::as_str).collect();
    assert_eq!(gone, [
        "design/tokens/modes/compact.json", DARK, MORE, "design/tokens/modes/reduced-motion.json", "design/tokens/primitive.json", "design/voice.yaml",
    ]);
    let changed: Vec<&str> = before.iter().filter(|(f, text)| after.get(*f).is_some_and(|t| t != *text)).map(|(f, _)| f.as_str()).collect();
    assert_eq!(changed, [LOCK, RESOLVER, SEMANTIC, SETTINGS]);
    assert_eq!(work.json(&format!("shop/{SEMANTIC}")), json!({}));
    assert_eq!(work.json(&format!("shop/{RESOLVER}")), json!({
        "version": "2025-10-01",
        "sets": { "semantic": { "sources": [{ "$ref": "tokens/semantic.json" }] } },
        "resolutionOrder": [{ "$ref": "#/sets/semantic" }]
    }));
    assert_eq!(work.json(&format!("shop/{SETTINGS}"))["extends"], json!(["../brand"]));
    let lock = work.json(&format!("shop/{LOCK}"));
    assert_eq!(lock["shared"]["brand"]["source"], "../brand");
    assert!(lock["shared"]["brand"]["files"]["voice.yaml"].is_string() && lock.get("recipe").is_none(), "{lock}");

    assert_eq!(work.ok("shop", &["check"]), checked);
    assert_eq!(work.ok("shop", &["sync", "--check"]), "Everything is up to date.\n");
    assert_eq!(work.ok("shop", &["sync"]), "Everything is up to date.\n");
    assert_eq!(work.files("shop"), after);
}

#[test]
fn what_differs_stays_in_the_app_per_mode() {
    let work = Work::shop("differs");
    work.edit(&format!("shop/{SEMANTIC}"), |d| {
        d["radius"]["control"]["$value"] = json!("{radius.xl}");
        d["color"]["surface"]["page"]["$value"] = gray(0.99);
        d["custom"]["promo"] = json!({ "$type": "color", "$value": gray(0.4) });
        d["voice"]["$extensions"]["dev.trueline"]["tone"] = json!("Loud.");
    });
    work.edit(&format!("shop/{DARK}"), |d| {
        d["color"]["border"]["strong"] = json!({ "$type": "color", "$value": gray(0.61) });
        d["custom"]["promo"] = json!({ "$type": "color", "$value": gray(0.8) });
    });
    work.ok("shop", &["sync"]);
    work.commit("shop", "one");
    let css = work.css("shop");
    // The shared design goes its own way in the meantime.
    work.edit(&format!("brand/{MORE}"), |d| d["color"]["text"]["muted"] = json!({ "$type": "color", "$value": gray(0.1) }));
    work.edit("brand/design/tokens/modes/compact.json", |d| d["radius"]["card"] = json!({ "$type": "dimension", "$value": rem(0.25) }));
    work.edit(&format!("brand/{SEMANTIC}"), |d| {
        d["type"]["display"]["lg"]["$extensions"]["dev.trueline"]["fluid"]["min"] = rem(2.0);
        d["opacity"]["disabled"]["$extensions"]["dev.trueline"]["unit"] = json!("%");
    });

    let said = work.ok("shop", &["extend", "../brand"]);
    assert_eq!(work.css("shop"), css);
    assert_eq!(work.ok("shop", &["diff", "HEAD"]).lines().count(), 1);
    for text in [
        "radius.control: 0.875rem here, 0.5rem there\n    type.display.lg: Inter 4.5rem/1.05 700 spaced -0.09rem in both, with another `fluid`\n",
        "color.border.strong in dark: #838383 here,", "color.text.muted in more contrast:", "and 1 more\n", "opacity.disabled: 0.5 in both, with another `unit`\n",
        "1 token of this project stays, because it is not in ../brand: custom.promo\n",
    ] {
        assert!(said.contains(text), "{text} is not in {said}");
    }
    let own = work.json(&format!("shop/{SEMANTIC}"));
    assert_eq!(own["radius"]["control"]["$value"], "{radius.xl}", "written as it was");
    assert_eq!(own["opacity"]["disabled"]["$extensions"]["dev.trueline"], json!({ "unit": null, "css": "--opacity-disabled" }));
    assert_eq!(own["radius"].as_object().unwrap().keys().filter(|k| !k.starts_with('$')).collect::<Vec<_>>(), ["control"]);
    assert_eq!(own["voice"]["$extensions"]["dev.trueline"]["tone"], "Loud.");
    assert!(own.get("icon").is_none(), "{own}");
    let dark = work.json(&format!("shop/{DARK}"));
    assert_eq!(dark["color"]["border"], json!({ "strong": { "$type": "color", "$value": gray(0.61) } }));
    assert_eq!(dark["custom"]["promo"]["$value"], gray(0.8));
    assert!(!work.there("shop/design/tokens/primitive.json") && !work.there("shop/design/tokens/modes/reduced-motion.json"));
    let resolver = work.json(&format!("shop/{RESOLVER}"));
    assert_eq!(resolver["modifiers"].as_object().unwrap().keys().collect::<Vec<_>>(), ["theme", "contrast", "density"]);
    assert_eq!(resolver["modifiers"]["theme"], json!({ "contexts": { "dark": [{ "$ref": "tokens/modes/dark.json" }] } }));
    work.ok("shop", &["sync", "--check"]);
}

/// With some steps of each design, a button that follows the shared one gets a colour of the app under the pointer.
#[test]
fn a_range_of_colours_stays_whole() {
    let work = Work::shop("range");
    let (raw, css) = ("shop/design/tokens/primitive.json", "shop/design/trueline.css");
    let shared = work.read(css);
    work.edit(raw, |d| d["primitive"]["brand"]["700"]["$value"] = gray(0.5));
    let before = work.json(raw)["primitive"]["brand"].clone();
    let said = work.ok("shop", &["extend", "../brand"]);
    assert!(said.contains("  1 range of colours stays whole: primitive.brand. A token that follows the shared design has its colours from it. Take it out of \
design/tokens too, and it has those of ../brand.\n"), "{said}");
    let after = work.json(raw);
    let steps = |v: &Value| v.as_object().unwrap().iter().filter(|(k, _)| !k.starts_with('$')).map(|(k, v)| (k.clone(), v["$value"].clone())).collect::<Vec<_>>();
    assert_eq!(steps(&after["primitive"]["brand"]), steps(&before));
    assert_eq!(after["primitive"].as_object().unwrap().keys().filter(|k| !k.starts_with('$')).collect::<Vec<_>>(), ["brand"], "and no other range");
    // Without it everything has the colours of the shared design.
    work.write(raw, "{}");
    assert_ne!(work.read(css), shared);
    work.ok("shop", &["sync"]);
    assert_eq!(work.read(css), shared);
}

#[test]
fn nothing_goes_without_a_word() {
    let work = Work::shop("notes");
    work.edit(&format!("shop/{SEMANTIC}"), |d| {
        d["color"]["surface"]["page"]["$description"] = json!("Paper, as in our shops");
        d["radius"]["$description"] = json!("Round, like the logo");
        d["radius"]["card"]["$deprecated"] = json!("Use radius.control");
        d["color"]["action"]["primary"]["bg"]["$extensions"]["com.figma"] = json!({ "id": 7 });
        d["primitive"]["campaign"] = json!({ "500": { "$type": "color", "$value": gray(0.5) }, "600": { "$type": "color", "$value": gray(0.4) } });
        // This one has another value here, so it stays with its words.
        d["radius"]["control"] = json!({ "$type": "dimension", "$value": rem(0.125), "$description": "Sharp" });
    });
    work.ok("shop", &["sync"]);
    let some = "  3 notes beside tokens went, such as a `$description`: color.action.primary.bg, color.surface.page, radius.card. Put them in";
    let every = "  5 notes beside tokens went, such as a `$description`: color.action.primary.bg, color.surface.page, radius, radius.card and 1 more. Put";
    let raw = "  2 raw values went, because no token uses them: primitive.campaign.500, primitive.campaign.600. Put them in ../brand if they should stay.\n";
    for (args, notes) in [(&["extend", "../brand", "--replace", "--dry-run"][..], every), (&["extend", "../brand"], some)] {
        let said = work.ok("shop", args);
        assert!(said.contains(notes) && said.contains(raw), "{said}");
    }
    let radius = &work.json(&format!("shop/{SEMANTIC}"))["radius"];
    assert_eq!((&radius["$description"], &radius["control"]["$description"]), (&json!("Round, like the logo"), &json!("Sharp")));
}

#[test]
fn one_of_everything() {
    let work = Work::shop("single");
    work.edit(&format!("shop/{SEMANTIC}"), |d| {
        d["radius"]["card"] = json!({ "$type": "dimension", "$value": rem(2.0), "$description": "Round, like the logo" });
        d["primitive"]["campaign"] = json!({ "500": { "$type": "color", "$value": gray(0.5) } });
    });
    work.ok("shop", &["sync"]);
    let said = work.ok("shop", &["extend", "../brand", "--replace", "--dry-run"]);
    for text in [
        "  1 token gets another value: 1 in every mode. Once the files are written, `trueline diff HEAD` lists it.\n",
        "  1 note beside a token went, such as a `$description`: radius.card. Put it in ../brand if it should stay.\n",
        "  1 raw value went, because no token uses it: primitive.campaign.500. Put it in ../brand if it should stay.\n",
    ] {
        assert!(said.contains(text), "{text} is not in {said}");
    }
}

#[test]
fn a_change_in_the_shared_design_arrives_with_sync() {
    let work = Work::shop("arrives");
    work.edit(&format!("shop/{SEMANTIC}"), |d| d["radius"]["card"]["$value"] = rem(2.0));
    work.ok("shop", &["sync"]);
    work.ok("shop", &["extend", "../brand"]);
    work.edit(&format!("brand/{SEMANTIC}"), |d| {
        d["radius"]["card"]["$value"] = rem(3.0);
        d["radius"]["control"]["$value"] = rem(0.125);
        d["color"]["surface"]["page"]["$value"] = gray(0.97);
    });
    work.edit(&format!("brand/{DARK}"), |d| d["color"]["surface"]["page"]["$value"] = gray(0.11));
    let said = work.fails("shop", &["sync", "--check"]);
    assert!(said.contains("design/shared/brand is not the same as ../brand") && said.contains("Run `trueline sync`"), "{said}");
    let said = work.ok("shop", &["sync"]);
    assert!(said.contains("design/shared/brand is out of date, and is copied again from ../brand") && said.contains("/trueline.css is out of date"), "{said}");
    assert_eq!((work.shows("shop", "--radius-card"), work.shows("shop", "--radius-control")), (vec!["2rem".into()], vec!["0.125rem".into()]));
    // The page is what the brand says in both themes. An own value for light leaves dark alone.
    let page = || work.shows("shop", "--background");
    let shared = page();
    work.edit(&format!("shop/{SEMANTIC}"), |d| d["color"]["surface"]["page"] = json!({ "$type": "color", "$value": gray(0.95) }));
    work.ok("shop", &["sync"]);
    let own = page();
    assert!(own.contains(&"oklch(0.95 0 0)".to_string()) && !own.contains(&shared[0]), "{own:?}");
    assert!(own.contains(&"oklch(0.11 0 0)".to_string()), "{own:?}");
    work.ok("shop", &["sync", "--check"]);

    // A file that the shared design does not have any more goes from the copy too.
    work.edit(&format!("brand/{RESOLVER}"), |d| d["modifiers"]["motion"]["contexts"]["reduced"] = json!([]));
    fs::remove_file(work.0.join("brand/design/tokens/modes/reduced-motion.json")).unwrap();
    work.ok("shop", &["sync"]);
    assert!(!work.there("shop/design/shared/brand/tokens/modes/reduced-motion.json"));
    work.ok("shop", &["check"]);
}

#[test]
fn tokens_that_the_shared_design_drops() {
    let work = Work::shop("drops");
    work.edit(&format!("brand/{SEMANTIC}"), |d| {
        d["primitive"]["promo"] = json!({ "$type": "color", "$value": gray(0.5) });
        d["custom"] = json!({ "promo": { "$value": "{primitive.promo}" }, "sale": { "$value": "{primitive.promo}" } });
    });
    work.ok("shop", &["extend", "../brand"]);
    let drop = |name: &str| work.edit(&format!("brand/{SEMANTIC}"), |d| _ = d["custom"].as_object_mut().unwrap().shift_remove(name));
    drop("sale");
    let said = work.ok("shop", &["sync"]);
    assert!(said.ends_with("\n1 token is gone: custom.sale. `trueline diff HEAD` shows what changed, and `trueline check` finds code that still uses it.\n"), "{said}");
    assert_eq!(work.ok("shop", &["sync"]), "Everything is up to date.\n");
    // A value of the project refers to one that went.
    work.edit(&format!("shop/{SEMANTIC}"), |d| d["custom"] = json!({ "own": { "$value": "{primitive.promo}" } }));
    work.ok("shop", &["sync"]);
    drop("promo");
    work.edit(&format!("brand/{SEMANTIC}"), |d| _ = d["primitive"].as_object_mut().unwrap().shift_remove("promo"));
    // Nothing changes until that is repaired, so the project goes on with the design that it has.
    let said = work.fails("shop", &["sync"]);
    let help = "custom.own: points to primitive.promo, which does not exist\nThe shared design does not have it, or not any more. Change \
this value in design/tokens, and run `trueline sync` again";
    assert!(said.contains(help), "{said}");
    work.ok("shop", &["check"]);
    work.edit(&format!("shop/{SEMANTIC}"), |d| d["custom"]["own"] = json!({ "$type": "color", "$value": gray(0.5) }));
    work.ok("shop", &["sync"]);
    // Without the design itself nothing of it is left, also no empty folder.
    work.edit(&format!("shop/{SETTINGS}"), |d| _ = d.as_object_mut().unwrap().shift_remove("extends"));
    let said = work.ok("shop", &["sync"]);
    assert!(said.contains("design/shared/brand is removed") && said.contains(" tokens are gone: ") && said.contains(" more. `trueline diff HEAD`"), "{said}");
    assert!(!work.there("shop/design/shared"));
}

#[test]
fn a_computer_without_the_source_uses_the_copy() {
    let work = Work::shop("absent");
    work.ok("shop", &["extend", "../brand"]);
    fs::rename(work.0.join("brand"), work.0.join("elsewhere")).unwrap();
    let before = work.files("shop");
    let said = work.ok("shop", &["sync"]);
    assert!(said.contains("../brand is not on this computer, so its copy in design/shared/brand was used."), "{said}");
    let said = work.ok("shop", &["sync", "--check"]);
    assert!(said.contains("only its copy in design/shared/brand was checked") && said.contains("Everything is up to date."), "{said}");
    work.ok("shop", &["check"]);
    assert_eq!(work.files("shop"), before);

    fs::remove_dir_all(work.0.join("shop/design/shared")).unwrap();
    let said = work.fails("shop", &["sync"]);
    assert!(said.contains("../brand is not on this computer, and design/shared/brand is missing. Take the copy back from git"), "{said}");
    assert!(work.fails("shop", &["sync", "--check"]).contains("design/shared/brand is missing"));
    let said = work.fails("shop", &["check"]);
    assert!(said.contains("generated-stale") && said.contains("This copy from the shared design ../brand is missing"), "{said}");
    let said = work.fails("shop", &["diff"]);
    assert!(said.contains("the copy of ../brand in design/shared/brand is missing. `trueline sync` makes it again"), "{said}");
}

/// One thing to do, and nothing that is only wrong because of it. The names of the components are known all the same.
#[test]
fn a_design_that_cannot_be_read_is_one_finding() {
    let work = Work::shop("one-finding");
    work.ok("shop", &["add", "field", "input"]);
    work.write("shop/src/name.tsx", "import { Field, FieldLabel } from \"./components/ui/field\";\nimport { Input } from \"./components/ui/input\";\n\n\
export const Name = () => (\n  <Field>\n    <FieldLabel>Name</FieldLabel>\n    <Input />\n  </Field>\n);\n");
    let tokens = work.read("shop/design/tokens/semantic.json");
    work.write("shop/design/tokens/semantic.json", &tokens.replacen(": {", ": {{", 1));
    let said = work.fails("shop", &["check"]);
    assert!(said.contains("1 blocking: token-invalid 1\n"), "{said}");
    work.write("shop/design/tokens/semantic.json", &tokens);

    work.ok("shop", &["extend", "../brand"]);
    work.ok("shop", &["check"]);
    // As after a clone of a project that does not keep its copies in git.
    fs::rename(work.0.join("shop/design/shared"), work.0.join("elsewhere")).unwrap();
    let said = work.fails("shop", &["check"]);
    assert!(said.contains("1 blocking: generated-stale 1\n"), "{said}");
    assert!(said.contains("Theme contrast was not measured, because the copy of the shared design is missing. See generated-stale."), "{said}");
}

#[test]
fn a_copy_that_was_edited_is_found_and_put_back() {
    let work = Work::shop("edited");
    work.ok("shop", &["extend", "../brand"]);
    let copy = "shop/design/shared/brand/tokens/semantic.json";
    let (right, after) = (work.read(copy), work.files("shop"));
    work.edit(copy, |d| d["radius"]["card"]["$value"] = rem(9.0));
    let said = work.fails("shop", &["sync", "--check"]);
    assert!(said.contains("design/shared/brand/tokens/semantic.json was edited by hand"), "{said}");
    assert!(said.contains("Make the change in the shared design, or give this app its own value"), "{said}");
    let said = work.fails("shop", &["check"]);
    assert!(said.contains("generated-edited") && said.contains("is a copy from the shared design ../brand"), "{said}");
    let said = work.ok("shop", &["sync"]);
    assert!(said.contains("was edited by hand, and is copied again from ../brand"), "{said}");
    assert_eq!(work.read(copy), right);
    assert_eq!(work.files("shop"), after);
    // Without the source nobody can put it back.
    fs::rename(work.0.join("brand"), work.0.join("elsewhere")).unwrap();
    work.edit(copy, |d| d["radius"]["card"]["$value"] = rem(9.0));
    assert!(work.fails("shop", &["sync"]).contains("tokens/semantic.json was edited by hand. Take the copy back from git"));
}

#[test]
fn a_design_from_a_tag_in_git() {
    let work = Work::shop("git");
    let first = work.commit("brand", "v1");
    let (one, two) = (work.address("brand", "v1"), work.address("brand", "v2"));
    let css = work.css("shop");
    let said = work.ok("shop", &["extend", &one]);
    assert!(said.contains(&format!("This project builds on {one} now.")), "{said}");
    assert_eq!(work.css("shop"), css);
    let lock = || work.json(&format!("shop/{LOCK}"))["shared"]["brand"].clone();
    assert_eq!((&lock()["source"], &lock()["commit"]), (&json!(one), &json!(first)));

    work.edit(&format!("brand/{SEMANTIC}"), |d| d["radius"]["control"]["$value"] = rem(0.125));
    let second = work.commit("brand", "v2");
    // The settings still say v1, so nothing is asked and nothing changes.
    fs::rename(work.0.join("brand"), work.0.join("away")).unwrap();
    assert_eq!(work.ok("shop", &["sync"]), "Everything is up to date.\n");
    work.edit(&format!("shop/{SETTINGS}"), |d| d["extends"] = json!([two]));
    let said = work.fails("shop", &["sync", "--check"]);
    assert!(said.contains(&format!("design/shared/brand is a copy of {one}")), "{said}");
    assert!(work.fails("shop", &["check"]).contains("and this copy is of another one. Run `trueline sync`."));
    assert!(work.fails("shop", &["sync"]).contains(&format!("git cannot get {two}")));
    fs::rename(work.0.join("away"), work.0.join("brand")).unwrap();
    let said = work.ok("shop", &["sync"]);
    assert!(said.contains(&format!("design/shared/brand is a copy of {one}, and is copied again from {two}")), "{said}");
    assert_eq!((&lock()["commit"], work.shows("shop", "--radius-control")), (&json!(second), vec!["0.125rem".to_string()]));
    work.ok("shop", &["sync", "--check"]);

    // Someone moves the tag. Nobody notices until the copy has to be made again, and then it is said.
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["radius"]["control"]["$value"] = rem(0.75));
    work.git("brand", &["tag", "-d", "v2"]);
    let third = work.commit("brand", "v2");
    assert_eq!(work.ok("shop", &["sync"]), "Everything is up to date.\n");
    fs::remove_file(work.0.join("shop/design/shared/brand/tokens/primitive.json")).unwrap();
    let said = work.ok("shop", &["sync"]);
    assert!(said.contains("primitive.json is missing, and is copied again from"), "{said}");
    assert!(said.contains(&format!("Someone moved that tag. It was the commit {second}, and it is {third} now.")), "{said}");

    // Only a tag stays what it is.
    work.git("brand", &["branch", "next"]);
    for name in ["next", "main", "v3"] {
        work.edit(&format!("shop/{SETTINGS}"), |d| d["extends"] = json!([work.address("brand", name)]));
        let said = work.fails("shop", &["sync"]);
        assert!(said.contains(&format!("there is no tag called `{name}`")) && said.contains("Push the tag there first, or check its name."), "{said}");
        assert!(said.contains("A branch does not work here"), "{said}");
    }
    // A tag with a message is a tag too.
    work.git("brand", &["tag", "-a", "v4", "-m", "Four"]);
    work.edit(&format!("shop/{SETTINGS}"), |d| d["extends"] = json!([work.address("brand", "v4")]));
    work.ok("shop", &["sync"]);
    assert_eq!(lock()["commit"], third);
}

/// Every message here has to be enough for the next step.
#[test]
fn the_daily_work_of_a_team() {
    let work = Work::shop("team");
    work.commit("brand", "v1");
    let said = work.ok("shop", &["extend", &work.address("brand", "v1")]);
    let next = "After a change there, give it a new tag, write that tag in design/trueline.json here, and run `trueline sync`.";
    assert!(said.ends_with(&format!("{next}\n")), "{said}");
    work.commit("shop", "start");
    let corner = |file: &str, name: &str| work.edit(file, |d| d["radius"][name] = json!({ "$type": "dimension", "$value": rem(0.125) }));

    // Two people each give the app a value of its own.
    work.git("shop", &["checkout", "-q", "-b", "cards"]);
    corner(&format!("shop/{SEMANTIC}"), "card");
    work.ok("shop", &["sync"]);
    work.ok("shop", &["add", "button"]);
    work.commit("shop", "cards");
    work.git("shop", &["checkout", "-q", "main"]);
    // The first one forgets that the resolver file has to name a file for dark.
    work.write(&format!("shop/{DARK}"), &json!({ "color": { "surface": { "page": { "$type": "color", "$value": gray(0.3) } } } }).to_string());
    let own = r#""modifiers": { "theme": { "contexts": { "dark": [{ "$ref": "tokens/modes/dark.json" }] } } }"#;
    for args in [&["sync"][..], &["sync", "--check"]] {
        let said = work.ok("shop", args);
        let why = format!("{DARK} does nothing, because {RESOLVER} does not name it. Add this there: `{own}`\n");
        assert!(said.starts_with(&why), "{said}");
    }
    work.edit(&format!("shop/{RESOLVER}"), |d| d["modifiers"] = serde_json::from_str::<Value>(&format!("{{ {own} }}")).unwrap()["modifiers"].clone());
    let said = work.ok("shop", &["sync"]);
    assert!(!said.contains("does nothing") && work.shows("shop", "--background").contains(&"oklch(0.3 0 0)".to_string()), "{said}");
    work.ok("shop", &["add", "badge"]);
    work.commit("shop", "dark");

    // Both changed the generated files and the lock file.
    let merge = Command::new("git").args(["merge", "-q", "cards"]).current_dir(work.0.join("shop")).output().unwrap();
    assert!(!merge.status.success() && work.read(&format!("shop/{LOCK}")).contains("<<<<<<< "));
    let help = "git left a conflict in design/lock.json. Keep either side, such as with `git checkout --theirs design/lock.json`, and run \
`trueline sync`. When a branch added components, run `trueline add` with their names too";
    for args in [&["sync"][..], &["sync", "--check"], &["check"], &["diff"]] {
        assert!(work.fails("shop", args).contains(help), "{args:?}");
    }
    work.git("shop", &["checkout", "--theirs", LOCK]);
    work.ok("shop", &["sync"]);
    work.ok("shop", &["add", "badge", "button"]);
    let added = work.json(&format!("shop/{LOCK}"))["components"].as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(added, ["badge", "button"]);
    assert_eq!(work.ok("shop", &["sync", "--check"]), "Everything is up to date.\n");
    assert!(work.files("shop").iter().all(|(file, text)| !text.contains("<<<<<<< ") || panic!("{file}")));
    assert!(work.shows("shop", "--background").contains(&"oklch(0.3 0 0)".to_string()));
    assert_eq!(work.shows("shop", "--radius-card"), ["0.125rem"]);
    work.ok("shop", &["check"]);
}

/// A script stands in for ssh. It runs what git asks for on this computer.
#[cfg(unix)]
#[test]
fn a_design_over_ssh() {
    let work = Work::shop("ssh");
    work.commit("brand", "v1");
    work.git("", &["clone", "-q", "--bare", "brand", "brand.git"]);
    let folder = work.0.canonicalize().unwrap().display().to_string();
    work.write("ssh.sh", &format!("echo \"$*\" >> '{folder}/asked'\nfor last; do :; done\ncd '{folder}' && exec sh -c \"$last\"\n"));
    for (app, address, asked) in [
        ("one", "git@localhost:brand.git#v1".to_string(), "git@localhost git-upload-pack 'brand.git'".to_string()),
        ("two", format!("ssh://git@localhost:2222{folder}/brand.git#v1"), format!("-p 2222 git@localhost git-upload-pack '{folder}/brand.git'")),
    ] {
        fs::create_dir(work.0.join(app)).unwrap();
        let mut run = Command::new(env!("CARGO_BIN_EXE_trueline"));
        run.args(["extend", &address, "--to", "css", "--folder", "styles"]).current_dir(work.0.join(app));
        let out = run.env("GIT_SSH_COMMAND", format!("sh '{folder}/ssh.sh'")).env("GIT_SSH_VARIANT", "ssh").output().unwrap();
        let said = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).to_string();
        assert!(said.contains(&format!("This project follows {address} now")), "{said}");
        assert!(work.read("asked").trim().ends_with(&asked), "{}", work.read("asked"));
        work.ok(app, &["sync", "--check"]);
    }
}

#[test]
fn a_design_from_an_npm_package() {
    let work = Work::shop("npm");
    // The app is in a folder of a larger repository, which has the packages.
    fs::create_dir_all(work.0.join("mono/apps")).unwrap();
    fs::rename(work.0.join("shop"), work.0.join("mono/apps/shop")).unwrap();
    let package = "mono/node_modules/@acme/design";
    let install = |version: &str| {
        let _ = fs::remove_dir_all(work.0.join(package));
        copy(&work.0.join("brand"), &work.0.join(package));
        work.write(&format!("{package}/package.json"), &json!({ "name": "@acme/design", "version": version }).to_string());
    };
    let shop = "mono/apps/shop";
    let said = work.fails(shop, &["extend", "@acme/design"]);
    assert!(said.contains("@acme/design is not installed here") && said.contains("Install it with the package manager"), "{said}");
    install("1.0.0");
    work.ok(shop, &["extend", "@acme/design"]);
    let lock = || work.json(&format!("{shop}/{LOCK}"))["shared"]["acme-design"].clone();
    assert_eq!((&lock()["source"], &lock()["version"]), (&json!("@acme/design"), &json!("1.0.0")));
    assert!(work.there(&format!("{shop}/design/shared/acme-design/tokens/semantic.json")));
    // A package can have more in it than a design, so a new version is not always another design.
    install("1.0.1");
    assert_eq!(work.ok(shop, &["sync", "--check"]), "Everything is up to date.\n");
    assert_eq!(work.ok(shop, &["sync"]), "Everything is up to date.\n");
    assert_eq!(lock()["version"], "1.0.1");
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["radius"]["control"]["$value"] = rem(0.125));
    install("1.1.0");
    assert!(work.fails(shop, &["sync", "--check"]).contains("design/shared/acme-design is not the same as @acme/design"));
    work.ok(shop, &["sync"]);
    assert_eq!((&lock()["version"], work.shows(shop, "--radius-control")), (&json!("1.1.0"), vec!["0.125rem".to_string()]));
    fs::remove_dir_all(work.0.join("mono/node_modules")).unwrap();
    assert!(work.ok(shop, &["sync"]).contains("@acme/design is not installed here"));
    work.ok(shop, &["check"]);
}

#[test]
fn a_design_that_builds_on_another_one() {
    let work = Work::shop("chain");
    // `event` is a brand of its own on top of `brand`, and the shop follows only `event`.
    work.ok("shop", &["extend", "../brand"]);
    work.ok("shop", &["share", "../designs/event"]);
    let settings = work.json(&format!("designs/event/{SETTINGS}"));
    assert_eq!(settings, json!({ "name": "event", "extends": ["../../brand"], "targets": [] }));
    work.ok("designs/event", &["sync", "--check"]);
    work.edit(&format!("designs/event/{SEMANTIC}"), |d| d["radius"] = json!({ "control": { "$type": "dimension", "$value": rem(0.125) } }));
    work.ok("designs/event", &["check"]);
    work.app("other");
    work.ok("other", &["extend", "../designs/event", "--replace"]);
    let copied = work.names("other/design/shared");
    assert!(copied.contains(&"event/shared/brand/tokens/semantic.json".to_string()) && copied.iter().all(|f| f.starts_with("event/")), "{copied:?}");
    assert_eq!(work.shows("other", "--radius-control"), ["0.125rem"]);
    // A change at the start of the chain has to go through the design in between.
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["radius"]["card"]["$value"] = rem(0.25));
    assert_eq!(work.ok("other", &["sync"]), "Everything is up to date.\n");
    work.ok("designs/event", &["sync"]);
    work.ok("other", &["sync"]);
    assert_eq!(work.shows("other", "--radius-card"), ["0.25rem"]);
    work.ok("other", &["check"]);
    // Someone names another design in between, and forgets `sync` there.
    fs::rename(work.0.join("brand"), work.0.join("brand-2")).unwrap();
    work.edit(&format!("designs/event/{SETTINGS}"), |d| d["extends"] = json!(["../../brand-2"]));
    work.edit(&format!("designs/event/{LOCK}"), |d| {
        let copy = d["shared"]["brand"].clone();
        d["shared"] = json!({ "brand-2": copy });
    });
    fs::rename(work.0.join("designs/event/design/shared/brand"), work.0.join("designs/event/design/shared/brand-2")).unwrap();
    let help = "the copy of ../../brand-2 in design/shared/brand-2 is not the one that its settings name. Run `trueline sync` in that design first";
    assert!(work.fails("other", &["sync"]).contains(&format!("the shared design ../designs/event cannot be used, because {help}")));
    assert!(work.fails("designs/event", &["share", "../party"]).contains(help));
    work.ok("designs/event", &["sync"]);
    work.ok("other", &["sync"]);
}

#[test]
fn two_designs_at_once() {
    let work = Work::shop("two");
    let small = |name: &str, value: f64| {
        work.write(&format!("{name}/{SETTINGS}"), &json!({ "name": name, "targets": [] }).to_string());
        work.write(&format!("{name}/{RESOLVER}"), &json!({
            "version": "2025-10-01",
            "sets": { "season": { "sources": [{ "$ref": "season.json" }] } },
            "resolutionOrder": [{ "$ref": "#/sets/season" }]
        }).to_string());
        work.write(&format!("{name}/design/season.json"), &json!({
            "radius": { "$type": "dimension", "card": { "$value": rem(value) }, name: { "$value": rem(value) } }
        }).to_string());
    };
    small("summer", 1.5);
    small("winter", 0.0);
    work.ok("shop", &["extend", "../brand"]);
    let css = work.css("shop");
    let said = work.ok("shop", &["extend", "../summer"]);
    assert!(said.contains("radius.card: 0.875rem here, 1.5rem there"), "{said}");
    assert!(said.contains("1 token comes from ../summer. One of them is new here."), "{said}");
    assert_eq!(work.shows("shop", "--radius-card"), ["var(--radius-xl)"]);
    assert_eq!(work.css("shop").lines().filter(|l| !css.contains(*l)).collect::<Vec<_>>(), ["  --radius-summer: 1.5rem;"]);
    // Without a value of its own the app follows the last one that has it.
    work.write(&format!("shop/{SEMANTIC}"), "{}");
    let card = |extends: Value| {
        work.edit(&format!("shop/{SETTINGS}"), |d| d["extends"] = extends.clone());
        (work.ok("shop", &["sync"]), work.shows("shop", "--radius-card").remove(0))
    };
    assert_eq!(card(json!(["../brand", "../summer", "../winter"])).1, "0rem");
    assert_eq!(card(json!(["../brand", "../winter", "../summer"])).1, "1.5rem");
    // A design that is gone from the settings goes from the project, except for what someone changed.
    work.edit("shop/design/shared/winter/season.json", |d| d["mine"] = json!({}));
    let (said, value) = card(json!(["../brand", "../summer"]));
    assert!(said.contains("design/shared/winter is removed, because no design in `extends` has that name"), "{said}");
    assert!(said.contains("design/shared/winter/season.json was edited by hand, so it stays. Remove it when you do not need it."), "{said}");
    assert_eq!((value.as_str(), work.names("shop/design/shared/winter")), ("1.5rem", vec!["season.json".to_string()]));
    let (_, value) = card(json!(["../brand"]));
    assert_eq!((value.as_str(), work.there("shop/design/shared/summer")), ("var(--radius-xl)", false));
    assert_eq!(work.json(&format!("shop/{LOCK}"))["shared"].as_object().unwrap().len(), 1);
    work.ok("shop", &["sync", "--check"]);
}

#[test]
fn replace_takes_the_shared_values() {
    let work = Work::shop("replace");
    work.edit(&format!("brand/{SEMANTIC}"), |d| {
        d["color"]["surface"]["page"]["$value"] = gray(0.97);
        d["radius"]["control"]["$value"] = rem(0.125);
        d["color"]["action"]["primary"]["bg"]["$extensions"]["dev.trueline"]["css"] = json!("--brand");
    });
    work.edit(&format!("brand/{DARK}"), |d| d["color"]["surface"]["page"]["$value"] = gray(0.11));
    work.edit(&format!("shop/{SEMANTIC}"), |d| {
        d["radius"]["card"]["$value"] = rem(2.0);
        d["custom"]["promo"] = json!({ "$type": "color", "$value": "{primitive.mine.500}" });
    });
    work.edit("shop/design/tokens/primitive.json", |d| {
        d["primitive"]["mine"] = json!({ "$type": "color", "500": { "$value": gray(0.5) }, "900": { "$value": gray(0.2) } });
    });
    work.edit(&format!("shop/{DARK}"), |d| d["custom"]["promo"] = json!({ "$type": "color", "$value": gray(0.8) }));
    work.ok("shop", &["sync"]);
    work.commit("shop", "one");
    let said = work.ok("shop", &["extend", "../brand", "--replace"]);
    for text in [
        "5 tokens get another value: 3 in light, 2 in every mode, 2 in dark. Once the files are written, `trueline diff HEAD` lists them.",
        "2 tokens of this project stay, because they are not in ../brand: custom.promo, primitive.mine.500\n",
        "1 other name in CSS, so change it in the code too:\n", "`--primary` is `--brand` now",
    ] {
        assert!(said.contains(text), "{text} is not in {said}");
    }
    assert_eq!((work.shows("shop", "--radius-card"), work.shows("shop", "--radius-control")), (vec!["var(--radius-xl)".into()], vec!["0.125rem".into()]));
    assert!(work.shows("shop", "--background").contains(&"oklch(0.11 0 0)".to_string()));
    assert_eq!(work.json(&format!("shop/{SEMANTIC}")), json!({ "custom": { "promo": { "$type": "color", "$value": "{primitive.mine.500}" } } }));
    let raw = work.json("shop/design/tokens/primitive.json");
    assert_eq!(raw["primitive"]["mine"], json!({ "$type": "color", "500": { "$value": gray(0.5) } }), "only what something uses");
    assert!(raw["primitive"].get("blue").is_none(), "{raw}");
    assert_eq!(work.json(&format!("shop/{DARK}")), json!({ "custom": { "promo": { "$type": "color", "$value": gray(0.8) } } }));
    let said = work.run("shop", &["diff", "HEAD"]).1;
    assert!(said.contains("radius.card") && said.contains("color.surface.page") && !said.contains("custom.promo"), "{said}");
    work.ok("shop", &["sync", "--check"]);
}

#[test]
fn a_java_project_follows_a_shared_design() {
    let work = Work::shop("java");
    work.write("desk/pom.xml", "<project/>");
    work.write("desk/src/main/java/App.java", "class App {}");
    let folder = "src/main/java";
    let said = work.fails("desk", &["extend", "../brand"]);
    assert!(said.contains("run `trueline init` first") && said.contains("`trueline extend ../brand --to javafx --folder"), "{said}");
    assert!(work.fails("desk", &["extend", "../brand", "--to", "javafy", "--folder", folder]).contains("Did you mean `javafx`?"));
    assert!(work.fails("desk", &["extend", "../brand", "--to", "react-tailwind", "--folder", folder]).contains("starts with `trueline init`"));
    assert!(work.fails("desk", &["extend", "../brand", "--to", "javafx", "--folder", "../out"]).contains("has to be a path inside the project"));
    let to = ["extend", "../brand", "--to", "javafx", "--folder", folder];
    let before = work.files("desk");
    let dry = work.ok("desk", &[&to[..], &["--dry-run"]].concat());
    assert!(dry.contains("Nothing was written") && dry.contains(&format!("{folder}/")), "{dry}");
    assert_eq!(work.files("desk"), before);
    work.ok("desk", &to);
    let made = work.names(&format!("desk/{folder}"));
    assert_eq!(made, ["App.java", "trueline/Trueline.java", "trueline/trueline.css"]);
    assert!(!work.there("desk/AGENTS.md") && !work.there("desk/DESIGN.md"), "the guide is for apps with classes");
    let said = work.ok("desk", &["check"]);
    assert!(said.contains("0 blocking") && !said.contains("Tailwind"), "{said}");
    work.ok("desk", &["sync", "--check"]);
    assert!(work.fails("desk", &to).contains("this folder has a design already"));

    let old = work.files(&format!("desk/{folder}"));
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["color"]["surface"]["page"]["$value"] = gray(0.97));
    work.ok("desk", &["sync"]);
    assert_ne!(work.files(&format!("desk/{folder}")), old);
    // Its own value goes where every project has its own values.
    work.write(&format!("desk/{SEMANTIC}"), &json!({ "color": { "surface": { "page": { "$type": "color", "$value": gray(1.0) } } } }).to_string());
    work.ok("desk", &["sync"]);
    assert_eq!(work.files(&format!("desk/{folder}")), old);
    let said = work.fails("desk", &["add", "button"]);
    assert!(said.contains("which components need"), "{said}");
    assert!(work.fails("desk", &["new", "gauge"]).contains("which components need"));
    // A file of the project is never replaced.
    work.write(&format!("board/{folder}/{}", made[1]), "mine");
    assert!(work.fails("board", &to).contains("exists already, and Trueline writes a file with that name"));
}

#[test]
fn high_contrast_wins_from_an_own_dark_theme() {
    let work = Work::shop("order");
    // The shared design has no dark theme. The app keeps its own, below high contrast as it was.
    let resolver = format!("brand/{RESOLVER}");
    work.edit(&resolver, |d| {
        d["modifiers"].as_object_mut().unwrap().shift_remove("theme");
        d["resolutionOrder"].as_array_mut().unwrap().retain(|r| r["$ref"] != "#/modifiers/theme");
    });
    let shown = || Cascade::read(&[&work.css("shop")]);
    let before = shown();
    let said = work.ok("shop", &["extend", "../brand"]);
    assert!(said.contains(" values for dark stay as they are, because ../brand does not have dark."), "{said}");
    assert!(said.contains("Every value is the same as before, in all 16 combinations of modes."), "{said}");
    let resolver = work.json(&format!("shop/{RESOLVER}"));
    let order: Vec<&str> = resolver["resolutionOrder"].as_array().unwrap().iter().filter_map(|r| r["$ref"].as_str()).collect();
    assert_eq!(order, ["#/sets/semantic", "#/modifiers/theme", "#/modifiers/contrast"]);
    assert_eq!(resolver["modifiers"].as_object().unwrap().keys().collect::<Vec<_>>(), ["theme"]);
    // With high contrast and a dark theme at once, too.
    let now = shown();
    assert_eq!(before.rules.keys().filter_map(|name| differs(&before, &now, name)).collect::<Vec<_>>(), [""; 0]);
}

#[test]
fn a_mode_with_one_value_there_can_have_two_here() {
    let work = Work::shop("two-values");
    // The app has a light and a dark page. The shared design has one page for more contrast, and one for small screens.
    let page = |v: Value| json!({ "$type": "color", "$value": v });
    let compact = format!("brand/{RESOLVER}");
    work.edit(&format!("brand/{MORE}"), |d| d["color"]["surface"]["page"] = page(gray(0.5)));
    work.edit(&compact, |d| d["modifiers"]["density"]["contexts"]["compact"].as_array_mut().unwrap().push(json!({ "$ref": "tokens/small.json" })));
    work.write("brand/design/tokens/small.json", &json!({ "color": { "surface": { "page": page(gray(0.4)) } } }).to_string());
    let shown = || Cascade::read(&[&work.css("shop")]);
    let before = shown();
    let said = work.ok("shop", &["extend", "../brand"]);
    assert!(said.contains("    color.surface.page in more contrast: #ffffff here, #636363 there\n"), "{said}");
    assert!(said.contains("Every value is the same as before, in all 16 combinations of modes.") && !said.contains("primitive.own"), "{said}");
    let now = shown();
    assert_eq!(before.rules.keys().filter_map(|name| differs(&before, &now, name)).collect::<Vec<_>>(), [""; 0]);
    // One place in the app for each of the two.
    let value = |file: &str, group: &str| work.json(&format!("shop/{file}")).pointer(&format!("/{group}/color/surface/page/$value")).cloned();
    assert_eq!(value(SEMANTIC, "primitive/own").unwrap(), "{primitive.neutral.0}");
    assert_eq!(value(DARK, "primitive/own").unwrap(), "{primitive.neutral.950}");
    assert_eq!(work.json(&format!("shop/{MORE}"))["color"]["surface"]["page"]["$value"], "{primitive.own.color.surface.page}");
    work.ok("shop", &["sync", "--check"]);
    work.ok("shop", &["check"]);
}

/// Tailwind gives a name in `@theme` its value once, on the page. A light part of a dark page keeps the dark one.
#[test]
fn a_part_of_a_page_with_another_theme_stays_the_same() {
    let work = Work::shop("parts");
    let color = |v: Value, place: &str| json!({ "$type": "color", "$value": v, "$extensions": { "dev.trueline": { "tailwind": place } } });
    let text = |file: &str, v: Value| work.edit(file, |d| d["color"]["text"]["default"] = json!({ "$type": "color", "$value": v }));
    let no_text = |file: &str| work.edit(file, |d| _ = d["color"]["text"].as_object_mut().unwrap().shift_remove("default"));
    work.edit(&format!("shop/{SEMANTIC}"), |d| d["custom"] = json!({ "ink": color(gray(0.2), "none"), "color-ink": color(json!("{custom.ink}"), "inline") }));
    work.edit(&format!("shop/{DARK}"), |d| d["custom"] = json!({ "ink": color(gray(0.9), "none") }));
    text(&format!("shop/{SEMANTIC}"), json!("{custom.ink}"));
    no_text(&format!("shop/{DARK}"));
    work.ok("shop", &["sync"]);
    // There the text reads the one that would stand in `@theme` here.
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["custom"] = json!({ "color-ink": { "$type": "color", "$value": gray(0.3) } }));
    text(&format!("brand/{SEMANTIC}"), json!("{custom.color-ink}"));
    no_text(&format!("brand/{DARK}"));
    // And here the dark file says once more what a name reads, so that it counts in a dark part too.
    let quiet = |v: Value| color(v, "none");
    for (file, raw, repeats) in [(format!("shop/{SEMANTIC}"), 0.4, true), (format!("shop/{DARK}"), 0.6, true), (format!("brand/{SEMANTIC}"), 0.4, true), (format!("brand/{DARK}"), 0.6, false)] {
        work.edit(&file, |d| {
            d["custom"]["hush"] = json!({ "$type": "color", "$value": gray(raw) });
            if repeats {
                d["custom"]["quiet"] = quiet(json!("{custom.hush}"));
            }
        });
    }
    work.ok("shop", &["sync"]);
    let shown = || Cascade::read(&[&work.css("shop")]);
    let before = shown();
    work.ok("shop", &["extend", "../brand"]);
    let now = shown();
    assert_eq!(before.rules.keys().filter_map(|name| differs(&before, &now, name)).collect::<Vec<_>>(), [""; 0]);
}

#[test]
fn an_app_without_a_dark_theme_does_not_get_one() {
    let work = Work::shop("light");
    work.edit(&format!("shop/{RESOLVER}"), |d| {
        d["modifiers"].as_object_mut().unwrap().shift_remove("theme");
        d["resolutionOrder"].as_array_mut().unwrap().retain(|r| r["$ref"] != "#/modifiers/theme");
    });
    fs::remove_file(work.0.join("shop").join(DARK)).unwrap();
    work.ok("shop", &["sync"]);
    copy(&work.0.join("shop"), &work.0.join("taker"));
    let said = work.ok("shop", &["extend", "../brand"]);
    assert!(said.contains("../brand also has dark, which this project did not have.") && said.contains("in design/tokens/modes/dark.json keep the look"), "{said}");
    // `dark:` in a class still follows the setting of the computer.
    let selectors = work.json(&format!("shop/{RESOLVER}"))["modifiers"]["theme"]["$extensions"]["dev.trueline"]["selectors"].clone();
    assert_eq!(selectors, json!({ "dark": "@media (prefers-color-scheme: dark)" }));
    assert!(!work.css("shop").contains("@custom-variant dark"));
    let page = work.shows("shop", "--background");
    assert!(page.iter().all(|v| *v == page[0]), "{page:?}");
    // The advice to follow the shared design there.
    work.write(&format!("shop/{DARK}"), "{}");
    work.ok("shop", &["sync"]);
    let page = work.shows("shop", "--background");
    assert!(page.iter().any(|v| *v != page[0]), "{page:?}");
    // With --replace it gets one, and it is on where the shared design says, and not for everyone with a dark computer.
    work.commit("taker", "one");
    let said = work.ok("taker", &["extend", "../brand", "--replace"]);
    assert!(said.contains("../brand also has dark, which this project did not have. `.dark` switches it on, and `dark:` in the code follows that now."), "{said}");
    assert!(said.contains("No value changes.") && !work.css("taker").contains("prefers-color-scheme"), "{said}");
    let report: Value = serde_json::from_str(&work.run("taker", &["diff", "HEAD", "--json"]).1).unwrap();
    assert_eq!((&report["new_modes"], &report["changed"]), (&json!(["light theme", "dark theme"]), &json!([])));
}

#[test]
fn what_switches_a_mode_on_stays_the_same() {
    let work = Work::shop("selector");
    work.edit(&format!("shop/{RESOLVER}"), |d| {
        d["modifiers"]["theme"]["$extensions"]["dev.trueline"]["selectors"] = json!({ "dark": "[data-look=\"night\"]" });
    });
    work.ok("shop", &["sync"]);
    let css = work.css("shop");
    work.ok("shop", &["extend", "../brand"]);
    assert_eq!(work.css("shop"), css);
    let theme = work.json(&format!("shop/{RESOLVER}"))["modifiers"]["theme"].clone();
    assert_eq!(theme, json!({ "contexts": {}, "$extensions": { "dev.trueline": { "selectors": { "dark": "[data-look=\"night\"]" } } } }));
}

#[test]
fn a_shared_name_that_tailwind_has_too_does_not_change_the_app() {
    let work = Work::shop("tailwind");
    work.write("shop/node_modules/tailwindcss/theme.css", "@theme default { --radius-2xl: 1rem; --text-xs: 0.75rem; --text-xs--line-height: calc(1 / 0.75); }");
    work.write("shop/src/card.tsx", "export const Card = () => <p className=\"rounded-2xl rounded-badge max-w-prose\">Hello</p>;\n");
    work.edit(&format!("brand/{SEMANTIC}"), |d| {
        d["radius"]["2xl"] = json!({ "$value": rem(1.25) });
        d["radius"]["badge"] = json!({ "$value": rem(1.25) });
        d["text"] = json!({ "xs": { "$type": "typography", "$value": {
            "fontFamily": "{font.family.sans}", "fontSize": rem(0.7), "fontWeight": 400, "lineHeight": 1.5, "letterSpacing": rem(0.0)
        } } });
    });
    let said = work.fails("shop", &["extend", "../brand"]);
    assert!(said.contains("names in the stylesheet of this app would get the value of ../brand") && said.contains("--text-xs is 0.75rem"), "{said}");
    // What it says to do works.
    assert!(said.contains("To keep them, add their names to `keep`, under `targets` in design/trueline.json"), "{said}");
    let kept = Work::new("tailwind-kept");
    copy(&work.0, &kept.0);
    let names: Vec<&str> = said.lines().filter_map(|l| l.trim().strip_prefix("--")).map(|l| l.split(' ').next().unwrap()).collect();
    assert_eq!(names, ["text-xs", "text-xs--font-family", "text-xs--font-weight", "text-xs--letter-spacing", "text-xs--line-height"]);
    kept.edit(&format!("shop/{SETTINGS}"), |d| d["targets"][0]["keep"] = names.iter().map(|n| format!("--{n}")).collect());
    kept.ok("shop", &["extend", "../brand"]);
    assert_eq!(kept.shows("shop", "--text-xs"), [""; 0]);
    let said = kept.ok("shop", &["check"]);
    assert!(!said.contains("token-override") && !kept.css("shop").contains("text-xs"), "{said}");
    work.edit(&format!("brand/{SEMANTIC}"), |d| _ = d.as_object_mut().unwrap().shift_remove("text"));
    let said = work.ok("shop", &["extend", "../brand"]);
    assert!(said.contains("1 token is new in this project, to keep what the app has from Tailwind") && said.contains("radius.2xl: 1rem here, 1.25rem there"), "{said}");
    assert!(said.contains("These did nothing in the code until now, and ../brand gives them a meaning. Look at them:\n    rounded-badge in src/card.tsx"), "{said}");
    assert_eq!((work.shows("shop", "--radius-2xl"), work.shows("shop", "--radius-badge")), (vec!["1rem".into()], vec!["1.25rem".into()]));
}

/// There a class can have the value of Tailwind itself, while the variable with that name does not exist.
#[test]
fn classes_of_tailwind_3_keep_their_values() {
    let work = Work::new("three");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tailwind3"), &work.0.join("old"));
    work.ok("old", &["init"]);
    work.ok("old", &["share", "../brand"]);
    work.edit(&format!("brand/{SEMANTIC}"), |d| {
        d["radius"]["3xl"] = json!({ "$value": rem(1.0) });
        d["radius"]["badge"] = json!({ "$value": rem(0.25) });
    });
    work.write("old/src/card.tsx", "export const Card = () => <p className=\"rounded-3xl rounded-badge\" />;\n");
    let said = work.ok("old", &["extend", "../brand"]);
    assert!(said.contains("1 token is new in this project, to keep what the app has from Tailwind or its own stylesheet:\n    radius.3xl: 1.5rem here, 1rem there"), "{said}");
    assert!(said.contains("and ../brand gives them a meaning. Look at them:\n    rounded-badge in src/card.tsx\n"), "{said}");
    assert!(!said.contains("Only the tokens were compared"), "{said}");
    assert!(work.read("old/src/index.css").contains("--radius-3xl: 1.5rem;"));
    let preset = work.read("old/trueline.preset.cjs");
    assert!(preset.contains("badge: \"var(--radius-badge)\"") && !preset.contains("3xl"), "Tailwind has that value itself: {preset}");
    work.ok("old", &["sync", "--check"]);
}

#[test]
fn something_odd_in_a_token_stops_nothing() {
    let work = Work::shop("odd");
    let page = json!({ "$type": "color", "$value": gray(0.7), "$extensions": { "dev.trueline": [] } });
    work.edit(&format!("shop/{SEMANTIC}"), |d| d["color"]["surface"]["page"] = page.clone());
    work.ok("shop", &["sync"]);
    let said = work.ok("shop", &["extend", "../brand"]);
    assert!(said.contains("1 value of this project stays, because ../brand has something else:\n    color.surface.page: "), "{said}");
    assert_eq!(work.json(&format!("shop/{SEMANTIC}"))["color"]["surface"], json!({ "page": page }));
}

#[test]
fn reasons_not_to_start() {
    let work = Work::shop("refuse");
    let says = |args: &[&str], text: &str| {
        let said = work.fails("shop", args);
        assert!(said.contains(text), "{text} is not in {said}");
    };
    says(&["extend", "../gone"], "../gone is not on this computer. In the project whose design it should have, `trueline share ../gone` makes one");
    says(&["extend", "../shop"], "it is this project itself, or builds on it");
    says(&["extend", "brand"], "brand is not installed here");
    says(&["extend", "../brand", "--to", "javafx", "--folder", "x"], "this folder has a design already");
    says(&["extend", "../brand", "--to", "javafx"], "--folder");
    // Tokens that another project can use too.
    let resolver = work.read(&format!("shop/{RESOLVER}"));
    copy(&work.0.join("shop/design/tokens"), &work.0.join("all"));
    work.write(&format!("shop/{RESOLVER}"), &resolver.replace("tokens/semantic.json", "../../all/semantic.json"));
    work.ok("shop", &["sync"]);
    says(&["extend", "../brand"], "names ../../all/semantic.json. That is not in the design folder, so another project can use it too");
    says(&["share", "../more"], "`../../all/semantic.json` leads out of the design folder");
    work.write(&format!("shop/{RESOLVER}"), &resolver);
    work.ok("shop", &["sync"]);
    // Another usual mode, so no value can be compared with its own.
    let default = |theme: &str| work.edit(&format!("brand/{RESOLVER}"), |d| d["modifiers"]["theme"]["default"] = json!(theme));
    default("dark");
    says(&["extend", "../brand"], "the usual theme is light here and dark in the shared design");
    let before = work.files("shop");
    work.ok("shop", &["extend", "../brand", "--replace"]);
    assert_eq!(work.shows("shop", "--background")[0], "oklch(1 0 0)", "light stays the usual theme");
    before.iter().for_each(|(path, text)| work.write(&format!("shop/{path}"), text));
    fs::remove_dir_all(work.0.join("shop/design/shared")).unwrap();
    default("light");
    // Dark comes last there, so it wins from more contrast.
    let turn = || work.edit(&format!("brand/{RESOLVER}"), |d| d["resolutionOrder"].as_array_mut().unwrap()[2..].reverse());
    turn();
    let wins = "another mode wins in the shared design. Nothing was written\n    color.border.control in dark with more contrast: #fafafa now, #a1a1a1 there\n";
    says(&["extend", "../brand"], wins);
    says(&["extend", "../brand"], "Give the modes the same order in `resolutionOrder` in design/tokens.resolver.json here and there.");
    turn();
    // Two names in the tokens and one in the stylesheet.
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["radius"]["box"] = json!({ "$value": rem(3.0), "$extensions": { "dev.trueline": { "css": "--radius-card" } } }));
    says(&["extend", "../brand"], "radius.card of this project and radius.box of the shared design are both `--radius-card`\n");
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["radius"]["box"] = json!({ "$value": "{radius.nowhere}" }));
    says(&["extend", "../brand"], "the shared design ../brand cannot be used, because the tokens have a problem");
    work.edit(&format!("brand/{SEMANTIC}"), |d| _ = d["radius"].as_object_mut().unwrap().shift_remove("box"));
    // One class for two colours.
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["custom"] = json!({ "color-primary": { "$type": "color", "$value": gray(0.4) } }));
    says(&["extend", "../brand"], "color.action.primary.bg of this project and custom.color-primary of the shared design are both `--color-primary`\n");
    work.edit(&format!("brand/{SEMANTIC}"), |d| _ = d.as_object_mut().unwrap().shift_remove("custom"));
    // One name that means something else here. The app has a value for both tokens, and one of them is its own.
    let own = work.read(&format!("shop/{SEMANTIC}"));
    work.edit(&format!("shop/{SEMANTIC}"), |d| {
        d["color"]["action"]["ghost"]["bg-hover"]["$extensions"] = json!({ "dev.trueline": { "css": "--quiet" } });
        d["custom"]["accent"] = json!({ "$type": "color", "$value": gray(0.4), "$extensions": { "dev.trueline": { "css": "--accent" } } });
    });
    work.ok("shop", &["sync"]);
    let clash = "Nothing was written\n    custom.accent of this project and color.action.ghost.bg-hover of the shared design are both `--accent`\n\
To take the shared one, remove the token of this project from design/tokens. To keep both, give one another name in CSS";
    says(&["extend", "../brand", "--replace"], clash);
    work.edit(&format!("shop/{SEMANTIC}"), |d| _ = d["custom"].as_object_mut().unwrap().shift_remove("accent"));
    work.ok("shop", &["extend", "../brand", "--replace", "--dry-run"]);
    work.write(&format!("shop/{SEMANTIC}"), &own);
    work.ok("shop", &["sync"]);

    work.ok("shop", &["extend", "../brand"]);
    says(&["extend", "../brand"], "this project builds on ../brand already. `trueline sync` gets what changed there");
    says(&["extend", "../brand", "--replace"], "already. To take its values, remove your own from design/tokens and run `trueline sync`");
    says(&["extend", "../other/brand"], "write ../other/brand in design/trueline.json instead, and run `trueline sync`");
    says(&["restyle", "poster"], "../brand");
    // Around in a circle.
    let said = work.fails("brand", &["extend", "../shop"]);
    assert!(said.contains("it is this project itself, or builds on it"), "{said}");
}

/// What stops a command stops it before it writes anything, so the design in the project never changes by half.
#[test]
fn a_command_that_stops_has_changed_nothing() {
    let work = Work::shop("stops");
    work.app("other");
    work.edit("other/package.json", |d| {
        for name in ["clsx", "tailwind-merge"] {
            d["dependencies"][name] = json!("^3.0.0");
        }
    });
    work.write("other/src/lib/trueline.ts", "export const mine = 1;\n");
    let want = "src/lib/trueline.ts exists already, and Trueline writes a file with that name. Rename yours and try again";
    for args in [&["extend", "../brand"][..], &["restyle", "poster"], &["restyle", "poster", "--dry-run"], &["add", "badge"]] {
        let said = work.fails("other", args);
        assert!(said.contains(&format!("{want}. Nothing was written")), "{args:?}: {said}");
    }
    // This one can have copied a shared design before.
    assert!(work.fails("other", &["sync"]).contains(want));
    fs::remove_file(work.0.join("other/src/lib/trueline.ts")).unwrap();
    // Nobody can add a section to this one and keep its words.
    let agents = work.read("other/AGENTS.md");
    fs::write(work.0.join("other/AGENTS.md"), b"Skriv p\xe5 norsk.\n").unwrap();
    for args in [&["extend", "../brand"][..], &["extend", "../brand", "--dry-run"], &["restyle", "poster"]] {
        let said = work.fails("other", args);
        assert!(said.contains("AGENTS.md is not UTF-8, and Trueline adds a section to it"), "{args:?}: {said}");
    }
    work.write("other/AGENTS.md", &agents);
    work.ok("other", &["extend", "../brand"]);
    // The copy of a shared design is not renewed either when something else is in the way.
    let good = work.read(&format!("brand/{SEMANTIC}"));
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["radius"]["card"]["$value"] = rem(3.0));
    let agents = work.read("other/AGENTS.md");
    fs::write(work.0.join("other/AGENTS.md"), b"Skriv p\xe5 norsk.\n").unwrap();
    assert!(work.fails("other", &["sync"]).contains("AGENTS.md is not UTF-8"));
    work.write("other/AGENTS.md", &agents);
    work.write(&format!("brand/{SEMANTIC}"), &good);
    // A mistake in the shared design does not get into the copy.
    work.write(&format!("brand/{SEMANTIC}"), &good.replacen('{', "{ \"opacity\": {},", 1));
    let said = work.fails("other", &["sync"]);
    assert!(said.contains("the shared design ../brand cannot be used, because design/tokens/semantic.json has `opacity` twice in one group"), "{said}");
    work.ok("other", &["check"]);
}

/// All files of a command are written, or none of them.
#[cfg(unix)]
#[test]
fn a_file_that_may_not_change_stops_a_command_as_a_whole() {
    use std::os::unix::fs::PermissionsExt;
    let work = Work::shop("closed");
    let stops = |file: &str, args: &[&str]| {
        let set = |mode: u32| fs::set_permissions(work.0.join("shop").join(file), fs::Permissions::from_mode(mode)).unwrap();
        set(0o444);
        let said = work.fails("shop", args);
        set(0o644);
        let want = "cannot be written, because you have no permission for it. Change that and try again. Nothing was written";
        assert_eq!(said, format!("trueline: {file} {want}\n"), "{args:?}");
    };
    // The lock file is the last one that they write.
    for args in [&["add", "dialog"][..], &["restyle", "poster"], &["extend", "../brand", "--replace"]] {
        stops(LOCK, args);
    }
    let button = "src/components/ui/button.tsx";
    work.ok("shop", &["add", "button"]);
    work.write(&format!("shop/{button}"), "// Ours.\n");
    stops(button, &["add", "badge", "button", "--overwrite"]);
    // A shared design is not copied when the files that are made from it cannot change.
    work.ok("shop", &["extend", "../brand"]);
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["radius"]["card"]["$value"] = rem(3.0));
    for file in ["design/shared/brand/tokens/semantic.json", "design/trueline.css", LOCK] {
        stops(file, &["sync"]);
    }
    work.ok("shop", &["export", "tailwind", "--out", "out"]);
    work.ok("shop", &["sync"]);
    stops("out/trueline.ts", &["export", "tailwind", "--out", "out"]);
}

#[test]
fn a_shared_design_cannot_reach_outside_its_folder() {
    let work = Work::shop("harm");
    work.write("secret.json", &json!({ "color": { "stolen": { "$type": "number", "$value": 1 } } }).to_string());
    let resolver = work.read(&format!("brand/{RESOLVER}"));
    for path in ["../../secret.json", "/etc/hosts", "tokens/../../../secret.json", "C:\\secret.json"] {
        work.edit(&format!("brand/{RESOLVER}"), |d| d["sets"]["semantic"]["sources"][0]["$ref"] = json!(path));
        let said = work.fails("shop", &["extend", "../brand"]);
        assert!(said.contains("leads out of the design folder"), "{path}: {said}");
        let tag = format!("bad-{}", path.len());
        work.commit("brand", &tag);
        assert!(work.fails("shop", &["extend", &work.address("brand", &tag)]).contains("leads out of the design folder"), "{path}");
    }
    work.write(&format!("brand/{RESOLVER}"), &resolver);
    // Names in the lock file do not reach outside a copy either.
    work.ok("shop", &["extend", "../brand"]);
    work.edit(&format!("shop/{LOCK}"), |d| {
        d["shared"]["brand"]["files"]["../../../../secret.json"] = json!("x");
        d["shared"]["../../.."] = json!({ "source": "../old", "files": { "secret.json": "x" } });
    });
    work.ok("shop", &["sync"]);
    assert!(work.there("secret.json"));
    assert_eq!(work.json(&format!("shop/{LOCK}"))["shared"].as_object().unwrap().keys().collect::<Vec<_>>(), ["brand"]);
}

#[cfg(unix)]
#[test]
fn links_are_not_followed() {
    use std::os::unix::fs::symlink;
    let work = Work::shop("links");
    work.write("secret.json", "{}");
    let file = work.0.join("brand/design/tokens/semantic.json");
    fs::remove_file(&file).unwrap();
    symlink("../../../secret.json", &file).unwrap();
    assert!(work.fails("shop", &["extend", "../brand"]).contains("is a link, and a shared design cannot have links in it"));
    work.commit("brand", "v1");
    let said = work.fails("shop", &["extend", &work.address("brand", "v1")]);
    assert!(said.contains("design/tokens/semantic.json is a link, and a shared design cannot have links in it"), "{said}");
    // A folder that is a link would also lead somewhere else.
    fs::remove_file(&file).unwrap();
    fs::rename(work.0.join("brand/design/tokens"), work.0.join("tokens")).unwrap();
    symlink("../../tokens", work.0.join("brand/design/tokens")).unwrap();
    assert!(work.fails("shop", &["extend", "../brand"]).contains("is a link"));
    // The project's own files can be links to those of another project.
    let work = Work::shop("links-own");
    fs::rename(work.0.join("shop").join(SEMANTIC), work.0.join("all.json")).unwrap();
    symlink("../../../all.json", work.0.join("shop").join(SEMANTIC)).unwrap();
    assert!(work.fails("shop", &["extend", "../brand"]).contains("design/tokens/semantic.json is a link, and Trueline does not write through links"));
    // Nothing is written through a link in the project.
    let work = Work::shop("links-out");
    fs::create_dir_all(work.0.join("outside")).unwrap();
    symlink("../../outside", work.0.join("shop/design/shared")).unwrap();
    let said = work.run("shop", &["extend", "../brand"]).1;
    assert!(said.contains("is a link, and Trueline does not write through links there"), "{said}");
    assert_eq!(work.names("outside"), Vec::<String>::new());
}

/// A repository of somebody else can have a link with the name of a file that Trueline writes.
#[cfg(unix)]
#[test]
fn nothing_is_written_outside_the_repository() {
    use std::os::unix::fs::symlink;
    let work = Work::new("outside");
    work.app("repo/shop");
    let link = |to: &str, name: &str| {
        let _ = fs::remove_file(work.0.join("repo/shop").join(name));
        symlink(to, work.0.join("repo/shop").join(name)).unwrap();
    };
    work.git("repo", &["init", "-q"]);
    for (to, name) in [("../../profile", "DESIGN.md"), ("../../../profile", "design/trueline.css"), ("../../../lock.json", LOCK), ("../../gone", "AGENTS.md")] {
        work.write("profile", "mine\n");
        work.write("lock.json", "{}");
        let kept = work.read(&format!("repo/shop/{name}"));
        link(to, name);
        let said = work.fails("repo/shop", &["sync"]);
        assert!(said.contains(&format!("{name} is a link that leads out of this repository, so nothing is written there. Remove the link")), "{said}");
        assert_eq!((work.read("profile"), work.read("lock.json")), ("mine\n".to_string(), "{}".to_string()));
        assert!(!work.there("gone"));
        fs::remove_file(work.0.join("repo/shop").join(name)).unwrap();
        work.write(&format!("repo/shop/{name}"), &kept);
    }
    // One guide for every agent, and one for every app.
    work.write("repo/GUIDE.md", "# Ours\n");
    link("../GUIDE.md", "AGENTS.md");
    work.ok("repo/shop", &["sync"]);
    assert!(work.read("repo/GUIDE.md").starts_with("# Ours\n"));
    assert!(work.read("repo/GUIDE.md").contains("trueline check"));
}

#[test]
fn addresses_that_could_do_harm() {
    let work = Work::shop("addresses");
    let marker = work.0.join("ran");
    let run = format!("ext::sh -c touch% {}", marker.display());
    for (source, why) in [
        (run.as_str(), "has a space in it"),
        ("ext::sh#v1", "is no address that Trueline reads"),
        ("http://acme.com/brand.git#v1", "is no address that Trueline reads"),
        ("ssh://-oProxyCommand=x/brand.git#v1", "does not name a server"),
        ("git@-oProxyCommand=x:brand.git#v1", "does not name a server"),
        ("https://acme.com/brand.git", "needs a tag"),
        ("https://acme.com/brand.git#--upload-pack=x", "does not end with the name of a tag"),
        ("https://acme.com/brand.git#v1:refs/heads/main", "does not end with the name of a tag"),
        ("https://me:hunter2@acme.com/brand.git#v1", "has a password in it"),
        ("/etc", "only works on one computer"),
        ("../..", "ends without a name for its copy"),
    ] {
        let said = work.fails("shop", &["extend", "--", source]);
        assert!(said.contains(why) && !said.contains("hunter2"), "{source}: {said}");
        // The same address in settings that came with a repository.
        work.edit(&format!("shop/{SETTINGS}"), |d| d["extends"] = json!([source]));
        for command in [&["sync"][..], &["sync", "--check"], &["check"], &["diff"]] {
            let said = work.fails("shop", command);
            assert!(said.contains(why) && !said.contains("hunter2"), "{source}: {said}");
        }
        work.edit(&format!("shop/{SETTINGS}"), |d| _ = d.as_object_mut().unwrap().shift_remove("extends"));
    }
    assert!(!marker.exists());
    // Options of git in the settings of a person or a repository are no way around it.
    let out = Command::new(env!("CARGO_BIN_EXE_trueline"))
        .args(["extend", &work.address("brand", "v1")])
        .current_dir(work.0.join("shop"))
        .envs([("GIT_CONFIG_COUNT", "1"), ("GIT_CONFIG_KEY_0", "url.ext::sh -c touch%20ran;.insteadOf"), ("GIT_CONFIG_VALUE_0", "file://")])
        .output().unwrap();
    assert!(!out.status.success() && !marker.exists() && !work.there("shop/ran"));
}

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
