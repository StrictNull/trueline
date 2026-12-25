//! Several projects that build on one design, with the real program.

mod commands;
mod modes;
mod safety;
mod sources;
mod start;
mod sync;

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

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
