//! Puts Trueline into copies of a small app on Tailwind 3 with the real program.

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use trueline_check::config::{Config, theme};
use trueline_export::tailwind3::names;
use trueline_tokens::css::{Theme, declarations};
use trueline_tokens::names::namespace;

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

#[test]
fn a_theme_moves_to_the_tokens_and_keeps_every_character() {
    let app = App::new("theme");
    let (css, config) = (app.read(CSS), app.read(CONFIG));
    let said = app.ok(&["init"]);
    assert!(said.contains("9 variables from your stylesheet and 16 names from tailwind.config.js moved to design/tokens"), "{said}");
    assert!(said.contains("in light and dark"), "{said}");
    assert!(said.contains("1 name stays in tailwind.config.js: maxWidth.text. No token can have such a value."), "{said}");

    // The variables hold the same three numbers, in the place where they were.
    let after = app.read(CSS);
    assert_eq!(values(&css, &css), values(&after, &css));
    let (before, rest) = after.split_once("  /* trueline:start */\n").unwrap();
    let (section, rest) = rest.split_once("  /* trueline:end */\n").unwrap();
    assert_eq!(before, css.split_once("  :root {").unwrap().0);
    assert_eq!(rest, css.split_once("15.1%;\n    --ring: 20.5 90.2% 48.2%;\n  }\n").unwrap().1);
    assert!(section.contains("    --primary: 24.6 95% 53.1%;\n") && !section.contains("@layer"), "{section}");
    assert!(!app.has("src/styles"), "there is no second stylesheet");

    // What is a token now is gone from the config, and nothing else in it changed.
    let gone = [
        // The font had the ones of Tailwind behind it, and nothing else needs those.
        ("import {", "/** @type", ""), ("colors: {", "borderRadius: {", ""), ("borderRadius: {", "fontFamily: {", ""),
        ("fontFamily: {", "maxWidth: {", ""), ("page: \"80rem\", ", "text:", ""),
    ];
    let want = gone.iter().fold(config, |text, (from, to, new)| {
        let start = text.find(from).unwrap();
        let end = start + text[start..].find(to).unwrap();
        format!("{}{new}{}", &text[..start], &text[end..])
    });
    assert_eq!(app.read(CONFIG), want.replace("export default {\n", &format!("export default {{\n{LINE}")));

    // The classes have the text that they had.
    for (key, name, want) in [
        ("colors", "border", "hsl(var(--border))"),
        ("colors", "primary.DEFAULT", "hsl(var(--primary))"),
        ("colors", "muted.foreground", "hsl(var(--muted-foreground))"),
        // Tailwind takes a colour apart that is written out, and `bg-opacity-50` works with it.
        ("colors", "brand.500", "hsl(var(--color-brand-500) / <alpha-value>)"),
        ("borderRadius", "sm", "var(--radius-sm)"),
        ("borderRadius", "md", "var(--radius-md)"),
        ("maxWidth", "page", "var(--container-page)"),
        ("fontFamily", "code", "var(--font-code)"),
        ("fontFamily", "sans", "var(--font-sans)"),
        ("spacing", "control-md", "var(--spacing-control-md)"),
    ] {
        assert_eq!(app.class(key, name).as_deref(), Some(want), "{key}.{name}");
    }
    // These are the same as in Tailwind itself.
    for (key, name) in [("borderRadius", "lg"), ("spacing", "4"), ("screens", "md"), ("colors", "white")] {
        assert_eq!(app.class(key, name), None, "{key}.{name}");
    }
    let tokens: Value = serde_json::from_str(&app.read(SEMANTIC)).unwrap();
    assert_eq!(tokens["custom"]["color-brand-500"]["$description"], "Only for boxes.");
    let primary = tokens["color"]["action"]["primary"]["bg"]["$description"].as_str().unwrap();
    assert!(primary.ends_with(" Orange, as on the boxes.") && primary.len() > 30, "{primary}");
    let sans = tokens["font"]["family"]["sans"]["$value"].as_array().unwrap();
    assert_eq!((&sans[0], &sans[4], sans.len()), (&json!("Inter"), &json!("Apple Color Emoji"), 8));

    app.ok(&["sync", "--check"]);
    app.ok(&["check"]);
    let (code, said) = app.run(&["init"]);
    assert!(code == 2 && said.contains("trueline sync"), "{said}");
}

