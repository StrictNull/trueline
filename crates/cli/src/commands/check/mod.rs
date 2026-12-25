//! `trueline check`

pub mod render;

use crate::adopt::joined;
use crate::app::{App, relative};
use self::render::Rendered;
use crate::{count, few, write_json};
use clap::Args;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use trueline_check::baseline::{self, Baseline};
use trueline_check::component::contract_name;
use trueline_check::finding::{By, Finding, Level, RENDERED, RULES, Status};
use trueline_check::fix::{self, Change};
use trueline_check::project::{self, Report};
use trueline_contracts::words::suggest;
use trueline_project::packages::normal;
use trueline_tokens::contrast::Option_;
use trueline_tokens::dtcg;

#[derive(Args)]
pub struct CheckArgs {
    /// App folders, or files and folders in an app to look at only those
    #[arg(default_value = ".")]
    paths: Vec<PathBuf>,
    /// Find every React and Tailwind app inside the given folders
    #[arg(long)]
    discover: bool,
    /// Machine-readable output
    #[arg(long)]
    json: bool,
    /// Only these rules, and with them what was there before Trueline
    #[arg(long, value_delimiter = ',')]
    rule: Vec<String>,
    /// Only files that differ from the last commit, including new ones
    #[arg(long)]
    changed: bool,
    /// Replace what looks and works the same, such as bg-[var(--primary)] with bg-primary
    #[arg(long)]
    fix: bool,
    /// Also open the components in a real browser, and try keys, focus, contrast and small screens
    #[arg(long)]
    render: bool,
    /// Also open this page of an app that is running, such as http://localhost:5173. Can be given more than once
    #[arg(long, value_delimiter = ',')]
    url: Vec<String>,
    /// A signed-in session for the pages of --url, as saved by `npx playwright open --save-storage=<file> <address>`
    #[arg(long, value_name = "file", requires = "url")]
    session: Option<PathBuf>,
    /// Click on what has this name first, such as the button that opens a dialog. Can be given more than once
    #[arg(long, value_name = "name", requires = "url")]
    click: Vec<String>,
    /// List warnings one by one, not only as totals
    #[arg(long)]
    warnings: bool,
    /// List written exceptions
    #[arg(long)]
    exceptions: bool,
    /// Only totals per app
    #[arg(long)]
    summary: bool,
    /// Record today's violations in design/baseline.json, or shrink it if it exists
    #[arg(long)]
    write_baseline: bool,
}

/// Why nothing in a path was checked.
pub const LEFT_OUT: &str = "Trueline reads TSX, JSX, TS, JS and CSS files. It leaves out tests, stories, settings, generated files, what git \
ignores, folders such as public, and packages with a package.json of their own.";

const NEEDS_A_PERSON: &str = "Not checked, needs a person: meaningful alt text, focus order, clear labels and errors, \
screen reader experience, captions.";

