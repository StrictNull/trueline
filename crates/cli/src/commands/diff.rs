//! `trueline diff`: what changed in the design since a commit, for the person who reviews it.

use crate::adopt::MADE_FROM;
use crate::design::project::{self, Project, RESOLVER, Settings, explain, token_files};
use crate::design::values::{plain, show};
use crate::count;
use clap::Args;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;
use trueline_contracts::{Contract, Mode, Problem, line};
use trueline_tokens::Color;
use trueline_tokens::contrast::Option_;
use trueline_tokens::dtcg::{Token, font_weight};
use trueline_tokens::names::is_private;
use trueline_tokens::resolver::{Input, Resolver};

#[derive(Args)]
pub struct DiffArgs {
    /// A commit, branch or tag. For a merge request, the commit where the branch started
    #[arg(default_value = "HEAD", value_name = "REF")]
    since: String,
    /// Tables for a comment in GitLab or GitHub
    #[arg(long, conflicts_with = "json")]
    markdown: bool,
    /// Machine-readable output
    #[arg(long)]
    json: bool,
}

/// Lower than this many times the minimum is close to it.
const CLOSE: f64 = 1.1;
const PAGE: &str = "color.surface.page";

#[derive(Serialize)]
pub struct Report {
    /// The commit.
    since: String,
    /// Every pair of colours has enough contrast, and every rule about it can be measured.
    valid: bool,
    new_modes: Vec<String>,
    removed_modes: Vec<String>,
    pub changed: Vec<Change>,
    added: BTreeMap<String, String>,
    removed: BTreeMap<String, String>,
    /// Old name, new name.
    renamed: BTreeMap<String, String>,
    /// Raw values that changed. Only other tokens use them.
    raw: Vec<String>,
    /// Fills that changed, and the colours that were made from the old one or are still the same as it.
    behind: BTreeMap<String, Vec<String>>,
    contrast: Vec<Moved>,
    /// Rules about contrast with a mistake in them.
    mistakes: Vec<String>,
    /// Rules about contrast that are gone or ask for less.
    pub rules: Vec<String>,
    /// Components that use a token that changed or is gone.
    components: BTreeMap<String, Vec<String>>,
    contracts: BTreeMap<String, Vec<String>>,
}

