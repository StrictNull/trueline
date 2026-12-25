//! `trueline mcp`: a Model Context Protocol server over stdio. Reads only.
//!
//! Two revisions work side by side. Since 2026-07-28 every request carries its version. Before that, a client started
//! with `initialize`.

use crate::add;
use crate::adopt::joined;
use crate::app::{App, adopted};
use crate::check::{Changed, LEFT_OUT, name_the_new_ones};
use crate::count;
use crate::project::{self, Project};
use clap::Args;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, IsTerminal, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;
use trueline_check::baseline::Baseline;
use trueline_check::class;
use trueline_check::component::contract_name;
use trueline_check::finding::{By, Finding, Level, Status};
use trueline_check::project as checker;
use trueline_check::rules::palette_of;
use trueline_check::snippet;
use trueline_contracts::words::{nearest, suggest};
use trueline_contracts::{Contract, Mode, line, modes};
use trueline_export::{guide, tailwind};
use trueline_tokens::dtcg::Token;
use trueline_tokens::names::{css_variable, is_private};
use trueline_tokens::{Color, contrast};

#[derive(Args)]
pub struct McpArgs {
    /// App folder
    #[arg(default_value = ".")]
    app: PathBuf,
}

const MODERN: &str = "2026-07-28";
const LEGACY: &str = "2025-11-25";
const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const SERVER: &str = "io.modelcontextprotocol/serverInfo";

const INSTRUCTIONS: &str = "The design system of this project. Call guide once before you write interface code. \
Ask find_token instead of guessing a class or colour, get_component before you use or change a component, and check_code \
before you save.";

pub fn run(args: &McpArgs) -> Result<bool, String> {
    let input = std::io::stdin().lock();
    if input.is_terminal() {
        eprintln!("This command is for agents, which start it themselves. To register it with Claude Code:");
        eprintln!("  claude mcp add trueline -- npx -y trueline mcp");
    }
    let mut out = std::io::stdout().lock();
    let mut server = Server { app: args.app.clone(), started: false };
    for line in input.split(b'\n') {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim_ascii().is_empty() {
            continue;
        }
        // The client is gone when this fails, so there is nobody left to tell.
        if server.answer(&line).is_some_and(|a| writeln!(out, "{a}").and_then(|()| out.flush()).is_err()) {
            break;
        }
    }
    Ok(true)
}

struct Server {
    app: PathBuf,
    /// The client opened with `initialize`, so its requests carry no version.
    started: bool,
}

struct Failure(i64, String, Value);

fn failure<T>(code: i64, message: impl Into<String>) -> Result<T, Failure> {
    Err(Failure(code, message.into(), Value::Null))
}

fn info() -> Value {
    json!({ "name": "trueline", "title": "Trueline", "version": env!("CARGO_PKG_VERSION") })
}

impl Server {
    fn answer(&mut self, line: &[u8]) -> Option<Value> {
        let (id, result) = match serde_json::from_slice::<Value>(line) {
            Ok(message) => {
                let id = message["id"].clone();
                let named = id.is_string() || id.is_i64() || id.is_u64();
                if message["jsonrpc"] != "2.0" || !message["method"].is_string() || (message.get("id").is_some() && !named) {
                    let why = "Invalid request: send one JSON-RPC 2.0 message per line, with a method and a string or whole number as id";
                    (if named { id } else { Value::Null }, failure(-32600, why))
                } else if named {
                    (id, self.request(message["method"].as_str().unwrap_or_default(), &message["params"]))
                } else {
                    return None;
                }
            }
            Err(e) => (Value::Null, failure(-32700, format!("Parse error: {e}"))),
        };
        let mut out = json!({ "jsonrpc": "2.0" });
        if !id.is_null() {
            out["id"] = id;
        }
        match result {
            Ok(result) => out["result"] = result,
            Err(Failure(code, message, data)) => {
                out["error"] = json!({ "code": code, "message": message });
                if !data.is_null() {
                    out["error"]["data"] = data;
                }
            }
        }
        Some(out)
    }

    fn request(&mut self, method: &str, params: &Value) -> Result<Value, Failure> {
        let meta = &params["_meta"];
        let modern = match &meta[VERSION] {
            Value::String(v) if v == MODERN => {
                if !meta[CAPABILITIES].is_object() {
                    return failure(-32602, format!("Invalid params: _meta needs `{CAPABILITIES}`"));
                }
                true
            }
            Value::Null => false,
            other => {
                let data = json!({ "supported": [MODERN, LEGACY], "requested": other });
                return Err(Failure(-32022, "Unsupported protocol version".into(), data));
            }
        };
        if !modern && !self.started && !matches!(method, "initialize" | "ping") {
            return failure(-32602, format!("Invalid params: _meta needs `{VERSION}`, or start with `initialize` for revision {LEGACY}"));
        }
        let capabilities = json!({ "tools": {} });
        let mut result = match method {
            "initialize" if !modern => {
                self.started = true;
                json!({ "protocolVersion": LEGACY, "capabilities": capabilities, "serverInfo": info(), "instructions": INSTRUCTIONS })
            }
            "ping" if !modern => json!({}),
            "server/discover" if modern => {
                json!({ "supportedVersions": [MODERN, LEGACY], "capabilities": capabilities, "instructions": INSTRUCTIONS })
            }
            "tools/list" => json!({ "tools": TOOLS.iter().map(Tool::describe).collect::<Vec<_>>() }),
            "tools/call" => self.call(params)?,
            _ => return failure(-32601, format!("Method not found: {method}")),
        };
        if modern {
            result["resultType"] = json!("complete");
            result["_meta"] = json!({ SERVER: info() });
            if method != "tools/call" {
                // The list is part of the program, so it only changes with a new version.
                result["ttlMs"] = json!(3_600_000);
                result["cacheScope"] = json!("public");
            }
        }
        Ok(result)
    }