pub fn run(args: &CheckArgs) -> Result<bool, String> {
    let apps: Vec<(PathBuf, Vec<PathBuf>)> = if args.discover {
        args.paths.iter().flat_map(|p| project::discover(p)).map(|app| (app, Vec::new())).collect()
    } else {
        parts(&args.paths)?
    };
    if apps.is_empty() {
        return Err("no React and Tailwind apps found".into());
    }
    let browser = args.render || !args.url.is_empty();
    let rules: Vec<&str> = RULES.into_iter().chain(RENDERED).collect();
    if let Some(wrong) = args.rule.iter().find(|r| !rules.contains(&r.as_str())) {
        return Err(format!("there is no rule called `{wrong}`. {}", suggest(wrong, &rules)));
    }
    if browser && args.write_baseline {
        return Err("a baseline has no place for what the browser finds. Leave out --render and --url, or --write-baseline".into());
    }
    if args.write_baseline && (!args.rule.is_empty() || args.changed || apps.iter().any(|(_, only)| !only.is_empty())) {
        return Err("--write-baseline needs every rule and file, so it cannot be combined with --rule, --changed or a part of an app".into());
    }
    let mut reports = Vec::new();
    for (app, only) in &apps {
        let file = app.join("design/baseline.json");
        let mut known = if file.is_file() {
            Some(Baseline::from_json(&crate::design::project::read(&file)?).map_err(|e| format!("{}: {e}", file.display()))?)
        } else {
            None
        };
        let changed = if args.changed { Some(Changed::read(app)?) } else { None };
        let is_in = |file: &Path| only.is_empty() || app.join(file).canonicalize().is_ok_and(|file| only.iter().any(|o| file.starts_with(o)));
        let wanted = |f: &Finding| {
            (args.rule.is_empty() || args.rule.iter().any(|r| r == f.rule)) && changed.as_ref().is_none_or(|c| c.covers(f)) && is_in(Path::new(&f.file))
        };
        let mut report = project::check(app, known.as_ref())?;
        let is_empty = report.read.is_empty() && report.unreadable.is_empty();
        let asked = if only.is_empty() { std::slice::from_ref(app) } else { only };
        if (is_empty || !report.adopted && asked.iter().all(|folder| is_above(folder))) && !args.discover && args.url.is_empty() {
            return Err(nothing(app, only));
        }
        let mut fixed = Vec::new();
        if args.fix {
            // Of two classes for one property the first can only be replaced after the second, or the other one would win.
            loop {
                let (mut files, round) = fix::apply(app, report.findings.iter().filter(|f| wanted(f)))?;
                if round.is_empty() {
                    break;
                }
                if let Some(known) = known.as_mut() {
                    for c in &round {
                        known.remove(&c.file, &c.from);
                        known.rename(&c.file, &c.from, &c.to);
                    }
                    files.insert("design/baseline.json".into(), dtcg::format(&known.to_json()));
                }
                crate::design::project::write_all(app, &files)?;
                fixed.extend(round);
                report = project::check(app, known.as_ref())?;
            }
            fixed.sort_by(|a: &Change, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
        }
        if args.write_baseline {
            let next = match &report.baseline {
                Some((_, left)) => left.clone(),
                None => {
                    let all = Baseline::record(report.all());
                    for f in report.findings.iter_mut().filter(|f| f.level == Level::Block) {
                        f.status = Status::Existing;
                    }
                    all
                }
            };
            write_json(&file, &next.to_json())?;
            report.baseline = Some((next.len(), next));
        }
        name_the_new_ones(&mut report.findings, changed.as_ref(), app);
        let known = report.known_pairs();
        let unmeasured = unmeasured(&report);
        let without = without(&report, only);
        report.findings.retain(|f| wanted(f));
        let mut rendered = None;
        if browser {
            let same = |a: &Finding, b: &Finding| (a.rule, &a.file, a.line, &a.found) == (b.rule, &b.file, b.line, &b.found);
            let covers = |file: &Path| changed.as_ref().is_none_or(|c| c.has(file)) && is_in(file);
            let what = render::Wanted { components: args.render, urls: &args.url, session: args.session.as_deref(), clicks: &args.click };
            let known = render::Known { pairs: &known, unseen: &report.unseen };
            let mut seen = render::run(app, &what, &known, covers)?;
            // The browser only opened what `--changed` asks for, so all that it found counts.
            let asked = |f: &Finding| args.rule.is_empty() || args.rule.iter().any(|r| r == f.rule);
            seen.findings.retain(|f| asked(f) && !report.findings.iter().any(|known| same(known, f)));
            seen.known.retain(|(_, f)| asked(f));
            report.findings.append(&mut seen.findings);
            rendered = Some(seen);
        }
        report.findings.iter_mut().for_each(|f| f.message = crate::commands(&f.message));
        reports.push(Checked { report, fixed, rendered, unmeasured, without });
    }
    let clean = reports.iter().all(|c| !c.report.findings.iter().any(Finding::blocks));
    let mut out = BufWriter::new(std::io::stdout().lock());
    let written = if args.json { print_json(&mut out, &reports, args) } else { print_text(&mut out, &reports, args) };
    match written.and_then(|()| out.flush()) {
        // `trueline check | head` closes the pipe early, which is fine.
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(e.to_string()),
        _ => Ok(clean),
    }
}

/// Whether apps lie below a folder that is none itself, such as the root of a repository. A script there does not make it one.
fn is_above(folder: &Path) -> bool {
    let apps = project::discover(folder);
    !apps.iter().any(|app| app == folder) && !(apps.is_empty() && project::adopted(folder).is_empty())
}

/// For a folder without a file that counts, such as the root of a repository. "0 blocking" would say that all is well.
fn nothing(app: &Path, only: &[PathBuf]) -> String {
    let here = match only {
        [] => app.to_path_buf(),
        [one, ..] => one.clone(),
    };
    let start = Path::new(".").canonicalize().unwrap_or_default();
    let path = |folder: PathBuf| relative(&start, &folder.canonicalize().unwrap_or(folder)).trim_start_matches("./").to_string();
    let (what, apps) = match project::adopted(&here) {
        none if none.is_empty() => ("There are apps in", project::discover(&here)),
        all => ("Trueline is set up in", all),
    };
    let here = path(here);
    let apps: Vec<String> = apps.into_iter().map(path).filter(|app| *app != here).collect();
    let name = if here.is_empty() { "this folder" } else { &here };
    match apps.len() {
        0 => format!("there is nothing to check in {name}. {LEFT_OUT}"),
        1..=3 => format!("there is nothing to check in {name} itself. {what} {}, so run `trueline check {}`", joined(&apps), apps.join(" ")),
        _ => format!("there is nothing to check in {name} itself. {what} {}. `trueline check --discover` looks at all of them", few(&apps, 3)),
    }
}

/// The apps that somebody asked for, each with the files and folders in it that count. None means all of them.
fn parts(paths: &[PathBuf]) -> Result<Vec<(PathBuf, Vec<PathBuf>)>, String> {
    let mut out: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    let here = Path::new(".").canonicalize().unwrap_or_default();
    for path in paths {
        let full = path.canonicalize().map_err(|_| format!("there is no file or folder called {}", path.display()))?;
        let is_app = |folder: &Path| folder.join("package.json").is_file();
        let (app, part) = if is_app(&full) || full.is_dir() && full.ancestors().all(|f| !is_app(f)) {
            (path.clone(), None)
        } else {
            let app = full.ancestors().find(|f| is_app(f)).ok_or_else(|| format!("{} is not in an app: no folder above it has a package.json", path.display()))?;
            let from_here = app.strip_prefix(&here).unwrap_or(app);
            (if from_here.as_os_str().is_empty() { ".".into() } else { from_here.to_path_buf() }, Some(full))
        };
        match (out.iter_mut().find(|(a, _)| a.canonicalize().ok() == app.canonicalize().ok()), part) {
            // The whole app was asked for as well.
            (Some((_, all)), None) => all.clear(),
            (Some((_, all)), Some(part)) if !all.is_empty() => all.push(part),
            (Some(_), Some(_)) => {}
            (None, part) => out.push((app, part.into_iter().collect())),
        }
    }
    Ok(out)
}

/// Rules that look things up in the stylesheets and the Tailwind config, for every file.
const BY_THEME: [&str; 4] = ["contrast-text", "contrast-ui", "focus-removed", "unknown-token"];

/// The files of one app that differ from the last commit.
pub struct Changed {
    root: PathBuf,
    files: BTreeSet<PathBuf>,
    /// The first line and the number of lines of each change. In a file that is not in here every line counts.
    lines: BTreeMap<PathBuf, Vec<(usize, usize)>>,
}

impl Changed {
    fn read(app: &Path) -> Result<Self, String> {
        let root = app.canonicalize().map_err(|e| format!("{}: {e}", app.display()))?;
        let git = |folder: &Path, args: &[&str]| -> Result<Option<String>, String> {
            let out = Command::new("git").args(args).current_dir(folder).output().map_err(|e| format!("--changed needs git: {e}"))?;
            Ok(out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned()))
        };
        let Some(top) = git(&root, &["rev-parse", "--show-toplevel"])? else {
            return Err(format!("--changed compares with the last commit, but {} is not in a git repository", app.display()));
        };
        let top = PathBuf::from(top.trim_end_matches(['\r', '\n']));
        let new = git(&top, &["ls-files", "-z", "--others", "--exclude-standard"])?.unwrap_or_default();
        // Before the first commit every file is new.
        let known = match git(&top, &["diff", "-z", "--name-only", "HEAD"])? {
            Some(list) => list,
            None => git(&top, &["ls-files", "-z"])?.unwrap_or_default(),
        };
        let files = new.split('\0').chain(known.split('\0')).filter(|f| !f.is_empty()).map(|f| top.join(f)).collect();
        // The settings of whoever runs this can give a difference another form.
        let plain = ["-c", "core.quotepath=false", "diff", "HEAD", "-U0", "-M", "--no-color", "--no-ext-diff", "--no-textconv", "--dst-prefix=b/"];
        let difference = git(&top, &plain)?.unwrap_or_default();
        let lines = changed_lines(&difference).into_iter().map(|(file, lines)| (top.join(file), lines)).collect();
        Ok(Self { root, files, lines })
    }

    fn has(&self, file: &Path) -> bool {
        self.files.contains(&self.full(file))
    }

    fn full(&self, file: &Path) -> PathBuf {
        let path = self.root.join(file);
        path.canonicalize().unwrap_or(path)
    }

    /// The code that somebody wants to write into a file. What its last version does not have is new.
    pub fn of_draft(app: &Path, file: &str, code: &str) -> Self {
        let root = app.canonicalize().unwrap_or_else(|_| app.to_path_buf());
        let committed = Command::new("git").args(["show", &format!("HEAD:./{file}")]).current_dir(&root).output().ok().filter(|out| out.status.success());
        let old = committed.map(|out| String::from_utf8_lossy(&out.stdout).into_owned()).or_else(|| std::fs::read_to_string(root.join(file)).ok());
        let mut before = BTreeMap::<&str, usize>::new();
        old.iter().flat_map(|text| text.lines()).for_each(|line| *before.entry(line.trim()).or_default() += 1);
        let mut is_new = |line: &str| before.get_mut(line.trim()).filter(|n| **n > 0).map(|n| *n -= 1).is_none();
        let new = code.lines().enumerate().filter(|(_, line)| is_new(line)).map(|(i, _)| (i + 1, 1)).collect();
        let mut me = Self { files: BTreeSet::new(), lines: BTreeMap::new(), root };
        let path = me.full(Path::new(file));
        me.files.insert(path.clone());
        me.lines.insert(path, new);
        me
    }

    /// It is on a line that changed, or in a file that is new.
    fn has_line(&self, f: &Finding) -> bool {
        let file = self.full(Path::new(&f.file));
        self.files.contains(&file) && self.lines.get(&file).is_none_or(|all| all.iter().any(|(from, n)| (*from..from + n).contains(&f.line)))
    }

    /// Warnings stop nobody, so an old file can be full of them. Those on other lines say nothing about this change.
    fn is_part(&self, f: &Finding) -> bool {
        f.level == Level::Block && self.has(Path::new(&f.file)) || self.has_line(f)
    }

    fn covers(&self, f: &Finding) -> bool {
        let has = |file: &str| self.has(Path::new(file));
        let design = self.root.join("design");
        let tokens = ["tokens", "tokens.resolver.json", "trueline.json", "shared"].map(|n| design.join(n));
        let is_theme = |p: &Path| {
            let is_sheet = p.extension().is_some_and(|e| ["css", "scss", "sass", "less"].iter().any(|kind| e == *kind));
            is_sheet || p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("tailwind.config."))
        };
        // A change in the tokens can break any file, a change in the theme whatever has its name or colour from there, and a change in a
        // contract its component and the colours that it asks for.
        let breaks = |p: &PathBuf| {
            tokens.iter().any(|t| p.starts_with(t)) || BY_THEME.contains(&f.rule) && is_theme(p) || f.rule.starts_with("contrast-") && p.starts_with(design.join("contracts"))
        };
        let contracts = design.join("contracts");
        let is_its_contract = |p: &PathBuf| p.parent() == Some(&contracts) && contract_name(&p.to_string_lossy()) == contract_name(&f.file);
        self.is_part(f)
            || f.blocks() && self.files.iter().any(breaks)
            || f.rule.starts_with("voice-") && has("design/voice.yaml")
            || f.rule.starts_with("contract-") && self.files.iter().any(is_its_contract)
    }
}