/// Tokens that changed in the same way.
#[derive(Serialize)]
pub struct Change {
    #[serde(rename = "type")]
    kind: String,
    pub tokens: Vec<String>,
    pub values: Vec<Values>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Values {
    pub mode: String,
    before: String,
    after: String,
    what: String,
}

/// A pair of colours that changed in a way that matters.
#[derive(Serialize)]
struct Moved {
    kind: Kind,
    text: String,
    on: String,
    mode: String,
    #[serde(flatten)]
    ratios: Ratios,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
struct Ratios {
    before: Option<f64>,
    after: f64,
    min: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Fails,
    Closer,
    Better,
    /// It was too low before, and this change did not make it worse.
    Known,
}

/// A contrast that is lower by less than this is the same one.
const SAME: f64 = 0.05;

/// A pair of colours in one mode.
pub struct Pair {
    pub ratio: f64,
    pub min: f64,
    pub options: Vec<Option_>,
}

/// One combination of modes with every value filled in.
pub fn mode(resolver: &Resolver, input: Input) -> Result<Mode, String> {
    let tokens = resolver.resolve(&input).map_err(|p| explain(vec![p]))?;
    Ok(Mode { name: String::new(), input, tokens })
}

/// Every combination of modes, the default first. Fails when a token has a problem.
pub fn modes(resolver: &Resolver) -> Result<Vec<Mode>, String> {
    let one = |input: Input| Ok(Mode { name: String::new(), tokens: resolver.usable(&input)?, input });
    resolver.inputs().into_iter().map(one).collect::<Result<_, _>>().map_err(explain)
}

/// Rules about contrast with a mistake in them. Nothing measures those.
pub fn mistakes(modes: &[Mode]) -> Vec<String> {
    let all: BTreeSet<(String, String)> = modes.iter().flat_map(|m| m.tokens.contrast(PAGE).1).map(|p| (p.path, p.message)).collect();
    all.into_iter().map(|(path, message)| format!("{}: {message}", code(&path))).collect()
}

/// The old version of each mode. `None` for a mode that is new.
pub fn before(old: &Resolver, new: &[Mode]) -> Result<Vec<Option<Mode>>, String> {
    let (contexts, usual) = (old.contexts(), &new[0].input);
    let input = |m: &Mode| {
        let mut out = old.inputs().swap_remove(0);
        for (name, known) in &contexts {
            match m.input.get(name) {
                Some(c) if known.contains(c) => _ = out.insert(name.clone(), c.clone()),
                Some(c) if usual.get(name) != Some(c) => return None,
                _ => {}
            }
        }
        // A kind of mode that was not there yet has nothing to compare, except for its default.
        let is_new = |(name, c): (&String, &String)| usual.get(name) != Some(c) && !contexts.iter().any(|(n, _)| n == name);
        (!m.input.iter().any(is_new)).then_some(out)
    };
    new.iter().map(|m| input(m).map(|i| mode(old, i)).transpose()).collect()
}

/// The names of tokens with another value in at least one mode, without raw values.
pub fn changed(old: &[Option<Mode>], new: &[Mode]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (old, new) in old.iter().zip(new).filter_map(|(old, new)| Some((old.as_ref()?, new))) {
        let differs = |path: &str, now: &Token| old.tokens.tokens.get(path).is_none_or(|t| plain(&t.value) != plain(&now.value));
        out.extend(new.tokens.tokens.iter().filter(|(p, t)| !is_private(p) && differs(p, t)).map(|(p, _)| p.clone()));
    }
    out
}

/// Every pair of colours that tokens and contracts name, in one mode.
pub fn measure<'c>(mode: &Mode, contracts: impl IntoIterator<Item = &'c Contract>) -> BTreeMap<(String, String), Pair> {
    let mut out: BTreeMap<(String, String), Pair> = BTreeMap::new();
    let own = mode.tokens.contrast(PAGE).0.into_iter().map(|p| (p.foreground, p.background, p.ratio, p.min, p.options));
    let theirs = contracts.into_iter().flat_map(|c| c.measure(mode));
    let theirs = theirs.map(|m| (m.pair.foreground, m.pair.background, m.ratio, m.pair.min, m.options));
    for (text, on, ratio, min, options) in own.chain(theirs) {
        // The strictest rule counts, on the worst background.
        let known = out.get(&(text.clone(), on.clone()));
        if known.is_none_or(|k| ratio / min < k.ratio / k.min) {
            out.insert((text, on), Pair { ratio, min, options });
        }
    }
    out
}

/// A name for some of the modes: `dark`, `light, dark with more contrast`. Empty when it is all of them.
pub fn name(all: &[&Input], some: &[&Input]) -> String {
    let mut left: Vec<Input> = some.iter().map(|i| (*i).clone()).collect();
    for modifier in all.first().into_iter().flat_map(|i| i.keys()) {
        let contexts: BTreeSet<&String> = all.iter().filter_map(|i| i.get(modifier)).collect();
        let with = |i: &Input, c: &String| {
            let mut i = i.clone();
            i.insert(modifier.clone(), c.clone());
            i
        };
        // It makes no difference here.
        if some.iter().all(|i| contexts.iter().all(|c| some.contains(&&with(i, c)))) {
            left.iter_mut().for_each(|i| _ = i.remove(modifier));
        }
    }
    let one = |i: &Input| {
        let theme = i.get("theme").cloned();
        let rest = |usual: bool| {
            let list = i.iter().filter(|(m, c)| *m != "theme" && (usual || all[0].get(*m) != Some(c)));
            list.map(|(m, c)| format!("{c} {m}")).collect::<Vec<_>>().join(" and ")
        };
        match (theme, rest(false)) {
            (Some(theme), rest) if rest.is_empty() => theme,
            (Some(theme), rest) => format!("{theme} with {rest}"),
            (None, rest_) if rest_.is_empty() => rest(true),
            (None, rest) => rest,
        }
    };
    let mut names: Vec<String> = Vec::new();
    for n in left.iter().map(one) {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    names.join(", ")
}

/// The modes that have the same value, by name. Modes without a value are left out.
fn grouped<T: PartialEq>(inputs: &[&Input], values: impl IntoIterator<Item = Option<T>>) -> Vec<(String, T)> {
    let mut groups: Vec<(T, Vec<&Input>)> = Vec::new();
    for (input, value) in inputs.iter().zip(values) {
        let Some(value) = value else { continue };
        match groups.iter_mut().find(|(v, _)| *v == value) {
            Some((_, list)) => list.push(input),
            None => groups.push((value, vec![input])),
        }
    }
    groups.into_iter().map(|(value, list)| (name(inputs, &list), value)).collect()
}

fn color_words(a: &Color, b: &Color) -> String {
    let ([l, c, h], [l2, c2, h2]) = (a.oklch(), b.oklch());
    let mut out: Vec<String> = Vec::new();
    let mut say = |text: &str| out.push(text.into());
    if a.alpha == 0.0 || b.alpha == 0.0 {
        return if b.alpha == 0.0 { "transparent now" } else { "not transparent any more" }.into();
    }
    if (a.alpha - b.alpha).abs() > 0.01 {
        say(if b.alpha < a.alpha { "more transparent" } else { "less transparent" });
    }
    let (step, darker) = ((l2 - l).abs(), l2 < l);
    match (step, darker) {
        (..0.015, _) => {}
        (..0.05, _) => say(if darker { "a little darker" } else { "a little lighter" }),
        (0.25.., _) => say(if darker { "much darker" } else { "much lighter" }),
        _ => say(if darker { "darker" } else { "lighter" }),
    }
    let gap = ((h2 - h + 180.0).rem_euclid(360.0) - 180.0).abs();
    match (c > 0.03, c2 > 0.03) {
        (false, true) => say("has a colour now"),
        (true, false) => say("hardly any colour now"),
        (true, true) => {
            if (c2 - c).abs() > 0.02 {
                say(if c2 > c { "more vivid" } else { "less vivid" });
            }
            if gap > 10.0 {
                say("another hue");
            }
        }
        (false, false) if (c2 - c).abs() > 0.012 => say(if c2 > c { "more tinted" } else { "less tinted" }),
        _ => {}
    }
    if out.is_empty() { "almost the same".into() } else { out.join(", ") }
}

/// Pixels or milliseconds.
fn amount(v: &Value) -> Option<f64> {
    let n = v["value"].as_f64()?;
    Some(match v["unit"].as_str()? {
        "rem" => n * 16.0,
        "s" => n * 1000.0,
        _ => n,
    })
}

/// A corner of this many pixels is round in full, whatever the size of the thing.
fn round(a: &Value, b: &Value) -> Option<String> {
    const ROUND: f64 = 9999.0;
    match (amount(a)? >= ROUND, amount(b)? >= ROUND) {
        (false, true) => Some("fully round now".into()),
        (true, false) => Some("not fully round any more".into()),
        _ => None,
    }
}

/// `20% larger`, or only the word when a percentage says nothing.
fn growth(a: f64, b: f64, [less, more]: [&str; 2]) -> String {
    let word = if b < a { less } else { more };
    let percent = ((b / a - 1.0) * 100.0).abs().round();
    if a <= 0.0 || b <= 0.0 || percent < 1.0 { word.into() } else { format!("{percent}% {word}") }
}

/// What happened to a value, in words.
fn words(kind: &str, a: &Value, b: &Value) -> String {
    let sizes = |a: &Value, b: &Value, words| Some(growth(amount(a)?, amount(b)?, words));
    let numbers = |words| Some(growth(a.as_f64()?, b.as_f64()?, words));
    let said = match kind {
        "color" => Color::from_token(a).ok().zip(Color::from_token(b).ok()).map(|(a, b)| color_words(&a, &b)),
        "dimension" => sizes(a, b, ["smaller", "larger"]),
        "duration" => sizes(a, b, ["shorter", "longer"]),
        "number" => numbers(["lower", "higher"]),
        "fontWeight" => font_weight(a).zip(font_weight(b)).map(|(a, b)| if b > a { "bolder" } else { "less bold" }.to_string()),
        "fontFamily" => Some(if show(a) == show(b) { "other fonts when it is missing" } else { "another font" }.to_string()),
        "typography" => {
            let part = |name: &str, kind: &str| (plain(&a[name]) != plain(&b[name])).then(|| words(kind, &a[name], &b[name]));
            let line = part("lineHeight", "number").map(|w| {
                if w.ends_with("lower") { "lines closer together" } else { "lines further apart" }.to_string()
            });
            let list = [part("fontSize", "dimension"), part("fontFamily", "fontFamily"), part("fontWeight", "fontWeight"), line];
            let list: Vec<String> = list.into_iter().flatten().collect();
            Some(if list.is_empty() { "other space between letters".into() } else { list.join(", ") })
        }
        "shadow" => Some(match (show(a) == "none", show(b) == "none") {
            (true, _) => "has a shadow now",
            (_, true) => "no shadow any more",
            _ => "another shadow",
        }.into()),
        "cubicBezier" => Some("another curve".into()),
        _ => None,
    };
    said.unwrap_or_default()
}

/// Names that are gone, each with the only new name that has the same values.
fn renames(old: &[Option<Mode>], new: &[Mode], gone: &BTreeSet<String>, fresh: &BTreeSet<String>) -> BTreeMap<String, String> {
    let value = |m: &Mode, path: &str| m.tokens.tokens.get(path).map(|t| (t.kind.clone(), plain(&t.value)));
    let was = |path: &str| old.iter().flatten().map(|m| value(m, path)).collect::<Vec<_>>();
    let is = |path: &str| old.iter().zip(new).filter(|(o, _)| o.is_some()).map(|(_, m)| value(m, path)).collect::<Vec<_>>();
    let group = |path: &str| path.split('.').next().unwrap_or_default().to_string();
    let twins = |a: &str| gone.iter().filter(|b| was(b) == was(a)).count();
    gone.iter()
        .filter(|a| twins(a) == 1)
        .filter_map(|a| {
            let mut same = fresh.iter().filter(|b| group(a) == group(b) && was(a) == is(b));
            Some((a.clone(), same.next().filter(|_| same.next().is_none())?.clone()))
        })
        .collect()
}

fn set_changes(what: &str, old: &[&String], new: &[&String]) -> Vec<String> {
    let list = |a: &[&String], b: &[&String]| a.iter().filter(|n| !b.contains(n)).map(|n| format!("`{n}`")).collect::<Vec<_>>();
    let (fresh, gone) = (list(new, old), list(old, new));
    let say = |word: &str, names: Vec<String>| {
        (!names.is_empty()).then(|| format!("{word} {what}{}: {}", if names.len() == 1 { "" } else { "s" }, names.join(", ")))
    };
    say("new", fresh).into_iter().chain(say("removed", gone)).collect()
}

fn contract_changes(old: &Contract, new: &Contract) -> Vec<String> {
    let mut out = set_changes("prop", &old.props.keys().collect::<Vec<_>>(), &new.props.keys().collect::<Vec<_>>());
    for (name, prop) in &new.props {
        let Some(was) = old.props.get(name).filter(|was| *was != prop) else { continue };
        let (a, b) = (was.values.clone().unwrap_or_default(), prop.values.clone().unwrap_or_default());
        out.extend(set_changes(&format!("`{name}` value"), &a.iter().collect::<Vec<_>>(), &b.iter().collect::<Vec<_>>()));
        if was.default != prop.default {
            let text = |v: &Option<Value>| v.as_ref().map_or("nothing".into(), |v| format!("`{}`", show(v)));
            out.push(format!("default of `{name}`: {} to {}", text(&was.default), text(&prop.default)));
        }
        if was.kind != prop.kind || was.required != prop.required {
            out.push(format!("`{name}` has another type, or is required now and was not"));
        }
    }
    out.extend(set_changes("state", &old.states.iter().collect::<Vec<_>>(), &new.states.iter().collect::<Vec<_>>()));
    out.extend(set_changes("part", &old.parts.keys().collect::<Vec<_>>(), &new.parts.keys().collect::<Vec<_>>()));
    if old.tokens != new.tokens {
        let (a, b) = (old.tokens(), new.tokens());
        let tokens = set_changes("token", &a.iter().collect::<Vec<_>>(), &b.iter().collect::<Vec<_>>());
        out.extend(if tokens.is_empty() { vec!["uses its tokens in other places".into()] } else { tokens });
    }
    if old.accessibility != new.accessibility {
        out.push("other accessibility rules".into());
    }
    if out.is_empty() && old != new {
        out.push("other text".into());
    }
    out
}

/// Runs git here. The error is what git says.
fn git(args: &[&str]) -> Result<String, String> {
    let out = Command::new("git").args(args).output().map_err(|e| format!("git does not start: {e}"))?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).to_string();
    if out.status.success() { Ok(text(&out.stdout)) } else { Err(text(&out.stderr).trim().into()) }
}

/// Contracts by the name of their file.
pub type Contracts = BTreeMap<String, Contract>;

fn parse(files: impl IntoIterator<Item = (String, String)>) -> Result<Contracts, String> {
    let read = |(file, yaml): (String, String)| match Contract::parse(&yaml) {
        Ok(c) => Ok((file.split('.').next().unwrap_or_default().to_string(), c)),
        Err(problems) => {
            let one = |p: &Problem| format!("design/contracts/{file}:{}: {}", line(&yaml, &p.path), p.message);
            Err(problems.iter().map(one).collect::<Vec<_>>().join("\n  "))
        }
    };
    files.into_iter().map(read).collect()
}

/// The contracts of the project as they are now.
pub fn contracts(root: &Path) -> Result<Contracts, String> {
    let mut found = Vec::new();
    for file in fs::read_dir(root.join("design/contracts")).into_iter().flatten().flatten().map(|e| e.path()) {
        if file.extension().is_some_and(|e| e == "yaml" || e == "yml") {
            let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            found.push((file.file_name().unwrap_or_default().to_string_lossy().to_string(), text));
        }
    }
    parse(found)
}

fn report(since: &str) -> Result<Report, String> {
    let project = Project::open(Path::new("."))?;
    git(&["rev-parse", "--show-toplevel"]).map_err(|e| format!("diff compares with a commit, and needs a git repository. {e}"))?;
    let commit = git(&["rev-parse", "--verify", "--quiet", "--end-of-options", &format!("{since}^{{commit}}")]).map_err(|_| {
        if since == "HEAD" {
            return "there is no commit here yet. Commit once, and `trueline diff` compares with that".to_string();
        }
        format!(
            "there is no commit, branch or tag called `{since}` here. A CI job often has only the last commit, so fetch it first \
with `git fetch origin {since}`"
        )
    })?;
    let commit = commit.trim();
    let read = |path: &str| git(&["show", &format!("{commit}:./design/{path}")]);
    // Git says the same about a file that is not there and one it cannot read.
    let json = |path: &str| read(path).ok().map(|text| trueline_project::plain(&text).map_err(|e| format!("design/{path}: {e}"))).transpose();
    let then = |e: String| format!("in `{since}`, {e}");
    let settings = json("trueline.json").and_then(|v| v.map(Settings::read).transpose()).map_err(then)?;
    let Some(settings) = settings.filter(|s| !s.extends.is_empty() || read(RESOLVER).is_ok()) else {
        return Err(format!("`{since}` has no design/{RESOLVER}, so there is nothing to compare with. Choose a later commit"));
    };
    let old_files = token_files(&settings, json).map_err(then)?;
    let (old_resolver, resolver) = (project::resolver(&old_files)?, project.resolver()?);
    let new = modes(&resolver)?;
    let old = before(&old_resolver, &new)?;
    let now = contracts(&project.root)?;
    let list = git(&["ls-tree", "--name-only", commit, "design/contracts/"])?;
    let names = list.lines().filter_map(|l| l.rsplit('/').next()).filter(|n| n.ends_with(".yaml") || n.ends_with(".yml"));
    // An old contract with a mistake is as good as none.
    let was: Contracts =
        names.filter_map(|n| parse([(n.to_string(), read(&format!("contracts/{n}")).ok()?)]).ok()).flatten().collect();

    let short = git(&["rev-parse", "--short", commit])?.trim().to_string();
    let mut out = compare(&old, &new, &was, &now);
    out.since = if short.starts_with(since) || since.starts_with(&short) { short } else { format!("{since} ({short})") };
    let contexts = |r: &Resolver| -> Vec<String> {
        r.contexts().into_iter().flat_map(|(m, all)| all.into_iter().map(move |c| format!("{c} {m}"))).collect()
    };
    let (a, b) = (contexts(&old_resolver), contexts(&resolver));
    out.new_modes = b.iter().filter(|m| !a.contains(m)).cloned().collect();
    out.removed_modes = a.into_iter().filter(|m| !b.contains(m)).collect();
    Ok(out)
}

pub fn compare(old: &[Option<Mode>], new: &[Mode], was: &Contracts, now: &Contracts) -> Report {
    let both: Vec<(&Mode, &Mode)> = old.iter().zip(new).filter_map(|(o, n)| Some((o.as_ref()?, n))).collect();
    let inputs: Vec<&Input> = both.iter().map(|(_, n)| &n.input).collect();
    let names = |modes: &mut dyn Iterator<Item = &Mode>| modes.flat_map(|m| m.tokens.tokens.keys().cloned()).collect::<BTreeSet<_>>();
    let (then, today) = (names(&mut old.iter().flatten()), names(&mut new.iter()));
    let public = |p: &&String| !is_private(p);
    let gone: BTreeSet<String> = then.difference(&today).filter(public).cloned().collect();
    let fresh: BTreeSet<String> = today.difference(&then).filter(public).cloned().collect();
    let renamed = renames(old, new, &gone, &fresh);

    let get = |m: &'_ Mode, path: &str| m.tokens.tokens.get(path).cloned();
    let mut raw = Vec::new();
    let mut changed: Vec<Change> = Vec::new();
    for path in then.intersection(&today) {
        let one = |(a, b): &(&Mode, &Mode)| {
            let (a, b) = (get(a, path)?, get(b, path)?);
            let (before, after) = (show(&a.value), show(&b.value));
            let what = || match &b.kind {
                kind if a.kind != *kind => "another type".into(),
                kind => path.starts_with("radius").then(|| round(&a.value, &b.value)).flatten().unwrap_or_else(|| words(kind, &a.value, &b.value)),
            };
            (plain(&a.value) != plain(&b.value)).then(|| (before, after, what()))
        };
        let values = grouped(&inputs, both.iter().map(one)).into_iter();
        let values: Vec<Values> = values.map(|(mode, (before, after, what))| Values { mode, before, after, what }).collect();
        if values.is_empty() {
            continue;
        }
        if is_private(path) {
            raw.push(path.clone());
            continue;
        }
        let kind = both.iter().find_map(|(_, m)| get(m, path)).map(|t| t.kind).unwrap_or_default();
        match changed.iter_mut().find(|c| c.kind == kind && c.values == values) {
            Some(same) => same.tokens.push(path.clone()),
            None => changed.push(Change { kind, tokens: vec![path.clone()], values }),
        }
    }

    let list = |modes: Vec<&Mode>, paths: &BTreeSet<String>, skip: &dyn Fn(&String) -> bool| {
        let inputs: Vec<&Input> = modes.iter().map(|m| &m.input).collect();
        let text = |path: &String| {
            let values = grouped(&inputs, modes.iter().map(|m| Some(show(&m.tokens.tokens.get(path)?.value))));
            let one = |(mode, v): (String, String)| if mode.is_empty() { v } else { format!("{v} in {mode}") };
            values.into_iter().map(one).collect::<Vec<_>>().join(", ")
        };
        paths.iter().filter(|p| !skip(p)).map(|p| (p.clone(), text(p))).collect::<BTreeMap<_, _>>()
    };
    let added = list(new.iter().collect(), &fresh, &|p| renamed.values().any(|n| n == p));
    let removed = list(old.iter().flatten().collect(), &gone, &|p| renamed.contains_key(p));

    let moved = changed.iter().flat_map(|c| &c.tokens).chain(removed.keys()).chain(renamed.keys()).collect::<BTreeSet<_>>();
    let uses = |c: &Contract| c.tokens().into_iter().filter(|t| moved.contains(t)).collect::<Vec<_>>();
    let components = now.iter().map(|(name, c)| (name.clone(), uses(c))).filter(|(_, l)| !l.is_empty()).collect();

    let mut contracts: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, c) in now {
        let what = was.get(name).map_or_else(|| vec!["new".to_string()], |w| contract_changes(w, c));
        if !what.is_empty() {
            contracts.insert(name.clone(), what);
        }
    }
    contracts.extend(was.keys().filter(|n| !now.contains_key(*n)).map(|n| (n.clone(), vec!["removed".to_string()])));

