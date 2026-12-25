//! Talks to `trueline mcp` the way a client does: one message per line, over its standard input and output.

use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct App(PathBuf);

impl App {
    /// An empty app with a button in it.
    fn new(name: &str) -> Self {
        let app = Self::bare(name);
        for args in [&["init"][..], &["add", "button"]] {
            let out = Command::new(env!("CARGO_BIN_EXE_trueline")).args(args).current_dir(&app.0).output().unwrap();
            assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        }
        app
    }

    fn bare(name: &str) -> Self {
        Self::copy_of("empty", name)
    }

    fn copy_of(fixture: &str, name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("trueline-mcp-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(fixture), &dir);
        Self(dir)
    }

    /// Sends every line at once, closes the input and reads the answers.
    fn send(&self, lines: &[String]) -> Vec<Value> {
        let mut server = Command::new(env!("CARGO_BIN_EXE_trueline"))
            .arg("mcp").current_dir(&self.0).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        server.stdin.take().unwrap().write_all((lines.join("\n") + "\n").as_bytes()).unwrap();
        let out = server.wait_with_output().unwrap();
        assert!(out.status.success(), "the server ends well when its input closes");
        String::from_utf8(out.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    /// The result of one tool.
    fn call(&self, name: &str, arguments: Value) -> Value {
        self.send(&[request(1, "tools/call", json!({ "name": name, "arguments": arguments }))]).remove(0)["result"].take()
    }

    fn fails(&self, name: &str, arguments: Value) -> String {
        let result = self.call(name, arguments);
        assert_eq!(result["isError"], true, "{result}");
        result["content"][0]["text"].as_str().unwrap().to_string()
    }

    fn data(&self, name: &str, arguments: Value) -> Value {
        let mut result = self.call(name, arguments);
        assert_eq!(result["isError"], false, "{result}");
        assert!(!result["content"][0]["text"].as_str().unwrap().is_empty());
        result["structuredContent"].take()
    }

    /// The class that comes first for a question.
    fn best(&self, query: &str) -> String {
        self.data("find_token", json!({ "query": query }))["tokens"][0]["class"].as_str().unwrap().to_string()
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

fn old(id: impl Into<Value>, method: &str, params: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id.into(), "method": method, "params": params }).to_string()
}

/// A request of revision 2026-07-28, which says its version itself.
fn request(id: impl Into<Value>, method: &str, mut params: Value) -> String {
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    old(id, method, params)
}

#[test]
fn speaks_the_current_revision() {
    let app = App::bare("modern");
    let answers = app.send(&[
        request("a", "server/discover", json!({})),
        request(2, "tools/list", json!({})),
        request(3, "tools/run", json!({})),
        request(4, "tools/call", json!({ "name": "find_tokn" })),
        old(5, "tools/list", json!({})),
        old(6, "tools/list", json!({ "_meta": { "io.modelcontextprotocol/protocolVersion": "2026-07-28" } })),
        old(7, "tools/list", json!({ "_meta": { "io.modelcontextprotocol/protocolVersion": "1900-01-01" } })),
    ]);
    let found = &answers[0]["result"];
    assert_eq!((&answers[0]["id"], &found["supportedVersions"][0]), (&json!("a"), &json!("2026-07-28")));
    assert_eq!(found["_meta"]["io.modelcontextprotocol/serverInfo"]["name"], "trueline");
    let list = &answers[1]["result"];
    assert_eq!((&list["resultType"], &list["cacheScope"]), (&json!("complete"), &json!("public")));
    let names: Vec<&str> = list["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["guide", "list_components", "get_component", "find_token", "check_code", "check_contrast"]);
    assert!(list["tools"].as_array().unwrap().iter().all(|t| t["annotations"]["readOnlyHint"] == true));
    let codes: Vec<i64> = answers[2..].iter().map(|a| a["error"]["code"].as_i64().unwrap()).collect();
    assert_eq!(codes, [-32601, -32602, -32602, -32602, -32022]);
    assert!(answers[3]["error"]["message"].as_str().unwrap().contains("Did you mean `find_token`?"));
    assert_eq!(answers[6]["error"]["data"], json!({ "supported": ["2026-07-28", "2025-11-25"], "requested": "1900-01-01" }));
}

#[test]
fn speaks_the_revision_with_a_handshake() {
    let app = App::bare("legacy");
    let answers = app.send(&[
        old(0, "initialize", json!({ "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } })),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string(),
        old(1, "ping", json!({})),
        old(2, "tools/list", json!({})),
        old(3, "tools/call", json!({ "name": "guide" })),
    ]);
    assert_eq!(answers.len(), 4, "a notification has no answer");
    assert_eq!(answers[0]["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(answers[1]["result"], json!({}));
    assert!(answers[2]["result"].get("resultType").is_none());
    assert_eq!(answers[3]["result"]["isError"], true);
}

#[test]
fn survives_what_is_not_a_request() {
    let app = App::bare("wrong");
    let answers = app.send(&[
        "{ not json".into(),
        String::new(),
        "[]".into(),
        json!({ "jsonrpc": "2.0", "id": null, "method": "ping" }).to_string(),
        json!({ "id": 4, "method": "ping" }).to_string(),
        json!({ "jsonrpc": "2.0", "method": "notifications/unknown" }).to_string(),
        old(9, "ping", json!({})),
    ]);
    let codes: Vec<Option<i64>> = answers.iter().map(|a| a["error"]["code"].as_i64()).collect();
    assert_eq!(codes, [Some(-32700), Some(-32600), Some(-32600), Some(-32600), None]);
    assert!(answers[0].get("id").is_none());
    assert_eq!((&answers[3]["id"], &answers[4]["id"]), (&json!(4), &json!(9)));
}

#[test]
fn says_how_to_start_outside_a_project() {
    let app = App::bare("outside");
    for (tool, args) in [
        ("guide", json!({})), ("list_components", json!({})), ("get_component", json!({ "name": "button" })),
        ("find_token", json!({ "query": "14px" })), ("check_code", json!({ "paths": ["src"] })),
        ("check_contrast", json!({ "foreground": "red", "background": "white" })),
    ] {
        assert!(app.fails(tool, args).contains("npx @strictnull/trueline init"), "{tool}");
    }
}

#[test]
fn finds_components() {
    let app = App::new("components");
    let list = app.data("list_components", json!({}));
    let state = |name: &str| list["components"].as_array().unwrap().iter().find(|c| c["name"] == name).unwrap()["state"].clone();
    assert_eq!((state("button"), state("dialog")), (json!("in the project"), json!("can be added")));
    let button = app.data("get_component", json!({ "name": "Button" }));
    assert_eq!(button["file"], "src/components/ui/button.tsx");
    assert!(button["import"].as_str().unwrap().starts_with("import { Button, ButtonLink } from "), "{}", button["import"]);
    assert_eq!(button["contract"]["accessibility"]["role"], "button");
    let dialog = app.data("get_component", json!({ "name": "dialog" }));
    assert_eq!(dialog["add"], "trueline add dialog");
    assert!(!dialog["example"].as_str().unwrap().contains("@trueline/"));
    assert!(app.fails("get_component", json!({ "name": "dialg" })).contains("Did you mean `dialog`?"));
    // The field only came along, so its example is not in the project. Whoever asks still sees one, and what it takes.
    let out = Command::new(env!("CARGO_BIN_EXE_trueline")).args(["add", "radio-group"]).current_dir(&app.0).output().unwrap();
    assert!(out.status.success() && !app.0.join("design/examples/field.tsx").exists());
    let field = app.call("get_component", json!({ "name": "field" }));
    let said = field["content"][0]["text"].as_str().unwrap();
    assert!(said.contains("field: in the project") && said.contains("Example, which is not in this project. `trueline add field` brings it"), "{said}");
    assert!(field["structuredContent"]["example"].as_str().unwrap().contains("<FieldLabel>"));
    // The example of a dialog shows an input, and this project has its own.
    fs::write(app.0.join("src/components/ui/input.tsx"), "export const Input = () => <input className=\"px-2\" />;\n").unwrap();
    let dialog = app.call("get_component", json!({ "name": "dialog" }));
    let said = dialog["content"][0]["text"].as_str().unwrap();
    let why = "No example, because Trueline's shows a component that this project has in its own version.";
    assert!(said.contains(why) && !said.contains("Example"), "{said}");
    assert!(dialog["structuredContent"]["example"].is_null() && dialog["structuredContent"]["contract"].is_object());
    assert!(app.data("guide", json!({}))["guide"].as_str().unwrap().starts_with("## Interface"));
}

#[test]
fn finds_tokens_by_meaning_name_and_value() {
    let app = App::new("tokens");
    for (query, class) in [
        ("gray background for a quiet area", "bg-muted"), ("text-gray-500", "text-muted-foreground"), ("text-sm", "text-body-sm"),
        ("14px padding", "p-inset-md"), ("space between fields", "gap-stack-md"), ("error message text", "text-danger-subtle-foreground"),
        ("color.surface.page", "bg-background"), ("--primary", "bg-primary"), ("hover:bg-primary-hover", "bg-primary-hover"),
        ("rounded corner of a card", "rounded-card"), ("200ms", "duration-normal"), ("delete button", "bg-destructive"),
        ("gap-gutter", "gap-gutter"), ("p-gutter", "p-gutter"), ("gap-[24px]", "gap-gutter"), ("gap-[4rem]", "gap-section"), ("p-[24px]", "p-gutter"),
    ] {
        assert_eq!(app.best(query), class, "{query}");
    }
    let sizes = app.data("find_token", json!({ "query": "14px" }));
    let sizes: Vec<&str> = sizes["tokens"].as_array().unwrap().iter().map(|t| t["class"].as_str().unwrap()).collect();
    assert!(sizes.contains(&"p-inset-md") && sizes.contains(&"text-body-sm") && sizes.contains(&"rounded-card"), "{sizes:?}");
    let near = &app.data("find_token", json!({ "query": "#4f46e5" }))["tokens"][0];
    assert!(near["distance"].as_str().unwrap().contains("difference"), "{near}");
    let muted = &app.data("find_token", json!({ "query": "bg-muted" }))["tokens"][0];
    let with = |token: &Value| -> Vec<String> { token["contrast"].as_array().unwrap().iter().map(|p| p["with"].as_str().unwrap().into()).collect() };
    assert!(muted["value"] != muted["dark"] && with(muted)[..2] == ["text-foreground", "text-muted-foreground"], "{muted}");
    let text = &app.data("find_token", json!({ "query": "text-muted-foreground" }))["tokens"][0];
    assert_eq!(with(text), ["bg-background", "bg-card", "bg-muted"], "{text}");
    assert!(app.fails("find_token", json!({ "query": "zxqv" })).contains("semantic.json"));
    assert!(app.fails("find_token", json!({ "query": 14 })).contains("has to be text"));
    assert!(app.fails("find_token", json!({})).contains("needs `query`"));
}

/// The class was in the file before, on another line. The line that an agent writes is the one that blocks, saved or not.
#[test]
fn the_line_that_an_agent_adds_is_the_new_one() {
    let app = App::new("new-line");
    let page = |rows: &[&str]| {
        let rows: String = rows.iter().map(|class| format!("  <p className=\"{class}\">Hi</p>\n")).collect();
        format!("export const Row = () => <div>\n{rows}</div>;\n")
    };
    let run = |program: &str, args: &[&str]| Command::new(program).args(args).current_dir(&app.0).output().unwrap();
    fs::write(app.0.join("src/row.tsx"), page(&["text-gray-500"; 2])).unwrap();
    run(env!("CARGO_BIN_EXE_trueline"), &["check", "--write-baseline"]);
    let marks = |arguments: Value| -> Vec<(u64, String)> {
        let found = app.data("check_code", arguments)["findings"].take();
        found.as_array().unwrap().iter().map(|f| (f["line"].as_u64().unwrap(), f["status"].as_str().unwrap().to_string())).collect()
    };
    let draft = page(&["text-gray-500 p-4", "text-gray-500", "text-gray-500"]);
    let want = [(2, "new".to_string()), (3, "existing".into()), (4, "existing".into())];
    assert_eq!(marks(json!({ "file": "src/row.tsx", "code": draft })), want, "compared with the file");
    for args in [&["init", "-q"][..], &["add", "-A"], &["-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-qm", "x"]] {
        assert!(run("git", args).status.success());
    }
    fs::write(app.0.join("src/row.tsx"), &draft).unwrap();
    assert_eq!(marks(json!({ "file": "src/row.tsx", "code": draft })), want, "compared with the last commit");
    assert_eq!(marks(json!({ "paths": ["src/row.tsx"] })), want);
}

#[test]
fn checks_code_before_it_is_saved() {
    let app = App::new("code");
    let code = "export const Row = () => <p className=\"text-gray-500 bg-backgroud\">Hi</p>;\n";
    let found = app.data("check_code", json!({ "file": "src/row.tsx", "code": code }));
    let rules: Vec<&str> = found["findings"].as_array().unwrap().iter().map(|f| f["rule"].as_str().unwrap()).collect();
    assert_eq!((rules, &found["blocking"]), (vec!["palette-class", "unknown-token"], &json!(2)));
    assert!(!app.0.join("src/row.tsx").exists(), "nothing is written");
    let good = app.data("check_code", json!({ "file": "src/row.tsx", "code": code.replace("gray-500 bg-backgroud", "muted-foreground") }));
    assert_eq!((&good["blocking"], &good["total"]), (&json!(0), &json!(0)));

    fs::write(app.0.join("src/row.tsx"), code).unwrap();
    assert_eq!(app.data("check_code", json!({ "paths": ["src/row.tsx"] }))["findings"], found["findings"], "the same as for a file");
    // A contract counts for its component, also in a draft.
    let button = fs::read_to_string(app.0.join("src/components/ui/button.tsx")).unwrap().replace("bg-primary ", "bg-danger ");
    let found = app.data("check_code", json!({ "file": "src/components/ui/button.tsx", "code": button }));
    assert!(found["blocking"].as_u64().unwrap() > 0, "{found}");

    assert!(app.fails("check_code", json!({ "file": "../row.tsx", "code": code })).contains("outside the app"));
    assert!(app.fails("check_code", json!({ "file": "src/row.tsx", "code": "const = <" })).contains("not valid"));
    assert!(app.fails("check_code", json!({ "paths": ["src/gone.tsx"] })).contains("does not exist"));
    // A stylesheet is checked too. A test is not, and a folder with only tests has nothing to say either.
    fs::write(app.0.join("src/row.css"), ".row { color: var(--gone); }\n").unwrap();
    assert_eq!(app.data("check_code", json!({ "paths": ["src/row.css"] }))["findings"][0]["found"], "--gone");
    fs::create_dir(app.0.join("src/tests")).unwrap();
    fs::write(app.0.join("src/tests/row.tsx"), code).unwrap();
    for path in ["src/tests/row.tsx", "src/tests", "package.json"] {
        let said = app.fails("check_code", json!({ "paths": ["src/row.tsx", path] }));
        assert!(said.contains(&format!("Nothing in {path} was checked. Trueline reads TSX, JSX, TS, JS and CSS files. It leaves out tests")), "{said}");
    }
    assert!(app.fails("check_code", json!({ "code": code })).contains("needs `file`"));
}

#[test]
fn measures_contrast_in_every_mode() {
    let app = App::new("contrast");
    let pair = |foreground: &str, background: &str| app.data("check_contrast", json!({ "foreground": foreground, "background": background }));
    let known = pair("black", "#fff");
    assert_eq!((&known["lowest"], known["ratios"].as_object().unwrap().len()), (&json!(21.0), 4));
    assert_eq!(pair("text-muted-foreground", "bg-muted")["uses"][0]["passes"], true);
    let low = pair("#777777", "white");
    assert_eq!((&low["lowest"], &low["uses"][0]["passes"], &low["uses"][1]["passes"]), (&json!(4.47), &json!(false), &json!(true)));
    assert!(low["options"]["choices"][0]["ratio"].as_f64().unwrap() >= 4.5);
    assert!(pair("text-primary/50", "bg-background")["lowest"].as_f64() < pair("text-primary", "bg-background")["lowest"].as_f64());
    assert!(app.fails("check_contrast", json!({ "foreground": "text-mutd-foreground", "background": "white" })).contains("`text-muted-foreground`"));
}

/// The colours of Tailwind 3 have the same names as those of Tailwind 4, and other values.
#[test]
fn knows_the_colours_of_the_tailwind_that_is_there() {
    let old = App::copy_of("tailwind3", "palette");
    let out = Command::new(env!("CARGO_BIN_EXE_trueline")).arg("init").current_dir(&old.0).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let lowest = |app: &App| app.data("check_contrast", json!({ "foreground": "white", "background": "orange-500" }))["lowest"].clone();
    assert_eq!((lowest(&old), lowest(&App::new("palette-4"))), (json!(2.8), json!(2.89)));
    // The main button of this app has that very colour.
    let found = old.data("find_token", json!({ "query": "orange-500" }));
    let main = found["tokens"].as_array().unwrap().iter().find(|t| t["class"] == "bg-primary").unwrap_or_else(|| panic!("{found}"));
    assert_eq!(main["distance"], "the same", "{found}");
}

#[test]
fn reads_the_files_again_and_explains_broken_tokens() {
    let app = App::new("broken");
    let file = app.0.join("design/tokens/semantic.json");
    let good = fs::read_to_string(&file).unwrap();
    fs::write(&file, good.replace("{primitive.neutral.100}", "{primitive.neutral.gone}")).unwrap();
    for (tool, args) in [("find_token", json!({ "query": "14px" })), ("check_code", json!({ "paths": ["src"] })), ("guide", json!({}))] {
        assert!(app.fails(tool, args).contains("primitive.neutral.gone"), "{tool}");
    }
    fs::write(&file, "{ \"color\": ").unwrap();
    assert!(app.fails("guide", json!({})).contains("semantic.json"));
    fs::write(&file, good.replace("Quiet areas inside a page or card.", "Lavender corner.")).unwrap();
    assert_eq!(app.best("lavender"), "bg-muted");
}

/// An editor starts the server in the root of a repository, and the app can be in a folder below it.
#[test]
fn the_message_in_a_repository_names_the_app() {
    let app = App::new("web");
    let root = App(app.0.with_extension("repo"));
    let _ = fs::remove_dir_all(&root.0);
    fs::create_dir_all(root.0.join("apps")).unwrap();
    fs::write(root.0.join("package.json"), "{ \"private\": true, \"workspaces\": [\"apps/*\"] }").unwrap();
    fs::rename(&app.0, root.0.join("apps/web")).unwrap();
    let said = root.fails("find_token", json!({ "query": "muted" }));
    assert!(said.contains(", but in apps/web. Start this server with the path of the app: `trueline mcp apps/web`."), "{said}");
}