    fn call(&self, params: &Value) -> Result<Value, Failure> {
        let name = params["name"].as_str().unwrap_or_default();
        let Some(tool) = TOOLS.iter().find(|t| t.name == name) else {
            let names: Vec<&str> = TOOLS.iter().map(|t| t.name).collect();
            return failure(-32602, format!("Unknown tool: {name}. {}", suggest(name, &names)));
        };
        let empty = Map::new();
        let args = match &params["arguments"] {
            Value::Null => &empty,
            Value::Object(args) => args,
            _ => return failure(-32602, "Invalid params: `arguments` has to be an object"),
        };
        // One bad file must not end the server.
        let answer = catch_unwind(AssertUnwindSafe(|| tool.valid(args).and_then(|()| (tool.run)(&open(&self.app)?, args))));
        Ok(match answer {
            Ok(Ok((text, data))) => {
                json!({ "content": [{ "type": "text", "text": crate::commands(text.trim_end()) }], "structuredContent": data, "isError": false })
            }
            Ok(Err(message)) => json!({ "content": [{ "type": "text", "text": crate::commands(&message) }], "isError": true }),
            Err(_) => return failure(-32603, format!("Trueline failed in {name}. The reason is in the log of this server")),
        })
    }
}

/// Text to read, and the same as data. Clients pass on one of the two, so each has to be complete.
type Answer = Result<(String, Value), String>;

struct Tool {
    name: &'static str,
    title: &'static str,
    about: &'static str,
    /// Name, JSON type, description.
    inputs: &'static [(&'static str, &'static str, &'static str)],
    required: &'static [&'static str],
    run: fn(&Project, &Map<String, Value>) -> Answer,
}

const TOOLS: [Tool; 6] = [
    Tool {
        name: "guide",
        title: "Read the design guide",
        about: "How to build interface code in this project: the order of work, every class name that exists, and the rules for \
            components. Call it once, before you write or change anything people see.",
        inputs: &[],
        required: &[],
        run: read_guide,
    },
    Tool {
        name: "list_components",
        title: "List components",
        about: "Every component with what it is for, and whether it is in the project or can be added. Call it before you build \
            something yourself.",
        inputs: &[],
        required: &[],
        run: list_components,
    },
    Tool {
        name: "get_component",
        title: "Get one component",
        about: "How to use one component: its import line, file, contract (parts, options, states, accessibility) and a working \
            example. Call it before you use or change a component. For one that is not in the project yet it gives the command \
            that adds it.",
        inputs: &[("name", "string", "Name of the component, such as button or alert-dialog")],
        required: &["name"],
        run: get_component,
    },
    Tool {
        name: "find_token",
        title: "Find a design token",
        about: "The right class for a colour, size, text style, corner, shadow or duration. Search by meaning (\"gray background \
            for a quiet area\"), by class (\"text-gray-500\"), by token path or by raw value (\"#4f46e5\", \"14px\"). Gives class, \
            value in light and dark, purpose and contrast. Use it instead of a raw value or a Tailwind colour.",
        inputs: &[("query", "string", "A purpose, class name, token path or raw value")],
        required: &["query"],
        run: find_token,
    },
    Tool {
        name: "check_code",
        title: "Check code",
        about: "Checks interface code against the tokens, the contracts and WCAG rules of this project. Give `code` with `file` to \
            check it before you save it, or `paths` for files that exist. Fix every finding with level block. When fix.by is person, \
            show the options to a person instead of choosing.",
        inputs: &[
            ("code", "string", "The whole text of one TSX, JSX, TS or JS file"),
            ("file", "string", "Where the code will be saved, from the app folder, such as src/components/ui/card.tsx"),
            ("paths", "array", "Files or folders that exist, from the app folder"),
        ],
        required: &[],
        run: check_code,
    },
    Tool {
        name: "check_contrast",
        title: "Check contrast",
        about: "Contrast between two colours in every mode of the project, and which WCAG minimums it meets. Each colour is a \
            class, a token path or a CSS colour.",
        inputs: &[
            ("foreground", "string", "Text, icon or edge, such as text-muted-foreground or #6b7280"),
            ("background", "string", "What it is on, such as bg-muted, color.surface.page or white"),
        ],
        required: &["foreground", "background"],
        run: check_contrast,
    },
];

impl Tool {
    fn describe(&self) -> Value {
        let mut schema = json!({ "type": "object", "additionalProperties": false });
        for (name, kind, about) in self.inputs {
            schema["properties"][name] = json!({ "type": kind, "description": about });
            if *kind == "array" {
                schema["properties"][name]["items"] = json!({ "type": "string" });
            }
        }
        if !self.required.is_empty() {
            schema["required"] = json!(self.required);
        }
        json!({
            "name": self.name, "title": self.title, "description": self.about, "inputSchema": schema,
            "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false },
        })
    }

    fn valid(&self, args: &Map<String, Value>) -> Result<(), String> {
        let names: Vec<&str> = self.inputs.iter().map(|(n, ..)| *n).collect();
        for (name, value) in args {
            let Some((_, kind, _)) = self.inputs.iter().find(|(n, ..)| n == name) else {
                let hint = if names.is_empty() { "It takes none.".to_string() } else { suggest(name, &names) };
                return Err(format!("{} has no argument `{name}`. {hint}", self.name));
            };
            let fits = match value {
                Value::String(_) => *kind == "string",
                Value::Array(list) => *kind == "array" && list.iter().all(Value::is_string),
                _ => false,
            };
            if !fits {
                return Err(format!("`{name}` has to be {}.", if *kind == "array" { "a list of texts" } else { "text" }));
            }
        }
        match self.required.iter().find(|n| text(args, n).trim().is_empty()) {
            Some(name) => Err(format!("{} needs `{name}`.", self.name)),
            None => Ok(()),
        }
    }
}

fn text<'a>(args: &'a Map<String, Value>, name: &str) -> &'a str {
    args.get(name).and_then(Value::as_str).unwrap_or_default()
}

/// Reads the files again on every call, so an answer is never old.
fn open(app: &Path) -> Result<Project, String> {
    let root = app.canonicalize().map_err(|e| format!("{}: {e}", app.display()))?;
    if !root.join("design/trueline.json").is_file() {
        let there = adopted(&root);
        if let Some(one) = there.first() {
            return Err(format!(
                "Trueline is not set up in {}, but in {}. Start this server with the path of the app: `trueline mcp {one}`.",
                root.display(), joined(&there)
            ));
        }
        return Err(format!(
            "Trueline is not set up in {}. To start, run `npx trueline init` in the folder of an app with React and Tailwind. \
             If the app is in another folder, start this server with its path: `trueline mcp path/to/app`.",
            root.display()
        ));
    }
    Project::open(&root)
}