    let (contrast, passes) = pairs(old, new, was, now, &renamed);
    let behind = behind(&both, &changed);
    let mistakes = mistakes(new);
    let rules = rules(&both);
    Report {
        since: String::new(), new_modes: Vec::new(), removed_modes: Vec::new(), valid: passes && mistakes.is_empty(), changed, added, removed, renamed,
        raw, behind, contrast, mistakes, rules, components, contracts,
    }
}

/// The colours of a button under the pointer and while it is pressed are made from its own, and so is its edge. In an app that had
/// its colours already, links and the focus ring can be the same one. Whoever changes only the button leaves the old colour there.
fn behind(both: &[(&Mode, &Mode)], changed: &[Change]) -> BTreeMap<String, Vec<String>> {
    let moved: BTreeSet<&String> = changed.iter().flat_map(|c| &c.tokens).collect();
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for fill in moved.iter().filter(|p| p.starts_with("color.action.")) {
        let made: &[&str] = if fill.ends_with(".bg") { &["-hover", "-pressed"] } else { &[] };
        let made: Vec<String> = made.iter().map(|state| format!("{fill}{state}")).collect();
        // An edge that has another colour than the button on purpose says nothing here.
        let edge = fill.strip_suffix(".bg").map(|button| format!("{button}.border"));
        let is_made = |path: &String| both.iter().any(|(_, new)| new.tokens.tokens.get(path).and_then(|t| t.description.as_deref()).is_some_and(|about| about.contains(MADE_FROM)));
        let made: Vec<String> = made.into_iter().chain(edge.filter(is_made)).collect();
        let made = if fill.ends_with("ghost.bg-hover") { vec![fill.replace("-hover", "-pressed")] } else { made };
        let was = both.iter().filter_map(|(old, new)| Some((old.tokens.color(fill)?, new))).filter(|(was, new)| new.tokens.color(fill).is_some_and(|is| is.hex() != was.hex()));
        // Grays are often the same without having to do with each other.
        let is_same = |was: &Color, new: &Mode, path: &str| was.oklch()[1] >= 0.05 && new.tokens.color(path).is_some_and(|c| c.hex() == was.hex());
        let stays = |(was, new): (Color, &&Mode)| {
            let all = new.tokens.tokens.iter().filter(|(p, t)| t.kind == "color" && !is_private(p) && !moved.contains(p));
            all.map(|(p, _)| p).filter(|p| made.contains(p) || !made.is_empty() && is_same(&was, new, p)).cloned().collect::<Vec<_>>()
        };
        let stay: BTreeSet<String> = was.flat_map(stays).collect();
        if !stay.is_empty() {
            out.insert((*fill).clone(), stay.into_iter().collect());
        }
    }
    out
}