/// The baseline says how many there were in a file, and not on which lines. When there are more now, those on lines that changed are the
/// new ones. Where git does not know either, the message says that another line can be it.
pub fn name_the_new_ones(findings: &mut [Finding], changed: Option<&Changed>, app: &Path) {
    let mut same: BTreeMap<(baseline::Key, String), Vec<usize>> = BTreeMap::new();
    for (i, f) in findings.iter().enumerate().filter(|(_, f)| f.level == Level::Block && f.contrast.as_ref().is_none_or(|c| c.name.is_none())) {
        same.entry((baseline::key(f), f.message.clone())).or_default().push(i);
    }
    let new = |all: &[usize]| all.iter().filter(|i| findings[**i].status == Status::New).count();
    let same: Vec<(usize, Vec<usize>)> = same.into_values().map(|all| (new(&all), all)).filter(|(new, all)| (1..all.len()).contains(new)).collect();
    let read = if same.is_empty() || changed.is_some() { None } else { Changed::read(app).ok() };
    for (new, all) in same {
        let is_changed = |i: &usize| changed.or(read.as_ref()).is_some_and(|c| c.has_line(&findings[*i]));
        let (lines, others): (Vec<usize>, Vec<usize>) = all.iter().partition(|i| is_changed(i));
        let is_sure = lines.len() == new;
        for (at, i) in lines.iter().rev().chain(others.iter().rev()).enumerate() {
            let f = &mut findings[*i];
            f.status = if at < new { Status::New } else { Status::Existing };
            if at < new && !is_sure {
                f.message += &format!(" There are {} of these in this file, and design/baseline.json knows {}. Another line can be the new one.", all.len(), all.len() - new);
            }
        }
    }
}

