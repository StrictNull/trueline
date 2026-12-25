//! `trueline extend`: a project starts to build on a design that others use too.

use crate::commands::diff::{self, Report, contracts, modes};
use crate::design::entries::{Entry, all, notes};
use crate::design::merge::{Design, Files, Kept, Plan, details, list_of, pins, range, usual_with, with};
use crate::design::project::{self, LOCK, New, Output, Project, RESOLVER, SETTINGS, Settings, Target, resolver, sources, token_files};
use crate::design::screen::Screen;
use crate::design::shared::{self, Found};
use crate::commands::sync::Update;
use crate::design::values::{same, show};
use crate::{count, few, lines, write_json};
use clap::Args;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use trueline_check::baseline::{Baseline, key};
use trueline_check::finding::Finding;
use trueline_check::project::{self as checker, check};
use trueline_contracts::Mode;
use trueline_contracts::words::suggest;
use trueline_export::tailwind::{clashes, triggers};
use trueline_project::compose::inside;
use trueline_project::settings::{REACT, REACT3, formats};
use trueline_project::source::Kind;
use trueline_project::{Source, VOICE};
use trueline_tokens::dtcg::{self, Token};
use trueline_tokens::names::{css_variable, is_private};
use trueline_tokens::resolver::{Layer, Resolver};

#[derive(Args)]
pub struct ExtendArgs {
    /// A folder such as `../brand`, an npm package, or a git address with a tag such as `https://host/brand.git#v1`
    source: String,
    /// Take the value of the shared design for everything it has. This changes how the app looks
    #[arg(long)]
    replace: bool,
    /// Show what would change, and write nothing
    #[arg(long)]
    dry_run: bool,
    /// In a folder without a design: the format to write there, from `trueline export --list`
    #[arg(long, value_name = "FORMAT", requires = "folder", conflicts_with = "replace")]
    to: Option<String>,
    /// The folder for the files of that format, such as src/main/java
    #[arg(long, requires = "to")]
    folder: Option<String>,
}

const SEMANTIC: &str = "tokens/semantic.json";
const WORDS: &str = include_str!("../../../../templates/voice.yaml");

/// The start of a line, such as `  2 values stay`.
fn some(n: usize, one: &str, [is, are]: [&str; 2]) -> String {
    format!("  {} {}", count(n, one), if n == 1 { is } else { are })
}

/// `dark`, or `more contrast`.
fn mode_name(modifier: &str, context: &str) -> String {
    if modifier == "theme" { context.into() } else { format!("{context} {modifier}") }
}

/// The own token files are about to change. One that is somewhere else can be the file of another project too.
fn check_files(project: &Project) -> Result<(), String> {
    for file in project.files.keys().filter(|f| !f.starts_with("shared/")) {
        let path = inside(file).ok_or_else(|| {
            format!(
                "design/{RESOLVER} names {file}. That is not in the design folder, so another project can use it too, and it stays as it is. \
Copy it to design/tokens, name the copy instead, and try again"
            )
        })?;
        shared::real_place(&project.root, &format!("design/{path}"))?;
    }
    Ok(())
}

/// Reads the design at its source.
fn find(root: &Path, source: &Source) -> Result<Found, String> {
    let hint = match source.kind {
        Kind::Package => "Install it with the package manager of this project and try again".to_string(),
        _ => format!("In the project whose design it should have, `trueline share {source}` makes one"),
    };
    shared::find(root, source)?.ok_or_else(|| format!("{}. {hint}", shared::absent(root, source)))
}

/// Every token file of a project that builds on designs, one of which is not written yet. `own` has the files of the
/// project itself.
fn token_files_with(root: &Path, settings: &Settings, (source, found): (&Source, &Found), own: &Files) -> Result<Files, String> {
    let copy = format!("{}/", trueline_project::shared::folder(&source.name));
    token_files(settings, |path| match path.strip_prefix(&copy) {
        Some(rest) => found.files.get(rest).map(|text| trueline_project::json(text).map_err(|e| format!("{path} {e}"))).transpose(),
        None if path.starts_with("shared/") => project::read_if_there(&root.join("design").join(path)),
        None => Ok(own.get(path).cloned()),
    })
}