/// Pairs that matter to a reviewer, the worst first, and whether this change leaves none of them with too little contrast.
fn pairs(old: &[Option<Mode>], new: &[Mode], was: &Contracts, now: &Contracts, renamed: &BTreeMap<String, String>) -> (Vec<Moved>, bool) {
    // A token with another name is still the same one.
    let old_name = |path: &String| renamed.iter().find(|(_, now)| *now == path).map_or(path, |(old, _)| old).clone();
    let inputs: Vec<&Input> = new.iter().map(|m| &m.input).collect();
    let after: Vec<_> = new.iter().map(|m| measure(m, now.values())).collect();
    let before: Vec<_> = old.iter().map(|m| m.as_ref().map(|m| measure(m, was.values())).unwrap_or_default()).collect();
    let rank = |ratio: f64, min: f64| if ratio < min { 0 } else { 1 + u8::from(ratio >= min * CLOSE) };
    let judge = |b: Option<&Pair>, a: &Pair| {
        let (now, then) = (rank(a.ratio, a.min), b.map(|b| rank(b.ratio, b.min)));
        let kind = match then {
            Some(0) if now == 0 && b.is_some_and(|b| a.ratio > b.ratio - SAME) => Kind::Known,
            _ if now == 0 => Kind::Fails,
            Some(then) if now > then => Kind::Better,
            // The ratio can also stay, or grow, while the minimum moves up.
            Some(then) if now < then && b.is_some_and(|b| a.ratio < b.ratio) => Kind::Closer,
            None if now == 1 => Kind::Closer,
            _ => return None,
        };
        Some((kind, Ratios { before: b.map(|b| b.ratio), after: a.ratio, min: a.min }))
    };
    let mut out = Vec::new();
    for pair in after.iter().flat_map(BTreeMap::keys).collect::<BTreeSet<_>>() {
        let old = (old_name(&pair.0), old_name(&pair.1));
        let values = before.iter().zip(&after).map(|(b, a)| judge(b.get(&old), a.get(pair)?));
        for (mode, (kind, ratios)) in grouped(&inputs, values) {
            out.push(Moved { kind, text: pair.0.clone(), on: pair.1.clone(), mode, ratios });
        }
    }
    out.sort_by_key(|m| m.kind as u8);
    let passes = out.iter().all(|m| m.kind != Kind::Fails);
    (out, passes)
}