#[test]
fn a_dry_run_and_a_refusal_write_nothing() {
    let app = App::new("dry");
    let before = app.files();
    assert!(app.ok(&["init", "--dry-run"]).contains("Nothing was written"));
    assert_eq!(app.files(), before);

    // The file, what is changed in it, and what the refusal says.
    for (i, (file, from, to, want)) in [
        (CONFIG, "content:", "prefix: \"tw-\", content:", "has a `prefix`"),
        (CONFIG, "content:", "separator: \"_\", content:", "has a `separator`"),
        (CONFIG, "content:", "...base, content:", "Name that place in `presets` instead, as in `presets: [require(\"../../tailwind.config.js\")]`"),
        (CONFIG, "content:", "presets: [], content:", "turns Tailwind's own theme off. Take that list out"),
        (CONFIG, "content:", "presets: shared, content:", "Write them out in this file, as in `presets: [require(\"./brand.js\")]`"),
        (CONFIG, "theme: {", "theme: shared, other: {", "its `theme` is made in another place. Write it out in this file"),
        (CONFIG, "content:", "presets: [require(\"@acme/preset\")], content:", "@acme/preset"),
        (CONFIG, "    extend: {", "    ...base,\n    extend: {", "takes values from another place"),
        (CONFIG, "    extend: {", "    colors: { ...palette },\n    extend: {", "code gives some of the names in `theme.colors`"),
        (CONFIG, "export default {", "export default merge(a, b);\nconst c = {", "Write them out in this file, and name another config in `presets`"),
        (CONFIG, "export default {", "export { default } from \"../../tailwind.config.js\";\nconst c = {", "Write them out in this file, and name another config in `presets`"),
        (CONFIG, "require(\"tailwindcss-animate\")],\n}", "],\n};\nmodule.exports.theme.extend.zIndex = { top: 60 }", "it uses `module.exports.theme` outside the settings"),
        (CSS, "--primary: 24.6 95% 53.1%", "--primary: 249 115 22", "Write them for hsl, as in `--primary: 24.6 95% 53.1%`"),
        (CSS, "@tailwind base;", "@config \"../other.config.js\";\n@tailwind base;", "names another config"),
        (CSS, "@tailwind base;\n", "", "If that file is in another package, run init there. If not, add the line to the main stylesheet of this app"),
    ]
    .into_iter()
    .enumerate()
    {
        let app = App::new(&format!("refused-{i}"));
        app.edit(file, from, to);
        if to.ends_with("249 115 22") {
            app.edit(CONFIG, "hsl(var(--primary))", "rgb(var(--primary))");
        }
        let before = app.files();
        let (code, said) = app.run(&["init"]);
        assert!(code == 2 && said.contains(want), "{to}: {said}");
        assert!(app.files() == before, "{to}: something was written");
    }

    // A preset can have them too, and an empty one is none.
    let app = App::new("refused-preset");
    app.write("brand.js", "module.exports = { prefix: \"tw-\" };\n");
    app.edit(CONFIG, "content:", "presets: [require(\"./brand.js\")], content:");
    let (code, said) = app.run(&["init"]);
    assert!(code == 2 && said.contains("has a `prefix`") && !app.has("design"), "{said}");
    app.edit(CONFIG, "content:", "prefix: undefined, content:");
    assert_eq!(app.run(&["init"]).0, 2);
    app.edit(CONFIG, "prefix: undefined", "prefix: null");
    app.ok(&["init"]);

    // Without a config here, the one that Tailwind gets can still be known.
    let app = App::new("refused-shared");
    fs::remove_file(app.0.join(CONFIG)).unwrap();
    assert!(app.run(&["init"]).1.contains("there is no tailwind.config.js here"));
    app.write("shared/tailwind.config.js", "module.exports = { content: [\"./src/**/*.tsx\"] };\n");
    app.write("postcss.config.js", "module.exports = { plugins: { tailwindcss: { config: \"./shared/tailwind.config.js\" } } };\n");
    let said = app.run(&["init"]).1;
    let want = "Make a tailwind.config.js here with `presets: [require(\"./shared/tailwind.config.js\")]` and the `content` of this app, name it in postcss.config.js";
    assert!(said.contains(want), "{said}");

    // Trueline writes a stylesheet that a browser can read.
    let app = App::new("refused-sass");
    fs::rename(app.0.join(CSS), app.0.join("src/globals.scss")).unwrap();
    let before = app.files();
    let (code, said) = app.run(&["init"]);
    let want = "src/globals.scss loads Tailwind, and Trueline works with a .css file. Move the lines that load Tailwind and the variables to a .css file, let the app import that one, and try again";
    assert!(code == 2 && said.contains(want) && app.files() == before, "{said}");

    // Two stylesheets with Tailwind belong to one app or to two.
    let app = App::new("refused-two");
    app.write("admin/index.css", "@tailwind base;\n");
    let said = app.run(&["init"]).1;
    assert!(said.contains("let that one import the others. If these are separate apps, run init in the folder of each"), "{said}");
}

#[test]
fn another_app_that_uses_the_config_keeps_its_look() {
    let repo = App(std::env::temp_dir().join(format!("trueline-tailwind3-neighbour-{}", std::process::id())));
    let _ = fs::remove_dir_all(&repo.0);
    repo.write(".git/HEAD", "");
    let app = App(repo.0.join("web"));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tailwind3"), &app.0);
    repo.write("admin/src/index.css", "@tailwind base;\n@tailwind utilities;\n");
    for (file, text) in [
        ("tailwind.config.js", "module.exports = { ...require(\"../web/tailwind.config\"), content: [\"./src/**/*.tsx\"] };\n"),
        ("tailwind.config.ts", "import web from 'shop/tailwind.config.js';\nexport default { presets: [web], content: ['./src/**/*.tsx'] };\n"),
        ("postcss.config.js", "module.exports = { plugins: { tailwindcss: { config: \"../web/tailwind.config.js\" } } };\n"),
    ] {
        repo.write(&format!("admin/{file}"), text);
        let before = repo.files();
        let (code, said) = app.run(&["init"]);
        let want = format!("../admin/{file} takes its theme from tailwind.config.js here, and ../admin/src/index.css would not have the variables of the tokens");
        assert!(code == 2 && said.contains(&want) && repo.files() == before, "{said}");
        fs::remove_file(repo.0.join(format!("admin/{file}"))).unwrap();
    }
    // One that has the stylesheet of this app gets the variables with it. Its classes and those of a package that Tailwind
    // reads do nothing today, and go on like that.
    repo.write("admin/tailwind.config.js", "module.exports = require(\"../web/tailwind.config\");\n");
    repo.write("admin/src/index.css", "@import \"../../web/src/index.css\";\n");
    repo.write("admin/src/page.tsx", "export const Page = () => <main className=\"bg-popover\">Hello</main>;\n");
    repo.write("ui/src/card.tsx", "export const Card = () => <div className=\"rounded-card\">Hello</div>;\n");
    app.write("node_modules/@acme/kit/dist/kit.js", "export const kit = \"bg-success\";\n");
    app.write("node_modules/@acme/other/index.js", "export const other = \"bg-warning\";\n");
    app.edit(CONFIG, "content: [", "content: [\"../ui/src/**/*.tsx\", \"./node_modules/@acme/kit/dist/**/*.js\", ");
    let said = app.ok(&["init"]);
    for want in ["`bg-popover` (../admin/src/page.tsx:1)", "`rounded-card` (../ui/src/card.tsx:1)", "`bg-success` (node_modules/@acme/kit/dist/kit.js:1)"] {
        assert!(said.contains(want), "{want}: {said}");
    }
    let words = classes(&app.read("AGENTS.md"));
    let all = ["bg-ui-popover", "rounded-ui-card", "bg-ui-success", "bg-warning"];
    assert!(all.iter().all(|class| words.contains(*class)), "{words:?}");
}

/// Webpack, and Next.js with it, takes every import to the top of the file.
#[test]
fn an_import_counts_wherever_it_stands() {
    let app = App::new("imports");
    app.ok(&["init"]);
    app.write("src/brand.css", ":root { --primary: 0 0% 0%; }\n");
    let css = app.read(CSS);
    let rest = css.strip_prefix("@tailwind base;\n").unwrap();
    let import = "@import \"./brand.css\";";
    for (text, is_there) in [
        (format!("{import}\n{css}"), true), (format!("@tailwind base;\n{import}\n{rest}"), true), (format!("{css}@import url(./brand.css);\n"), true),
        (format!("/* {import} */\n{css}"), false), (format!("{css}@media print {{ {import} }}\n"), false),
    ] {
        app.write(CSS, &text);
        assert_eq!(app.findings().contains(&"token-override --primary".to_string()), is_there, "{text}");
    }
}