/// Two tokens with one name in CSS, of which only one can count there. `is_own` knows the values that stay.
fn same_name(plan: &Plan, modes: &[Mode], is_own: &dyn Fn(&String) -> bool, replace: bool) -> Result<(), String> {
    let found: BTreeSet<(String, String, String)> = modes.iter().flat_map(|mode| clashes(&mode.tokens)).collect();
    let say = |(name, a, b): (String, String, String)| {
        // The one that only one of them has belongs to that one. When both have both, the one that stays is the project's.
        let rank = |path: &String| (!plan.old.has(path), plan.shared.has(path), !is_own(path));
        let (mine, theirs) = if rank(&a) < rank(&b) { (a, b) } else { (b, a) };
        format!("{mine} of this project and {theirs} of the shared design are both `{name}`")
    };
    let list: Vec<String> = found.into_iter().filter(|(_, a, b)| plan.old.has(a) || plan.old.has(b)).map(say).collect();
    if list.is_empty() {
        return Ok(());
    }
    let same = if replace {
        "To take the shared one, remove the token of this project from design/tokens. To keep both"
    } else {
        "When two of these mean the same, rename one, so that it has the same name in both designs. When they do not"
    };
    Err(format!(
        "two tokens cannot have one name in CSS and different values. Nothing was written\n{}{same}, give one another name in CSS, such as \
`\"$extensions\": {{ \"dev.strictnull.trueline\": {{ \"css\": \"--brand-accent\" }} }}`, and use that in the code too. Then try again",
        lines(&list)
    ))
}

/// Everything that happens to a project, worked out before anything is written.
struct Change {
    settings: Settings,
    /// The files of the project itself, by their path in `design/`.
    own: Files,
    /// What to tell about it.
    said: String,
    drops_words: bool,
}

/// What a project and a shared design have for one token in one mode.
fn both(path: &str, mine: &Token, theirs: &Token) -> String {
    if !same(&mine.value, &theirs.value) {
        return format!("{} here, {} there", show(&mine.value), show(&theirs.value));
    }
    let [a, b] = [mine, theirs].map(|t| css_variable(path, &t.extensions));
    let (more, less) = (details(mine), details(theirs));
    let other = more.keys().chain(less.keys()).find(|field| more.get(*field) != less.get(*field));
    let what = match other {
        _ if a != b => format!("but `{a}` here and `{b}` there"),
        _ if mine.kind != theirs.kind => format!("but a {} here and a {} there", mine.kind, theirs.kind),
        Some(field) => format!("with another `{field}`"),
        None => match [mine, theirs].map(|t| dtcg::reference(&t.source)) {
            [a, b] if a == b => "but not in every combination of modes".into(),
            [_, Some(there)] => format!("but it follows {there} there"),
            [here, None] => format!("but it follows {} here", here.unwrap_or_default()),
        },
    };
    format!("{} in both, {what}", show(&mine.value))
}