/// A pair can also pass because its rule is gone.
fn rules(both: &[(&Mode, &Mode)]) -> Vec<String> {
    let mut out = BTreeSet::new();
    for (old, new) in both {
        let after = measure(new, []);
        for ((text, on), was) in measure(old, []) {
            let both_exist = new.tokens.tokens.contains_key(&text) && new.tokens.tokens.contains_key(&on);
            match after.get(&(text.clone(), on.clone())) {
                None if both_exist => _ = out.insert(format!("`{text}` on `{on}` is not measured any more")),
                Some(now) if now.min < was.min => {
                    out.insert(format!("`{text}` on `{on}` needs {}:1, and needed {}:1", now.min, was.min));
                }
                _ => {}
            }
        }
    }
    out.into_iter().collect()
}

/// A table. Names and values are between backticks, which only Markdown shows.
struct Table {
    title: &'static str,
    head: &'static [&'static str],
    rows: Vec<Vec<String>>,
}

fn code(text: &str) -> String {
    format!("`{text}`")
}

/// Names in one cell: a few, and how many more there are.
fn few(list: &[String]) -> String {
    let shown = list.iter().take(3).map(|t| code(t)).collect::<Vec<_>>().join(", ");
    if list.len() > 3 { format!("{shown} and {} more", list.len() - 3) } else { shown }
}

