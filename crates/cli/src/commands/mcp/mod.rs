//! `trueline mcp`: a Model Context Protocol server over stdio. Reads only.
//!
//! Two revisions work side by side. Since 2026-07-28 every request carries its version. Before that, a client started
//! with `initialize`.

mod code;
mod components;
mod measure;
mod tokens;

use self::code::check_code;
use self::components::{get_component, list_components};
use self::measure::check_contrast;
use self::tokens::find_token;
use crate::adopt::joined;
use crate::app::adopted;
use crate::design::project::{self, Project};
use clap::Args;
use serde_json::{Map, Value, json};
use std::io::{BufRead, IsTerminal, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use trueline_contracts::words::suggest;
use trueline_export::guide;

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
        eprintln!("  claude mcp add trueline -- npx -y @strictnull/trueline mcp");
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
            "Trueline is not set up in {}. To start, run `npx @strictnull/trueline init` in the folder of an app with React and Tailwind. \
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