/// The own values that are left, and why. `pins` had no token before.
fn values_that_stay(plan: &Plan, (kept, own): (&Kept, &Files), pins: &[Entry], source: &Source) -> Result<String, String> {
    let (mut different, mut pinned, mut only_here, mut kept_in_new) = (Vec::new(), Vec::new(), BTreeSet::new(), BTreeMap::new());
    let (mut own_modes, mut ranges): (BTreeMap<String, usize>, BTreeSet<&str>) = (BTreeMap::new(), BTreeSet::new());
    let mut seen = BTreeMap::new();
    // Raw values say little to a person, so they come last.
    let mut places: Vec<&(Layer, String)> = kept.keys().collect();
    places.sort_by_key(|(layer, path)| (is_private(path), plan.rank(layer)));
    // A raw value that is new here stands behind a token that is in the list.
    for (layer, path) in places.into_iter().filter(|(_, path)| !is_private(path) || plan.old.has(path)) {
        let mode = if let Layer::Mode(modifier, context) = layer { mode_name(modifier, context) } else { String::new() };
        if !plan.old.knows(layer) {
            let file = sources(list_of(&own[RESOLVER], layer)).pop().unwrap_or_default();
            *kept_in_new.entry((mode, file)).or_insert(0) += 1;
            continue;
        }
        if !plan.shared.knows(layer) {
            *own_modes.entry(mode).or_default() += 1;
            continue;
        }
        // Its steps say little one by one.
        if let Some(range) = range(path).filter(|range| plan.shared.has(path) || ranges.contains(range)) {
            ranges.insert(range);
            continue;
        }
        if !plan.shared.has(path) {
            only_here.insert(path.clone());
            continue;
        }
        if !seen.contains_key(layer) {
            let tokens = |design: &Design| design.tokens(&usual_with(design, layer));
            seen.insert(layer, (tokens(&plan.old)?, tokens(&plan.shared)?));
        }
        let (old, new) = &seen[layer];
        if let (Some(a), Some(b)) = (old.tokens.get(path), new.tokens.get(path)) {
            let place = if mode.is_empty() { mode } else { format!(" in {mode}") };
            let list = if pins.iter().any(|p| p.path == *path) { &mut pinned } else { &mut different };
            list.push(format!("{path}{place}: {}", both(path, a, b)));
        }
    }
    let mut out = String::new();
    if !different.is_empty() {
        let start = some(different.len(), "value", ["of this project stays", "of this project stay"]);
        out += &format!("{start}, because {source} has something else:\n{}", lines(&different));
    }
    if !ranges.is_empty() {
        let list: Vec<String> = ranges.iter().map(|range| range.to_string()).collect();
        let (start, them) = (some(list.len(), "range", ["of colours stays whole", "of colours stay whole"]), if list.len() == 1 { "it" } else { "them" });
        out += &format!(
            "{start}: {}. A token that follows the shared design has its colours from {them}. Take {them} out of design/tokens too, and it has \
those of {source}.\n",
            few(&list, 6)
        );
    }
    if !only_here.is_empty() {
        let list: Vec<String> = only_here.into_iter().collect();
        let start = some(list.len(), "token", ["of this project stays, because it is", "of this project stay, because they are"]);
        out += &format!("{start} not in {source}: {}\n", few(&list, 4));
    }
    if !pinned.is_empty() {
        let start = some(pinned.len(), "token", ["is", "are"]);
        out += &format!("{start} new in this project, to keep what the app has from Tailwind or its own stylesheet:\n{}", lines(&pinned));
    }
    for (mode, n) in own_modes {
        let stay = if n == 1 { "stays as it is" } else { "stay as they are" };
        out += &format!("  {} for {mode} {stay}, because {source} does not have {mode}.\n", count(n, "value"));
    }
    for ((mode, file), n) in kept_in_new {
        out += &format!(
            "  {source} also has {mode}, which this project did not have. {} in design/{file} keep the look as it is there. To follow the \
shared design in {mode}, leave only `{{}}` in that file and run `trueline sync`.\n",
            count(n, "value")
        );
    }
    Ok(out)
}

/// What was in the files of the project and is in none now, though no value changes by it.
fn what_goes(before: &Files, after: &Files, source: &Source) -> String {
    let notes = |files: &Files| {
        let mut out = Vec::new();
        files.values().for_each(|doc| notes(doc, "", &mut out));
        out.into_iter().collect::<BTreeSet<_>>()
    };
    let raw = |files: &Files| files.values().flat_map(all).map(|e| e.path).filter(|p| is_private(p)).collect::<BTreeSet<_>>();
    let gone: BTreeSet<String> = notes(before).difference(&notes(after)).map(|(path, _)| path.clone()).collect();
    let unused: Vec<String> = raw(before).difference(&raw(after)).cloned().collect();
    let mut out = String::new();
    for (list, what, [one, more]) in [
        (gone.into_iter().collect(), "note", [" beside a token went, such as a `$description`", " beside tokens went, such as a `$description`"]),
        (unused, "raw value", [" went, because no token uses it", " went, because no token uses them"]),
    ] {
        let (why, put) = if list.len() == 1 { (one, ["it", "it"]) } else { (more, ["them", "they"]) };
        if !list.is_empty() {
            out += &format!("  {}{why}: {}. Put {} in {source} if {} should stay.\n", count(list.len(), what), few(&list, 4), put[0], put[1]);
        }
    }
    out
}

