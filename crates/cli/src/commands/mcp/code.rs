//! The tool that checks code before it is written, or as it is.

use super::{Answer, text};
use crate::commands::check::{Changed, LEFT_OUT, name_the_new_ones};
use crate::count;
use crate::design::project::{self, Project};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::{Component, Path};
use trueline_check::baseline::Baseline;
use trueline_check::component::contract_name;
use trueline_check::finding::{By, Finding, Level, Status};
use trueline_check::project as checker;
use trueline_contracts::modes;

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

pub(super) fn check_code(project: &Project, args: &Map<String, Value>) -> Answer {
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