fn read_guide(project: &Project, _: &Map<String, Value>) -> Answer {
    if project.settings.react().is_none() {
        let files: Vec<&str> = project.settings.targets.iter().map(|t| t.folder.as_str()).collect();
        let files = if files.is_empty() { "design/tokens".into() } else { files.join(" and ") };
        return Err(format!("The guide is about apps with React and Tailwind, and this project is not one. Its values are in {files}."));
    }
    let (resolver, tailwind) = (project.resolver()?, project.settings.tailwind());
    let section = project.settings.words(&guide::agents_section(&resolver, tailwind).map_err(project::explain)?);
    let skill = project.settings.words(&guide::skill(&resolver, tailwind).map_err(project::explain)?);
    let skill = skill.find("\n# ").map_or(skill.as_str(), |i| &skill[i..]);
    let text = format!("{}\n{}", section.trim(), skill.trim_end());
    Ok((text.clone(), json!({ "project": project.settings.name, "guide": text })))
}

const ADDED: &str = "in the project";
const AVAILABLE: &str = "can be added";
const BARE: &str = "in the project, without a contract";
const DRAFT: &str = "contract only, the component is not written yet";

/// Folder for components. An app on Tailwind 3 has only its own in there.
fn folder(project: &Project) -> Result<&str, String> {
    Ok(&project.settings.react().map_or_else(|| project.settings.target(), Ok)?.components)
}

/// Whether the components of Trueline work here.
fn has_ours(project: &Project) -> bool {
    project.settings.tailwind() >= 4
}

/// What a component is called, and where it stands.
fn components(project: &Project) -> Result<BTreeMap<String, &'static str>, String> {
    let names = |folder: &str, end: &str| -> BTreeSet<String> {
        let files = fs::read_dir(project.root.join(folder)).into_iter().flatten().flatten();
        files.filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(end)?.to_string())).filter(|n| !n.contains('.')).collect()
    };
    let (code, contracts) = (names(folder(project)?, ".tsx"), names("design/contracts", ".yaml"));
    let ours = add::names().into_iter().filter(|_| has_ours(project));
    let mut out: BTreeMap<String, &str> = ours.map(|n| (n.to_string(), AVAILABLE)).collect();
    for name in code.union(&contracts) {
        let state = match (code.contains(name), contracts.contains(name)) {
            (true, true) => ADDED,
            (true, false) => BARE,
            _ => DRAFT,
        };
        out.insert(name.clone(), state);
    }
    Ok(out)
}

fn contract_text(project: &Project, name: &str, state: &str) -> Result<Option<String>, String> {
    match state {
        AVAILABLE => Ok(add::file("contracts", &format!("{name}.yaml")).map(str::to_string)),
        BARE => Ok(None),
        _ => {
            let file = format!("design/contracts/{name}.yaml");
            fs::read_to_string(project.root.join(&file)).map(Some).map_err(|e| format!("{file}: {e}"))
        }
    }
}

fn list_components(project: &Project, _: &Map<String, Value>) -> Answer {
    let (mut out, mut list) = (String::new(), Vec::new());
    let all = components(project)?;
    for state in [ADDED, DRAFT, BARE, AVAILABLE] {
        let names: Vec<&String> = all.iter().filter(|(_, s)| **s == state).map(|(n, _)| n).collect();
        if names.is_empty() {
            continue;
        }
        out += &format!("{}{}:\n", state[..1].to_uppercase(), &state[1..]);
        for name in names {
            let contract = contract_text(project, name, state)?.and_then(|t| Contract::parse(&t).ok());
            // The first sentence says what it is. The rest is in `get_component`.
            let about = contract.map(|c| c.summary.split_inclusive(". ").next().unwrap_or_default().trim().to_string()).unwrap_or_default();
            out += &format!("- {name}{}{about}\n", if about.is_empty() { "" } else { ": " });
            list.push(json!({ "name": name, "for": about, "state": state }));
        }
    }
    out += match has_ours(project) {
        true => "\nAdd one with `trueline add <name>`. When none fits, `trueline new <name>` starts your own.",
        false => "\nTrueline has no components for Tailwind 3. Use these, or write what is missing in the same way.",
    };
    Ok((out, json!({ "components": list })))
}

/// The parts a file exports, without types and helpers.
fn exports(code: &str) -> Vec<&str> {
    let starts = ["export function ", "export const "];
    let names = code.lines().filter_map(|l| starts.iter().find_map(|s| l.strip_prefix(s)));
    let mut out: Vec<&str> = names.map(|n| n.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or_default()).collect();
    for list in code.split("export {").skip(1).filter_map(|rest| rest.split('}').next()) {
        out.extend(list.split(',').map(|n| n.rsplit(" as ").next().unwrap_or(n).trim()));
    }
    out.retain(|n| n.starts_with(char::is_uppercase));
    out
}