/// Modes that `--replace` brings along, and what switches them on.
fn new_modes(plan: &Plan, new: &Resolver, source: &Source, is_react: bool) -> String {
    let usual = new.inputs().swap_remove(0);
    let mut out = String::new();
    for (modifier, contexts) in new.contexts() {
        let is_new = |c: &&String| usual.get(&modifier) != Some(c) && !plan.old.knows(&Layer::Mode(modifier.clone(), (*c).clone()));
        for context in contexts.iter().filter(is_new) {
            let on = triggers(new, &modifier, context).join("` or `");
            let too = if is_react && context == "dark" { ", and `dark:` in the code follows that now" } else { "" };
            let mode = mode_name(&modifier, context);
            out += &format!("  {source} also has {mode}, which this project did not have. `{on}` switches it on{too}.\n");
        }
    }
    out
}

/// What `--replace` changes in the values and in the names in CSS.
fn values_that_change(before: &[Option<Mode>], after: &[Mode], report: &Report) -> String {
    let mut by_mode: BTreeMap<&str, usize> = BTreeMap::new();
    for change in &report.changed {
        change.values.iter().for_each(|v| *by_mode.entry(&v.mode).or_default() += change.tokens.len());
    }
    let mut by_mode: Vec<(&str, usize)> = by_mode.into_iter().collect();
    by_mode.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let by_mode: Vec<String> = by_mode.iter().map(|(m, n)| format!("{n} in {}", if m.is_empty() { "every mode" } else { m })).collect();
    let mut out = match report.changed.iter().map(|c| c.tokens.len()).sum() {
        0 => "  No value changes.\n".to_string(),
        n => {
            let them = if n == 1 { "it" } else { "them" };
            let start = some(n, "token", ["gets", "get"]);
            format!("{start} another value: {}. Once the files are written, `trueline diff HEAD` lists {them}.\n", few(&by_mode, 4))
        }
    };
    let old = before[0].iter().flat_map(|m| &m.tokens.tokens).filter(|(path, _)| !is_private(path));
    let renamed = old.filter_map(|(path, a)| {
        let (a, b) = (css_variable(path, &a.extensions), css_variable(path, &after[0].tokens.tokens.get(path)?.extensions));
        (a != b).then(|| format!("`{a}` is `{b}` now"))
    });
    let renamed: Vec<String> = renamed.collect();
    if !renamed.is_empty() {
        let them = if renamed.len() == 1 { "it" } else { "them" };
        out += &format!("  {} in CSS, so change {them} in the code too:\n{}", count(renamed.len(), "other name"), lines(&renamed));
    }
    out
}

/// The last proof: the stylesheet of the app gives every variable the value that it had.
fn on_screen(
    root: &Path, source: &Source, before: Result<Screen, String>, outputs: &BTreeMap<String, Output>, tailwind: u32,
) -> Result<String, String> {
    let (before, after) = match before.and_then(|before| Ok((before, Screen::read(root, outputs, tailwind)?))) {
        Ok(both) => both,
        Err(e) => return Ok(format!("  Only the tokens were compared, and not the stylesheet of the app: {e}.\n")),
    };
    let wrong = before.differences(&after);
    if !wrong.is_empty() {
        let keep = if tailwind == 3 {
            "give their classes the values they have now in `theme.extend` in the config of Tailwind"
        } else {
            "add their names to `keep`, under `targets` in design/trueline.json"
        };
        return Err(format!(
            "names in the stylesheet of this app would get the value of {source}. Nothing was written\n{}To keep them, {keep}. Or use \
--replace to take the shared design as it is",
            lines(&wrong)
        ));
    }
    let mut out = String::new();
    if !after.is_whole {
        out += "  Tailwind is not installed here, so not all of its own names were compared. Install the packages first to be sure.\n";
    }
    let woken = before.woken(&after, root, outputs);
    if !woken.is_empty() {
        out += &format!("  These did nothing in the code until now, and {source} gives them a meaning. Look at them:\n{}", lines(&woken));
    }
    Ok(out)
}