/// The changes in the output of `git diff -U0`: the file as it is called now, with the first line and the number of lines.
fn changed_lines(difference: &str) -> BTreeMap<&str, Vec<(usize, usize)>> {
    let mut out = BTreeMap::<&str, Vec<(usize, usize)>>::new();
    let (mut file, mut text) = (None, 0);
    for line in difference.lines() {
        // A line of the file itself can look like anything.
        if text > 0 && line.starts_with(['+', '-']) {
            text -= 1;
        } else if line.starts_with("diff --git ") {
            file = None;
        } else if let Some(name) = line.strip_prefix("rename to ").or_else(|| line.strip_prefix("+++ b/")) {
            // Git puts a tab behind a name with a space in it.
            let name = name.trim_end_matches('\t');
            file = Some(name);
            out.entry(name).or_default();
        } else if let Some((old, new)) = line.strip_prefix("@@ -").and_then(|l| l.split_once(" @@")?.0.split_once(" +")) {
            let part = |s: &str| {
                let (from, n) = s.split_once(',').unwrap_or((s, "1"));
                Some((from.parse::<usize>().ok()?, n.parse::<usize>().ok()?))
            };
            let (Some((_, gone)), Some((from, n))) = (part(old), part(new)) else { continue };
            text = gone + n;
            if let Some(all) = file.and_then(|f| out.get_mut(f)) {
                all.push((from, n));
            }
        }
    }
    out
}

