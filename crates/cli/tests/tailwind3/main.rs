//! Puts Trueline into copies of a small app on Tailwind 3 with the real program.

mod dark;
mod later;
mod start;
mod stays;

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use trueline_tokens::css::{Theme, declarations};

struct App(PathBuf);

const CONFIG: &str = "tailwind.config.js";
const PRESET: &str = "trueline.preset.cjs";
const CSS: &str = "src/index.css";
const SEMANTIC: &str = "design/tokens/semantic.json";
const LINE: &str = "  presets: [require(\"./trueline.preset.cjs\")],\n";

impl App {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("trueline-tailwind3-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tailwind3"), &dir);
        Self(dir)
    }

    /// The app with another config, and with one component that has these classes.
    fn with(name: &str, file: &str, config: &str, classes: &str) -> Self {
        let app = Self::new(name);
        for gone in [CONFIG, "src/components/cart.tsx", "src/components/ui/button.tsx"] {
            fs::remove_file(app.0.join(gone)).unwrap();
        }
        app.write(file, config);
        app.write("src/page.tsx", &format!("export const Page = () => <main className=\"{classes}\">Hello</main>;\n"));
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

    /// Rule and what was found, of everything that is new.
    fn findings(&self) -> Vec<String> {
        let (_, text) = self.run(&["check", "--json"]);
        let report: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
        let text = |f: &Value, key: &str| f[key].as_str().unwrap().to_string();
        let all = report["apps"][0]["findings"].as_array().unwrap().iter();
        all.filter(|f| f["status"] != "existing").map(|f| format!("{} {}", text(f, "rule"), text(f, "found"))).collect()
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
    }

    fn write(&self, file: &str, text: &str) {
        fs::create_dir_all(self.0.join(file).parent().unwrap()).unwrap();
        fs::write(self.0.join(file), text).unwrap();
    }

    fn edit(&self, file: &str, from: &str, to: &str) {
        let text = self.read(file);
        assert!(text.contains(from), "{file} has no {from}");
        self.write(file, &text.replace(from, to));
    }

    fn has(&self, file: &str) -> bool {
        self.0.join(file).exists()
    }

    /// Every file and its text.
    fn files(&self) -> BTreeMap<PathBuf, String> {
        let (mut out, mut folders) = (BTreeMap::new(), vec![self.0.clone()]);
        while let Some(folder) = folders.pop() {
            for path in fs::read_dir(folder).unwrap().flatten().map(|e| e.path()) {
                if path.is_dir() { folders.push(path) } else { _ = out.insert(path.clone(), fs::read_to_string(path).unwrap()) }
            }
        }
        out
    }

    /// The value of a class in the preset, such as `primary` of `colors`.
    fn class(&self, key: &str, name: &str) -> Option<String> {
        let preset = self.read(PRESET);
        let group = preset.split(&format!("\n      {key}: {{\n")).nth(1)?.split("\n      },\n").next()?.to_string();
        let mut lines = group.lines();
        let mut depth = "        ".to_string();
        for (i, step) in name.split('.').enumerate() {
            let starts = [format!("{}{step}: ", "  ".repeat(4 + i)), format!("{}\"{step}\": ", "  ".repeat(4 + i))];
            let line = lines.by_ref().take_while(|l| l.starts_with(&depth)).find(|l| starts.iter().any(|s| l.starts_with(s)))?;
            if let Some(value) = line.trim_end_matches(',').split_once(": ").map(|(_, v)| v).filter(|v| *v != "{") {
                return Some(value.trim_matches('"').to_string());
            }
            depth += "  ";
        }
        None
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

/// Every class in the table of AGENTS.md, where `bg-{card,popover}` stands for two.
fn classes(text: &str) -> BTreeSet<String> {
    let words = text.lines().filter(|l| l.starts_with("| ")).flat_map(|l| l.split('|').nth(2).unwrap_or_default().split('`').skip(1).step_by(2));
    let all = |word: &str| match word.split_once('{') {
        Some((start, names)) => names.trim_end_matches('}').split(',').map(|name| format!("{start}{name}")).collect(),
        None => vec![word.to_string()],
    };
    words.flat_map(all).collect()
}

/// The text that every variable of `names` has in light and dark, with other variables filled in.
fn values(css: &str, names: &str) -> BTreeMap<(String, String), String> {
    let theme = Theme::parse(css);
    let mut out = BTreeMap::new();
    for mode in theme.modes(|_| true).iter().filter(|m| matches!(m.name.as_str(), "light" | "dark" | "default")) {
        for name in declarations(names).into_iter().map(|d| d.name) {
            let text = theme.raw(mode, &name).and_then(|v| theme.expand(mode, v)).unwrap_or_else(|| panic!("{name} is gone in {}", mode.name));
            out.insert((mode.name.clone(), name), text);
        }
    }
    out
}

/// A config with this theme, in the style of the file it is in.
fn themed(theme: &str) -> String {
    format!("module.exports = {{\n  darkMode: \"class\",\n  content: [\"./src/**/*.tsx\"],\n  theme: {{\n{theme}  }},\n}};\n")
}

/// A config with these colours, something in front of them, and more settings.
fn colored(before: &str, colors: &str, more: &str) -> String {
    let end = format!("\n  }},\n{more}}};\n");
    themed(&format!("    extend: {{\n      colors: {{\n{before}{colors}      }},\n    }},\n")).replace("\n  },\n};\n", &end)
}

const COLORS: &str = "        background: \"hsl(var(--background))\",
        brand: \"#f97316\",
        muted: { DEFAULT: \"hsl(var(--muted))\", foreground: \"hsl(var(--muted-foreground))\" },
";