impl Report {
    fn is_empty(&self) -> bool {
        let lists = [&self.new_modes, &self.removed_modes, &self.raw, &self.rules];
        let maps = [&self.added, &self.removed, &self.renamed];
        self.changed.is_empty() && self.contracts.is_empty() && lists.iter().all(|l| l.is_empty()) && maps.iter().all(|m| m.is_empty())
    }

    fn verdict(&self) -> String {
        let of = |kind| self.contrast.iter().filter(|m| m.kind == kind).map(|m| (&m.text, &m.on)).collect::<BTreeSet<_>>().len();
        let known = match of(Kind::Known) {
            0 => String::new(),
            1 => " 1 pair of colours had too little contrast before, and still has.".to_string(),
            n => format!(" {n} pairs of colours had too little contrast before, and still have."),
        };
        match (self.valid, of(Kind::Fails) > 0) {
            (true, _) if known.is_empty() => " Every pair of colours has enough contrast.".into(),
            (true, _) => known,
            (false, false) => format!(" Some contrast cannot be measured.{known}"),
            (false, true) => format!(" Some contrast is too low.{known}"),
        }
    }

    fn summary(&self) -> String {
        if self.is_empty() {
            let is_fine = self.valid && self.contrast.iter().all(|m| m.kind != Kind::Known);
            return format!("The design is the same as in {}.{}", self.since, if is_fine { String::new() } else { self.verdict() });
        }
        let tokens: usize = self.changed.iter().map(|c| c.tokens.len()).sum();
        let mut out: Vec<String> = (tokens > 0).then(|| format!("{} changed", count(tokens, "token"))).into_iter().collect();
        for (list, word) in [(&self.added, "added"), (&self.removed, "removed"), (&self.renamed, "renamed")] {
            if !list.is_empty() {
                out.push(format!("{} {word}", count(list.len(), "token")));
            }
        }
        let mut text = if out.is_empty() { "The tokens look the same.".to_string() } else { format!("{}.", out.join(", ")) };
        if tokens == 0 && !self.raw.is_empty() {
            text += &format!(" {} changed, and no token that components use shows it.", count(self.raw.len(), "raw value"));
        }
        if !self.components.is_empty() {
            let n = self.components.len();
            text += &format!(" {} {} a token that changed.", count(n, "component"), if n == 1 { "uses" } else { "use" });
        }
        text + &self.verdict()
    }