/// Whether the project can drop its own words. The template that `trueline init` wrote says nothing about this project.
fn drops_words(root: &Path, found: &Found) -> Option<bool> {
    let own = fs::read_to_string(root.join("design").join(VOICE)).ok()?;
    let same = |text: &str| own.lines().eq(text.lines());
    Some(same(found.files.get(VOICE)?) || same(WORDS))
}

/// Works out the new design of a project, or says why it cannot be.
fn work_out(project: &Project, (source, found): (&Source, &Found), replace: bool) -> Result<Change, String> {
    let root = &project.root;
    let mut settings = project.settings.clone();
    settings.extends.push(source.clone());
    let read = |own: &Files| token_files_with(root, &settings, (source, found), own);
    let theirs = read(&Files::new())?;
    let tailwind = settings.tailwind();
    let read_screen = || Screen::read(root, &project.settings.outputs(&project.resolver()?)?, tailwind);
    let screen = project.settings.react().filter(|_| !replace).map(|_| read_screen());
    let pins = if let Some(Ok(screen)) = &screen { pins(&project.files, &theirs, screen)? } else { Vec::new() };
    let old = with(&project.files, &pins)?;
    let plan = Plan::new(project, (&old, &theirs), project::read_if_there(&root.join("design").join(RESOLVER))?, &read, replace)?;
    let kept = if replace { plan.lacking(&read)? } else { plan.different(&read)? };
    let own = plan.write(&kept);
    let files = read(&own)?;
    let new = resolver(&files)?;
    let after = modes(&new)?;
    let before = if replace {
        diff::before(&plan.old.resolver, &after)?
    } else {
        after.iter().map(|m| diff::mode(&plan.old.resolver, plan.old.known(&m.input)).map(Some)).collect::<Result<_, _>>()?
    };
    let is_own = |path: &String| kept.keys().any(|(_, own)| own == path);
    same_name(&plan, &after, &is_own, replace)?;
    let outputs = settings.outputs(&new)?;
    project::free(root, &project.outputs(&new)?, &project.lock).map_err(project::unwritten)?;

    let alone = Settings { extends: vec![source.clone()], ..settings.clone() };
    let alone = token_files_with(root, &alone, (source, found), &Files::new())?;
    let alone = Design::new(&alone)?;
    let come: Vec<&String> = after[0].tokens.tokens.keys().filter(|p| !is_private(p) && alone.has(p) && !is_own(p)).collect();
    let new_here = match come.iter().filter(|p| !plan.old.has(p)).count() {
        0 => String::new(),
        1 => " One of them is new here.".to_string(),
        n => format!(" {n} of them are new here."),
    };
    let mut said = format!("{} from {source}.{new_here}\n", some(come.len(), "token", ["comes", "come"]));
    said += &values_that_stay(&plan, (&kept, &own), &pins, source)?;
    said += &what_goes(&project.files, &files, source);
    let contracts = contracts(root)?;
    let report = diff::compare(&before, &after, &contracts, &contracts);
    if replace {
        said += &new_modes(&plan, &new, source, settings.react().is_some());
        said += &values_that_change(&before, &after, &report);
    } else {
        said += &format!("  Every value is the same as before, in {}.\n", match after.len() {
            1 => "the one mode there is".to_string(),
            n => format!("all {n} combinations of modes"),
        });
        said += &screen.map_or(Ok(String::new()), |before| on_screen(root, source, before, &outputs, tailwind))?;
        if !report.rules.is_empty() {
            let rules: Vec<String> = report.rules.iter().map(|r| r.replace('`', "")).collect();
            said += &format!("  {} of this project about contrast went, because {source} does not have them:\n{}", count(rules.len(), "rule"), lines(&rules));
        }
    }
    let drops_words = drops_words(root, found);
    said += &match drops_words {
        Some(true) => format!("  The words come from {source} too, so design/{VOICE} is not needed any more.\n"),
        Some(false) => format!("  design/{VOICE} stays, because this project has words of its own.\n"),
        None => String::new(),
    };
    Ok(Change { settings, own, said, drops_words: drops_words == Some(true) })
}

