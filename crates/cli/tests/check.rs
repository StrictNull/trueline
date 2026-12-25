//! `trueline check` in a project that has adopted Trueline: a copy of `fixtures/adopted` with the
//! default tokens and freshly generated files.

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

#[test]
fn raw_values_and_invented_names() {
    let app = App::new("names");
    app.edit("src/orders.tsx", "gap-stack-md p-gutter", "gap-stack-mdd p-gutter bg-primry text-brand-600 rounded-(--primitive-x) bg-(--primitive-brand-600)");
    let line = app.line("src/orders.tsx", "bg-primry");
    let at = |rule: &str, found: &str| format!("{rule}! src/orders.tsx:{line} {found}");
    assert_eq!(app.findings(&[]), [
        at("unknown-token", "gap-stack-mdd"), at("unknown-token", "bg-primry"), at("private-token", "text-brand-600"),
        at("unknown-token", "--primitive-x"), at("private-token", "--primitive-brand-600"),
    ]);
    let findings = app.json(&[])["findings"].take();
    assert_eq!(findings[0]["fix"]["replace"], "gap-stack-md");
    assert_eq!(findings[1]["fix"]["replace"], "bg-primary");
}

#[test]
fn contrast_comes_from_the_tokens() {
    let app = App::new("contrast");
    // Only wrong in dark mode, and set in the file for dark mode.
    app.edit(DARK, "\"$value\": \"{primitive.neutral.300}\"", "\"$value\": \"{primitive.neutral.600}\"");
    app.sync();
    let line = app.line(DARK, "\"muted\"");
    let got = app.findings(&[]);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with(&format!("contrast-text! {DARK}:{line} color.text.muted on color.surface.")) && got[0].contains("(dark"), "{got:?}");
    assert_eq!(app.json(&[])["findings"][0]["fix"]["by"], "person");
    // Nobody sees dark mode, so it only warns.
    fs::remove_file(app.0.join("src/theme.ts")).unwrap();
    let got = app.findings(&[]);
    assert!(got.len() == 1 && got[0].starts_with("contrast-text design/"), "{got:?}");
    assert_eq!(app.run(&[]).status.code(), Some(0));
}

/// A theme that nobody sees only warns. What shows it is not the same where a page starts light and where it starts dark.
#[test]
fn what_turns_the_other_theme_on() {
    let light = ":root { --page: #ffffff; --ink: #333333; }\n.dark { --page: #000000; }\n";
    let dark = ":root { --page: #000000; --ink: #cccccc; }\n.light { --page: #ffffff; }\n";
    for (name, theme, more, code, is_seen) in [
        ("light", light, "", "", false),
        ("light-system", light, "@media (prefers-color-scheme: dark) { :root { --page: #000000; } }", "", true),
        ("light-other", light, "@media (prefers-color-scheme: light) { :root { --shade: #0001; } }", "", false),
        ("light-switch", light, "", "document.documentElement.classList.toggle('dark')", true),
        ("light-badge", light, "", "document.body.classList.add('is-locked', tone === \"light\")", false),
        // The wrapper that shadcn adds, and a page that gets its class or its attribute from the code.
        ("light-package", light, "", "import { ThemeProvider as NextThemesProvider } from \"next-themes\";\nexport const show = (props: object) => <NextThemesProvider {...props} />;", true),
        ("light-class", light, "", "return <html className={tone === \"dark\" ? \"dark\" : \"\"} />", true),
        ("light-named", light, "", "return <body className={`wide ${theme}`} />", true),
        ("light-data", light, "", "return <html data-theme={tone} />", true),
        ("light-lang", light, "", "return <html lang={tone} className={tone ? \"wide\" : \"\"} />", false),
        ("dark", dark, "", "", false),
        ("dark-system", dark, "@media (prefers-color-scheme: light) { :root { --page: #ffffff; } }", "", true),
        ("dark-switch", dark, "", "document.documentElement.classList.toggle(\"light\")", true),
        ("dark-data", dark, "", "document.documentElement.dataset.mode = `light`", true),
        ("dark-other", dark, "", "document.body.classList.toggle('highlight')", false),
    ] {
        let app = App(std::env::temp_dir().join(format!("trueline-check-shows-{name}-{}", std::process::id())));
        let _ = fs::remove_dir_all(&app.0);
        app.write("package.json", "{ \"name\": \"shop\", \"dependencies\": { \"react\": \"^19.0.0\", \"tailwindcss\": \"^4.1.0\" } }");
        let own = "@import \"tailwindcss\";\n@custom-variant dark (&:is(.dark *));\n@theme inline { --color-page: var(--page); --color-ink: var(--ink); }\n";
        app.write("src/index.css", &format!("{own}{theme}{more}\n"));
        app.write("src/page.tsx", "export const Page = () => <main className=\"bg-page text-ink\">Shop</main>;\n");
        let whole = if code.starts_with("import") { code.to_string() } else { format!("export const show = (tone: string) => {{ {code} }};\n") };
        app.write("src/show.tsx", &whole);
        let got = app.findings(&[]);
        assert!(got.len() == 1 && got[0].starts_with(if is_seen { "contrast-text! src/page.tsx" } else { "contrast-text src/page.tsx" }), "{name}: {got:?}");
    }
}

/// A brand is a setting on top of light and dark. It can be on any part of a page, and nobody sees its dark look in an app
/// that turns on no dark mode.
#[test]
fn a_brand_counts_where_people_see_it() {
    let app = App::new("brand");
    let brand = |step: &str| {
        app.brand(json!({ "text": { "muted": { "$value": format!("{{primitive.neutral.{step}}}") } } }));
        app.findings(&[])
    };
    for is_seen in [true, false] {
        if !is_seen {
            fs::remove_file(app.0.join("src/theme.ts")).unwrap();
        }
        // Too dark on a dark page, and too light on a light one.
        let got = brand("600");
        let blocks = if is_seen { "!" } else { "" };
        assert!(got.len() == 1 && got[0].starts_with(&format!("contrast-text{blocks} ")) && got[0].ends_with(" (dark, festival brand)"), "{got:#?}");
        let got = brand("400");
        assert!(got.len() == 1 && got[0].starts_with("contrast-text! ") && got[0].ends_with(" (light, festival brand)"), "{got:#?}");
    }
    // A brand can point at a colour in the other way that token files have for it.
    app.brand(json!({ "text": { "muted": { "$ref": "#/primitive/neutral/400" } } }));
    let got = app.findings(&[]);
    assert!(got.len() == 1 && got[0].ends_with(" (light, festival brand)"), "{got:#?}");
    // One that a class turns on is a setting too. Nobody sees its light look on a page that is always dark.
    app.edit("design/tokens.resolver.json", "\"brand\": {", "\"brand\": { \"$extensions\": { \"dev.trueline\": { \"selectors\": { \"festival\": \".festival\" } } },");
    app.sync();
    app.write("src/note.tsx", "export const Note = () => <p className=\"bg-accent text-muted-foreground\">A note</p>;\n");
    app.edit("index.html", "<html lang=\"en\">", "<html lang=\"en\" class=\"dark\">");
    let got = app.findings(&["--rule", "contrast-text"]);
    assert!(app.read(CSS).contains(".festival {") && got.len() == 2 && got.iter().all(|f| f.starts_with("contrast-text ")), "{got:#?}");
}

/// An app without Trueline that starts dark. Its light look with a brand or with more contrast counts like any other.
#[test]
fn a_brand_in_an_app_that_starts_dark() {
    let (dark, light) = ("--background: #000000; --foreground: #eeeeee; --muted: #222222; --primary: #dddddd;", "--background: #ffffff; --foreground: #333333; --muted: #f5f5f5; --primary: #333333;");
    let names = ["background", "foreground", "muted", "primary"].map(|n| format!("--color-{n}: var(--{n});")).concat();
    for (i, start) in [format!(":root {{ {light} }}\n.dark {{ {dark} }}"), format!(":root, .dark {{ {dark} }}\n.light {{ {light} }}"), format!(":root {{ {dark} }}\n.light {{ {light} }}")].iter().enumerate() {
        for (block, mode) in [("[data-brand=\"festival\"]", "brand-festival"), ("[data-contrast=\"more\"]", "contrast-more")] {
            let app = App(std::env::temp_dir().join(format!("trueline-check-start-{i}-{mode}-{}", std::process::id())));
            let _ = fs::remove_dir_all(&app.0);
            app.write("package.json", "{ \"name\": \"shop\", \"dependencies\": { \"react\": \"^19.0.0\", \"tailwindcss\": \"^4.1.0\" } }");
            app.write("src/toggle.ts", "export const toggle = () => document.documentElement.classList.toggle(\"light\");\n");
            app.write("src/card.tsx", "export const Card = () => <p className=\"bg-muted text-primary\">Hello</p>;\n");
            let found = |name: &str| {
                let own = format!("@import \"tailwindcss\";\n@custom-variant dark (&:is(.dark *));\n{start}\n{block} {{ --{name}: #bbbbbb; }}\n@theme inline {{ {names} }}\n");
                app.write("src/index.css", &own);
                let report = app.json(&["--rule", "contrast-text"]);
                let all = report["findings"].as_array().unwrap().iter().map(|f| format!("{} {} {}", f["level"], f["found"], f["message"])).collect::<Vec<_>>();
                assert_eq!(all.len(), 1, "{own}{all:#?}");
                all[0].clone()
            };
            // A pair that the names of the theme say, and one that only a class says.
            assert!(found("foreground").starts_with(&format!("\"block\" \"--foreground on --background ({mode})\"")), "{i} {mode}");
            let got = found("primary");
            assert!(got.starts_with("\"block\" \"text-primary on bg-muted\"") && got.contains(&format!("in {mode} mode")), "{i} {mode}: {got}");
        }
    }
}