struct Checked {
    report: Report,
    fixed: Vec<Change>,
    rendered: Option<Rendered>,
    unmeasured: Option<&'static str>,
    /// Paths that somebody named, and nothing in them was checked.
    without: Vec<String>,
}

/// Those of the named paths that have no file that counts. "0 blocking" would say too much about them.
fn without(report: &Report, only: &[PathBuf]) -> Vec<String> {
    let root = report.root.canonicalize().unwrap_or_else(|_| report.root.clone());
    let files: Vec<PathBuf> = report.read.iter().chain(report.findings.iter().map(|f| &f.file)).map(|file| normal(&root.join(file))).collect();
    let without = only.iter().filter(|path| !files.iter().any(|file| file.starts_with(path)));
    without.map(|path| relative(&root, path).trim_start_matches("./").to_string()).collect()
}

/// What keeps the tokens from being read, so nobody could measure them. The finding itself can be left out with `--rule`.
fn unmeasured(report: &Report) -> Option<&'static str> {
    let has = |rule: &str, place: &str| report.findings.iter().any(|f| f.rule == rule && f.file.starts_with(place));
    if has("token-invalid", "") {
        return Some("a token cannot be used. See token-invalid");
    }
    has("generated-stale", "design/shared/").then_some("the copy of the shared design is missing. See generated-stale")
}

fn print_json(out: &mut impl Write, reports: &[Checked], args: &CheckArgs) -> std::io::Result<()> {
    let apps: Vec<Value> = reports
        .iter()
        .map(|c @ Checked { report: r, fixed, rendered, .. }| {
            let mut app = json!({
                "app": r.root, "files": r.files, "tailwind": r.tailwind, "modes": r.modes, "unseenModes": r.unseen, "themePairs": r.pairs,
                "phase": phase(r), "unreadable": r.unreadable, "unchecked": unchecked(c), "fixedSinceBaseline": fixed_since(r),
                "findings": r.findings, "exceptions": r.excepted,
            });
            if args.fix {
                app["fixed"] = json!(fixed);
            }
            if let Some(b) = rendered {
                let known: Vec<_> = b.known.iter().map(|(pair, f)| json!({ "pair": pair, "finding": f })).collect();
                app["browser"] = json!({ "tested": b.tested, "seconds": b.seconds, "known": known });
            }
            app
        })
        .collect();
    serde_json::to_writer_pretty(&mut *out, &json!({ "version": 1, "apps": apps }))?;
    writeln!(out)
}