/// Only a part of the stylesheet is generated, and the rest cannot be read here.
#[test]
fn a_stylesheet_that_is_no_utf_8_is_not_lost() {
    let app = App::new("latin");
    app.ok(&["init"]);
    let text = [app.read(CSS).as_bytes(), b"/* Gr\xf8nn */\n.note { color: green }\n"].concat();
    fs::write(app.0.join(CSS), &text).unwrap();
    for command in [&["sync"][..], &["sync", "--check"], &["restyle", "poster"]] {
        let (code, said) = app.run(command);
        assert!(code == 2 && said.contains("src/index.css is not UTF-8, and Trueline adds a section to it"), "{command:?}: {said}");
        assert_eq!(fs::read(app.0.join(CSS)).unwrap(), text, "{command:?}");
    }
}

#[test]
fn an_old_tailwind_3_has_to_be_updated_first() {
    let app = App::new("old");
    app.write("node_modules/tailwindcss/package.json", "{ \"version\": \"3.3.7\" }");
    let before = app.files();
    let (code, said) = app.run(&["init"]);
    let want = "this app has Tailwind 3.3.7, and init needs 3.4.1 or later. Run `npm install tailwindcss@3` and try again";
    assert!(code == 2 && said.contains(want), "{said}");
    assert!(app.files() == before);
    app.write("node_modules/tailwindcss/package.json", "{ \"version\": \"3.4.1\" }");
    app.ok(&["init"]);
}

/// A config with this theme, in the style of the file it is in.
fn themed(theme: &str) -> String {
    format!("module.exports = {{\n  darkMode: \"class\",\n  content: [\"./src/**/*.tsx\"],\n  theme: {{\n{theme}  }},\n}};\n")
}