    fn tables(&self) -> Vec<Table> {
        let every = |mode: &str| if mode.is_empty() { "all".to_string() } else { mode.to_string() };
        let changes = |title, kinds: &[&str], other: bool| {
            let mine = self.changed.iter().filter(|c| kinds.contains(&c.kind.as_str()) != other);
            let rows = mine.flat_map(|c| {
                c.values.iter().enumerate().map(|(i, v)| {
                    let tokens = if i == 0 { few(&c.tokens) } else { String::new() };
                    vec![tokens, every(&v.mode), code(&v.before), code(&v.after), v.what.clone()]
                })
            });
            Table { title, head: &["Token", "Mode", "Before", "After", "What it does"], rows: rows.collect() }
        };
        let contrast = |title, kind| {
            let ratio = |r: f64| format!("{r:.2}:1");
            let row = |m: &Moved| {
                let was = m.ratios.before.map_or("new".into(), ratio);
                let colors = format!("{} on {}", code(&m.text), code(&m.on));
                vec![colors, every(&m.mode), was, ratio(m.ratios.after), format!("needs {}:1", m.ratios.min)]
            };
            let rows = self.contrast.iter().filter(|m| m.kind == kind).map(row).collect();
            Table { title, head: &["Colours", "Mode", "Before", "After", "Minimum"], rows }
        };
        let pairs = |title, head, map: &BTreeMap<String, String>, cell: fn(&str) -> String| {
            Table { title, head, rows: map.iter().map(|(a, b)| vec![code(a), cell(b)]).collect() }
        };
        let modes = [("new", &self.new_modes), ("removed", &self.removed_modes)];
        let modes = modes.iter().flat_map(|(word, list)| list.iter().map(|m| vec![code(m), (*word).to_string()])).collect();
        let what = |list: &Vec<String>| list.join(". ");
        let list = |title, all: &[String]| Table { title, head: &["Rule"], rows: all.iter().map(|r| vec![r.clone()]).collect() };
        let all = vec![
            contrast("Contrast that is too low", Kind::Fails),
            list("Contrast that cannot be measured", &self.mistakes),
            contrast("Contrast that came close to its minimum", Kind::Closer),
            list("Contrast that is checked less", &self.rules),
            contrast("Contrast that got better", Kind::Better),
            changes("Colours", &["color"], false),
            Table {
                title: "Colours that did not change along", head: &["Changed", "Still from the old colour"],
                rows: self.behind.iter().map(|(fill, all)| vec![code(fill), all.iter().map(|t| code(t)).collect::<Vec<_>>().join(", ")]).collect(),
            },
            changes("Type", &["typography", "fontFamily", "fontWeight"], false),
            changes("Sizes and space", &["dimension"], false),
            changes("Shadows, motion and other values", &["color", "typography", "fontFamily", "fontWeight", "dimension"], true),
            pairs("Renamed tokens", &["Before", "After"], &self.renamed, code),
            pairs("Removed tokens", &["Token", "It was"], &self.removed, str::to_string),
            pairs("Added tokens", &["Token", "Value"], &self.added, str::to_string),
            Table { title: "Modes", head: &["Mode", "Change"], rows: modes },
            Table {
                title: "Contracts", head: &["Component", "Change"],
                rows: self.contracts.iter().map(|(n, l)| vec![code(n), what(l)]).collect(),
            },
            Table {
                title: "Components that use these tokens", head: &["Component", "Tokens"],
                rows: self.components.iter().map(|(n, l)| vec![code(n), few(l)]).collect(),
            },
        ];
        all.into_iter().filter(|t| !t.rows.is_empty()).collect()
    }