/// On a page that is always dark nobody sees a brand in light. The finding about the tokens and the one about the classes say
/// the same.
#[test]
fn a_page_that_is_always_dark() {
    let app = App::new("always-dark");
    fs::remove_file(app.0.join("src/theme.ts")).unwrap();
    app.edit("index.html", "<html lang=\"en\">", "<html lang=\"en\" class=\"dark\">");
    app.brand(json!({ "text": { "muted": { "$value": "{primitive.neutral.400}" } } }));
    let found = |inner: &str| -> Vec<(String, String)> {
        app.write("src/note.tsx", &format!("export const Note = () => {inner};\n"));
        let all = app.json(&["--rule", "contrast-text"])["findings"].take();
        all.as_array().unwrap().iter().map(|f| (f["level"].as_str().unwrap().into(), f["message"].as_str().unwrap().into())).collect()
    };
    let note = "<p className=\"bg-accent text-muted-foreground\">A note</p>";
    let got = found(note);
    let hint = "Nothing in this app turns on light mode, so this is only a warning.";
    assert!(got.len() == 2 && got.iter().all(|(level, said)| level == "warn" && said.ends_with(hint)), "{got:#?}");
    // A part of it can still be light.
    let got = found(&format!("<section className=\"light bg-background text-foreground\">{note}</section>"));
    assert!(got.len() == 2 && got.iter().all(|(level, said)| level == "block" && !said.contains("only a warning")), "{got:#?}");
}

/// A pair of classes is one finding, whatever the number of modes that it fails in.
#[test]
fn a_pair_of_classes_is_named_where_people_see_it() {
    let app = App::new("seen-first");
    fs::remove_file(app.0.join("src/theme.ts")).unwrap();
    // Too faint on a dark page, which nobody sees, and with the brand on a light one.
    app.brand(json!({ "action": { "primary": { "bg": { "$value": "{primitive.brand.500}" } } } }));
    app.write("src/note.tsx", "export const Note = () => <p className=\"bg-muted text-primary\">A note</p>;\n");
    let all = app.json(&["--rule", "contrast-text"])["findings"].take();
    let all: Vec<&Value> = all.as_array().unwrap().iter().filter(|f| f["file"] == "src/note.tsx").collect();
    assert!(all.len() == 1 && all[0]["level"] == "block" && all[0]["message"].as_str().unwrap().contains("in brand-festival mode"), "{all:#?}");
}

/// Whether people have to see the edge of a field is for a person to say, whatever is next to the edge.
#[test]
fn the_edge_of_a_field_only_warns() {
    let app = App::new("edge");
    for field in ["neutral.0", "neutral.300"] {
        app.set(&[("surface/field", field), ("border/control", "neutral.400")]);
        let all = app.json(&["--rule", "contrast-ui"])["findings"].take();
        let edges: Vec<&Value> = all.as_array().unwrap().iter().filter(|f| f["found"].as_str().unwrap().starts_with("color.border.control on ")).collect();
        let is_question = |f: &&Value| f["level"] == "warn" && f["message"].as_str().unwrap().contains("Only required when the border is all that shows where the field is.");
        assert!(!edges.is_empty() && edges.iter().all(is_question), "{field}: {all:#?}");
        // On its own surface it is the worst when that is darker than the page.
        assert_eq!(edges.iter().any(|f| f["found"].as_str().unwrap().contains("color.surface.field")), field == "neutral.300", "{field}: {edges:#?}");
    }
}

#[test]
fn two_themes_are_never_on_at_once() {
    let app = App::new("party");
    let party = json!({ "color": { "$type": "color", "text": { "muted": { "$value": "{primitive.neutral.500}" } } } });
    app.write("design/tokens/modes/party.json", &party.to_string());
    app.edit("design/tokens.resolver.json", "\"dark\": [", "\"party\": [{ \"$ref\": \"tokens/modes/party.json\" }],\n        \"dark\": [");
    app.sync();
    let modes = app.json(&[])["modes"].take();
    let modes: Vec<&str> = modes.as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(modes.contains(&"theme-party") && !modes.iter().any(|m| m.contains("party") && m.contains("dark")), "{modes:?}");
}

#[test]
fn a_colour_that_fails_twice_is_named_where_it_is_worst() {
    let app = App::new("worst");
    let usual = "\"$value\": \"{primitive.neutral.600}\",\n        \"$description\": \"Supporting text.\"";
    app.edit("design/tokens/semantic.json", usual, &usual.replace("600", "500"));
    app.sync();
    let found = || {
        let findings = app.json(&[])["findings"].take();
        let text = |f: &Value, key: &str| f[key].as_str().unwrap().to_string();
        let all = findings.as_array().unwrap().iter().map(|f| (text(f, "found"), text(f, "message")));
        all.filter(|(found, _)| found.contains("(light")).collect::<Vec<_>>()
    };
    let pair = "color.text.muted on color.surface.sunken";
    assert_eq!(found(), [(format!("{pair} (light)"), "Contrast is 4.30:1 and needs 4.5:1.".to_string())]);
    // It fails without the brand too, and there it is less bad. Whoever repairs this one has repaired both.
    app.brand(json!({ "surface": { "sunken": { "$value": "{primitive.neutral.200}" } } }));
    let got = found();
    assert!(got.len() == 1 && got[0].0 == format!("{pair} (light, festival brand)") && got[0].1.starts_with("Contrast is 3."), "{got:#?}");
}

#[test]
fn a_faint_colour_is_known_until_it_gets_worse() {
    let app = App::new("known-colours");
    let usual = "\"$value\": \"{primitive.neutral.600}\",\n        \"$description\": \"Supporting text.\"";
    app.edit("design/tokens/semantic.json", usual, &usual.replace("600", "500"));
    let surface = |name: &str, step: u32| {
        let text = app.read("design/tokens/semantic.json");
        let start = text.find(&format!("\"{name}\": {{\n        \"$value\": \"{{primitive.neutral.")).unwrap();
        let step = format!("\"$value\": \"{{primitive.neutral.{step}}}\"");
        let line = text[start..].lines().nth(1).unwrap().trim_end_matches(',').trim();
        app.write("design/tokens/semantic.json", &format!("{}{}", &text[..start], text[start..].replacen(line, &step, 1)));
        app.sync();
    };
    // What it says about supporting text in light, and whether that stops anybody.
    let said = || {
        let report = app.json(&[]);
        let all = report["findings"].as_array().unwrap().iter().filter(|f| f["found"].as_str().unwrap().starts_with("color.text.muted on color.surface."));
        let one = |f: &Value| format!("{} {}", f["status"].as_str().unwrap(), f["found"].as_str().unwrap().trim_start_matches("color.text.muted on color.surface."));
        (all.filter(|f| f["found"].as_str().unwrap().contains("(light")).map(one).collect::<Vec<_>>(), app.run(&[]).status.code())
    };
    let known = |name: &str, code: i32| (vec![format!("existing {name}")], Some(code));
    app.brand(json!({ "surface": { "sunken": { "$value": "{primitive.neutral.200}" } } }));
    assert_eq!(said(), (vec!["new sunken (light, festival brand)".to_string()], Some(1)));
    app.run(&["--write-baseline"]);
    assert_eq!(said(), known("sunken (light, festival brand)", 0));
    let file = app.read("design/baseline.json");
    assert!(file.contains("\"color.text.muted on color.surface.sunken (light), 3."), "{file}");
    // Without the brand it was there before too.
    app.brand(json!({}));
    assert_eq!(said(), known("sunken (light)", 0));
    // A brand can make the same pair unreadable.
    app.brand(json!({ "text": { "muted": { "$value": "{primitive.neutral.200}" } } }));
    let worse = app.json(&[])["findings"].as_array().unwrap().iter().find(|f| f["status"] == "new").unwrap()["message"].clone();
    assert!(worse.as_str().unwrap().starts_with("Contrast is 1.1") && worse.as_str().unwrap().contains(" It was 3."), "{worse}");
    assert_eq!(said().1, Some(1));
    let out = String::from_utf8(app.run(&["--write-baseline"]).stdout).unwrap();
    assert!(!out.contains("fixed since"), "{out}");
    assert_eq!(said().1, Some(1), "a baseline cannot make room for it");
    // On another background it is new, although the worst one was there before.
    app.brand(json!({}));
    surface("sunken", 200);
    app.run(&["--write-baseline"]);
    surface("raised", 100);
    assert_eq!(said(), (vec!["existing sunken (light)".to_string(), "new raised (light)".into()], Some(1)));
    // Whoever repairs the worst one gets no blame for the next one, when that was there too.
    fs::remove_file(app.0.join("design/baseline.json")).unwrap();
    app.run(&["--write-baseline"]);
    assert_eq!(said(), known("sunken (light)", 0));
    surface("sunken", 50);
    assert_eq!(said(), known("raised (light)", 0));
}

#[test]
fn colours_for_paper_say_nothing_about_the_screen() {
    let app = App(std::env::temp_dir().join(format!("trueline-check-paper-{}", std::process::id())));
    let _ = fs::remove_dir_all(&app.0);
    copy(&fixture("looks/import-print"), &app.0);
    app.write("package.json", "{ \"dependencies\": { \"react\": \"19.0.0\", \"tailwindcss\": \"4.1.0\" } }");
    app.write("src/App.tsx", "export default () => <p className=\"bg-background text-primary\">Page</p>;\n");
    assert_eq!(app.findings(&[]), Vec::<String>::new());
    // On paper this is black on white. On a dark screen it is dark grey on black.
    app.edit("src/theme.css", "--primary: #60a5fa", "--primary: #334155");
    assert_eq!(app.findings(&[]), ["contrast-text src/App.tsx:1 text-primary on bg-background"]);
}

