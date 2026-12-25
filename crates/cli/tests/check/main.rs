//! `trueline check` in a project that has adopted Trueline: a copy of `fixtures/adopted` with the
//! default tokens and freshly generated files.

mod browser;
mod contracts;
mod contrast;
mod files;
mod fix;
mod parts;
mod stylesheets;

use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use trueline_export::defaults;
use trueline_project::Settings;
use trueline_tokens::resolver::Resolver;

struct App(PathBuf);

/// A workspace can say the version of Tailwind in another file than the package.json of the app.
#[test]
fn the_version_of_tailwind_is_known_without_package_json() {
    for (name, asked, installed, css, want) in [
        ("catalog", Some("catalog:"), Some("3.4.19"), "", 3), ("catalog-4", Some("catalog:tailwind3"), Some("4.3.5"), "", 4),
        ("root-only", None, Some("3.4.19"), "", 3), ("newest", Some("latest"), None, "@tailwind base;\n", 3),
        ("newest-4", Some("latest"), None, "@import \"tailwindcss\";\n", 4), ("written", Some("^3.4.0"), Some("4.3.5"), "", 3),
    ] {
        let app = App(std::env::temp_dir().join(format!("trueline-check-version-{name}-{}", std::process::id())));
        let _ = fs::remove_dir_all(&app.0);
        let mut package = json!({ "name": "shop", "dependencies": { "react": "^19.0.0" } });
        if let Some(asked) = asked {
            package["dependencies"]["tailwindcss"] = json!(asked);
        }
        app.write("package.json", &package.to_string());
        app.write("src/index.css", css);
        app.write("src/page.tsx", "export const Page = () => <main className=\"p-[1.875rem]\">Shop</main>;\n");
        if let Some(version) = installed {
            app.write("node_modules/tailwindcss/package.json", &json!({ "version": version }).to_string());
        }
        let said = String::from_utf8_lossy(&app.run(&[]).stdout).into_owned();
        assert!(said.contains(&format!("Tailwind {want}")), "{name}: {said}");
    }
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name)
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().flatten() {
        let target = to.join(e.file_name());
        if e.path().is_dir() { copy(&e.path(), &target) } else { fs::copy(e.path(), target).map(|_| ()).unwrap() }
    }
}

const BUTTON: &str = "src/components/ui/button.tsx";
const CONTRACT: &str = "design/contracts/button.yaml";
const CSS: &str = "src/styles/trueline.css";
const HELPER: &str = "src/lib/trueline.ts";
const SEMANTIC: &str = "design/tokens/semantic.json";
const DARK: &str = "design/tokens/modes/dark.json";

impl App {
    fn new(name: &str) -> Self {
        let app = Self(std::env::temp_dir().join(format!("trueline-check-{name}-{}", std::process::id())));
        let _ = fs::remove_dir_all(&app.0);
        copy(&fixture("adopted"), &app.0);
        for (file, text) in defaults::files() {
            app.write(&format!("design/{file}"), text);
        }
        app.sync();
        app
    }

    /// Writes the generated files and their fingerprints, as `trueline sync` does.
    fn sync(&self) {
        let read = |file: &str| serde_json::from_str::<Value>(&self.read(&format!("design/{file}"))).map_err(|e| e.to_string());
        let doc = read("tokens.resolver.json").unwrap();
        let resolver = Resolver::new(&doc, read).ok().unwrap();
        let mut lock = json!({ "generated": {} });
        let settings = Settings::read(serde_json::from_str(&self.read("design/trueline.json")).unwrap()).unwrap();
        for (path, output) in settings.outputs(&resolver).unwrap() {
            self.write(&path, &output.text(None));
            lock["generated"][&path] = json!(output.fingerprint());
        }
        self.write("design/lock.json", &lock.to_string());
    }

    /// Gives colours of the design another step of a ramp.
    fn set(&self, colors: &[(&str, &str)]) {
        let mut doc: Value = serde_json::from_str(&self.read(SEMANTIC)).unwrap();
        for (path, step) in colors {
            doc.pointer_mut(&format!("/color/{path}")).unwrap_or_else(|| panic!("there is no {path}"))["$value"] = json!(format!("{{primitive.{step}}}"));
        }
        self.write(SEMANTIC, &doc.to_string());
    }

    /// Adds a brand with these colours, or gives it others.
    fn brand(&self, mut colors: Value) {
        let (doc, file) = ("design/tokens.resolver.json", "tokens/modes/festival.json");
        colors["$type"] = json!("color");
        self.write(&format!("design/{file}"), &json!({ "color": colors }).to_string());
        if !self.read(doc).contains(file) {
            self.edit(doc, "\"contrast\": {", &format!("\"brand\": {{ \"contexts\": {{ \"main\": [], \"festival\": [{{ \"$ref\": \"{file}\" }}] }}, \"default\": \"main\" }},\n    \"contrast\": {{"));
            self.edit(doc, "{ \"$ref\": \"#/modifiers/contrast\" }", "{ \"$ref\": \"#/modifiers/brand\" },\n    { \"$ref\": \"#/modifiers/contrast\" }");
        }
        self.sync();
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).unwrap()
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn edit(&self, file: &str, from: &str, to: &str) {
        let text = self.read(file);
        assert!(text.contains(from), "{from} is not in {file}");
        self.write(file, &text.replacen(from, to, 1));
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_trueline")).arg("check").args(args).current_dir(&self.0).output().unwrap()
    }

    fn json(&self, args: &[&str]) -> Value {
        let out = self.run(&[&["--json"], args].concat());
        let text = String::from_utf8_lossy(&out.stdout);
        serde_json::from_str::<Value>(&text).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)))["apps"][0].take()
    }

    /// Every finding as `rule! file:line found`, with `!` when it blocks.
    fn findings(&self, args: &[&str]) -> Vec<String> {
        let show = |f: &Value| {
            let block = if f["level"] == "block" { "!" } else { "" };
            format!("{}{block} {}:{} {}", f["rule"].as_str().unwrap(), f["file"].as_str().unwrap(), f["line"], f["found"].as_str().unwrap())
        };
        self.json(args)["findings"].as_array().unwrap().iter().map(show).collect()
    }

    fn line(&self, file: &str, text: &str) -> usize {
        self.read(file).lines().position(|l| l.contains(text)).unwrap_or_else(|| panic!("{text} is not in {file}")) + 1
    }

    fn git(&self, args: &[&str]) {
        let out = Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@example.com"]).args(args).current_dir(&self.0).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Applies one change to a fresh project and compares every finding.
fn after(name: &str, change: impl Fn(&App), want: &[&str]) {
    let app = App::new(name);
    change(&app);
    let mut got = app.findings(&[]);
    got.sort();
    assert_eq!(got, want, "{name}");
}