fn get_component(project: &Project, args: &Map<String, Value>) -> Answer {
    let all = components(project)?;
    let name = text(args, "name").trim().to_lowercase().replace(' ', "-");
    let Some((name, &state)) = all.get_key_value(&name) else {
        let names: Vec<&str> = all.keys().map(String::as_str).collect();
        let hint = suggest(&name, &names);
        let own = if has_ours(project) { format!(" To make your own, run `trueline new {name}`.") } else { String::new() };
        return Err(format!("There is no component called `{name}`. {hint}{own}"));
    };
    let app = App::open(&project.root)?;
    let folder = folder(project)?;
    let file = format!("{folder}/{name}.tsx");
    let read = |path: &str| fs::read_to_string(project.root.join(path)).unwrap_or_default();
    let code = match state {
        AVAILABLE => add::file("components", &format!("{name}.tsx")).unwrap_or_default().to_string(),
        _ => read(&file),
    };
    let own = read(&format!("design/examples/{name}.tsx"));
    // A component that came along with another one has none in the project.
    let borrowed = own.is_empty() && !project.lock["components"][name].is_null();
    let example = if state == AVAILABLE || borrowed { add::example(&app, project, name)? } else { Some(own) };
    let mut data = json!({ "name": name, "state": state, "file": file });
    let mut out = format!("{name}: {state}\n");
    if state == AVAILABLE {
        let command = format!("{} add {name}", crate::me());
        out += &format!("add it first: {command}\n");
        data["add"] = json!(command);
    }
    out += &format!("file: {file}\n");
    let names = exports(&code);
    if !names.is_empty() {
        let import = format!("import {{ {} }} from \"{}\";", names.join(", "), app.import("design/examples", &file));
        // Without an alias the path depends on the file that imports it.
        let note = if import.contains("\"../") { "  (from design/examples, so change the path for another folder)" } else { "" };
        out += &format!("{import}{note}\n");
        data["import"] = json!(import);
    }
    if state == BARE {
        out += "It has no contract, so read the file before you use it.\n";
    }
    if let Some(yaml) = contract_text(project, name, state)? {
        let contract = Contract::parse(&yaml).map_err(|problems| {
            let list: Vec<String> = problems.iter().map(|p| format!("line {}: {}", line(&yaml, &p.path), p.message)).collect();
            format!("design/contracts/{name}.yaml has a problem\n  {}", list.join("\n  "))
        })?;
        out += &format!("\nContract:\n{}\n", yaml.trim_end());
        data["contract"] = json!(contract);
    }
    if example.is_none() {
        out += "\nNo example, because Trueline's shows a component that this project has in its own version.\n";
    }
    if let Some(example) = example.filter(|e| !e.is_empty()) {
        let which = if borrowed { format!(", which is not in this project. `trueline add {name}` brings it, with the components that it shows") } else { String::new() };
        out += &format!("\nExample{which}:\n{}\n", example.trim_end());
        data["example"] = json!(example);
    }
    Ok((out, data))
}

const PAGE: &str = "color.surface.page";
/// How many tokens an answer has at most.
const SHOWN: usize = 5;

static PALETTE: LazyLock<BTreeMap<String, Color>> = LazyLock::new(|| {
    let raw: BTreeMap<String, String> =
        serde_json::from_str(include_str!("../../check/data/tailwind-palette.json")).expect("bundled palette is valid");
    raw.into_iter().filter_map(|(name, v)| Some((name, Color::parse_css(&v)?))).collect()
});

/// How different two colours look: 0 is the same, 2 is just visible, 100 is black next to white.
fn difference(a: &Color, b: &Color) -> f64 {
    let lab = |c: &Color| {
        let [l, chroma, hue] = c.oklch();
        [l, chroma * hue.to_radians().cos(), chroma * hue.to_radians().sin(), c.alpha]
    };
    lab(a).iter().zip(lab(b)).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt() * 100.0
}

/// The everyday word for a colour.
fn hue(color: &Color) -> &'static str {
    let near = PALETTE.iter().min_by(|a, b| difference(a.1, color).total_cmp(&difference(b.1, color)));
    let family = near.and_then(|(name, _)| name.split('-').next()).unwrap_or_default();
    match family {
        _ if difference(color, &Color::WHITE) < 1.0 => "white",
        _ if difference(color, &Color::BLACK) < 5.0 => "black",
        "red" | "rose" => "red",
        "green" | "emerald" | "lime" | "teal" => "green",
        "blue" | "sky" | "cyan" | "indigo" => "blue",
        "purple" | "violet" | "fuchsia" => "purple",
        "yellow" | "amber" => "yellow",
        "orange" => "orange",
        "pink" => "pink",
        _ => "gray",
    }
}

/// Words people use for what the tokens call something else.
const SYNONYMS: [(&str, &[&str]); 34] = [
    ("background", &["bg"]), ("fill", &["bg"]), ("foreground", &["text"]), ("font", &["text", "type"]), ("grey", &["gray"]),
    ("indigo", &["blue"]), ("violet", &["purple"]), ("error", &["danger"]), ("invalid", &["danger"]), ("destructive", &["danger"]),
    ("alert", &["warning", "danger"]), ("delete", &["danger"]), ("main", &["primary"]), ("brand", &["primary"]), ("cta", &["primary"]),
    ("button", &["action", "control"]), ("outline", &["border"]), ("line", &["border"]), ("divider", &["border"]), ("edge", &["border"]),
    ("corner", &["radius"]), ("rounded", &["radius"]), ("modal", &["dialog", "overlay"]), ("popup", &["overlay"]), ("dropdown", &["menu"]),
    ("spacing", &["space"]), ("margin", &["space"]), ("padding", &["inset"]), ("heading", &["title"]), ("secondary", &["muted"]),
    ("placeholder", &["muted"]), ("subtle", &["muted", "tinted"]), ("animation", &["motion", "transition"]), ("elevation", &["shadow"]),
];

const FILLERS: [&str; 18] =
    ["a", "an", "the", "for", "of", "in", "on", "to", "and", "or", "with", "is", "that", "it", "my", "color", "colour", "token"];

fn words(text: &str) -> impl Iterator<Item = String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase)
}

/// `area` and `areas`, `select` and `selected`.
fn alike(a: &str, b: &str) -> bool {
    a == b || (a.len().min(b.len()) >= 4 && (a.starts_with(b) || b.starts_with(a)))
}

/// A length in pixels, a time in milliseconds or a colour.
enum Raw {
    Color(Color),
    Size(f64),
    Time(f64),
}

impl Raw {
    /// `tailwind` is the version that the project has, because the colours of Tailwind are not the same in each.
    fn parse(text: &str, tailwind: u32) -> Option<Self> {
        Self::written(text).or_else(|| palette_of(tailwind).get(text).copied().map(Self::Color))
    }

    fn written(text: &str) -> Option<Self> {
        for (unit, scale) in [("rem", 16.0), ("em", 16.0), ("px", 1.0), ("pt", 4.0 / 3.0)] {
            if let Some(n) = text.strip_suffix(unit).and_then(|n| n.trim().parse::<f64>().ok()) {
                return Some(Self::Size(n * scale));
            }
        }
        for (unit, scale) in [("ms", 1.0), ("s", 1000.0)] {
            if let Some(n) = text.strip_suffix(unit).and_then(|n| n.trim().parse::<f64>().ok()) {
                return Some(Self::Time(n * scale));
            }
        }
        Color::parse_css(text).map(Self::Color)
    }