#[test]
fn a_file_that_cannot_be_read_gives_one_finding() {
    let app = App::new("unreadable");
    // Two groups with one name. The first would be gone without a word.
    app.edit("design/tokens/semantic.json", "\"radius\": {", "\"radius\": { \"badge\": { \"$type\": \"dimension\", \"$value\": { \"value\": 1, \"unit\": \"rem\" } } },\n  \"radius\": {");
    let line = app.line("design/tokens/semantic.json", "\"radius\": {") + 1;
    let report = app.json(&[]);
    let findings = report["findings"].as_array().unwrap();
    assert!(findings.len() == 1 && findings[0]["rule"] == "token-invalid", "{findings:#?}");
    let want = format!("has `radius` twice in one group, the second time on line {line}. Only the last one would count, so put the two together");
    assert!(findings[0]["message"].as_str().unwrap().contains(&want), "{findings:#?}");
    // Also when the finding itself is not asked for.
    for args in [&[][..], &["--rule", "contrast-text"]] {
        let said = String::from_utf8(app.run(args).stdout).unwrap();
        assert!(said.contains("Theme contrast was not measured, because a token cannot be used. See token-invalid."), "{said}");
    }
    // Every command says the same.
    let says = |args: &[&str], want: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_trueline")).args(args).current_dir(&app.0).output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.code() == Some(2) && said.contains(want), "{args:?}: {said}");
    };
    says(&["sync"], &want);
    says(&["tokens", "design/tokens.resolver.json"], &format!("design/tokens/semantic.json {want}"));
    let app = App::new("settings-twice");
    app.edit("design/trueline.json", "{", "{\n  \"name\": \"other\",");
    for args in [&["check"][..], &["sync"], &["sync", "--check"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_trueline")).args(args).current_dir(&app.0).output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.code() == Some(2) && said.contains("design/trueline.json has `name` twice in one group"), "{args:?}: {said}");
    }
}

/// Browsers and bundlers read such a file with some wrong letters. Nobody could put the right ones back.
#[test]
fn a_file_in_another_encoding_is_checked_and_not_written() {
    let app = App::new("latin");
    for folder in ["design", "src"] {
        fs::remove_dir_all(app.0.join(folder)).unwrap();
    }
    app.write("src/styles.css", "@import \"tailwindcss\";\n@import \"./brand.css\";\n");
    let latin = |file: &str, text: &str| fs::write(app.0.join(file), text.chars().map(|c| c as u8).collect::<Vec<u8>>()).unwrap();
    latin("src/brand.css", "/* Gr\u{fc}\u{df}e */\n:root { --ink: #111; }\n.a { color: var(--gone); }\n");
    let page = "// Gr\u{fc}\u{df}e\nexport const A = () => <p className=\"p-[1rem] text-(--ink)\">1</p>;\n";
    latin("src/latin.tsx", page);
    app.write("src/plain.tsx", page);
    // This letter stands for one that could not be read, and it can be in a file that is fine.
    app.write("src/mark.tsx", &page.replace('\u{fc}', "\u{fffd}"));
    let mut found = app.findings(&["--rule", "raw-size", "--rule", "unknown-token"]);
    found.sort();
    let size = |name: &str| format!("raw-size! src/{name}.tsx:2 p-[1rem]");
    assert_eq!(found, [size("latin"), size("mark"), size("plain"), "unknown-token! src/brand.css:3 --gone".into()]);

    let before = fs::read(app.0.join("src/latin.tsx")).unwrap();
    let said = String::from_utf8(app.run(&["--fix"]).stdout).unwrap();
    assert!(said.contains("This file is not saved as UTF-8, so `--fix` leaves it. Save it that way first."), "{said}");
    assert_eq!(said.matches("p-[1rem] is now p-4").count(), 2, "{said}");
    assert!(fs::read(app.0.join("src/latin.tsx")).unwrap() == before && app.read("src/plain.tsx") == page.replace("p-[1rem]", "p-4"));
}

/// What is in it can be known problems, and the place that sets a variable.
#[cfg(unix)]
#[test]
fn a_file_that_is_closed_is_named() {
    use std::os::unix::fs::PermissionsExt;
    let app = App::new("closed");
    app.write("src/a.tsx", "export const A = () => <p className=\"bg-primry text-(--ink)\">1</p>;\n");
    app.write("src/b.tsx", "export const B = () => <p className=\"h-(--gone)\">1</p>;\n");
    app.write("src/ink.css", ":root { --ink: #111; }\n.a { top: var(--top); }\n");
    app.run(&["--write-baseline"]);
    let known = app.read("design/baseline.json");
    assert!(["bg-primry", "--gone", "--top"].iter().all(|name| known.contains(name)) && !known.contains("--ink"), "{known}");
    let set = |file: &str, mode: u32| fs::set_permissions(app.0.join(file), fs::Permissions::from_mode(mode)).unwrap();
    for (file, unchecked) in [("src/a.tsx", None), ("src/ink.css", Some("Not every class name was looked up, because `src/ink.css` cannot be opened."))] {
        set(file, 0o000);
        if fs::read(app.0.join(file)).is_ok() {
            return; // Nothing is closed to the administrator of a computer.
        }
        let report = app.json(&[]);
        assert_eq!((&report["unreadable"], &report["unchecked"]), (&json!([file]), &json!(unchecked)));
        assert_eq!(app.findings(&["--rule", "unknown-token"]), Vec::<String>::new(), "nobody knows what {file} sets");
        assert!(String::from_utf8(app.run(&[]).stdout).unwrap().contains(&format!("could not read: {file}")));
        app.run(&["--write-baseline"]);
        set(file, 0o644);
        assert_eq!(app.read("design/baseline.json"), known, "{file}: nothing is repaired");
    }
}

#[test]
fn a_broken_token_is_a_finding_and_a_broken_file_an_error() {
    let app = App::new("broken");
    app.edit("design/tokens/semantic.json", "\"{radius.md}\"", "\"{radius.mdd}\"");
    let got = app.findings(&["--rule", "token-invalid"]);
    // The line with the name of the token, which is above its value.
    assert_eq!(got, [format!("token-invalid! design/tokens/semantic.json:{} radius.control", app.line("design/tokens/semantic.json", "{radius.mdd}") - 1)]);
    // One mistake is one finding, however many tokens use the value, and it is in the file where the mistake is.
    let app = App::new("broken-dark");
    app.edit(DARK, "\"page\": {\n        \"$value\": \"{primitive.neutral.950}\"", "\"page\": {\n        \"$value\": \"{primitive.neutral.951}\"");
    assert_eq!(app.findings(&["--rule", "token-invalid"]), [format!("token-invalid! {DARK}:{} color.surface.page", app.line(DARK, "{primitive.neutral.951}") - 1)]);
    let sync = Command::new(env!("CARGO_BIN_EXE_trueline")).arg("sync").current_dir(&app.0).output().unwrap();
    let said = String::from_utf8_lossy(&sync.stderr).into_owned();
    assert!(said.contains("color.surface.page (dark): points to primitive.neutral.951, which does not exist"), "{said}");
    // Only the numbers count. Somebody who changes the other one would see no change.
    let app = App::new("two-colors");
    let raw = "design/tokens/primitive.json";
    app.edit(raw, "\"components\": [0.556, 0, 0]", "\"components\": [0.556, 0, 0], \"hex\": \"#2563eb\"");
    let line = app.line(raw, "#2563eb");
    let found = &app.json(&[])["findings"][0];
    assert_eq!((&found["file"], &found["found"]), (&json!(raw), &json!("primitive.neutral.500")), "line {line}");
    let want = "`hex` is #2563eb, but `components` are #737373, and only those count. For #2563eb write `\"components\": [0.546, 0.215, 262.88]`.";
    assert!(found["message"].as_str().unwrap().contains(want), "{found}");
    app.write("design/trueline.json", "{");
    let out = app.run(&[]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("design/trueline.json is not valid JSON"));
}

/// Nobody would know that the text is not measured any more.
#[test]
fn a_mistake_in_a_rule_about_contrast_is_a_finding() {
    let app = App::new("contrast-rule");
    let pairs = app.json(&[])["themePairs"].as_u64().unwrap();
    let at = app.line(SEMANTIC, "\"muted\": {");
    let text = app.read(SEMANTIC);
    let (before, after) = text.split_at(text.find("\"muted\": {").unwrap());
    app.write(SEMANTIC, &format!("{before}{}", after.replacen("{ \"on\": \"{color.surface.page}\"", "{ \"on\": \"{color.surface.pagee}\"", 1)));
    // The files of the modes set this colour too, and keep its rules. It is still one mistake.
    assert_eq!(app.findings(&["--rule", "token-invalid"]), [format!("token-invalid! {SEMANTIC}:{at} color.text.muted")]);
    let report = app.json(&[]);
    let message = report["findings"][0]["message"].as_str().unwrap();
    assert_eq!(message, "The contrast of this token cannot be measured: it has to be readable on color.surface.pagee, which does not exist.");
    // The others are measured.
    assert!((pairs - 40..pairs).contains(&report["themePairs"].as_u64().unwrap()), "{pairs}, and now {}", report["themePairs"]);
}

