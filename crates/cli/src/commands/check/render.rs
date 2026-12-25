//! `trueline check --render`: what only shows in a real browser. The tests themselves are JavaScript, in `render/`.

use crate::commands::add;
use crate::design::project::Project;
use crate::app::styles;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs};
use trueline_check::Faint;
use trueline_check::finding::{By, Finding, Fix, Level, Status};
use trueline_check::rules::unseen_note;
use trueline_export::tailwind::triggers;
use trueline_contracts::{Contract, document};
use trueline_tokens::resolver::Resolver;

#[derive(Default)]
pub struct Rendered {
    pub findings: Vec<Finding>,
    /// Those that show a pair of colours that is too faint in the tokens, and known: the pair, and what shows it.
    pub known: Vec<(String, Finding)>,
    /// One entry for each component and address, with what was measured and what was not.
    pub tested: Vec<Value>,
    pub seconds: f64,
}

/// The tests come with the npm package, which says where. In the repository they are above the program.
fn script() -> Result<PathBuf, String> {
    let above = || env::current_exe().ok()?.ancestors().map(|a| a.join("render/index.mjs")).find(|p| p.is_file());
    env::var_os("TRUELINE_RENDER")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(above)
        .ok_or_else(|| "the browser tests are part of the npm package. Run this as `npx trueline check --render`".into())
}

/// Every mode to look at, and which theme of the project the first one is. Dark and more contrast only when the project has them.
fn modes(resolver: &Resolver) -> (Vec<Value>, String) {
    let default = resolver.inputs().remove(0);
    let mut first = default.get("theme").cloned().unwrap_or_else(|| "light".into());
    // The page as it is, in a browser that asks for light.
    let mut out = vec![json!("light")];
    for (modifier, contexts) in resolver.contexts() {
        for context in contexts.iter().filter(|c| default.get(&modifier) != Some(*c)) {
            let ways = triggers(resolver, &modifier, context);
            let element = ways.iter().find(|t| !t.starts_with('@')).map(String::as_str);
            out.extend(match (modifier.as_str(), context.as_str(), element) {
                ("theme", "dark", None | Some(".dark" | "[data-theme=\"dark\"]" | "[data-theme='dark']")) => Some(json!("dark")),
                // This design starts dark. When the light theme follows the system, the first mode has it already.
                ("theme", "light", _) if ways.iter().any(|t| t.starts_with("@media (prefers-color-scheme: light)")) => {
                    first = "light".into();
                    Some(json!("dark"))
                }
                ("theme", "light", Some(selector)) => Some(json!({ "name": LIGHT, "selector": selector })),
                ("contrast", "more", None | Some("[data-contrast=\"more\"]")) => Some(json!("more-contrast")),
                ("density", "compact", None | Some("[data-density=\"compact\"]")) => Some(json!("compact")),
                // The browser asks for less motion anyway.
                ("motion", ..) => None,
                (_, name, Some(selector)) => Some(json!({ "name": name, "selector": selector })),
                // Only the system switches it on.
                _ => None,
            });
        }
    }
    out.extend(["right-to-left", "reduced-motion", "forced-colors"].map(|m| json!(m)));
    (out, first)
}

/// The light theme of a design that starts dark, where `light` is the page as it is.
const LIGHT: &str = "light-theme";

/// The components of a project that have a contract and an example, and what to say about those without an example.
/// `wanted` gets the paths of all three.
fn components(project: &Project, wanted: impl Fn(&Path) -> bool) -> Result<(Vec<Value>, Vec<Value>), String> {
    let folder = &project.settings.target()?.components;
    let (mut out, mut without) = (Vec::new(), Vec::new());
    for entry in fs::read_dir(project.root.join("design/contracts")).into_iter().flatten().flatten() {
        let file = entry.path();
        if file.extension().is_none_or(|e| e != "yaml" && e != "yml") {
            continue;
        }
        let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        // The check itself explains what is wrong with a contract that cannot be read.
        let (Ok(contract), Ok(doc)) = (Contract::parse(&text), document(&text)) else { continue };
        // The check itself says when there is a contract and no component.
        let Some(path) = add::component(&project.root, folder, &contract.name) else { continue };
        let example = format!("design/examples/{}.tsx", contract.name);
        if ![Path::new(&path), Path::new(&example), &file].into_iter().any(&wanted) {
            continue;
        }
        if project.root.join(&example).is_file() {
            out.push(json!({ "name": contract.name, "path": path, "example": example, "contract": doc }));
        } else {
            let why = json!({ "check": "everything", "reason": format!("{example} is not there") });
            without.push(json!({ "name": contract.name, "checks": {}, "skipped": [why] }));
        }
    }
    for list in [&mut out, &mut without] {
        list.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    }
    Ok((out, without))
}

/// Lives as long as the program, which ends right after.
fn keep(text: &str) -> &'static str {
    Box::leak(text.to_string().into_boxed_str())
}

fn finding(v: &Value) -> Option<Finding> {
    let text = |key: &str| v[key].as_str().map(str::to_string);
    let number = |key: &str| v[key].as_u64().map_or(1, |n| n as usize);
    Some(Finding {
        rule: keep(v["rule"].as_str()?),
        level: if v["level"] == "block" { Level::Block } else { Level::Warn },
        status: Status::New,
        file: text("file")?,
        line: number("line"),
        column: number("column"),
        found: text("found").unwrap_or_default(),
        message: text("message")?,
        wcag: v["wcag"].as_str().map(keep),
        fix: Fix::by(if v["fix"]["by"] == "person" { By::Person } else { By::Agent }),
        contrast: None,
    })
}