#[test]
fn configs_can_be_written_in_many_ways() {
    let colors = "    extend: {
      colors: {
        background: \"hsl(var(--background))\",
        brand: { DEFAULT: \"#f97316\", 500: \"#ea580c\", dark: \"rgb(0 0 0 / 0.5)\" },
      },
    },
";
    let plain = themed(colors);
    // What is left of the theme, in every one of them.
    let left = plain.replace("        background: \"hsl(var(--background))\",\n", "").replace(" DEFAULT: \"#f97316\", 500: \"#ea580c\",", "");
    let with = |text: &str, line: &str| text.replace("  darkMode", &format!("{line}  darkMode"));
    let typed = |text: &str| text.replace("module.exports = {", "export const config = {").replace("};\n", "} satisfies Config;\n\nexport default config;\n");
    let own = |text: &str| text.replace("  theme", "  important: true,\n  presets: [require(\"./brand.cjs\")],\n  theme");
    for (i, (file, before, after)) in [
        (CONFIG, plain.clone(), with(&left, LINE)),
        ("tailwind.config.ts", typed(&plain), with(&typed(&left), LINE)),
        ("tailwind.config.mjs", plain.replace("module.exports =", "export default"), with(&left.replace("module.exports =", "export default"), LINE)),
        ("tailwind.config.cjs", own(&plain), own(&left).replace("[require(\"./b", "[require(\"./trueline.preset.cjs\"), require(\"./b")),
    ]
    .into_iter()
    .enumerate()
    {
        let app = App::with(&format!("written-{i}"), file, &before, "bg-brand/50 text-brand-500 dark:bg-background");
        app.write("brand.cjs", "module.exports = { theme: { extend: { colors: { gold: '#ffd700' } } } };\n");
        app.ok(&["init"]);
        assert_eq!(app.read(file), after);
        assert_eq!(app.class("colors", "background").as_deref(), Some("hsl(var(--background))"));
        assert_eq!(app.class("colors", "brand.DEFAULT").as_deref(), Some("hsl(var(--color-brand) / <alpha-value>)"));
        assert!(app.read(CSS).contains("    --color-brand: 24.6 95% 53.1%;\n"));
        app.ok(&["sync", "--check"]);
        app.ok(&["check"]);
    }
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

#[test]
fn a_name_that_something_else_can_give_too_stays() {
    let same = |config: String| (config.clone(), config);
    // `shared` can have a `muted` as well, so the group stays without what is in it.
    let group = COLORS.replace(" DEFAULT: \"hsl(var(--muted))\", foreground: \"hsl(var(--muted-foreground))\"", "");
    let of_plugins = |list: &str| format!("  plugins: [{list}],\n");
    let around = colored("", COLORS, "").replace("= {\n  dark", "= withUI({\n  dark").replace("\n};", "\n});");
    for (i, ((before, after), why)) in [
        ((colored("        ...shared,\n", COLORS, ""), colored("        ...shared,\n", &group, "")), "Code in front can give the same name"),
        ((colored("        [name]: 1,\n", COLORS, ""), colored("        [name]: 1,\n", &group, "")), "Code in front can give the same name"),
        (same(colored("", COLORS, &of_plugins("require(\"@acme/ui\")"))), "`@acme/ui` can give the same name"),
        (same(colored("", COLORS, &of_plugins("ui({ theme })"))), "`ui` can give the same name"),
        (same(colored("", COLORS, &of_plugins("require(\"tailwindcss/plugin\")(() => {}, { theme })"))), "`tailwindcss/plugin` can give the same name"),
        (same(around), "`withUI` can give the same name"),
    ]
    .into_iter()
    .enumerate()
    {
        let app = App::with(&format!("covers-{i}"), CONFIG, &before, "bg-brand text-background bg-muted");
        let said = app.ok(&["init"]);
        assert!(said.contains(why), "{before}\n{said}");
        assert_eq!(app.read(CONFIG).replace(LINE, ""), after);
        // It is no token, because a new value of that would show nowhere.
        assert!(!app.read(CSS).contains("--color-brand:"), "{before}");
        app.ok(&["sync", "--check"]);
    }

    // `shared` can have `colors`, and these are there instead of those.
    let spread = colored("", COLORS, "").replace("      colors", "      ...shared,\n      colors");
    // Plugins without names of their own.
    let known = "require(\"tailwindcss-animate\"), require(\"@tailwindcss/typography\")({}), ({ addBase }) => addBase({}), plugin(() => {}), mine";
    let known = colored("", COLORS, &of_plugins(known)).replace("module", "const plugin = require(\"tailwindcss/plugin\");\nfunction mine() {}\nmodule");
    let theme = &known[known.find("  theme").unwrap()..known.find("  plugins").unwrap()];
    for (i, (before, after)) in [(spread.clone(), spread.replace(COLORS, "")), (known.clone(), known.replace(theme, ""))].into_iter().enumerate() {
        let app = App::with(&format!("covers-nothing-{i}"), CONFIG, &before, "bg-brand");
        assert!(!app.ok(&["init"]).contains("stay"), "{before}");
        assert_eq!(app.read(CONFIG).replace(LINE, ""), after);
        assert!(app.read(CSS).contains("--color-brand:"), "{before}");
    }
}

#[test]
fn a_value_that_code_needs_as_it_is_stays() {
    let own = "        gray: { 500: \"#6b7a80\", 600: \"#4b5a63\" },\n        blue: { 500: \"#3b83f6\", 600: \"#2563ec\" },\n        ink: \"#1c1917\",\n";
    let app = |name: &str, more: &str| {
        let sizes = "      maxWidth: { page: \"900px\", text: \"600px\" },\n      spacing: { aisle: \"24px\" },\n";
        App::with(name, CONFIG, &colored("", own, more).replace("    extend: {\n", &format!("    extend: {{\n{sizes}")), "bg-ink max-w-page")
    };
    for (i, (more, file, text, stays)) in [
        ("", "", "", "colors.blue.500. Tailwind needs the value itself"),
        ("  plugins: [require(\"@tailwindcss/forms\")],\n", "", "", "colors.gray.500, colors.blue.600. @tailwindcss/forms needs the value itself"),
        ("  plugins: [({ theme }) => theme(\"colors.gray\")[500]],\n", "", "", "colors.gray.500, colors.gray.600. Code in tailwind.config.js needs the value itself"),
        ("  plugins: [({ theme }) => theme(`colors.${name}`)],\n", "", "", "colors.gray.600, colors.blue.600, colors.ink. Code in tailwind.config.js needs the value itself"),
        ("  plugins: [(api) => api.theme(\"padding.aisle\")],\n", "", "", "spacing.aisle. Code in tailwind.config.js needs"),
        ("", "glow.js", "module.exports = ({ theme }) => theme(\"textColor.ink\");", "colors.ink. Code in glow.js needs the value itself"),
        ("", "src/wide.css", "@media (min-width: theme('maxWidth.page')) { a { max-width: theme('maxWidth.text') } }", "maxWidth.page. Code in src/wide.css needs the value itself"),
    ]
    .into_iter()
    .enumerate()
    {
        let app = app(&format!("needed-{i}"), more);
        if !file.is_empty() {
            app.write(file, text);
        }
        let said = app.ok(&["init"]);
        assert!(said.contains(stays), "{more}{text}\n{said}");
        let config = app.read(CONFIG);
        for name in stays.split(". ").next().unwrap().split(", ").filter(|n| n.contains('.')) {
            let variable = name.replace('.', "-").replace("colors-", "--color-").replace("maxWidth-", "--container-").replace("spacing-", "--spacing-");
            assert!(config.contains(&format!("{}: \"", name.rsplit('.').next().unwrap())), "{name}\n{config}");
            assert!(!app.read(CSS).contains(&format!("{variable}:")), "{name} is a token");
        }
        app.ok(&["sync", "--check"]);
    }
    // The class of `background` has the text that it had, so a plugin that reads every colour gets the same.
    let every = colored("", COLORS, "  plugins: [({ theme }) => theme(\"colors\")],\n");
    let app = App::with("needed-all", CONFIG, &every, "bg-background");
    assert!(app.ok(&["init"]).contains("1 name stays in tailwind.config.js: colors.brand. "));
}

#[test]
fn an_app_keeps_its_look_when_all_of_it_stays_in_the_config() {
    let made = themed("    extend: { colors: palette() },\n");
    let spread = colored("        ...shared,\n", "        brand: \"#f97316\",\n", "");
    let plugin = themed("    extend: {},\n").replace("\n};", "\n  plugins: [require(\"@acme/ui\")],\n};");
    for (i, config) in [made, spread, plugin].iter().enumerate() {
        let app = App::with(&format!("look-{i}"), CONFIG, config, "bg-brand");
        app.write(CSS, "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n");
        assert!(!app.ok(&["init"]).contains("no colours of its own"), "{config}");
        assert!(!app.read(CSS).contains("body {"), "{}", app.read(CSS));
        assert_eq!(app.read(CONFIG).replace(LINE, ""), *config);
    }
}

#[test]
fn colours_that_are_whole_stay_whole() {
    let theme = "    colors: { background: \"var(--background)\", primary: \"var(--primary)\", white: \"#fff\" },\n    extend: {},\n";
    let app = App::with("whole", CONFIG, &themed(theme), "bg-background text-primary");
    let colors = ":root { --background: oklch(1 0 0); --primary: #f97316; }\n.dark { --background: oklch(0.145 0 0); }\n";
    app.write(CSS, &format!("@tailwind base;\n@tailwind utilities;\n{colors}"));
    app.ok(&["init"]);
    // Without this group, Tailwind's own colours would come back.
    assert_eq!(app.read(CONFIG), themed("    colors: { white: \"#fff\" },\n    extend: {},\n").replace("  darkMode", &format!("{LINE}  darkMode")));
    for (name, want) in [("background", "var(--background)"), ("primary.DEFAULT", "var(--primary)"), ("destructive.DEFAULT", "var(--destructive)")] {
        assert_eq!(app.class("colors", name).as_deref(), Some(want), "{name}");
    }
    let css = app.read(CSS);
    // There is no `@layer` around the variables, because there was none.
    assert!(css.starts_with("@tailwind base;\n@tailwind utilities;\n/* trueline:start */\n"), "{css}");
    assert!(css.contains("\n  --background: oklch(1 0 0);\n") && css.contains("\n  --primary: #f97316;\n"), "{css}");
    let words = app.read("AGENTS.md");
    assert!(words.contains("a colour is `var(--primary)`") && !words.contains("hsl("), "{words}");
}

#[test]
fn a_colour_with_an_opacity_of_its_own_goes_on_without_another_one() {
    // Tailwind has no `--tw-bg-opacity` in the class of such a colour, so `bg-opacity-50` does nothing to it.
    let colors = "        sea: \"rgb(14 165 233 / 100%)\",\n        old: \"hsla(24, 95%, 53%, 1)\",\n        leaf: \"#22c55eff\",\n        sun: \"#facc15\",\n";
    let app = App::with("opacity", CONFIG, &colored("", colors, ""), "bg-sea bg-old bg-leaf bg-sun bg-opacity-50");
    assert!(app.ok(&["init"]).contains("4 names from tailwind.config.js"));
    for name in ["sea", "old", "leaf"] {
        assert_eq!(app.class("colors", name), Some(format!("hsl(var(--color-{name}))")));
    }
    assert_eq!(app.class("colors", "sun").as_deref(), Some("hsl(var(--color-sun) / <alpha-value>)"));
}

#[test]
fn a_class_that_the_config_decides_belongs_to_no_token() {
    let brand = "        brand: \"#f97316\",\n";
    let own = |colors: &str| format!("const colors = require(\"tailwindcss/colors\");\n{}", colored("", colors, ""));
    // The config, words that would be wrong, and some that are right.
    for (i, (config, wrong, right)) in [
        // A text or a function in the place of a group leaves nothing of that group.
        (colored("", "        accent: \"#f9731680\",\n", ""), &["text-accent-foreground", "bg-accent-pressed"][..], &["text-ui-accent-foreground", "bg-primary-hover"][..]),
        (colored("", "        primary: withOpacity(\"--primary\"),\n", ""), &["bg-primary", "bg-primary-hover"], &["bg-ui-primary", "bg-ui-primary-hover", "bg-secondary"]),
        // Nobody knows the names in these without running them.
        (colored("        ...shared,\n", brand, ""), &["bg-primary", "bg-success"], &["bg-ui-primary", "bg-ui-success"]),
        (themed("    extend: { colors: palette() },\n"), &["bg-primary", "bg-success"], &["bg-ui-primary", "bg-ui-success"]),
        (colored("", brand, "  plugins: [require(\"@acme/ui\")],\n"), &["bg-primary", "bg-success"], &["bg-ui-primary", "bg-ui-success", "rounded-full"]),
        // Tailwind has this corner itself, and not in an app that has its own list of them.
        (themed("    borderRadius: { none: \"0\", lg: \"0.75rem\" },\n"), &["rounded-full"], &["rounded-ui-full", "rounded-lg", "bg-primary"]),
        // What Tailwind has itself is known.
        (own("        ...colors,\n        brand: \"#f97316\",\n"), &["bg-ui-primary"], &["bg-primary", "bg-success", "bg-brand"]),
    ]
    .into_iter()
    .enumerate()
    {
        let app = App::with(&format!("decides-{i}"), CONFIG, &config, "p-4");
        app.write(CSS, "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n");
        let said = app.ok(&["init"]);
        let words = classes(&app.read("AGENTS.md"));
        for class in wrong {
            assert!(!words.contains(*class), "{class} in {config}");
        }
        for class in right {
            assert!(words.contains(*class), "{class} in {config}");
        }
        // Every word in the table is a class that Tailwind makes.
        let [own, preset] = [CONFIG, PRESET].map(|file| Config::read(&app.read(file)).unwrap());
        let theme = names(&theme(&[&own, &preset]));
        let known: BTreeSet<&str> = theme.iter().filter_map(|n| namespace(&n.variable)).map(|(_, name)| name).collect();
        for class in words.iter().filter(|c| !c.starts_with("transition-")) {
            let name = class.trim_start_matches("max-").trim_start_matches("min-").split_once('-').unwrap().1;
            assert!(known.contains(name), "{class} in {config}");
        }
        assert_eq!(said.contains("for tailwind.config.js and its plugins to decide"), right[0].contains("-ui-") || right[1].contains("-ui-"), "{said}");
        app.ok(&["sync", "--check"]);
    }

    // Code that uses a class of the plugin is no code with a class that means nothing.
    let app = App::with("decides-in-code", CONFIG, &colored("", brand, "  plugins: [require(\"@acme/ui\")],\n"), "bg-primary");
    let said = app.ok(&["init"]);
    assert!(said.contains("its plugins to decide") && !said.contains("does not set"), "{said}");
    assert!(classes(&app.read("AGENTS.md")).contains("bg-ui-primary"));
}

#[test]
fn sync_writes_its_own_part_of_the_stylesheet_only() {
    let app = App::new("sync");
    app.ok(&["init"]);
    let (css, preset) = (app.read(CSS), app.read(PRESET));
    let more = css.replace("@layer base {\n  * {", "/* Ours. */\n@layer base {\n  * {") + ".mine { color: hsl(var(--primary)) }\n";
    app.write(CSS, &more);
    app.ok(&["sync", "--check"]);

    // A new value goes to the stylesheet, a new name to the preset too.
    let mut tokens: Value = serde_json::from_str(&app.read(SEMANTIC)).unwrap();
    tokens["color"]["action"]["primary"]["bg"]["$value"] = json!({ "colorSpace": "hsl", "components": [262, 83, 58] });
    tokens["custom"]["radius-sheet"] = json!({ "$type": "dimension", "$value": { "value": 20, "unit": "px" } });
    app.write(SEMANTIC, &tokens.to_string());
    let (code, said) = app.run(&["sync", "--check"]);
    assert!(code == 1 && said.contains("src/index.css is out of date") && said.contains("trueline.preset.cjs is out of date"), "{said}");
    app.ok(&["sync"]);
    let want = more.replace("--primary: 24.6 95% 53.1%", "--primary: 262 83% 58%").replace("    --radius-sm:", "    --radius-sheet: 20px;\n    --radius-sm:");
    assert_eq!(app.read(CSS), want);
    assert_eq!(app.class("borderRadius", "sheet").as_deref(), Some("var(--radius-sheet)"));

    app.edit(CSS, "    --radius-sheet: 20px;", "    --radius-sheet: 30px;");
    let (code, said) = app.run(&["sync", "--check"]);
    assert!(code == 1 && said.contains("src/index.css was edited by hand"), "{said}");
    assert!(app.findings().contains(&"generated-edited src/index.css".to_string()), "{:?}", app.findings());
    app.ok(&["sync"]);
    assert_eq!(app.read(CSS), want);
    assert_ne!(app.read(PRESET), preset);

    let torn = want.replace("/* trueline:end */", "");
    app.write(CSS, &torn);
    let (code, said) = app.run(&["sync"]);
    assert!(code == 2 && said.contains("src/index.css has no `/* trueline:end */` behind the part that Trueline wrote"), "{said}");
    assert!(app.run(&["check"]).1.contains("This file has no `/* trueline:end */` behind the part that Trueline wrote. Put that line back, and run `trueline sync`."));
    assert_eq!(app.read(CSS), torn);
}

#[test]
fn a_stylesheet_that_moved_is_not_made_again() {
    let app = App::new("moved");
    app.ok(&["init"]);
    let css = app.read(CSS);
    fs::rename(app.0.join(CSS), app.0.join("src/app.css")).unwrap();
    let (code, said) = app.run(&["sync"]);
    assert!(code == 2 && said.contains("src/index.css is not there any more") && said.contains("Nothing was written"), "{said}");
    assert!(!app.0.join(CSS).exists());
    app.edit("design/trueline.json", CSS, "src/app.css");
    app.ok(&["sync"]);
    assert!(app.read("src/app.css") == css && !app.0.join(CSS).exists());
    app.ok(&["check"]);
}

#[test]
fn the_page_keeps_its_font_when_the_config_has_none_for_it() {
    // For a theme without `sans` and `mono`, the base rules of Tailwind write these lists out themselves. They would take
    // a token of that name instead, so the tokens have another one. New components look like the page all the same.
    let sans = "ui-sans-serif, system-ui, sans-serif, \"Apple Color Emoji\", \"Segoe UI Emoji\", \"Segoe UI Symbol\", \"Noto Color Emoji\"";
    let mono = "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, \"Liberation Mono\", \"Courier New\", monospace";
    let config = themed("    fontFamily: { brand: [\"Lora\", \"serif\"] },\n");
    for (i, classes) in ["font-brand", "font-brand font-sans font-mono"].into_iter().enumerate() {
        let app = App::with(&format!("page-font-{i}"), CONFIG, &config, classes);
        app.write(CSS, "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n");
        app.ok(&["init"]);
        let css = app.read(CSS);
        for line in [format!("--font-ui-sans: {sans};"), format!("--font-ui-mono: {mono};"), "--font-body: var(--font-ui-sans);".into()] {
            assert!(css.contains(&line), "{line} is not in {css}");
        }
        assert_eq!([app.class("fontFamily", "sans"), app.class("fontFamily", "mono")], [None, None]);
        assert_eq!(app.class("fontFamily", "ui-sans").as_deref(), Some("var(--font-ui-sans)"));
        app.ok(&["sync", "--check"]);
    }
}

#[test]
fn a_font_with_those_of_tailwind_behind_it_follows_its_token() {
    let app = App::new("font");
    app.ok(&["init"]);
    app.edit(SEMANTIC, "\"Inter\"", "\"Georgia\"");
    app.ok(&["sync"]);
    assert!(app.read(CSS).contains("    --font-sans: Georgia, ui-sans-serif, system-ui, "), "{}", app.read(CSS));

    // Code sets this variable on the page, so the class reads it there until the token says something else.
    let app = App::new("font-of-the-page");
    app.edit(CONFIG, "\"Inter\"", "\"var(--font-sans)\"");
    app.ok(&["init"]);
    let class = || app.class("fontFamily", "sans").unwrap();
    assert!(class().starts_with("var(--font-sans), ui-sans-serif, ") && !app.read(CSS).contains("--font-sans:"), "{}", class());
    app.edit(SEMANTIC, "\"var(--font-sans)\"", "\"Georgia\"");
    app.ok(&["sync"]);
    assert!(class() == "var(--font-sans)" && app.read(CSS).contains("    --font-sans: Georgia, ui-sans-serif, "), "{}", class());

    // Only the app knows what is behind this one, so its class stays in the config.
    let app = App::new("font-made");
    app.edit(CONFIG, "...fontFamily.sans", "...fallback");
    app.ok(&["init"]);
    assert!(app.read(CONFIG).contains("fontFamily: { sans: [\"Inter\", ...fallback] },"));
}

#[test]
fn restyle_changes_the_values_and_keeps_the_names() {
    let app = App::new("restyle");
    app.ok(&["init"]);
    let config = app.read(CONFIG);
    app.ok(&["restyle", "gazette"]);
    let css = app.read(CSS);
    let primary: Vec<String> = declarations(&css).into_iter().filter(|d| d.name == "--primary").map(|d| d.value).collect();
    let is_number = |v: &String| v.starts_with(|c: char| c.is_ascii_digit()) && !v.starts_with("24.6 ");
    assert!(!primary.is_empty() && primary.iter().all(is_number), "{primary:?}");
    assert_eq!(app.class("colors", "primary.DEFAULT").as_deref(), Some("hsl(var(--primary))"));
    assert_eq!(app.class("colors", "brand.500").as_deref(), Some("hsl(var(--color-brand-500) / <alpha-value>)"));
    assert_eq!(app.read(CONFIG), config);
    app.ok(&["sync", "--check"]);
}

#[test]
fn check_knows_the_names_in_the_config_and_the_preset() {
    let app = App::new("check");
    app.ok(&["init"]);
    assert_eq!(app.findings(), ["font-missing Inter", "text-size text-sm"]);
    app.write(
        "src/total.tsx",
        "export const Total = () => <p className=\"max-w-text bg-[hsl(var(--primary))] border-[var(--foreground)] ring-[hsl(var(--nope))] w-[41px]\">1</p>;\n",
    );
    let new = ["token-syntax bg-[hsl(var(--primary))]", "token-syntax border-[var(--foreground)]", "unknown-token --nope", "raw-size w-[41px]"];
    let found = app.findings();
    assert!(new.iter().all(|want| found.iter().any(|f| f == want)) && found.len() == 6, "{found:?}");
    // The first one looks the same. The other shows nothing today.
    app.run(&["check", "--fix"]);
    assert!(app.read("src/total.tsx").contains("max-w-text bg-primary border-[var(--foreground)]"), "{}", app.read("src/total.tsx"));

    // Tailwind says nothing about these. The first three work, and the others make no CSS.
    app.write("src/total.tsx", "export const Total = () => <p className=\"bg-primary/90 shadow-sm p-4 bg-primry shadow-xs p-13 aria-invalid:p-4 border-(--border)\">1</p>;\n");
    let found = app.findings();
    let dead: Vec<_> = found.iter().filter_map(|f| f.strip_prefix("unknown-token ")).collect();
    assert_eq!(dead, ["bg-primry", "shadow-xs", "p-13", "aria-invalid:p-4", "border-(--border)"]);

    // With a plugin that can have names of its own, only what came with Tailwind 4 is certain.
    let unchecked = || serde_json::from_str::<Value>(&app.run(&["check", "--json"]).1).unwrap()["apps"][0]["unchecked"].clone();
    assert_eq!(unchecked(), Value::Null);
    app.edit(CONFIG, "plugins: [", "plugins: [require(\"daisyui\"), ");
    assert_eq!(unchecked(), "Not every class name was looked up, because `daisyui` in tailwind.config can add names.");
    let found = app.findings();
    assert_eq!(found.iter().filter_map(|f| f.strip_prefix("unknown-token ")).collect::<Vec<_>>(), ["border-(--border)"]);
}

#[test]
fn what_needs_tailwind_4_says_so() {
    let app = App::new("add");
    app.ok(&["init"]);
    let files = app.files();
    for args in [&["add", "button"][..], &["add", "--list"], &["new", "price-tag"], &["check", "--render"]] {
        let (code, said) = app.run(args);
        assert_eq!((code, said.trim()), (2, "trueline: this app uses Tailwind 3, and the components need Tailwind 4. Tokens and checks work here"), "{args:?}");
    }
    assert!(app.files() == files);
    for file in ["AGENTS.md", "DESIGN.md", ".claude/skills/trueline/SKILL.md"] {
        let text = app.read(file);
        assert!(!["trueline add", "trueline new", "--render", "pointer-coarse:"].iter().any(|w| text.contains(w)), "{file}");
    }
    assert!(app.read("AGENTS.md").contains("a colour is `hsl(var(--primary))`"));
}

#[test]
fn the_class_helper_follows_the_version_of_tailwind_merge() {
    let app = App::new("merge");
    assert!(app.read("package.json").contains("\"tailwind-merge\": \"^2.6.0\""));
    app.ok(&["init"]);
    let helper = app.read("src/lib/trueline.ts");
    assert!(helper.contains("extendTailwindMerge<string, string>({") && helper.contains("borderRadius: ["), "{helper}");
    // Someone updates the package. The types of the old helper do not fit it.
    app.edit("package.json", "^2.6.0", "^3.4.0");
    let (code, said) = app.run(&["sync", "--check"]);
    assert!(code == 1 && said.contains("src/lib/trueline.ts is out of date"), "{said}");
    // The check says the same as `sync --check`, before and after.
    let stale = "generated-stale src/lib/trueline.ts".to_string();
    assert!(app.findings().contains(&stale));
    app.ok(&["sync"]);
    let helper = app.read("src/lib/trueline.ts");
    assert!(helper.contains("extendTailwindMerge({") && helper.contains("radius: [") && !helper.contains("borderRadius"), "{helper}");
    assert!(!app.findings().contains(&stale));
    // Only the package that is installed says the version here.
    app.edit("package.json", "\"^3.4.0\"", "\"catalog:\"");
    app.write("node_modules/tailwind-merge/package.json", "{ \"version\": \"3.4.0\" }");
    app.ok(&["sync", "--check"]);
    assert!(!app.findings().contains(&stale));

    let old = App::new("merge-1");
    old.edit("package.json", "^2.6.0", "^1.14.0");
    let said = old.ok(&["init"]);
    assert!(said.contains("This app has tailwind-merge 1") && said.contains("npm install tailwind-merge@2"), "{said}");
    assert!(!old.has("src/lib/trueline.ts") && old.read("src/lib/utils.ts").contains("twMerge"));
    old.ok(&["sync", "--check"]);
}

#[test]
fn names_that_are_in_use_go_around() {
    const CART: &str = "src/components/cart.tsx";
    // The file, what is changed in it, the name that the app has for something else, and the one that the token gets.
    for (i, (file, from, to, old, new)) in [
        // A variable that nothing sets, in the config and in code.
        (CONFIG, "\"hsl(var(--border))\"", "\"hsl(var(--link))\"", "--link", "--ui-link"),
        (CART, "font-code", "font-code w-[var(--spacing-gutter)]", "--spacing-gutter", "--spacing-ui-gutter"),
        // A font that code sets, and that no class has.
        ("src/theme.ts", "export", "const inter = Inter({ variable: \"--font-serif\" });\nexport", "--font-serif", "--font-ui-serif"),
        // A class that does nothing.
        (CART, "font-code", "font-code bg-popover", "--popover", "--ui-popover"),
        (CART, "font-code", "font-code rounded-card", "--radius-card", "--radius-ui-card"),
    ]
    .into_iter()
    .enumerate()
    {
        let app = App::new(&format!("around-{i}"));
        app.edit(file, from, to);
        let css = app.read(CSS);
        let said = app.ok(&["init"]);
        let after = app.read(CSS);
        assert_eq!(values(&css, &css), values(&after, &css), "{to}");
        assert!(!after.contains(&format!("  {old}:")) && after.contains(&format!("  {new}:")), "{to}: {after}");
        assert!(said.contains("Your code uses names that your theme does not set"), "{said}");
        app.ok(&["sync", "--check"]);
    }
}

#[test]
fn an_app_that_starts_dark() {
    let app = App::new("starts-dark");
    let css = app.read(CSS);
    let (start, dark) = (css.find("  :root {").unwrap(), css.find("  .dark {").unwrap());
    let end = dark + css[dark..].find("  }\n").unwrap() + 4;
    // Dark is what the page has, and light goes on top.
    let (light, night) = (&css[start..dark], &css[dark..end]);
    let page = light.replace("  }\n", "") + night.split_once('\n').unwrap().1;
    app.write(CSS, &format!("{}{page}\n{}{}", &css[..start], light.replace(":root", ".light"), &css[end..]));
    app.write("src/theme.ts", "export const setTheme = (name: string) => document.documentElement.classList.toggle(\"light\", name === \"light\");\n");
    app.ok(&["init"]);
}

/// Tailwind leaves out a rule in a layer when nothing mentions its class. The tokens would bring it back where the same theme
/// has another selector.
#[test]
fn a_theme_can_be_there_because_of_the_safelist() {
    for (i, (list, works)) in [
        ("", false), ("[\"theme-party\"]", true), ("[{ pattern: /bg-muted/ }, \"theme-party\"]", true), ("[\"flex theme-party\"]", true), ("kept", true),
        // A pattern is for the classes that Tailwind makes itself.
        ("[{ pattern: /theme-party/ }]", false),
    ].into_iter().enumerate() {
        let list = if list.is_empty() { String::new() } else { format!("safelist: {list}, ") };
        let app = App::new(&format!("safelist-{i}"));
        app.edit(CSS, "  .dark {", "  .theme-party {\n    --primary: 330 81% 60%;\n  }\n\n  .dark {");
        app.write(CSS, &(app.read(CSS) + "\n[data-theme=\"party\"] {\n  --primary: 330 81% 60%;\n}\n"));
        app.edit(CONFIG, "content: [", &format!("{list}content: ["));
        app.write(CONFIG, &format!("const kept = [\"theme-party\"];\n{}", app.read(CONFIG)));
        let (code, said) = app.run(&["init"]);
        let is_left_out = said.contains("Tailwind leaves `.theme-party` out of the CSS today") && said.contains("Add the class to `safelist` in tailwind.config.js");
        assert_eq!((code == 0, is_left_out, app.has("design")), (works, !works, works), "{list}: {said}");
    }
}

#[test]
fn a_dark_that_follows_something_else_stays() {
    let app = App::new("dark");
    app.edit(CONFIG, "  darkMode: [\"class\"],\n", "");
    app.ok(&["init"]);
    // The dark colours follow a class here, and `dark:` the system. Both go on doing that.
    let settings: Value = serde_json::from_str(&app.read("design/trueline.json")).unwrap();
    assert_eq!(settings["targets"][0]["keep"], json!(["darkMode"]));
    assert!(!app.read(PRESET).contains("darkMode") && !app.read(CONFIG).contains("darkMode"));
    app.ok(&["sync", "--check"]);

    // A section with dark colours is no switch for `dark:`, whatever its class is.
    let config = "module.exports = { content: ['./src/**/*.tsx'], theme: { extend: { colors: { paper: 'var(--paper)', ink: 'var(--ink)' } } } };\n";
    let app = App::with("dark-section", CONFIG, config, "");
    app.write(CSS, "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n:root { --paper: #ffffff; --ink: #1c1917; }
.hero { --paper: #0c0a09; --ink: #fafaf9; }\nbody { background: var(--paper); color: var(--ink); }\n");
    app.write("src/page.tsx", "export const Page = () => <section className=\"hero\"><p className=\"bg-paper text-ink dark:text-red-500\">Shop</p></section>;\n");
    app.ok(&["init"]);
    assert!(!app.read(PRESET).contains("darkMode"), "{}", app.read(PRESET));
    let settings: Value = serde_json::from_str(&app.read("design/trueline.json")).unwrap();
    assert_eq!(settings["targets"][0]["keep"], json!(["darkMode"]));
    app.ok(&["sync", "--check"]);
}

#[test]
fn classes_for_the_dark_theme_give_it_tokens() {
    let card = "<div className=\"rounded-lg border border-line bg-white p-6 dark:bg-coal\"><p className=\"text-ash dark:text-haze\">Open</p></div>";
    let page = format!("export const Page = () => <main className=\"min-h-screen bg-paper text-ink dark:bg-black dark:text-white\">
{}<button className=\"rounded-lg bg-fern px-4 py-2 text-sm text-white dark:bg-foam dark:text-ink\">Save</button></main>;\n", card.repeat(5));
    let css = "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n\n@layer base {\n  :root {\n    --line: 220 13% 91%;\n  }\n}\n";
    let colors = "paper: '#fafaf9', ink: '#1c1917', coal: '#18181b', ash: '#6b6b70', haze: '#a1a1aa', fern: '#0f766e', foam: '#5eead4', line: 'hsl(var(--line))'";
    for (name, dark, switch) in [
        ("system", "", "@media (prefers-color-scheme: dark) {"), ("class", "darkMode: 'class', ", ".dark {"),
        ("mode", "darkMode: ['selector', '[data-mode=\"dark\"]'], ", "[data-mode=\"dark\"] {"),
    ] {
        let config = format!("module.exports = {{ {dark}content: ['./src/**/*.tsx'], theme: {{ extend: {{ colors: {{ {colors} }} }} }} }};\n");
        let app = App::with(&format!("dark-{name}"), CONFIG, &config, "");
        app.write("src/page.tsx", &page);
        // In the layer Tailwind would leave a block for `.dark` out, because no file has that word on its own.
        fs::remove_file(app.0.join("src/theme.ts")).unwrap();
        app.write(CSS, css);
        let said = app.ok(&["init"]);
        assert!(said.contains("the main button is --color-fern (used once)") && said.contains("buttons are 36px high"), "{said}");
        assert!(said.contains("in dark the main button is --color-foam, the page is --color-black"), "{said}");
        let css = app.read(CSS);
        assert!(css.lines().any(|l| l.trim() == switch), "the tokens turn dark when the classes do: {css}");
        assert_eq!(css.contains("@layer base"), name != "class", "{css}");
        let all = values(&css, "a { --primary: 1; --color-fern: 1; --color-foam: 1 }");
        let value = |mode: &str, name: &str| &all[&(mode.to_string(), name.to_string())];
        assert_eq!((value("light", "--primary"), value("dark", "--primary")), (value("light", "--color-fern"), value("light", "--color-foam")));
        assert!(app.ok(&["check"]).contains("0 blocking"));
    }
    // Only running the config tells, so nothing is said about dark.
    let app = App::with("dark-code", CONFIG, &format!("module.exports = {{ darkMode: process.env.DARK, content: ['./src/**/*.tsx'], theme: {{ extend: {{ colors: {{ {colors} }} }} }} }};\n"), "");
    app.write("src/page.tsx", &page);
    app.write(CSS, css);
    let said = app.ok(&["init"]);
    assert!(said.contains("the main button is --color-fern") && !said.contains("dark"), "{said}");
}

#[test]
fn what_code_reads_out_of_the_config_stays_there() {
    let app = App::new("reader");
    app.edit("src/theme.ts", "export", "import config from \"../tailwind.config.js\";\nexport const brand = config.theme.extend.colors.brand;\nexport");
    app.edit(CONFIG, "export default {", "module.exports = {");
    let config = app.read(CONFIG);
    let said = app.ok(&["init"]);
    assert_eq!(app.read(CONFIG), config.replace("module.exports = {\n", &format!("module.exports = {{\n{LINE}")));
    assert!(said.contains("stay in tailwind.config.js: ") && said.contains("src/theme.ts reads them there."), "{said}");
    app.ok(&["sync", "--check"]);
}

#[test]
fn an_app_without_a_theme_gets_everything() {
    let config = "module.exports = {\n  content: [\"./src/**/*.tsx\"],\n  theme: {\n    extend: {},\n  },\n  plugins: [],\n};\n";
    let app = App::with("plain", CONFIG, config, "flex p-4 dark:hidden");
    app.write(CSS, "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n");
    let said = app.ok(&["init"]);
    assert!(!said.contains("moved to design/tokens"), "{said}");
    assert_eq!(app.read(CONFIG), config.replace("  content", &format!("{LINE}  content")));
    let css = app.read(CSS);
    assert!(css.starts_with("@tailwind base;\n@tailwind components;\n@tailwind utilities;\n\n/* trueline:start */\n"), "{css}");
    assert!(css.contains("@apply bg-background text-foreground text-body-md;") && css.contains("  --background: 0 0% 100%;\n"), "{css}");
    // The page uses `dark:`, which follows the system here, so the dark colours do too.
    assert!(app.read(PRESET).contains("  darkMode: \"media\",\n") && css.contains("@media (prefers-color-scheme: dark) {\n  :root {\n"), "{css}");
    app.ok(&["sync", "--check"]);
    assert!(app.ok(&["check"]).contains("0 blocking"));
}