    fn text(&self) -> String {
        let mut out = format!("Design changes since {}\n\n{}\n", self.since, self.summary());
        for table in self.tables() {
            let rows: Vec<Vec<String>> = table.rows.iter().map(|r| r.iter().map(|c| c.replace('`', "")).collect()).collect();
            let width = |i: usize| rows.iter().filter_map(|r| r.get(i)).map(|c| c.chars().count()).max().unwrap_or(0);
            let wide = table.head.len() > 2;
            out += &format!("\n{}\n", table.title);
            for row in &rows {
                let cells: Vec<String> = row.iter().enumerate().map(|(i, c)| format!("{c:<w$}", w = width(i))).collect();
                // The names are long, so they get a line of their own.
                let line = match row[0].as_str() {
                    _ if !wide => cells.join("  "),
                    "" => format!("  {}", cells[1..].join("  ")),
                    name => format!("{name}\n    {}", cells[1..].join("  ")),
                };
                out += &format!("  {}\n", line.trim_end());
            }
        }
        out
    }

    fn markdown(&self) -> String {
        let mut out = format!("## Design changes since {}\n\n{}\n", self.since, self.summary());
        for table in self.tables() {
            let row = |cells: Vec<String>| format!("| {} |\n", cells.join(" | "));
            let mut text = row(table.head.iter().map(|h| (*h).to_string()).collect());
            text += &row(table.head.iter().map(|_| "---".to_string()).collect());
            text.extend(table.rows.iter().map(|r| row(r.iter().map(|c| c.replace('|', "\\|")).collect())));
            // Long tables start closed, so the summary and what fails stay in view.
            out += &if table.rows.len() > 12 {
                format!("\n<details>\n<summary>{} ({})</summary>\n\n{text}\n</details>\n", table.title, table.rows.len())
            } else {
                format!("\n### {}\n\n{text}", table.title)
            };
        }
        out
    }
}

pub fn run(args: &DiffArgs) -> Result<bool, String> {
    let report = report(&args.since)?;
    if args.json {
        println!("{}", serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?);
    } else if args.markdown {
        print!("{}", report.markdown());
    } else if report.is_empty() && report.tables().is_empty() {
        println!("{}", report.summary());
    } else {
        print!("{}", report.text());
    }
    Ok(report.valid)
}