    fn of(token: &Token) -> Option<Self> {
        let measure = |v: &Value| Self::written(&format!("{}{}", v["value"].as_f64()?, v["unit"].as_str()?));
        match token.kind.as_str() {
            "color" => Color::from_token(&token.value).ok().map(Self::Color),
            "typography" => measure(&token.value["fontSize"]),
            "transition" => measure(&token.value["duration"]),
            _ => measure(&token.value),
        }
    }

    /// How far a token is from this value: a number to sort by, and words.
    fn distance(&self, token: &Token) -> Option<(f64, String)> {
        let signed = |d: f64, unit: &str| {
            let d = (d * 100.0).round() / 100.0;
            (d.abs(), if d == 0.0 { "the same".to_string() } else { format!("{d:+}{unit}") })
        };
        match (self, Self::of(token)?) {
            (Self::Size(want), Self::Size(has)) => Some(signed(has - want, "px")),
            (Self::Time(want), Self::Time(has)) => Some(signed(has - want, "ms")),
            (Self::Color(want), Self::Color(has)) => {
                let d = difference(want, &has);
                let word = match d {
                    d if d < 0.5 => return Some((d, "the same".into())),
                    d if d < 2.0 => "hardly visible",
                    d if d < 6.0 => "close",
                    d if d < 15.0 => "visibly different",
                    _ => "far off",
                };
                Some((d, format!("{word}, difference {d:.1} of 100")))
            }
            _ => None,
        }
    }
}

/// The value of a token, short enough to read.
fn show(token: &Token) -> String {
    let round = |n: f64| (n * 1000.0).round() / 1000.0;
    let measure = |v: &Value| {
        let (n, unit) = (v["value"].as_f64().unwrap_or_default(), v["unit"].as_str().unwrap_or_default());
        if unit == "rem" { format!("{}rem ({}px)", round(n), round(n * 16.0)) } else { format!("{}{unit}", round(n)) }
    };
    let v = &token.value;
    match token.kind.as_str() {
        "color" => Color::from_token(v).map(|c| c.hex()).unwrap_or_default(),
        "dimension" | "duration" => measure(v),
        "typography" => {
            let height = round(v["lineHeight"].as_f64().unwrap_or_default());
            format!("{}, weight {}, line height {height}", measure(&v["fontSize"]), v["fontWeight"])
        }
        "transition" => measure(&v["duration"]),
        "shadow" => String::new(),
        _ => v.to_string().replace('"', ""),
    }
}

/// A token that has a class, in the default mode.
struct Known<'m> {
    path: &'m str,
    class: String,
    token: &'m Token,
}

struct Hit<'k> {
    known: &'k Known<'k>,
    distance: Option<String>,
}

fn known(mode: &Mode) -> Vec<Known<'_>> {
    let all = mode.tokens.tokens.iter().filter(|(p, _)| !is_private(p));
    let mut all: Vec<Known> = all.filter_map(|(path, token)| Some(Known { path, class: guide::class(path, token)?, token })).collect();
    // Padding and a gap, as in the table of AGENTS.md.
    let gaps = ["space.gutter", "space.section"].into_iter().filter_map(|path| mode.tokens.tokens.get_key_value(path));
    all.extend(gaps.filter_map(|(path, token)| Some(Known { path, class: format!("gap-{}", guide::name(path, token)?), token })));
    all
}

/// Tokens that are called this, by path, class, variable or the name inside a class.
fn called<'k>(all: &'k [Known<'k>], text: &str) -> Vec<&'k Known<'k>> {
    let text = text.trim_start_matches("var(").trim_matches(['{', '}', '(', ')']);
    let class = class::parse(text, 0).base;
    let is_exact = |k: &&Known| k.path == text || k.class == class || css_variable(k.path, &k.token.extensions) == text;
    let exact: Vec<_> = all.iter().filter(is_exact).collect();
    if !exact.is_empty() {
        return exact;
    }
    let color = class::parse(text, 0).color_name().map(|(_, name)| name);
    let is_named = |k: &&Known| {
        guide::name(k.path, k.token).is_some_and(|n| n == text || (k.token.kind == "color" && Some(n.as_str()) == color))
    };
    all.iter().filter(is_named).collect()
}

/// The prefix of the class a token has, for a prefix that takes the same kind of value.
fn same_use(prefix: &str) -> &str {
    match prefix {
        "px" | "py" | "pt" | "pb" | "pl" | "pr" | "ps" | "pe" => "p",
        "gap-x" | "gap-y" | "space-x" | "space-y" => "gap",
        "m" | "mx" | "my" | "mt" | "mb" | "ml" | "mr" | "ms" | "me" => "gap",
        "fill" | "stroke" | "caret" | "decoration" | "placeholder" => "text",
        "ring" => "outline",
        "divide" => "border",
        p if p.starts_with("border-") => "border",
        p if p.starts_with("rounded-") => "rounded",
        p => p,
    }
}

fn is_used_as(known: &Known, prefix: &str) -> bool {
    known.class.strip_prefix(same_use(prefix)).is_some_and(|rest| rest.starts_with('-'))
}

/// Tokens closest to a raw value. A class only competes with tokens that are used the same way.
fn close<'k>(all: &[&'k Known<'k>], raw: &Raw, prefix: Option<&str>) -> Vec<Hit<'k>> {
    let mut found: Vec<_> = all.iter().filter_map(|k| Some((raw.distance(k.token)?, *k))).collect();
    let same = |k: &Known| prefix.is_some_and(|p| is_used_as(k, p));
    if found.iter().any(|(_, k)| same(k)) {
        found.retain(|(_, k)| same(k));
    } else if !matches!(raw, Raw::Color(_)) {
        // 14 pixels can be a text size, padding or a corner, so show some of each.
        found.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));
        let mut seen = BTreeMap::new();
        found.retain(|(_, k)| {
            let n = seen.entry(k.path.split('.').next()).or_insert(0);
            *n += 1;
            *n <= 2
        });
    }
    found.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));
    // Something much further away than the best one is no help.
    let limit = found.first().map_or(0.0, |(d, _)| d.0 * 1.25 + 2.0);
    found.into_iter().filter(|(d, _)| d.0 <= limit).take(SHOWN).map(|((_, words), known)| Hit { known, distance: Some(words) }).collect()
}