#[test]
fn generated_files_are_left_alone() {
    after("edited", |a| a.edit(CSS, "--radius-full: 9999px", "--radius-full: 99px"), &[&format!("generated-edited! {CSS}:1 {CSS}")]);
    after("stale", |a| a.edit("design/tokens/semantic.json", "\"{radius.xl}\"", "\"{radius.lg}\""), &[
        "generated-stale! DESIGN.md:1 DESIGN.md", &format!("generated-stale! {CSS}:1 {CSS}"),
    ]);
    after("gone", |a| fs::remove_file(a.0.join(HELPER)).unwrap(), &[&format!("generated-stale! {HELPER}:1 {HELPER}")]);
    let forget = |a: &App, file: &str| {
        let mut lock: Value = serde_json::from_str(&a.read("design/lock.json")).unwrap();
        lock["generated"].as_object_mut().unwrap().remove(file);
        a.write("design/lock.json", &lock.to_string());
        fs::remove_file(a.0.join(file)).unwrap();
    };
    // Somebody added an output to the settings and did not run `sync` yet. The class helper comes with the first component.
    after("never", |a| forget(a, "DESIGN.md"), &["generated-stale! DESIGN.md:1 DESIGN.md"]);
    after("no-helper", |a| forget(a, HELPER), &[]);
    // `sync` does not write over a file of somebody else, so it would be no use to ask for it.
    let app = App::new("theirs");
    forget(&app, HELPER);
    app.write(HELPER, "export const mine = 1;\n");
    let all = app.json(&[])["findings"].take();
    let said = all[0]["message"].as_str().unwrap();
    assert!(all.as_array().unwrap().len() == 1 && all[0]["rule"] == "generated-stale" && said.contains("somebody else wrote this one. Rename it"), "{all:#?}");
}

#[test]
fn fix_applies_only_what_looks_the_same() {
    let app = App::new("fix");
    // The scale of a shadcn project, where `p-[1rem]` and `p-4` are the same.
    fs::remove_dir_all(app.0.join("design")).unwrap();
    app.write("src/styles.css", "@import \"tailwindcss\";\n@theme inline { --color-ink: var(--ink); }\n:root { --ink: #111; }\n");
    fs::remove_dir_all(app.0.join("src/styles")).unwrap();
    fs::remove_file(app.0.join(BUTTON)).unwrap();
    let page = |a: &str, b: &str, c: &str| {
        format!("export const A = () => (\n  <p className=\"{a} text-[14px] ml-2\">\n    p-[1rem] <b className=\"{b} {c}\">x</b>\n  </p>\n);\n")
    };
    app.write("src/orders.tsx", &page("md:!-mt-[1rem]", "hover:text-[var(--ink)]/80", "p-[1rem]"));
    let before = app.findings(&[]);
    app.run(&["--write-baseline"]);
    let out = app.run(&["--fix"]);
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(text.contains("fixed  src/orders.tsx:2  md:!-mt-[1rem] is now md:!-mt-4"), "{text}");
    assert_eq!(app.read("design/baseline.json").matches("[1rem]").count(), 0, "what is fixed cannot come back as known");
    assert!(app.read("design/baseline.json").contains("text-[14px]") && !text.contains("--write-baseline"), "{text}");
    fs::remove_file(app.0.join("design/baseline.json")).unwrap();
    assert_eq!(app.read("src/orders.tsx"), page("md:!-mt-4", "hover:text-ink/80", "p-4"));
    // What is left was there before, and nothing is new.
    let left = app.findings(&[]);
    assert_eq!((before.len(), left.len()), (5, 2), "{before:#?} {left:#?}");
    assert!(left.iter().all(|f| before.contains(f)), "{left:#?}");
    let again = app.json(&["--fix"]);
    assert_eq!(again["fixed"], json!([]));

    // Each of these can win from the other, so one has to wait. One run still replaces both, and tells it in order.
    app.write("src/styles.css", "@import \"tailwindcss\";\n@theme inline { --color-ink: var(--ink); --color-line: var(--line); }\n:root { --ink: #111; --line: #ddd; }\n");
    let pair = |a: &str, b: &str| {
        format!("export const B = (p) => (\n  <p className={{cn(\"border\", p.on\n    ? \"{a}\"\n    : \"{b}\")}} />\n);\n")
    };
    for (one, two) in [("ink", "line"), ("line", "ink")] {
        app.write("src/orders.tsx", &pair(&format!("border-[var(--{one})]"), &format!("border-[var(--{two})]")));
        let fixed = app.json(&["--fix"])["fixed"].clone();
        assert_eq!(app.read("src/orders.tsx"), pair(&format!("border-{one}"), &format!("border-{two}")));
        assert_eq!(fixed.as_array().unwrap().iter().map(|f| f["line"].as_u64().unwrap()).collect::<Vec<_>>(), [3, 4]);
    }
}

/// Half of the files with new classes, or a baseline that knows them all, would be a state that nobody made.
#[cfg(unix)]
#[test]
fn a_fix_changes_every_file_or_none() {
    use std::os::unix::fs::PermissionsExt;
    let app = App::new("fix-closed");
    let page = "export const A = () => <p className=\"p-[1rem]\">x</p>;\n";
    let (files, baseline) = (["src/one.tsx", "src/two.tsx"], "design/baseline.json");
    files.iter().for_each(|file| app.write(file, page));
    app.run(&["--write-baseline"]);
    let before = app.read(baseline);
    for closed in ["src/two.tsx", baseline] {
        let set = |mode: u32| fs::set_permissions(app.0.join(closed), fs::Permissions::from_mode(mode)).unwrap();
        set(0o444);
        let out = app.run(&["--fix"]);
        set(0o644);
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.code() == Some(2) && said.contains(&format!("{closed} cannot be written, because you have no permission for it")), "{said}");
        assert_eq!((files.map(|file| app.read(file)), app.read(baseline)), ([page; 2].map(str::to_string), before.clone()), "{closed}");
    }
    app.run(&["--fix"]);
    assert!(files.iter().all(|file| app.read(file).contains("\"p-4\"")) && !app.read(baseline).contains("[1rem]"));
}

/// A program can write code that is nested deeper than anything can read. That file is named, and the others are checked.
#[test]
fn code_that_is_very_deep_stops_nothing() {
    let app = App::new("deep");
    let page = |levels: usize| format!("export const Page = () => {}<p className=\"p-[3px]\" />{};\n", "<b>".repeat(levels), "</b>".repeat(levels));
    app.write("src/made/less.tsx", &page(2000));
    app.write("src/made/more.tsx", &page(100_000));
    assert_eq!(app.findings(&[]), ["raw-size! src/made/less.tsx:1 p-[3px]"]);
    assert_eq!(app.json(&[])["unreadable"], json!(["src/made/more.tsx"]));
    let said = String::from_utf8(app.run(&[]).stdout).unwrap();
    assert!(said.contains("could not read: src/made/more.tsx"), "{said}");
}

/// Each of these looks like something that Tailwind has a class for, and is something else in this app.
#[test]
fn fix_leaves_what_can_be_different() {
    let app = App::new("fix-not");
    for folder in ["design", "src/styles", "src/components"] {
        fs::remove_dir_all(app.0.join(folder)).unwrap();
    }
    let theme = |more: &str| format!("@import \"tailwindcss\";\n@theme {{ --color-ink: var(--ink); }}\n:root {{ --ink: #111; }}\n{more}\n");
    let page = |classes: &str, more: &str| format!("export const A = ({{ size, tint }}) => <main className=\"{classes}\">{{size}}</main>;\n{more}\n");
    let raw = "p-[1rem] text-[var(--ink)]";
    let fixed = |css: &str, more: &str| {
        app.write("src/styles.css", &theme(css));
        app.write("src/orders.tsx", &page(raw, more));
        app.run(&["--fix"]);
        app.read("src/orders.tsx")
    };
    assert_eq!(fixed("", ""), page("p-4 text-ink", ""));
    // Another size for the step, and another value for a part of the page: in the theme, in code and in a stylesheet of its own.
    assert_eq!(fixed("@theme { --spacing-4: 1.5rem; --spacing-gutter: 1rem; }", ""), page("p-[1rem] text-ink", ""));
    assert_eq!(fixed(".night { --ink: #eee; }", ""), page("p-4 text-[var(--ink)]", ""));
    // A plugin can bring sizes and colours that nobody read.
    assert_eq!(fixed("@plugin \"./theme.js\";", ""), page(raw, ""));
    let tinted = "export const B = ({ tint }) => <b style={{ \"--ink\": tint, \"--spacing\": 0 }} />;";
    assert_eq!(fixed("", tinted), page(raw, tinted));
    app.write("src/night.css", ".night { --ink: #eee; }\n");
    assert_eq!(fixed("", ""), page("p-4 text-[var(--ink)]", ""));
    // What code compares, or keeps to do something else with.
    let code = "export const is = (name) => name === \"p-[1rem]\" || name.includes(\"p-[1rem]\");\nexport const sizes = { \"large\": \"p-[1rem]\" };";
    assert_eq!(fixed("", code), page("p-4 text-[var(--ink)]", code));
    // `text-ink` has the colour of the page at night, so nobody is asked to write it.
    assert_eq!(app.findings(&[]), ["raw-size! src/orders.tsx:3 p-[1rem]"]);
}