/// Contrast that nobody measured before is not new when no colour changed, so it does not stop anyone today.
fn known_problems(root: &Path, before: &checker::Report, baseline: Option<Baseline>) -> Result<Option<String>, String> {
    let is_ours = |f: &&Finding| f.blocks() && f.rule.starts_with("contrast-") && f.file.starts_with("design/");
    let after = check(root, baseline.as_ref())?;
    let mut known = baseline.unwrap_or_default();
    let mut fresh = 0;
    let was_open = |f: &Finding| before.all().filter(is_ours).any(|b| key(b) == key(f));
    let found: Vec<&Finding> = after.all().filter(is_ours).filter(|f| !was_open(f)).collect();
    for f in &found {
        fresh += usize::from(!known.follow(f));
    }
    if !found.is_empty() {
        write_json(&root.join("design/baseline.json"), &known.to_json())?;
    }
    Ok((fresh > 0).then(|| {
        format!(
            "The shared design measures {} that this project never did, and they are too hard to read. No colour changed, so they are \
recorded in design/baseline.json and only new ones count. `trueline check` shows them.",
            count(fresh, "colour pair")
        )
    }))
}

fn write(root: &Path, project: Project, (source, found): (&Source, &Found), change: Change) -> Result<Update, String> {
    let mut new = shared::copy(root, source, &found.files)?;
    let is_new = |(path, doc): &(&String, &Value)| *path == RESOLVER || project.files.get(*path) != Some(*doc);
    new.extend(change.own.iter().filter(is_new).map(|(path, doc)| (format!("design/{path}"), dtcg::format(doc))));
    new.insert(SETTINGS.into(), dtcg::format(&serde_json::to_value(&change.settings).map_err(|e| e.to_string())?));
    let mut lock = project.lock;
    lock["shared"][&source.name] = found.record(source);
    // The recipe of the design that was here. The shared design has its own.
    lock.as_object_mut().map(|lock| lock.shift_remove("recipe"));
    let update = Update::new(root, change.settings, lock, new)?;
    update.write()?;

    let design = root.join("design");
    let is_own = |path: &&String| *path != RESOLVER && !path.starts_with("shared/");
    for path in project.files.keys().filter(is_own).filter(|p| !change.own.contains_key(*p)).filter_map(|p| inside(p)) {
        let file = design.join(path);
        project::remove(&file)?;
        // Stops at the first folder that still has something in it.
        file.ancestors().skip(1).take(path.split('/').count() - 1).try_for_each(|folder| fs::remove_dir(folder).ok());
    }
    if change.drops_words {
        project::remove(&design.join(VOICE))?;
    }
    Ok(update)
}

pub fn run(args: &ExtendArgs) -> Result<bool, String> {
    let root = Path::new(".");
    let source = Source::read(&args.source)?;
    if !root.join(SETTINGS).is_file() {
        return start(root, &source, args);
    }
    if args.to.is_some() {
        return Err(format!("this folder has a design already. For another format, add a target to {SETTINGS} and run `trueline sync`"));
    }
    let project = Project::open(root)?;
    if let Some(other) = project.settings.extends.iter().find(|s| s.name.eq_ignore_ascii_case(&source.name)) {
        return Err(if other.text() == source.text() {
            let then = if args.replace {
                "To take its values, remove your own from design/tokens and run `trueline sync`"
            } else {
                "`trueline sync` gets what changed there"
            };
            format!("this project builds on {source} already. {then}")
        } else {
            format!("this project builds on {other} already. To change that, write {source} in {SETTINGS} instead, and run `trueline sync`")
        });
    }
    check_files(&project)?;
    let found = find(root, &source)?;
    let change = work_out(&project, (&source, &found), args.replace)?;
    let said = crate::commands(&change.said);
    if args.dry_run {
        println!("A dry run. Nothing was written. This project would build on {source}.\n\n{said}");
        return Ok(true);
    }
    let baseline = project::read_if_there(&root.join("design/baseline.json"))?;
    let baseline = baseline.map(|v| Baseline::from_json(&v)).transpose().map_err(|e| format!("design/baseline.json: {e}"))?;
    let before = check(root, baseline.as_ref())?;
    let update = write(root, project, (&source, &found), change)?;
    println!("This project builds on {source} now.\n\n{said}");
    update.finish()?;
    if !args.replace
        && let Some(said) = known_problems(root, &before, baseline)?
    {
        println!("\n{}", crate::commands(&said));
    }
    println!("{}", crate::commands(&format!(
        "\nCommit design/shared too, so nobody needs {source} to build this project. After a change there, {}.", shared::then(&source)
    )));
    Ok(true)
}