/// Tokens whose name, purpose or colour has the words of the question. A rare word counts more than a common one.
fn matching<'k>(all: &'k [Known<'k>], query: &str) -> Vec<&'k Known<'k>> {
    let described: Vec<(Vec<String>, Vec<String>)> = all
        .iter()
        .map(|k| {
            let mut name: Vec<String> = words(k.path).chain(words(&k.class)).collect();
            name.extend(Color::from_token(&k.token.value).ok().map(|c| hue(&c).to_string()));
            (name, words(k.token.description.as_deref().unwrap_or_default()).collect())
        })
        .collect();
    let mut scores = vec![0.0; all.len()];
    // An error or a success is a status, and not the button that deletes something.
    let status = words(query).any(|w| ["error", "invalid", "failed", "success", "warning"].contains(&w.as_str()));
    for word in words(query).chain(status.then(|| "status".into())).filter(|w| !FILLERS.contains(&w.as_str())) {
        let others = SYNONYMS.iter().find(|(w, _)| alike(w, &word)).map_or(&[][..], |(_, others)| others);
        let has = |list: &[String]| list.iter().any(|w| alike(w, &word) || others.contains(&w.as_str()));
        let hits: Vec<f64> = described.iter().map(|(name, about)| if has(name) { 1.0 } else if has(about) { 0.8 } else { 0.0 }).collect();
        let n = hits.iter().filter(|h| **h > 0.0).count().max(1);
        let weight = (1.0 + all.len() as f64 / n as f64).ln();
        scores.iter_mut().zip(hits).for_each(|(s, h)| *s += h * weight);
    }
    let best = scores.iter().copied().fold(0.0, f64::max);
    let mut found: Vec<(f64, &Known)> = scores.into_iter().zip(all).filter(|(s, _)| *s > 0.0 && *s >= best * 0.6).collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.into_iter().map(|(_, k)| k).collect()
}

/// What the checker would put in the place of a class.
fn replacement(project: &Project, class: &str) -> Option<String> {
    let css = tailwind::files(&project.resolver().ok()?).ok()?.into_iter().find(|f| f.path.ends_with(".css"))?.text;
    let code = format!("export const A = () => <p className={}>x</p>;", json!(class));
    snippet::check("a.tsx", &code, &css).ok()?.into_iter().find_map(|f| f.fix?.replace)
}