/// What a run without findings does not say anything about.
fn unchecked(c: &Checked) -> Option<String> {
    let paths = (!c.without.is_empty()).then(|| format!("Nothing in {} was checked. {LEFT_OUT}", c.without.join(" and ")));
    let names = c.report.gap.as_ref().map(|gap| format!("Not every class name was looked up, because {gap}."));
    let all: Vec<String> = paths.into_iter().chain(names).collect();
    (!all.is_empty()).then(|| all.join(" "))
}

/// How many of the known findings are gone.
fn fixed_since(r: &Report) -> usize {
    r.baseline.as_ref().map_or(0, |(before, left)| before.saturating_sub(left.len()))
}

fn phase(r: &Report) -> &'static str {
    match &r.baseline {
        None if r.adopted => "enforced",
        None => "not adopted",
        Some((_, left)) if left.is_empty() => "enforced",
        Some(_) => "migrating",
    }
}

fn by_rule<'f>(findings: impl Iterator<Item = &'f Finding>) -> Vec<(&'static str, usize)> {
    let mut m = BTreeMap::new();
    for f in findings {
        *m.entry(f.rule).or_insert(0) += 1;
    }
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by_key(|(r, n)| (std::cmp::Reverse(*n), *r));
    v
}

pub fn print_options(out: &mut impl Write, options: &[Option_]) -> std::io::Result<()> {
    for o in options {
        writeln!(out, "        option: {}, {} {} gives {:.2}:1", o.description, o.hex, o.value, o.ratio)?;
    }
    Ok(())
}

fn print_finding(out: &mut impl Write, f: &Finding) -> std::io::Result<()> {
    let wcag = f.wcag.map(|w| format!(" (WCAG {w})")).unwrap_or_default();
    writeln!(out, "  {}:{}:{}  {}  {}", f.file, f.line, f.column, f.rule, f.found)?;
    writeln!(out, "        {}{wcag}", f.message)?;
    if let Some(fix) = &f.fix {
        if let Some(r) = &fix.replace {
            let certain = if fix.by == By::Trueline { "same result" } else { "suggestion" };
            writeln!(out, "        use: {r} ({certain})")?;
        }
        print_options(out, &fix.options)?;
    }
    Ok(())
}

/// What was tested, because no findings and nothing tested are not the same.
fn print_browser(out: &mut impl Write, b: &Rendered, args: &CheckArgs) -> std::io::Result<()> {
    let checks = |t: &Value| t["checks"].as_object().into_iter().flatten().filter_map(|(_, n)| n.as_u64()).sum::<u64>();
    let total: u64 = b.tested.iter().map(checks).sum();
    match b.tested.iter().filter(|t| checks(t) > 0).count() {
        0 if b.tested.is_empty() && args.changed => writeln!(out, "  in a browser: nothing was opened, because no component with a contract and an example changed")?,
        0 if b.tested.is_empty() => {
            let other = crate::commands("`trueline check --url <address>`");
            writeln!(out, "  in a browser: nothing was opened. No component here has a contract and an example. {other} opens a page that is running")?;
        }
        0 => writeln!(out, "  in a browser: nothing was opened")?,
        n => writeln!(out, "  in a browser: {n} opened, {total} things measured in {:.0} s", b.seconds)?,
    }
    let mut known = BTreeMap::<&str, usize>::new();
    b.known.iter().for_each(|(pair, _)| *known.entry(pair).or_default() += 1);
    for (pair, n) in &known {
        writeln!(out, "  known from the tokens: {pair}, seen in {}", count(*n, "place"))?;
    }
    for t in b.tested.iter().filter(|t| checks(t) == 0) {
        let why = t["skipped"][0]["reason"].as_str().map(|r| format!(", because {}", r.trim_end_matches('.'))).unwrap_or_default();
        writeln!(out, "  not tested: {}{why}", t["name"].as_str().unwrap_or_default())?;
    }
    let all = args.warnings;
    let skipped = b.tested.iter().filter(|t| checks(t) > 0).flat_map(|t| t["skipped"].as_array().into_iter().flatten().map(move |s| (t, s)));
    let skipped: Vec<_> = skipped.collect();
    for (t, s) in skipped.iter().filter(|_| all) {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        writeln!(out, "  skipped  {}  {}  {}", text(&t["name"]), text(&s["check"]), text(&s["reason"]))?;
    }
    if !all && !skipped.is_empty() {
        writeln!(out, "  {} skipped. --warnings says which, and why.", count(skipped.len(), "check"))?;
    }
    Ok(())
}