#[test]
fn changed_looks_at_new_and_edited_files_only() {
    let app = App::new("changed");
    let out = app.run(&["--changed"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("not in a git repository"));
    let page = |class: &str| format!("export const A = () => <p className=\"{class}\">x</p>;\n");
    app.write("src/old.tsx", &page("w-[37px]"));
    app.git(&["init", "-q"]);
    // Everything is new before the first commit.
    assert_eq!(app.findings(&["--changed"]), ["raw-size! src/old.tsx:1 w-[37px]"]);
    app.git(&["add", "-A"]);
    app.git(&["commit", "-qm", "x"]);
    assert_eq!(app.run(&["--changed"]).status.code(), Some(0));
    assert_eq!(app.run(&[]).status.code(), Some(1));
    app.write("src/new.tsx", &page("w-[38px]"));
    app.edit("src/orders.tsx", "p-gutter", "p-gutter w-[39px]");
    assert_eq!(app.findings(&["--changed"]), ["raw-size! src/new.tsx:1 w-[38px]", "raw-size! src/orders.tsx:5 w-[39px]"]);
    // A contract belongs to a component that did not change itself.
    app.git(&["add", "-A"]);
    app.git(&["commit", "-qm", "y"]);
    app.edit(CONTRACT, "disabled, loading]", "disabled, loading, invalid]");
    assert_eq!(app.findings(&["--changed"]), [format!("contract-states! {BUTTON}:1 invalid")]);
}

/// The baseline knows how many there were in a file, and no line numbers. Somebody who fixes what is new may not end up at an old line.
#[test]
fn the_line_that_changed_is_the_new_one() {
    let app = App::new("new-line");
    let page = |rows: &[&str]| {
        let rows: String = rows.iter().map(|class| format!("  <p className=\"{class}\">x</p>\n")).collect();
        app.write("src/a.tsx", &format!("export const A = () => <div>\n{rows}</div>;\n"));
    };
    let marks = |args: &[&str]| -> Vec<(u64, String, bool)> {
        let one = |f: &Value| (f["line"].as_u64().unwrap(), f["status"].as_str().unwrap().to_string(), f["message"].as_str().unwrap().ends_with("Another line can be the new one."));
        app.json(args)["findings"].as_array().unwrap().iter().map(one).collect()
    };
    let (new, old) = (|line: u64, is_unsure: bool| (line, "new".to_string(), is_unsure), |line: u64| (line, "existing".to_string(), false));
    page(&["w-[37px]"; 2]);
    app.run(&["--write-baseline"]);
    assert_eq!(marks(&[]), [old(2), old(3)]);
    // Without git nobody knows which of the three it is.
    page(&["w-[37px]"; 3]);
    assert_eq!(marks(&[]), [old(2), old(3), new(4, true)]);
    let said = String::from_utf8_lossy(&app.run(&[]).stdout).into_owned();
    assert!(said.contains("There are 3 of these in this file, and design/baseline.json knows 2. Another line can be the new one."), "{said}");

    page(&["w-[37px]"; 2]);
    app.git(&["init", "-q"]);
    app.git(&["add", "-A"]);
    app.git(&["commit", "-qm", "x"]);
    page(&["w-[37px] p-4", "w-[37px]", "w-[37px]"]);
    for args in [&[][..], &["--changed"]] {
        assert_eq!(marks(args), [new(2, false), old(3), old(4)], "{args:?}");
    }
    // Two of the lines changed, and one of them had the class before.
    page(&["w-[37px] p-4", "w-[37px] p-6", "w-[37px]"]);
    assert_eq!(marks(&["--changed"]), [old(2), new(3, true), old(4)]);
    assert_eq!(app.run(&["--changed"]).status.code(), Some(1));
}

#[test]
fn tests_and_generated_files_are_left_out() {
    let app = App::new("left-out");
    let text = "export const A = () => <p className=\"bg-primry\">1</p>;\n";
    for file in [
        "src/test/setup.tsx", "e2e/a.tsx", "tests/a.tsx", "src/cart/__tests__/a.tsx", "src/a.test.tsx", "src/routes.gen.tsx", "src/api.generated.tsx",
        "src/__generated__/a.tsx", "client/tests/a.tsx", "src/features/cart/tests/a.tsx", "src/components/tests/button.tsx", "src/lib/e2e/a.tsx",
    ] {
        app.write(file, text);
    }
    assert_eq!(app.findings(&[]), Vec::<String>::new());
    // Pages for tests of another kind.
    for file in ["src/routes/tests/index.tsx", "app/tests/page.tsx", "src/pages/e2e/index.tsx"] {
        app.write(file, text);
        assert_eq!(app.findings(&[]), [format!("unknown-token! {file}:1 bg-primry")]);
        fs::remove_file(app.0.join(file)).unwrap();
    }
}

#[test]
fn a_part_of_an_app_can_be_checked() {
    let app = App::new("part");
    let page = |class: &str| format!("export const A = () => <p className=\"{class}\">x</p>;\n");
    for (file, class) in [("src/pages/a.tsx", "w-[37px]"), ("src/pages/b.tsx", "w-[38px]"), ("src/other/c.tsx", "w-[39px]")] {
        app.write(file, &page(class));
    }
    let found = |args: &[&str]| -> Vec<String> {
        let mut files: Vec<_> = app.findings(args).iter().map(|f| f.split(' ').nth(1).unwrap().split(':').next().unwrap().to_string()).collect();
        files.sort();
        files
    };
    let full = app.0.join("src/pages/b.tsx").display().to_string();
    assert_eq!(found(&["src/pages/a.tsx"]), ["src/pages/a.tsx"]);
    assert_eq!(found(&["src/pages"]), ["src/pages/a.tsx", "src/pages/b.tsx"]);
    assert_eq!(found(&["src/other", &full]), ["src/other/c.tsx", "src/pages/b.tsx"]);
    assert_eq!(found(&["src/pages/a.tsx", "."]).len(), 3, "the whole app was asked for as well");
    assert_eq!(app.run(&["src/orders.tsx"]).status.code(), Some(0));

    // From a folder above it, an app has one name, and is there once.
    let name = app.0.file_name().unwrap().to_str().unwrap();
    for paths in [vec![name.to_string(), format!("{name}/src/pages")], vec![format!("{name}/src/pages"), format!("{name}/src/other/c.tsx")]] {
        let out = Command::new(env!("CARGO_BIN_EXE_trueline")).arg("check").args(&paths).current_dir(app.0.parent().unwrap()).output().unwrap();
        let said = String::from_utf8(out.stdout).unwrap();
        assert!(said.lines().filter(|l| l.contains(" files, Tailwind")).map(|l| l.split(' ').next().unwrap()).eq([name]), "{said}");
    }

    let said = |args: &[&str]| {
        let out = app.run(args);
        (out.status.code(), String::from_utf8_lossy(&out.stderr).into_owned())
    };
    assert_eq!(said(&["src/pages/d.tsx"]), (Some(2), "trueline: there is no file or folder called src/pages/d.tsx\n".into()));
    assert!(said(&["src/pages", "--write-baseline"]).1.contains("a part of an app"));
}

/// Programs write `.js` and `.css` into such a folder, and people write pages in one of any name.
#[test]
fn a_folder_with_the_name_of_a_build_can_hold_code() {
    let app = App::new("folders");
    let is_read = |file: &str| {
        let is_css = file.ends_with(".css");
        app.write(file, if is_css { ".a { color: var(--gone); }\n" } else { "export const A = () => <p className=\"bg-primry\">1</p>;\n" });
        let (found, want) = (app.findings(&[]), format!("unknown-token! {file}:1 {}", if is_css { "--gone" } else { "bg-primry" }));
        assert!(found.is_empty() || found == [want], "{file}: {found:?}");
        fs::remove_file(app.0.join(file)).unwrap();
        !found.is_empty()
    };
    for file in [
        "src/routes/vendor/page.tsx", "src/routes/build/page.tsx", "src/out/a.jsx", "app/coverage/page.tsx", "src/ios/a.tsx", "src/ios/a.js", "src/design/site.css",
        "src/vendor/table.css", "src/target/card.tsx",
    ] {
        assert!(is_read(file), "{file} was not looked at");
    }
    for file in [
        "dist/a.tsx", "build/a.tsx", "out/a.css", "ios/a.js", "android/a.js", "coverage/a.js", "target/a.tsx", "public/a.css", "vendor/a.tsx", "storybook-static/a.js",
        "src/dist/a.js", "src/build/a.css", "src/widget/out/a.mjs", "src/node_modules/a/a.tsx", "src/.next/a.tsx", ".output/a.tsx",
    ] {
        assert!(!is_read(file), "{file} was looked at");
    }
}

/// "0 blocking" would say that all is well with the apps below.
#[test]
fn the_root_of_a_repository_is_no_app() {
    let app = App::new("root");
    let root = App(app.0.with_extension("repo"));
    let _ = fs::remove_dir_all(&root.0);
    root.write("package.json", r#"{ "private": true, "workspaces": ["apps/*"] }"#);
    fs::create_dir_all(root.0.join("apps")).unwrap();
    fs::rename(&app.0, root.0.join("apps/web")).unwrap();
    let said = |command: &str, args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_trueline")).arg(command).args(args).current_dir(&root.0).output().unwrap();
        (out.status.code().unwrap(), String::from_utf8([out.stdout, out.stderr].concat()).unwrap())
    };
    let there = "trueline: there is nothing to check in this folder itself. Trueline is set up in apps/web, so run `trueline check apps/web`\n";
    root.git(&["init", "-q"]);
    // A script of the repository does not make it an app.
    for script in ["", "scripts/release.ts"] {
        if !script.is_empty() {
            root.write(script, "export const version = 1;\n");
        }
        for args in [&[][..], &["--json"], &["--write-baseline"], &["."], &["--changed"], &["--fix"]] {
            assert_eq!(said("check", args), (2, there.to_string()), "{script} {args:?}");
        }
        assert_eq!(said("check", &["apps"]), (2, there.replace("this folder itself", "apps itself")), "{script}");
    }
    assert_eq!(said("check", &["scripts"]).0, 0);
    assert!(!root.0.join("design").exists());
    assert_eq!(said("check", &["apps/web"]).0, 0);
    assert!(said("check", &["--discover"]).1.contains("apps/web  ("));
    assert_eq!(said("sync", &[]), (2, "trueline: design/trueline.json does not exist here. Trueline is set up in apps/web, so run this there\n".into()));
    root.write("apps/shop/package.json", r#"{ "dependencies": { "react": "19.0.0", "tailwindcss": "4.1.0" } }"#);
    fs::remove_dir_all(root.0.join("apps/web")).unwrap();
    assert!(said("check", &[]).1.contains("in this folder itself. There are apps in apps/shop, so run `trueline check apps/shop`"));
    assert!(said("sync", &[]).1.contains("Run `trueline init` first, or go to the folder of the app"));
    // Tailwind can be in a package beside the app, or in the root.
    root.write("apps/shop/package.json", r#"{ "dependencies": { "react": "19.0.0", "@acme/ui": "workspace:*" } }"#);
    root.write("packages/ui/package.json", r#"{ "name": "@acme/ui", "dependencies": { "react": "19.0.0", "tailwindcss": "4.1.0" } }"#);
    root.write("apps/shop/src/a.tsx", "export const A = () => <img src=\"a.png\" />;\n");
    root.write("packages/api/package.json", r#"{ "name": "@acme/api", "dependencies": { "react": "19.0.0" } }"#);
    let both = "There are apps in apps/shop and packages/ui, so run `trueline check apps/shop packages/ui`";
    assert!(said("check", &[]).1.contains(both), "{}", said("check", &[]).1);
    let (code, all) = said("check", &["--discover"]);
    assert!(code == 1 && all.contains("apps/shop  (1 file") && all.contains("image-alt") && !all.contains("packages/api"), "{all}");
    fs::remove_dir_all(root.0.join("packages")).unwrap();
    assert!(said("check", &["--discover"]).1.contains("no React and Tailwind apps found"));
    root.write("package.json", r#"{ "private": true, "workspaces": ["apps/*"], "devDependencies": { "tailwindcss": "4.1.0" } }"#);
    assert!(said("check", &["--discover"]).1.contains("apps/shop  (1 file"));
    root.write("package.json", "{}");
    fs::remove_dir_all(root.0.join("scripts")).unwrap();
    fs::remove_dir_all(root.0.join("apps")).unwrap();
    assert!(said("check", &[]).1.starts_with("trueline: there is nothing to check in this folder. Trueline reads TSX, JSX, TS, JS and CSS files."));
    // One that is an app itself is checked, whatever lies below it.
    for folder in ["", "apps/shop/"] {
        root.write(&format!("{folder}package.json"), r#"{ "dependencies": { "react": "19.0.0", "tailwindcss": "4.1.0" } }"#);
    }
    root.write("src/a.ts", "export const a = 1;\n");
    assert_eq!(said("check", &[]).0, 0);
    // Without any file that counts there is nothing to say about an app in this folder.
    fs::remove_dir_all(root.0.join("src")).unwrap();
    fs::remove_dir_all(root.0.join("apps")).unwrap();
    let (code, text) = said("check", &[]);
    assert!(code == 2 && text.starts_with("trueline: there is nothing to check in this folder. Trueline reads"), "{text}");
}

/// "0 blocking" about a file that nobody looked at would be wrong.
#[test]
fn a_path_that_is_left_out_is_named() {
    let app = App::new("named");
    let bad = "export const A = () => <p className=\"bg-primry\">1</p>;\n";
    for file in ["src/a.test.tsx", "src/a.stories.tsx", "src/routes.gen.tsx", "src/tests/a.tsx", "public/a.css", "docs/README.md", "kits/a/package.json", "kits/a/a.tsx"] {
        app.write(file, if file.ends_with(".json") { "{}" } else { bad });
    }
    let why = "Trueline reads TSX, JSX, TS, JS and CSS files. It leaves out tests, stories, settings, generated files, what git ignores, folders \
such as public, and packages with a package.json of their own.";
    let about = |args: &[&str]| {
        let out = app.run(args);
        assert_eq!(out.status.code(), Some(0), "{args:?}");
        (app.json(args)["unchecked"].as_str().unwrap_or_default().to_string(), String::from_utf8(out.stdout).unwrap())
    };
    for path in ["src/a.test.tsx", "src/a.stories.tsx", "src/routes.gen.tsx", "src/tests", "public", "public/a.css", "docs", "docs/README.md", "kits", "package.json"] {
        let (json, text) = about(&[path]);
        assert_eq!(json, format!("Nothing in {path} was checked. {why}"));
        assert!(text.contains(&json), "{text}");
    }
    assert!(about(&["src/a.test.tsx", "src/orders.tsx", "public"]).0.starts_with("Nothing in src/a.test.tsx and public was checked. "));
    for args in [&[][..], &["src"], &["."], &["src/orders.tsx"], &["src/styles.css"], &[CSS], &["design"], &[CONTRACT]] {
        let (json, text) = about(args);
        assert!(json.is_empty() && !text.contains("was checked"), "{args:?}: {text}");
    }
}

/// Warnings do not stop anything, so an old file can be full of them. Only those on lines that changed say something about the change.
#[test]
fn changed_leaves_old_warnings_out() {
    let app = App::new("lines");
    let page = |rows: &[&str]| {
        let rows: String = rows.iter().map(|c| format!("    <p className=\"{c}\">x</p>\n")).collect();
        format!("export const A = () => (\n  <>\n{rows}  </>\n);\n")
    };
    // Git writes such a name in another way.
    let old = "src/old p\u{e5}ge.tsx";
    app.write(old, &page(&["ml-4", "w-[37px]"]));
    app.write("src/other.tsx", &page(&["ml-5", "w-[38px]"]));
    app.write("src/moved.tsx", &page(&["ml-6", "pl-6", "left-6", "pr-6"]));
    app.git(&["init", "-q"]);
    app.git(&["add", "-A"]);
    app.git(&["commit", "-qm", "x"]);
    app.write(old, &format!("// An order\n{}", page(&["ml-4", "p-4", "++ b/x mr-4", "w-[37px]"])));
    app.git(&["mv", "src/moved.tsx", "src/here.tsx"]);
    app.write("src/new.tsx", &page(&["ml-7"]));
    let direction = |file: &str, line: usize, class: &str| format!("physical-direction {file}:{line} {class}");
    let mine = [direction("src/new.tsx", 3, "ml-7"), direction(old, 6, "mr-4"), format!("raw-size! {old}:7 w-[37px]")];
    let sorted = |args: &[&str]| {
        let mut all = app.findings(args);
        all.sort();
        all
    };
    assert_eq!(sorted(&["--changed"]), mine);
    assert_eq!(sorted(&[]).len(), 10, "{:#?}", sorted(&[]));

    // A change in the design can break any file, and then it blocks there. It makes no old warning new.
    app.edit(DARK, "{", "{ ");
    let broken = [&mine[..2], &[mine[2].clone(), "raw-size! src/other.tsx:4 w-[38px]".into()]].concat();
    assert_eq!(sorted(&["--changed"]), broken);
    app.run(&["--write-baseline"]);
    assert_eq!(sorted(&["--changed"]), mine, "what was known in another file has nothing to do with this change");

    // The baseline knows nothing about warnings, so they do not say whether they are new.
    let all = app.json(&["--changed"])["findings"].take();
    let status: Vec<_> = all.as_array().unwrap().iter().map(|f| (f["level"].as_str().unwrap(), f["status"].as_str())).collect();
    assert_eq!(status.iter().filter(|s| **s == ("warn", None)).count(), 2, "{status:?}");
    assert!(status.contains(&("block", Some("existing"))), "{status:?}");
}

/// The files that it breaks are the same as before, and `--changed` is what an agent looks at.
#[test]
fn a_stylesheet_or_a_contract_can_break_other_files() {
    let app = App::new("breaks");
    let theme = "@theme { --color-shop: #123; }\n";
    app.write("src/shop.css", theme);
    app.edit("src/styles.css", "trueline.css\";\n", "trueline.css\";\n@import \"./shop.css\";\n");
    app.write("src/a.tsx", "export const A = () => <p className=\"bg-shop w-[37px]\">x</p>;\n");
    for args in [&["init", "-q"][..], &["add", "-A"], &["commit", "-qm", "x"]] {
        app.git(args);
    }
    assert_eq!(app.findings(&["--changed"]), [""; 0]);
    let breaks = ["unknown-token! src/a.tsx:1 bg-shop"];
    app.write("src/shop.css", "@theme { --color-shops: #123; }\n");
    assert_eq!(app.findings(&["--changed"]), breaks, "and nothing about the size, which no stylesheet changes");
    fs::remove_file(app.0.join("src/shop.css")).unwrap();
    app.edit("src/styles.css", "@import \"./shop.css\";\n", "");
    assert_eq!(app.findings(&["--changed"]), breaks);
    app.git(&["checkout", "-q", "."]);
    app.edit(CONTRACT, "min: 4.5", "min: 19");
    let found = app.findings(&["--changed"]);
    assert!(!found.is_empty() && found.iter().all(|f| f.starts_with("contrast-text! design/tokens")), "{found:?}");
}

/// Bundlers and `check` have to agree about which files belong to a page.
#[test]
fn a_stylesheet_is_found_the_way_bundlers_find_it() {
    let app = App::new("imports");
    app.write("tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"] } } }");
    app.edit("package.json", "\"dependencies\"", "\"imports\": { \"#theme/*\": \"./src/theme/*\" },\n  \"dependencies\"");
    app.write("src/theme/shop.css", ":root { --primary: #f00; }\n");
    let css = app.read("src/styles.css");
    let look = |before: &str, line: &str| {
        app.write("src/styles.css", &css.replace("trueline.css\";\n", &format!("trueline.css\";\n{before}{line}\n")));
        assert_eq!(app.json(&[])["unchecked"], Value::Null, "{line}");
        app.findings(&[])
    };
    let names = [
        "\"./theme/shop.css\"", "'./theme/shop.css'", "\"theme/shop.css\"", "\"./theme/shop\"", "\"@/theme/shop.css\"", "\"/src/theme/shop.css\"", "\"#theme/shop.css\"",
        "url(./theme/shop.css)", "url(\"./theme/shop.css\")", "url( '@/theme/shop.css' )",
    ];
    for name in names {
        assert_eq!(look("", &format!("@import {name};")), ["token-override! src/theme/shop.css:1 --primary"], "{name}");
    }
    // Tailwind puts a name in quotes where it stands, and a browser reads no address after the first rule.
    for (line, is_there) in [
        ("@import \"./theme/shop.css\";", true), ("@import url(./theme/shop.css);", false), ("/* @import \"./theme/shop.css\"; */", false),
        ("@media print { @import \"./theme/shop.css\"; }", false),
    ] {
        assert_eq!(look(".intro { color: inherit; }\n", line).len(), usize::from(is_there), "{line}");
    }
}

/// A variable that nobody sets does nothing, so it blocks. One that is set where `check` does not look does its work.
#[test]
fn a_variable_can_be_set_anywhere_in_the_app() {
    let app = App::new("set-elsewhere");
    app.write("src/a.tsx", "export const A = () => <p className=\"h-(--app-h)\">1</p>;\n");
    let blocks = ["unknown-token! src/a.tsx:1 --app-h"];
    assert_eq!(app.findings(&[]), blocks);
    let sets = ":root { --app-h: 10px; }\n";
    let with = |file: &str, text: &str| {
        let old = fs::read(app.0.join(file)).ok();
        app.write(file, text);
        let found = app.findings(&["--rule", "unknown-token"]);
        old.map_or_else(|| fs::remove_file(app.0.join(file)), |old| fs::write(app.0.join(file), old)).unwrap();
        found
    };
    for (file, text) in [
        ("public/page.css", sets), ("src/page.scss", ":root {\n  // The bar\n  --app-h: #{$h};\n}\n"), ("src/page.less", sets), ("src/page.styl", ":root\n  --app-h: 10px\n"),
        ("src/page.pcss", sets), ("index.html", "<html style=\"--app-h: 10px\"></html>"), ("src/Page.vue", "<style>\n:root { --app-h: 10px; }\n</style>\n"),
        ("src/Page.svelte", "<div style:--app-h=\"10px\">"), ("src/page.astro", "<style is:global>:root { --app-h: 10px }</style>"), ("src/page.mdx", "<div style={{ \"--app-h\": 10 }} />"),
        ("src/page.js", "root.style.setProperty(\"--app-h\", h);\n"), ("src/a.test.tsx", "const style = { '--app-h': 10 };\n"), ("src/page.ts", "const list = [[\"--app-h\", h]];\n"),
        ("src/Global.tsx", "export const Global = createGlobalStyle`\n  :root { --app-h: ${h}px; }\n`;\n"),
        ("src/extra.css", "@property --app-h { syntax: \"<length>\"; inherits: true; initial-value: 0px; }\n"),
    ] {
        assert_eq!(with(file, text), Vec::<String>::new(), "{file}: {text}");
    }
    // These read it, name another one, or are not a part of the app.
    for (file, text) in [
        ("src/page.scss", ".a { height: var(--app-h); }\n"), ("src/page.scss", "// --app-h: 10px;\n:root { --app-height: 1px; }\n"), ("public/page.css", "/* :root { --app-h: 10px; } */\n"),
        ("src/page.ts", "// style[\"--app-h\"] was here\nconst h = \"var(--app-h)\";\n"), ("node_modules/kit/kit.css", sets), ("dist/page.css", sets), ("widget/node_modules/a.css", sets),
    ] {
        assert_eq!(with(file, text), blocks, "{file}: {text}");
    }

    // The same for a class that a rule defines.
    app.write("src/a.tsx", "export const A = () => <p className=\"bg-hero\">1</p>;\n");
    assert_eq!(with("src/page.scss", ".page {\n  .bg-hero { color: red; }\n}\n"), Vec::<String>::new());
    assert_eq!(with("src/page.scss", ".bg-heroes { color: red; }\n// .bg-hero {}\n"), ["unknown-token! src/a.tsx:1 bg-hero"]);
}

/// In an app that has no design yet, what `check` names has to be there.
#[test]
fn a_class_that_is_advised_exists() {
    let app = App(std::env::temp_dir().join(format!("trueline-check-advised-{}", std::process::id())));
    let _ = fs::remove_dir_all(&app.0);
    app.write("package.json", "{ \"name\": \"shop\", \"dependencies\": { \"react\": \"^19.0.0\", \"tailwindcss\": \"^4.1.0\" } }");
    app.write("src/a.tsx", "export const A = () => <p className=\"border border-gray-200 bg-[#abcdef]\">Sale</p>;\n");
    let advised = |css: &str| {
        app.write("src/index.css", &format!("@import \"tailwindcss\";\n{css}\n"));
        let found = app.json(&["--rule", "palette-class"])["findings"][0].clone();
        found["fix"]["replace"].as_str().unwrap_or_default().to_string()
    };
    assert_eq!(advised(":root { --border: #e5e4e7; }"), "");
    assert_eq!(advised(":root { --border: #e5e4e7; } @theme inline { --color-border: var(--border); }"), "border-border");
    // A config of Tailwind 3 has the names there, and other values for those of Tailwind.
    app.write("package.json", "{ \"name\": \"shop\", \"dependencies\": { \"react\": \"^19.0.0\", \"tailwindcss\": \"^3.4.0\" } }");
    app.write("src/index.css", "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n");
    app.write("src/a.tsx", "export const A = () => <><p className=\"bg-orange-500 text-white\">Sale</p><p className=\"bg-pale text-white\">Sale</p></>;\n");
    app.write("tailwind.config.js", "module.exports = { content: [\"./src/**/*.tsx\"], theme: { extend: { colors: { orange: { 500: \"#b34700\" }, pale: \"#fde68a\" } } }, plugins: [] };\n");
    assert_eq!(app.findings(&["--rule", "contrast-text"]), ["contrast-text! src/a.tsx:1 text-white on bg-pale"]);
    // One kind of class can have another colour under the same name.
    let config = |theme: &str| app.write("tailwind.config.js", &format!("module.exports = {{ content: [\"./src/**/*.tsx\"], theme: {{ extend: {{ {theme} }} }} }};\n"));
    app.write("src/a.tsx", "export const A = () => <><p className=\"bg-white text-moss\">Paid</p><p className=\"border-[hsl(var(--moss))] p-[1rem] m-[1rem]\">Paid</p></>;\n");
    app.write("src/index.css", "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n:root { --moss: 222 47% 11%; }\n.p-4 { padding: 3px; }\n");
    config("colors: { moss: \"#bbf7d0\" }");
    assert_eq!(app.findings(&["--rule", "contrast-text"]), ["contrast-text! src/a.tsx:1 text-moss on bg-white"]);
    config("colors: { moss: \"#bbf7d0\" }, textColor: { moss: \"#166534\" }");
    assert_eq!(app.findings(&["--rule", "contrast-text"]), [""; 0]);
    // The edge has a colour of its own, and the app has more in a class that is called like one of Tailwind.
    config("colors: { moss: \"hsl(var(--moss))\" }, borderColor: { moss: \"#d4d4d8\" }, textColor: { moss: \"#166534\" }");
    app.run(&["--fix"]);
    let now = fs::read_to_string(app.0.join("src/a.tsx")).unwrap();
    assert!(now.contains("border-[hsl(var(--moss))] p-[1rem] m-4"), "{now}");
}

/// A theme can lose names of Tailwind, and a package that the app imports after that can bring some again.
#[test]
fn names_come_in_the_order_of_the_imports() {
    let app = App(std::env::temp_dir().join(format!("trueline-check-order-{}", std::process::id())));
    let _ = fs::remove_dir_all(&app.0);
    app.write("package.json", "{ \"name\": \"shop\", \"dependencies\": { \"react\": \"^19.0.0\", \"tailwindcss\": \"^4.1.0\", \"@garden/tokens\": \"^1.0.0\" } }");
    app.write("node_modules/@garden/tokens/package.json", "{ \"name\": \"@garden/tokens\", \"version\": \"1.0.0\" }");
    app.write("node_modules/@garden/tokens/theme.css", "@theme { --color-moss: #0f766e; }\n");
    app.write("node_modules/tailwindcss/package.json", "{ \"name\": \"tailwindcss\", \"version\": \"4.1.0\", \"exports\": { \".\": { \"style\": \"./index.css\" } } }");
    app.write("node_modules/tailwindcss/index.css", "@layer theme, base, components, utilities;\n@layer utilities { @tailwind utilities; }\n");
    app.write("src/reset.css", "@theme { --color-*: initial; --radius-*: initial; }\n");
    app.write("src/a.tsx", "export const A = () => <p className=\"bg-moss rounded-lg\">Sale</p>;\n");
    let found = |imports: [&str; 2]| {
        app.write("src/index.css", &format!("@import \"tailwindcss\";\n@import \"{}\";\n@import \"{}\";\n", imports[0], imports[1]));
        app.findings(&["--rule", "unknown-token"])
    };
    let corner = "unknown-token! src/a.tsx:1 rounded-lg";
    assert_eq!(found(["./reset.css", "@garden/tokens/theme.css"]), [corner]);
    assert_eq!(found(["@garden/tokens/theme.css", "./reset.css"]), ["unknown-token! src/a.tsx:1 bg-moss", corner]);
    // Tailwind makes no `rounded-l` here either.
    let report = app.json(&["--rule", "unknown-token"]);
    assert!(report["findings"].as_array().unwrap().iter().all(|f| f["fix"]["replace"].is_null()), "{report}");
}

/// Two pages can each have a stylesheet that brings in Tailwind. Nobody knows which of them has a file, so nothing is written.
#[test]
fn two_stylesheets_that_bring_in_tailwind_have_no_certain_class() {
    let page = "export const Page = () => <main className=\"bg-[var(--color-moss)] p-[1rem]\">Shop</main>;\n";
    for (name, first, second, is_written) in [
        ("two", "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n", "@import \"tailwindcss\";\n:root { --color-moss: #1d4ed8; }\n", false),
        ("one-inside", "@import \"./admin.css\";\n@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n", "@import \"tailwindcss\";\n", true),
        ("one", "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n", "main { margin: 0; }\n", true),
        // Both have the same classes, or only one of them has any.
        ("same", "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n", "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n", true),
        ("reference", "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n", "@import \"tailwindcss\" reference;\n.box { margin: 0; }\n", true),
        ("parts", "@import \"tailwindcss/theme.css\" layer(theme);\n@import \"tailwindcss/utilities.css\" layer(utilities);\n@theme { --color-moss: #0f766e; }\n", "@import \"tailwindcss/preflight.css\" layer(base);\n", true),
        // Tailwind reads the one on top, and that one has more names than the one with Tailwind in it.
        ("on-top", "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n", "@import \"./index.css\";\n@theme { --spacing-4: 3px; --background-color-moss: #ffffff; }\n", false),
        ("on-top-same", "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n", "@import \"./index.css\";\n.box { margin: 0; }\n", true),
    ] {
        let app = App(std::env::temp_dir().join(format!("trueline-check-starts-{name}-{}", std::process::id())));
        let _ = fs::remove_dir_all(&app.0);
        app.write("package.json", "{ \"name\": \"shop\", \"dependencies\": { \"react\": \"^19.0.0\", \"tailwindcss\": \"^4.1.0\" } }");
        app.write("src/index.css", first);
        app.write("src/admin.css", second);
        app.write("src/page.tsx", page);
        app.run(&["--fix"]);
        let now = fs::read_to_string(app.0.join("src/page.tsx")).unwrap();
        assert_eq!(now, if is_written { page.replace("bg-[var(--color-moss)] p-[1rem]", "bg-moss p-4") } else { page.into() }, "{name}");
    }
    // Two pages with a theme each, and one file with the classes of Tailwind for both. Or one page in three files.
    for (name, second, is_written) in [("shared", "@import \"./b.css\";\n@import \"./classes.css\";\n", false), ("split", "", true)] {
        let app = App(std::env::temp_dir().join(format!("trueline-check-starts-{name}-{}", std::process::id())));
        let _ = fs::remove_dir_all(&app.0);
        app.write("package.json", "{ \"name\": \"shop\", \"dependencies\": { \"react\": \"^19.0.0\", \"tailwindcss\": \"^4.1.0\" } }");
        app.write("src/classes.css", "@import \"tailwindcss/utilities.css\" layer(utilities);\n");
        app.write("src/a.css", "@import \"tailwindcss/theme.css\" layer(theme);\n@theme { --color-moss: #0f766e; }\n");
        app.write("src/shop.css", "@import \"./a.css\";\n@import \"./classes.css\";\n");
        if !is_written {
            app.write("src/b.css", "@import \"tailwindcss/theme.css\" layer(theme);\n@theme { --color-moss: #0f766e; --spacing-4: 3px; }\n");
            app.write("src/admin.css", second);
        }
        app.write("src/page.tsx", page);
        app.run(&["--fix"]);
        let now = fs::read_to_string(app.0.join("src/page.tsx")).unwrap();
        assert_eq!(now, if is_written { page.replace("bg-[var(--color-moss)] p-[1rem]", "bg-moss p-4") } else { page.into() }, "{name}");
    }
}

/// `"var(--x)"` and `"#fff"` are words that people read, or a picture.
#[test]
fn what_stands_between_quotes_is_no_value() {
    let app = App::new("quotes");
    let css = app.read("src/styles.css");
    app.write("src/styles.css", &format!("{css}\n.a::after {{ content: \"var(--nope)\"; background: url(\"data:image/svg+xml,#abcdef\") }}\n"));
    app.write("src/a.tsx", "export const A = () => <p className=\"before:content-['#fff'] after:content-['var(--nope)']\">1</p>;\n");
    assert_eq!(app.findings(&[]), Vec::<String>::new());
    app.write("src/a.tsx", "export const A = () => <p className=\"before:content-['#fff'] after:content-[var(--nope)] after:bg-[#fff]\">1</p>;\n");
    assert_eq!(app.findings(&[]), ["unknown-token! src/a.tsx:1 --nope", "raw-color! src/a.tsx:1 after:bg-[#fff]"]);
}

#[test]
fn a_package_brings_its_variables() {
    let app = App::new("package-variables");
    let page = |import: &str| app.write("src/a.tsx", &format!("import \"{import}\";\nexport const A = () => <p className=\"text-(--slider-ink) h-(--slidr-h)\">1</p>;\n"));
    page("slider/css");
    // Nobody can know the variables of a package that is not there. A name that has nothing to do with it still blocks.
    assert_eq!(app.findings(&[]), ["unknown-token src/a.tsx:2 --slider-ink", "unknown-token! src/a.tsx:2 --slidr-h"]);
    app.run(&["--write-baseline"]);
    app.write("node_modules/slider/package.json", "{ \"name\": \"slider\", \"exports\": { \"./css\": \"./dist/slider.css\" } }");
    app.write("node_modules/slider/dist/slider.css", ".slide { color: red; }\n");
    assert_eq!(app.findings(&[]), ["unknown-token! src/a.tsx:2 --slider-ink", "unknown-token! src/a.tsx:2 --slidr-h"]);
    app.write("node_modules/slider/dist/slider.css", ":root { --slider-ink: #111; }\n");
    assert_eq!(app.findings(&[]), ["unknown-token! src/a.tsx:2 --slidr-h"]);
    // A stylesheet that nobody imports does nothing.
    page("other/css");
    let blocks = ["unknown-token! src/a.tsx:2 --slider-ink", "unknown-token! src/a.tsx:2 --slidr-h"];
    assert_eq!(app.findings(&[]), blocks);
    for (text, count) in [("@import \"slider/css\";\n", 1), ("@use '~slider/css';\n", 1), ("// @import \"slider/css\";\n", 2)] {
        app.write("src/page.scss", text);
        assert_eq!(app.findings(&[]), blocks[2 - count..], "{text}");
    }
    // One that the main stylesheet imports can set any variable, but not a font or an animation.
    let app = App::new("package-theme");
    app.write("src/a.tsx", "export const A = () => <p className=\"h-(--bar-h)\">1</p>;\n");
    app.edit("src/styles.css", "@import \"tailwindcss\";", "@import \"tailwindcss\";\n@import \"tw-animate-css\";\n@import \"@fontsource-variable/inter\";");
    assert_eq!(app.findings(&[]), ["unknown-token! src/a.tsx:1 --bar-h"]);
    app.run(&["--write-baseline"]);
    let known = app.read("design/baseline.json");
    for (import, why) in [("@acme/tokens/tokens.css", "is not installed"), ("./made/tokens.css", "cannot be read")] {
        app.edit("src/styles.css", "@import \"tailwindcss\";", &format!("@import \"tailwindcss\";\n@import \"{import}\";"));
        assert_eq!(app.findings(&[]), ["unknown-token src/a.tsx:1 --bar-h"], "{import}");
        let said = String::from_utf8(app.run(&["--write-baseline", "--warnings"]).stdout).unwrap();
        assert!(said.contains(&format!("It can come from `{import}`, which {why} here.")) && known.contains("--bar-h"), "{said}");
        assert_eq!(app.read("design/baseline.json"), known, "{import}");
        let file = if import.starts_with('.') { "src/made/tokens.css" } else { "node_modules/@acme/tokens/tokens.css" };
        app.write(file, ":root { --bar-h: 1px; }\n");
        assert_eq!(app.findings(&[]), Vec::<String>::new(), "{import}");
        fs::remove_file(app.0.join(file)).unwrap();
        app.edit("src/styles.css", &format!("\n@import \"{import}\";"), "");
    }
}

/// Code can call a variable what it wants. Some packages have most of their code in others.
#[test]
fn the_code_of_a_package_brings_its_variables() {
    let app = App::new("package-code");
    let page = |import: &str, name: &str| {
        app.write("src/a.tsx", &format!("import {{ Frame }} from \"{import}\";\nexport const A = () => <Frame className=\"h-({name})\" />;\n"));
        app.findings(&[])
    };
    app.write("node_modules/slider/package.json", "{ \"name\": \"slider\", \"dependencies\": { \"@slider/core\": \"1\" } }");
    app.write("node_modules/slider/index.js", "Vars.height = \"--frame-h\"; // Vars.width = \"--frame-w\";\n");
    app.write("node_modules/@slider/core/package.json", "{ \"name\": \"@slider/core\" }");
    app.write("node_modules/@slider/core/index.js", "const { prefix = \"--slider-\" } = options;\n");
    assert_eq!(page("slider", "--frame-h"), [""; 0]);
    assert_eq!(page("slider", "--slider-dark"), [""; 0], "every name that starts like this");
    assert_eq!(page("slider", "--frame-w"), ["unknown-token! src/a.tsx:2 --frame-w"]);
    assert_eq!(page("other", "--frame-h"), ["unknown-token! src/a.tsx:2 --frame-h"]);
}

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
    theme["$extensions"] = json!({ "dev.trueline": { "selectors": { "theme-party": ".theme-party", "theme-party-dark": ".dark .theme-party" } } });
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
    let system = "\"default\": \"dark\", \"$extensions\": { \"dev.trueline\": { \"selectors\": { \"light\": \"@media (prefers-color-scheme: light)\" } } }";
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