fn search<'k>(project: &Project, all: &'k [Known<'k>], query: &str) -> Vec<Hit<'k>> {
    let plain = |list: Vec<&'k Known<'k>>| list.into_iter().take(SHOWN).map(|known| Hit { known, distance: None }).collect::<Vec<_>>();
    let exact = called(all, query);
    if !exact.is_empty() {
        return plain(exact);
    }
    let every: Vec<&Known> = all.iter().collect();
    let parse = |text: &str| Raw::parse(text, project.settings.tailwind());
    if let Some(raw) = parse(&query.to_lowercase()) {
        return close(&every, &raw, None);
    }
    if !query.contains(char::is_whitespace) {
        let class = class::parse(query, 0);
        let arbitrary = class.arbitrary().map(|(p, v)| (p, v.to_string()));
        let mut hits = match arbitrary.or_else(|| class.color_name().map(|(p, v)| (p, v.to_string()))) {
            Some((prefix, value)) => parse(&value).map(|raw| close(&every, &raw, Some(prefix))).unwrap_or_default(),
            None => Vec::new(),
        };
        // The checker and this answer have to agree.
        if let Some(best) = replacement(project, query).and_then(|r| all.iter().find(|k| k.class == r)) {
            let at = hits.iter().position(|h| h.known.path == best.path);
            let hit = at.map_or(Hit { known: best, distance: None }, |i| hits.remove(i));
            hits.insert(0, hit);
        }
        if !hits.is_empty() {
            return hits;
        }
    }
    // `14px padding`: a value with a purpose.
    let mut values = query.split_whitespace().filter(|w| w.contains(|c: char| c.is_ascii_digit()));
    if let Some((word, raw)) = values.find_map(|w| Some((w, parse(w)?))) {
        let meant = matching(all, &query.replace(word, " "));
        return close(if meant.is_empty() { &every } else { &meant }, &raw, None);
    }
    let mut found = matching(all, query);
    if let Some((prefix, _)) = query.split_once('-').filter(|(p, _)| found.iter().any(|k| is_used_as(k, p))) {
        found.retain(|k| is_used_as(k, prefix));
    }
    plain(found)
}

fn find_token(project: &Project, args: &Map<String, Value>) -> Answer {
    let query = text(args, "query").trim().trim_matches(['`', '"', '\'', '.']);
    let modes = modes(&project.resolver()?).map_err(project::explain)?;
    let all = known(&modes[0]);
    let hits = search(project, &all, query);
    if hits.is_empty() {
        return Err(format!(
            "No token fits `{query}`. Describe what it is for, such as \"supporting text\" or \"space between fields\". \
             If the design has no name for it, add a token to design/tokens/semantic.json and run `trueline sync`."
        ));
    }
    // The lowest contrast over all modes, for each pair the tokens declare.
    let mut pairs: BTreeMap<(String, String), (f64, f64)> = BTreeMap::new();
    for pair in modes.iter().flat_map(|m| m.tokens.contrast(PAGE).0) {
        let lowest = pairs.entry((pair.foreground, pair.background)).or_insert((pair.ratio, pair.min));
        *lowest = (lowest.0.min(pair.ratio), lowest.1.max(pair.min));
    }
    let theme = |m: &Mode| m.input.get("theme").cloned();
    let other = modes.iter().find(|m| theme(m) != theme(&modes[0]));
    let class_of = |path: &str| all.iter().find(|k| k.path == path).map_or(path.to_string(), |k| k.class.clone());
    let (mut out, mut list) = (String::new(), Vec::new());
    for Hit { known: k, distance } in hits {
        let value = show(k.token);
        let changed = other.and_then(|m| Some((m.name.as_str(), show(m.tokens.tokens.get(k.path)?)))).filter(|(_, v)| *v != value);
        let mut item = json!({ "class": k.class, "path": k.path });
        out += &format!("{}  {}", k.class, k.path);
        if !value.is_empty() {
            out += &format!("  {value}");
            item["value"] = json!(value);
        }
        if let Some((mode, v)) = changed {
            out += &format!(", {mode} {v}");
            item[mode] = json!(v);
        }
        if let Some(d) = distance {
            out += &format!("  ({d})");
            item["distance"] = json!(d);
        }
        out.push('\n');
        if let Some(about) = &k.token.description {
            out += &format!("  {about}\n");
            item["description"] = json!(about);
        }
        let meets = pairs.iter().filter(|((f, b), _)| f == k.path || b == k.path);
        let mut others: Vec<_> = meets.map(|((f, b), found)| (if f == k.path { b } else { f }, found)).collect();
        // What is asked for most comes first, because only a few are shown.
        const FIRST: [&str; 7] =
            ["color.text.default", "color.text.muted", "color.surface.page", "color.surface.raised", "color.surface.sunken", "color.text.", "color.surface."];
        others.sort_by_key(|(path, _)| FIRST.iter().position(|start| path.starts_with(start)).unwrap_or(FIRST.len()));
        let mut met: Vec<(String, f64, f64)> = others.into_iter().map(|(path, (ratio, min))| (class_of(path), *ratio, *min)).collect();
        if !met.is_empty() {
            let rest = met.len().saturating_sub(3);
            met.truncate(3);
            let shown: Vec<String> = met.iter().map(|(c, r, min)| format!("{c} {r}:1 (needs {min})")).collect();
            let more = if rest > 0 { format!(", {rest} more") } else { String::new() };
            out += &format!("  contrast, lowest of all modes: {}{more}\n", shown.join(", "));
            item["contrast"] = met.iter().map(|(c, r, min)| json!({ "with": c, "lowest": r, "needs": min })).collect();
        }
        list.push(item);
    }
    Ok((out, json!({ "tokens": list })))
}

/// A colour someone names: always the same, or a token with a value per mode.
struct Named {
    label: String,
    path: Option<String>,
    fixed: Color,
    opacity: f64,
}

impl Named {
    fn find(all: &[Known], text: &str, tailwind: u32) -> Result<Self, String> {
        let text = text.trim();
        let colors = called(all, text).into_iter().find(|k| k.token.kind == "color");
        let class = class::parse(text, 0);
        let opacity = class.opacity().filter(|_| class.modifier.is_some()).unwrap_or(1.0);
        if let Some(k) = colors {
            return Ok(Self { label: text.to_string(), path: Some(k.path.to_string()), fixed: Color::BLACK, opacity });
        }
        let lower = text.to_lowercase();
        let arbitrary = class.arbitrary().map(|(_, v)| v.to_string());
        let ways = [Some(lower.as_str()), arbitrary.as_deref(), class.color_name().map(|(_, n)| n)];
        let raw = ways.into_iter().flatten().find_map(|text| Raw::parse(text, tailwind));
        if let Some(Raw::Color(fixed)) = raw {
            // In `rgb(0 0 0 / 0.5)` the slash is part of the colour.
            let opacity = if lower.contains('(') { 1.0 } else { opacity };
            return Ok(Self { label: text.to_string(), path: None, fixed, opacity });
        }
        let names = all.iter().filter(|k| k.token.kind == "color").flat_map(|k| [k.class.as_str(), k.path]);
        let hint = match nearest(text, names) {
            Some(n) => format!("Did you mean `{n}`?"),
            None => "Use a class such as bg-primary, a token path or a CSS colour such as #4f46e5.".into(),
        };
        Err(format!("`{text}` is not a colour in this project. {hint}"))
    }

    fn at(&self, mode: &Mode) -> Option<Color> {
        let color = match &self.path {
            Some(path) => mode.tokens.color(path)?,
            None => self.fixed,
        };
        Some(Color { alpha: color.alpha * self.opacity, ..color })
    }
}

fn check_contrast(project: &Project, args: &Map<String, Value>) -> Answer {
    let modes = modes(&project.resolver()?).map_err(project::explain)?;
    let all = known(&modes[0]);
    let find = |name: &str| Named::find(&all, text(args, name), project.settings.tailwind());
    let (front, back) = (find("foreground")?, find("background")?);
    let mut found = Vec::new();
    for mode in &modes {
        let (Some(fg), Some(bg)) = (front.at(mode), back.at(mode)) else { continue };
        let page = mode.tokens.color(PAGE).map_or(Color::WHITE, |c| c.over(&Color::WHITE));
        // What shines through a transparent background can be the page or a card.
        let card = mode.tokens.color("color.surface.raised").map_or(page, |c| c.over(&page));
        let on = |below: &Color| contrast::ratio_on(&fg, &bg, below);
        let below = if on(&card) < on(&page) { card } else { page };
        // Rounded down, so 4.499 never looks like it passes.
        let ratio = (on(&below) * 100.0).floor() / 100.0;
        found.push((mode.name.as_str(), ratio, fg, bg, below));
    }
    let worst = found.iter().min_by(|a, b| a.1.total_cmp(&b.1)).ok_or("These colours do not exist in the same mode.")?;
    let (mode, lowest) = (worst.0, worst.1);
    let mut out = format!("{} on {}\n", front.label, back.label);
    if found.iter().all(|f| f.1 == lowest) {
        out += &format!("{lowest}:1 in every mode\n");
    } else {
        found.iter().for_each(|(mode, ratio, ..)| out += &format!("{mode}: {ratio}:1\n"));
    }
    let (mut uses, mut good, mut bad) = (Vec::new(), Vec::new(), Vec::new());
    for (what, wcag, min) in [
        ("text", "1.4.3 AA", 4.5), ("large text", "1.4.3 AA", 3.0), ("icons and edges", "1.4.11 AA", 3.0),
        ("text at the strictest level", "1.4.6 AAA", 7.0),
    ] {
        let passes = lowest >= min;
        if passes { &mut good } else { &mut bad }.push(format!("{what} ({wcag}, {min}:1)"));
        uses.push(json!({ "for": what, "wcag": wcag, "needs": min, "passes": passes }));
    }
    for (title, list) in [("Passes for", good), ("Too low for", bad)] {
        if !list.is_empty() {
            out += &format!("{title}: {}\n", list.join(", "));
        }
    }
    let ratios: Map<String, Value> = found.iter().map(|(mode, ratio, ..)| (mode.to_string(), json!(ratio))).collect();
    let mut data = json!({ "foreground": front.label, "background": back.label, "ratios": ratios, "lowest": lowest, "uses": uses });
    if lowest < 4.5 {
        let options = contrast::options(&worst.2, &worst.3, &worst.4, 4.5);
        out += &format!("To reach 4.5:1 in {mode}:\n");
        options.iter().for_each(|o| out += &format!("- {}: {} gives {}:1\n", o.description, o.hex, o.ratio));
        data["options"] = json!({ "mode": mode, "to": 4.5, "choices": options });
    }
    Ok((out, data))
}

/// How many findings an answer has at most.
const FINDINGS: usize = 30;

/// A path inside the app, written the way findings write it.
fn inside(project: &Project, path: &str) -> Result<String, String> {
    let outside = || format!("`{path}` is outside the app. Give a path from {}.", project.root.display());
    let given = Path::new(path);
    let relative = if given.is_absolute() { given.strip_prefix(&project.root).map_err(|_| outside())? } else { given };
    let mut out = Vec::new();
    for part in relative.components() {
        match part {
            Component::Normal(p) => out.push(p.to_string_lossy()),
            Component::CurDir => {}
            _ => return Err(outside()),
        }
    }
    Ok(out.join("/"))
}

/// Whether a file is in a folder of the app, or is that file. An empty path is the app itself.
fn is_in(file: &str, path: &str) -> bool {
    path.is_empty() || file.strip_prefix(path).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

fn check_code(project: &Project, args: &Map<String, Value>) -> Answer {
    let paths: Vec<&str> = args.get("paths").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
    // A broken token file would make every other finding wrong.
    modes(&project.resolver()?).map_err(project::explain)?;
    let baseline = project.root.join("design/baseline.json");
    let baseline = if baseline.is_file() {
        Some(Baseline::from_json(&project::read(&baseline)?).map_err(|e| format!("design/baseline.json: {e}"))?)
    } else {
        None
    };
    let (mut report, draft, wanted) = match (args.contains_key("code"), paths.is_empty()) {
        (true, true) => {
            let file = inside(project, text(args, "file").trim())?;
            if ![".tsx", ".jsx", ".ts", ".js"].iter().any(|e| file.ends_with(e)) {
                return Err("`code` needs `file`: where it will be saved, such as src/components/ui/card.tsx.".into());
            }
            let report = checker::check_draft(&project.root, baseline.as_ref(), Some((&file, text(args, "code"))))?;
            (report, Some(Changed::of_draft(&project.root, &file, text(args, "code"))), vec![file])
        }
        (false, false) => {
            let wanted: Vec<String> = paths.iter().map(|p| inside(project, p)).collect::<Result<_, _>>()?;
            if let Some(gone) = wanted.iter().find(|p| !project.root.join(p).exists()) {
                return Err(format!("{gone} does not exist in {}.", project.root.display()));
            }
            let report = checker::check(&project.root, baseline.as_ref())?;
            if let Some(path) = wanted.iter().find(|p| report.tailwind.is_none() && !p.is_empty() && p.split('/').next() != Some("design")) {
                return Err(format!("{path} was not checked. This project has no package.json, so only its design folder is read."));
            }
            if let Some(path) = wanted.iter().find(|p| !report.read.iter().any(|file| is_in(file, p))) {
                return Err(format!("Nothing in {path} was checked. {LEFT_OUT}"));
            }
            (report, None, wanted)
        }
        _ => return Err("Give either `code` with `file`, or `paths`.".into()),
    };
    name_the_new_ones(&mut report.findings, draft.as_ref(), &project.root);
    let covers = |file: &str| wanted.iter().any(|w| is_in(file, w));
    if let Some(file) = report.unreadable.iter().find(|f| covers(f)) {
        if fs::File::open(project.root.join(file)).is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound) {
            return Err(format!("{file} cannot be opened, so it was not checked. Ask for the right to read it."));
        }
        return Err(format!("{file} is not valid TypeScript or JSX, so it was not checked. Fix the syntax first."));
    }
    // A contract belongs to its component.
    let is_its_contract = |file: &str| file.starts_with("design/contracts/") && wanted.iter().any(|w| contract_name(w) == contract_name(file));
    let mut findings: Vec<&Finding> = report.findings.iter().filter(|f| covers(&f.file) || is_its_contract(&f.file)).collect();
    findings.sort_by_key(|f| (!f.blocks(), f.level, f.file.clone(), f.line, f.column));
    let blocking = findings.iter().filter(|f| f.blocks()).count();
    let (total, warnings) = (findings.len(), findings.iter().filter(|f| f.level == Level::Warn).count());
    findings.truncate(FINDINGS);

    let mut out = format!("{}: {blocking} blocking, {}\n", wanted.join(", "), count(warnings, "warning"));
    for f in &findings {
        let level = match (f.level, f.status) {
            (Level::Warn, _) => "warn",
            (_, Status::Existing) => "known",
            _ => "block",
        };
        let wcag = f.wcag.map(|w| format!(" (WCAG {w})")).unwrap_or_default();
        out += &format!("{level} {}:{}:{} {} {}\n  {}{wcag}\n", f.file, f.line, f.column, f.rule, f.found, f.message);
        let Some(fix) = &f.fix else { continue };
        if let Some(r) = &fix.replace {
            out += &format!("  use: {r} ({})\n", if fix.by == By::Trueline { "same result" } else { "suggestion" });
        }
        for o in &fix.options {
            out += &format!("  option for a person: {}, {} gives {}:1\n", o.description, o.hex, o.ratio);
        }
    }
    if total > findings.len() {
        out += &format!("{} more. Fix these first, or check fewer files.\n", total - findings.len());
    }
    out += "Needs a person: whether alt text, labels and errors make sense, focus order, and how it sounds in a screen reader.";
    Ok((out, json!({ "files": wanted, "blocking": blocking, "warnings": warnings, "total": total, "findings": findings })))
}