/// The known pair that a finding shows, when it is about nothing else.
fn pair<'a>(v: &Value, known: &'a [Faint]) -> Option<&'a Faint> {
    let (is_text, is_ring) = (v["rule"] == "contrast-text", v["rule"] == "focus-visible");
    let of = |colors: &Value| {
        let (ink, on) = (colors[0].as_str()?, colors[1].as_str()?);
        // What is too faint for an icon is not known to have text. The ring around a control can also be what goes away, when the one
        // next to it had focus.
        known.iter().find(|k| (k.min >= 4.5 || !is_text) && (k.shows(ink, on) || is_ring && k.shows(on, ink)))
    };
    let pairs = v["colors"].as_array().into_iter().flatten().map(of).collect::<Option<Vec<_>>>()?;
    pairs.first().copied()
}

/// What to open.
pub struct Wanted<'a> {
    pub components: bool,
    pub urls: &'a [String],
    /// The cookies of somebody who is signed in, for the addresses.
    pub session: Option<&'a Path>,
    /// What to click on in each of them, in this order, by the name that people see.
    pub clicks: &'a [String],
}

/// What the check of the files knows already.
pub struct Known<'a> {
    /// Pairs of colours in the tokens that nobody has to correct today.
    pub pairs: &'a [Faint],
    /// Modes that nothing in the app turns on.
    pub unseen: &'a BTreeSet<String>,
}

/// Opens components, when asked, and addresses. Nothing in the project changes. `covers` says which files count.
pub fn run(app: &Path, wanted: &Wanted<'_>, known: &Known<'_>, covers: impl Fn(&Path) -> bool) -> Result<Rendered, String> {
    let full = |path: &Path| path.canonicalize().map_err(|e| format!("{}: {e}", path.display()));
    let root = full(app)?;
    let mut input = json!({ "app": root, "urls": wanted.urls, "click": wanted.clicks });
    let (mut without, mut first, mut allow) = (Vec::new(), "light".to_string(), BTreeMap::new());
    if let Some(session) = wanted.session {
        input["session"] = json!(full(session)?);
    }
    if root.join("design/trueline.json").is_file() {
        let project = Project::open(&root)?;
        let (modes, theme) = modes(&project.resolver()?);
        input["modes"] = json!(modes);
        first = theme;
        allow.clone_from(&project.settings.allow);
        if wanted.components {
            let (with, others) = components(&project, covers)?;
            input["components"] = json!(with);
            input["css"] = json!(styles::entry_with(&root, &root.join(&project.settings.target()?.css)));
            without = others;
        }
    } else if wanted.components {
        return Err("--render opens the components in design/contracts, and this project has none. Use --url for a page that is running".into());
    }
    // After the project had its say: with Tailwind 3, the npm package would not help.
    let script = script()?;
    if wanted.urls.is_empty() && input["components"].as_array().is_none_or(Vec::is_empty) {
        return Ok(Rendered { tested: without, ..Rendered::default() });
    }

    let file = env::temp_dir().join(format!("trueline-render-{}.json", std::process::id()));
    fs::write(&file, input.to_string()).map_err(|e| format!("{}: {e}", file.display()))?;
    let runtime = env::var_os("TRUELINE_RUNTIME").unwrap_or_else(|| "node".into());
    // Node warns about what the packages of the app do.
    let done = Command::new(&runtime).arg(&script).arg(&file).env("NODE_NO_WARNINGS", "1").stdin(Stdio::null()).output();
    let _ = fs::remove_file(&file);
    let done = done.map_err(|e| format!("--render needs Node 22 or newer: {e}"))?;
    if !done.status.success() {
        return Err(format!("the browser tests could not run. {}", String::from_utf8_lossy(&done.stderr).trim()));
    }
    // In front of it can be what the settings of the app print.
    let answer = done.stdout.split(|b| *b == b'\n').rfind(|line| line.starts_with(b"{")).unwrap_or_default();
    let result: Value = serde_json::from_slice(answer).map_err(|e| format!("the browser tests gave no answer that can be read: {e}"))?;
    let (mut findings, mut faint) = (Vec::new(), Vec::new());
    for v in result["findings"].as_array().into_iter().flatten() {
        let Some(mut f) = finding(v).filter(|f| !allow.contains_key(f.rule)) else { continue };
        // Nobody sees a colour that is only wrong in a theme that nothing turns on, or the ring of a component that is only missing
        // there. Keys, and the rings of an address, are tested in the first theme alone and count for all of them.
        let by_theme = v["colors"].is_array() || v["rule"] == "focus-visible" && !wanted.urls.iter().any(|url| v["file"] == **url);
        let themes = v["modes"].as_array().into_iter().flatten().filter(|_| by_theme).map(|m| match m.as_str()? {
            LIGHT => Some("light"),
            // Settings on top of the first theme. Forced colours are those of the system, whatever the theme is.
            "light" | "more-contrast" | "compact" | "right-to-left" | "reduced-motion" => Some(first.as_str()),
            "forced-colors" => None,
            // Dark, or a theme of the design with its own name.
            name => Some(name),
        });
        let unseen = themes.map(|t| t.filter(|t| known.unseen.contains(*t))).collect::<Option<Vec<_>>>();
        if let Some(theme) = unseen.and_then(|all| all.first().copied()) {
            f.level = Level::Warn;
            f.message += &unseen_note(theme);
        }
        match pair(v, known.pairs) {
            Some(pair) => {
                f.status = Status::Existing;
                faint.push((format!("{} on {}", pair.foreground, pair.background), f));
            }
            None => findings.push(f),
        }
    }
    Ok(Rendered {
        findings,
        known: faint,
        tested: result["tested"].as_array().into_iter().flatten().cloned().chain(without).collect(),
        seconds: result["seconds"].as_f64().unwrap_or_default(),
    })
}