/// A small project that only follows a shared design, for an app that is not made with React.
fn start(root: &Path, source: &Source, args: &ExtendArgs) -> Result<bool, String> {
    let (Some(format), Some(folder)) = (&args.to, &args.folder) else {
        return Err(format!(
            "there is no design here yet. In an app with React and Tailwind, run `trueline init` first. For another platform, name a format \
and a folder for its files, such as `trueline extend {source} --to javafx --folder src/main/java`. \
`trueline export --list` shows the formats"
        ));
    };
    if [REACT, REACT3].contains(&format.as_str()) {
        return Err(format!("an app with React and Tailwind starts with `trueline init`. After that, run `trueline extend {source}`"));
    }
    let names: Vec<&str> = formats().map(|f| f.name).collect();
    let title = formats().find(|f| f.name == format).ok_or_else(|| format!("there is no format called `{format}`. {}", suggest(format, &names)))?.title;
    let full = root.canonicalize().map_err(|e| format!("{}: {e}", root.display()))?;
    let name = full.file_name().unwrap_or_default().to_string_lossy().to_string();
    let target = Target { adapter: format.clone(), folder: folder.clone(), ..Target::default() };
    let settings = serde_json::to_value(Settings { name, extends: vec![source.clone()], command: String::new(), targets: vec![target], allow: Default::default(), merge: None }).map_err(|e| e.to_string())?;
    let settings = Settings::read(settings)?;
    let found = find(root, source)?;

    let doc = json!({
        "version": "2025-10-01",
        "sets": { "semantic": { "sources": [{ "$ref": SEMANTIC }] } },
        "resolutionOrder": [{ "$ref": "#/sets/semantic" }]
    });
    let own = Files::from([(RESOLVER.to_string(), doc), (SEMANTIC.to_string(), json!({}))]);
    let files = token_files_with(root, &settings, (source, &found), &own)?;
    let outputs = settings.outputs(&resolver(&files)?)?;
    let mut lock = project::lock(&outputs);
    lock["shared"][&source.name] = found.record(source);

    let mut made: New = own.iter().map(|(path, v)| (format!("design/{path}"), dtcg::format(v))).collect();
    made.insert(SETTINGS.into(), dtcg::format(&serde_json::to_value(&settings).map_err(|e| e.to_string())?));
    made.insert(LOCK.into(), dtcg::format(&lock));
    made.extend(outputs.iter().map(|(path, output)| (path.clone(), output.text(None))));
    if let Some(path) = made.keys().find(|p| root.join(p).exists()) {
        return Err(project::unwritten(project::exists(path)));
    }
    let list: Vec<String> = outputs.keys().cloned().collect();
    let what = format!("{} for {title}:\n{}", count(list.len(), "file"), lines(&list));
    if args.dry_run {
        println!("A dry run. Nothing was written. This project would follow {source}, with {what}");
        return Ok(true);
    }
    made.extend(shared::copy(root, source, &found.files)?);
    project::write_all(root, &made)?;
    println!("This project follows {source} now, with {what}");
    println!("{}", crate::commands(&format!(
        "Commit these files and design. After a change in the shared design, {}. For a value of its own, this project has \
design/tokens/semantic.json.", shared::then(source)
    )));
    Ok(true)
}
