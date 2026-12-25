//! Puts Trueline into copies of small apps with the real program.

mod advice;
mod basics;
mod colours;
mod components;
mod files;
mod folders;
mod guide;
mod instructions;
mod names;
mod stylesheets;
mod themes;
mod titles;
mod unusual_apps;
mod values;

use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use trueline_tokens::cascade::{Cascade, differs};
use trueline_tokens::css::{Theme, declarations};

struct App(PathBuf);

impl App {
    /// A copy of a fixture.
    fn new(fixture: &str, name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("trueline-init-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(fixture), &dir);
        Self(dir)
    }

    /// The empty app with another stylesheet.
    fn styled(name: &str, css: &str) -> Self {
        let app = Self::new("empty", name);
        app.write("src/styles.css", &format!("@import \"tailwindcss\";\n{css}"));
        app
    }

    /// Exit code, and what is printed.
    fn run(&self, args: &[&str]) -> (i32, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_trueline")).args(args).current_dir(&self.0).output().unwrap();
        (out.status.code().unwrap(), String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).to_string())
    }

    fn ok(&self, args: &[&str]) -> String {
        let (code, text) = self.run(args);
        assert_eq!(code, 0, "{args:?}: {text}");
        text
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
    }

    fn json(&self, file: &str) -> Value {
        serde_json::from_str(&self.read(file)).unwrap()
    }

    fn write(&self, file: &str, text: &str) {
        fs::create_dir_all(self.0.join(file).parent().unwrap()).unwrap();
        fs::write(self.0.join(file), text).unwrap();
    }

    fn has(&self, file: &str) -> bool {
        self.0.join(file).exists()
    }

    /// Every variable of the old stylesheet that some element would get another value of.
    fn differences(&self, before: &str) -> Vec<String> {
        let (old, new) = (Cascade::read(&[before]), Cascade::read(&[&self.styles()]));
        let names: std::collections::BTreeSet<&String> = old.rules.keys().chain(old.theme.keys()).collect();
        names.into_iter().filter_map(|n| differs(&old, &new, n)).collect()
    }

    /// What the stylesheet of the app goes on setting itself.
    fn keep(&self) -> Vec<String> {
        let list = self.json("design/trueline.json")["targets"][0]["keep"].as_array().cloned().unwrap_or_default();
        list.iter().map(|k| k.as_str().unwrap().to_string()).collect()
    }

    /// The generated stylesheet and the app's own, in the order the browser reads them.
    fn styles(&self) -> String {
        format!("{}\n{}", self.read("design/trueline.css"), self.read("src/styles.css"))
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

/// What every variable of `css` gives in light and dark: a colour, or the text itself.
fn values(css: &str, names: &str) -> BTreeMap<(String, String), String> {
    let theme = Theme::parse(css);
    let mut out = BTreeMap::new();
    for mode in theme.modes(|_| true).iter().filter(|m| matches!(m.name.as_str(), "light" | "dark" | "default")) {
        for name in declarations(names).into_iter().map(|d| d.name) {
            let text = theme.raw(mode, &name).and_then(|v| theme.expand(mode, v)).unwrap_or_else(|| panic!("{name} is gone in {}", mode.name));
            out.insert((mode.name.clone(), name), trueline_tokens::Color::parse_css(&text).map_or(text, |c| c.hex()));
        }
    }
    out
}

/// The value that `var()` or a class gets, as the browser works it out from the generated stylesheet.
fn shown(app: &App, name: &str) -> String {
    let theme = Theme::parse(&app.read("design/trueline.css"));
    theme.expand(&theme.modes(|_| true)[0], theme.utilities.get(name).unwrap_or_else(|| panic!("{name} is not there"))).unwrap()
}