fn print_text(out: &mut impl Write, reports: &[Checked], args: &CheckArgs) -> std::io::Result<()> {
    for c @ Checked { report: r, fixed, rendered, unmeasured, .. } in reports {
        let new: Vec<&Finding> = r.findings.iter().filter(|f| f.blocks()).collect();
        let existing: Vec<&Finding> = r.findings.iter().filter(|f| f.status == Status::Existing).collect();
        let warnings: Vec<&Finding> = r.findings.iter().filter(|f| f.level == Level::Warn).collect();
        let modes: Vec<String> =
            r.modes.iter().map(|m| if r.unseen.contains(m) { format!("{m} (not turned on yet)") } else { m.clone() }).collect();
        let mut about = vec![count(r.files, "file")];
        about.extend(r.tailwind.map(|n| format!("Tailwind {n}")));
        about.extend((!modes.is_empty()).then(|| format!("themes: {}", modes.join(", "))));
        writeln!(out, "\n{}  ({}, {})", r.root.display(), about.join(", "), phase(r))?;
        for change in fixed {
            writeln!(out, "  fixed  {}:{}  {} is now {}", change.file, change.line, change.from, change.to)?;
        }
        if args.fix && fixed.is_empty() {
            writeln!(out, "  Nothing to fix without a review.")?;
        }
        // A shorter class can make a line fit that did not fit before.
        let changed: BTreeSet<&str> = fixed.iter().map(|change| change.file.as_str()).collect();
        let changed: Vec<&str> = changed.into_iter().collect();
        if let Some(line) = App::open(&r.root).ok().filter(|_| !fixed.is_empty()).and_then(|a| a.layout(&changed)) {
            writeln!(out, "  {line}")?;
        }
        if !args.summary {
            for f in &new {
                print_finding(out, f)?;
            }
            // Known accessibility failures stay visible until they are fixed. The rest shows up for whoever asks.
            for f in existing.iter().filter(|f| f.wcag.is_some() || !args.rule.is_empty()) {
                write!(out, "  known")?;
                print_finding(out, f)?;
            }
            if args.warnings {
                for f in &warnings {
                    print_finding(out, f)?;
                }
            }
            if args.exceptions {
                for f in &r.excepted {
                    writeln!(out, "  exception  {}:{}  {}  {}", f.file, f.line, f.rule, f.found)?;
                }
            }
        }
        let list = |v: Vec<(&str, usize)>| v.iter().map(|(r, n)| format!("{r} {n}")).collect::<Vec<_>>().join(", ");
        writeln!(out, "  {} blocking{}", new.len(), if new.is_empty() { String::new() } else { format!(": {}", list(by_rule(new.iter().copied()))) })?;
        if !existing.is_empty() {
            writeln!(out, "  {} known from before: {}", existing.len(), list(by_rule(existing.iter().copied())))?;
        }
        if fixed_since(r) > 0 {
            writeln!(out, "  {} fixed since the baseline. Run with --write-baseline to lock that in.", fixed_since(r))?;
        }
        if !warnings.is_empty() {
            writeln!(out, "  {}: {}", count(warnings.len(), "warning"), list(by_rule(warnings.iter().copied())))?;
        }
        if let Some(b) = rendered {
            print_browser(out, b, args)?;
        }
        if r.pairs == 0 && r.tailwind.is_none() {
            writeln!(out, "  Contrast was not measured, because {}.", unmeasured.unwrap_or("no token says what it has to be readable on"))?;
        } else if r.pairs == 0 {
            let why = unmeasured.unwrap_or("the names of the colours are not known");
            writeln!(out, "  Theme contrast was not measured, because {why}. Classes that set both text and background were.")?;
        }
        if let Some(sentence) = unchecked(c) {
            writeln!(out, "  {sentence}")?;
        }
        if !r.unreadable.is_empty() {
            writeln!(out, "  could not read: {}", r.unreadable.join(", "))?;
        }
    }
    writeln!(out, "\n{NEEDS_A_PERSON}")
}
