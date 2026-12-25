//! Finds an app's files, loads its theme and runs every rule. Never writes anything.

mod folders;
mod fonts;
mod styles;
#[cfg(test)]
mod tests;
mod versions;

pub use folders::{adopted, discover, is_checked, is_ignored, walk};
pub(crate) use folders::{relative, walk_all};
pub use fonts::loads;
pub use styles::{import, loaded_elsewhere, sheets_of_others, users};
pub use versions::major;
pub(crate) use versions::package;

use self::folders::real;
use self::fonts::missing_fonts;
use self::styles::{Styles, apart, styles};
use self::versions::tailwind;
use crate::baseline::{self, Baseline, Key};
use crate::config;
use crate::design;
use crate::elsewhere;
use crate::finding::{By, Contrast, Finding, Fix, Level, Status};
use crate::names3::Names3;
use crate::rules::{self, Context, Files};
use crate::sheets;
use crate::source;
use crate::voice::Voice;
use ignore::DirEntry;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use trueline_export::GENERATED_MARK;
use trueline_project::packages::{self, Finder, Sheet};
use trueline_tokens::css::Mode;
use trueline_tokens::shadcn;

#[derive(Debug)]
pub struct Report {
    pub root: PathBuf,
    pub files: usize,
    /// Every file that was looked at: code, stylesheets and the design. Also those that could not be read.
    pub read: BTreeSet<String>,
    pub unreadable: Vec<String>,
    /// Nothing in a folder with a design and no package.json, such as a shared design or a Java project.
    pub tailwind: Option<u32>,
    pub modes: Vec<String>,
    /// Modes in the stylesheet that nothing turns on.
    pub unseen: BTreeSet<String>,
    /// Colour pairs measured in the theme itself. 0 when it uses names Trueline does not know.
    pub pairs: usize,
    pub findings: Vec<Finding>,
    /// The same text of the theme on other backgrounds, where a worse one is among the findings.
    pub others: Vec<Finding>,
    pub excepted: Vec<Finding>,
    /// Pairs in the tokens that are too faint, with the colours they have.
    pub faint: Vec<design::Faint>,
    /// Entries in the baseline before and after this run.
    pub baseline: Option<(usize, Baseline)>,
    /// The project has a design folder of its own.
    pub adopted: bool,
    /// Why not every class name was looked up, in words that follow "because".
    pub gap: Option<String>,
}

/// Modes that exist in the stylesheet but that no visitor gets to see. A shadcn theme always comes
/// with `.dark`, and many apps never turn it on. Others fix `dark` on `<body>` and never show light.
fn unseen_modes(root: &Path, styles: &Styles, modes: &[Mode], is_setting: &dyn Fn(&Mode) -> bool, sources: &[(String, String)], facts: &[source::Facts]) -> BTreeSet<String> {
    // More contrast and a brand are settings on top of light and dark.
    let themes: Vec<&Mode> = modes.iter().filter(|m| m.own().is_none()).collect();
    let [default, other] = themes[..] else { return BTreeSet::new() };
    if styles.system[usize::from(!other.is_dark())] {
        return BTreeSet::new();
    }
    let html = packages::text(&root.join("index.html")).unwrap_or_default();
    let written: Vec<&str> = sources.iter().filter(|(path, _)| !path.ends_with("theme-switch.tsx")).map(|(_, s)| s.as_str()).collect();
    let Some(hidden) = hidden_theme(&html, [default, other], &written, &facts.iter().collect::<Vec<_>>()) else { return BTreeSet::new() };
    // On a page that is always dark, another theme can still show light colours. More contrast and a brand keep the dark ones.
    let is_hidden = |m: &&Mode| m.is_dark() == hidden.is_dark() && (hidden.is_dark() || m.own().is_none() || is_setting(m));
    modes.iter().filter(is_hidden).map(|m| m.name.clone()).collect()
}

/// Which of two themes no visitor gets to see: the other one when nothing turns it on, or the default one when the page always has the
/// other. The code comes without the switch of Trueline itself, which only counts when something uses it.
pub fn hidden_theme<'m>(html: &str, [default, other]: [&'m Mode; 2], sources: &[&str], facts: &[&source::Facts]) -> Option<&'m Mode> {
    let switched = sources.iter().copied().chain([html]).any(|s| {
        let page = s.contains("documentElement") || s.contains("document.body") || s.contains("querySelector");
        let sets = ["classList", "setAttribute", "dataset", ".className"].iter().any(|m| s.contains(m));
        // Where a page starts light, `"light"` is more often a tone of a badge.
        let is_theme = ["dark", "theme"].iter().any(|w| s.contains(w)) || !other.is_dark() && ["\"light\"", "'light'", "`light`"].iter().any(|w| s.contains(w));
        (page && sets && is_theme) || (s.contains("next-themes") && s.contains("ThemeProvider")) || s.contains("/theme-switch\"")
    });
    let is_page = |name: &str| matches!(name, "html" | "body" | "Html" | "Body");
    // The app decides about it, as in `className={theme === "dark" ? "dark" : ""}` and `data-theme={theme}`.
    let is_chosen = |a: &source::Attr| match (&a.value, a.name.as_str()) {
        (source::AttrValue::Code(_), "data-theme" | "data-mode" | "data-color-scheme") => true,
        (source::AttrValue::Code(code), "class" | "className") => {
            let has_condition = code.replace("?.", ".").contains('?') || code.contains("&&");
            let mut words = code.split(|c: char| !c.is_alphanumeric() && !matches!(c, '-' | '_'));
            has_condition && code.contains(other.name.as_str()) || words.any(|word| word == "theme" || word.ends_with("Theme"))
        }
        _ => false,
    };
    if switched || facts.iter().flat_map(|f| &f.elements).filter(|e| is_page(&e.name)).flat_map(|e| &e.attrs).any(is_chosen) {
        return None;
    }
    let (mut on_page, mut on_part, mut is_back) = (false, false, false);
    for f in facts {
        for (text, element) in f.texts.iter().filter_map(|t| Some((t, &f.elements[t.element?]))) {
            let says = |mode: &Mode| {
                let is_named = |a: &source::Attr| matches!(a.name.as_str(), "data-theme" | "data-mode" | "data-color-scheme") && a.value == source::AttrValue::Text(mode.name.clone());
                element.attrs.iter().any(is_named) || matches!(text.place, source::Place::Class) && text.text.split_whitespace().any(|w| w == mode.name)
            };
            if says(other) {
                let whole = is_page(&element.name);
                on_page |= whole;
                on_part |= !whole;
            }
            is_back |= says(default);
        }
    }
    for tag in ["<html", "<body"] {
        let inside = html.split(tag).nth(1).and_then(|t| t.split('>').next()).unwrap_or_default();
        on_page |= inside.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'')).any(|w| w == other.name);
    }
    match (on_page, on_part) {
        // A light part on a page that is always dark.
        (true, _) if is_back => None,
        (true, _) => Some(default),
        (false, true) => None,
        (false, false) => Some(other),
    }
}

fn theme_findings(root: &Path, styles: &Styles, modes: &[Mode], unseen: &BTreeSet<String>) -> (usize, Vec<Finding>) {
    let import = shadcn::import_in(&styles.theme, modes);
    let Ok(resolver) = import.resolver() else { return (0, Vec::new()) };
    let (mut measured, mut out) = (0, Vec::new());
    for input in resolver.inputs() {
        let Ok(tokens) = resolver.resolve(&input) else { continue };
        let mode = input.get("theme").map_or("default", String::as_str);
        let mut failing = tokens.contrast("color.surface.page").0;
        measured += failing.len();
        failing.retain(|p| !p.passes());
        // Of the backgrounds of a colour, the worst first.
        failing.sort_by(|a, b| a.foreground.cmp(&b.foreground).then(a.ratio.total_cmp(&b.ratio)));
        for pair in failing {
            let name = |path: &str| import.names.get(path).cloned().unwrap_or_else(|| path.to_string());
            let (fg, bg) = (name(&pair.foreground), name(&pair.background));
            let certain = shadcn::is_certain(&pair.foreground);
            let (file, line, column) = styles.locate(root, &fg, mode);
            let (rule, wcag) = if pair.min >= 4.5 { ("contrast-text", "1.4.3 AA") } else { ("contrast-ui", "1.4.11 AA") };
            let mut note = if certain { "" } else { rules::BORDER_NOTE }.to_string();
            if unseen.contains(mode) {
                note += &rules::unseen_note(mode);
            }
            out.push(Finding {
                rule,
                level: if certain && !unseen.contains(mode) { Level::Block } else { Level::Warn },
                status: Status::New,
                file,
                line,
                column,
                found: format!("{fg} on {bg} ({mode})"),
                message: format!("Contrast is {:.2}:1 and needs {}:1.{note}", pair.ratio, pair.min),
                wcag: Some(wcag),
                fix: Some(Fix { by: By::Person, replace: None, options: pair.options }),
                contrast: Some(Contrast { ratio: pair.ratio, group: Some(format!("{fg} ({mode})")), name: None }),
            });
        }
    }
    (measured, out)
}

/// Nobody could put the letters of another encoding back, so `--fix` may not write such a file.
fn leave_other_encodings(root: &Path, sources: &[(String, String)], findings: &mut [Finding]) {
    let is_other = |(name, text): &&(String, String)| text.contains('\u{fffd}') && fs::read_to_string(root.join(name)).is_err();
    let others: BTreeSet<&String> = sources.iter().filter(is_other).map(|(name, _)| name).collect();
    for f in findings.iter_mut().filter(|f| others.contains(&f.file)) {
        if let Some(fix) = f.fix.as_mut().filter(|fix| fix.by == By::Trueline) {
            fix.by = By::Agent;
            f.message += " This file is not saved as UTF-8, so `--fix` leaves it. Save it that way first.";
        }
    }
}

pub fn check(app: &Path, baseline: Option<&Baseline>) -> Result<Report, String> {
    check_draft(app, baseline, None)
}

/// The same, as if one file was already saved: its path from the app folder, and its text.
pub fn check_draft(app: &Path, baseline: Option<&Baseline>, draft: Option<(&str, &str)>) -> Result<Report, String> {
    let root = &real(app)?;
    let package = package(root);
    let mut settings = design::settings(root)?;
    if let Some(s) = &mut settings {
        s.merge = package.as_ref().and_then(|p| major(root, p, "tailwind-merge"));
    }
    if package.is_none() && (settings.is_none() || root.join("package.json").exists()) {
        return Err(format!("{} has no readable package.json", root.display()));
    }
    let tailwind = package.as_ref().map(|p| tailwind(root, p));
    let voice = Voice::load(root, settings.as_ref().map_or(&[], |s| &s.extends))?;
    let mut styles = package.as_ref().zip(tailwind).map(|(p, v)| styles(root, p, v)).unwrap_or_default();

    let mut unreadable: Vec<String> = styles.closed.iter().map(|p| relative(root, p)).collect();
    let mut sources: Vec<(String, String)> = walk(root, false)
        .filter(|e| package.is_some() && !e.path_is_symlink() && is_checked(e.path().strip_prefix(root).unwrap_or(e.path())))
        .filter_map(|e| {
            let name = relative(root, e.path());
            packages::text(e.path()).map_err(|_| unreadable.push(name.clone())).ok().map(|text| (name, text))
        })
        .filter(|(_, text)| !text.lines().next().is_some_and(|l| l.contains(GENERATED_MARK)))
        .collect();
    if let Some((file, text)) = draft {
        sources.retain(|(name, _)| name != file);
        sources.push((file.into(), text.into()));
    }
    let facts: Vec<source::Facts> =
        sources.par_iter().map(|(name, src)| source::read(Path::new(name), src)).collect();

    let (mut variables, mut set_apart) = (std::mem::take(&mut styles.variables), std::mem::take(&mut styles.set_apart));
    for f in &facts {
        set_apart.extend(f.variables.iter().cloned());
        // Arbitrary properties such as `[--gap:1rem]` define variables too.
        for t in f.texts.iter().filter(|t| t.text.contains("[--")) {
            set_apart.extend(t.text.split("[--").skip(1).filter_map(|s| s.split_once(':')).map(|(n, _)| format!("--{n}")));
        }
    }
    variables.extend(set_apart.iter().cloned());
    let variable_prefixes = facts
        .iter()
        .flat_map(|f| &f.texts)
        .filter(|t| t.open_end)
        .filter_map(|t| t.text.rsplit(char::is_whitespace).next())
        .filter(|w| w.starts_with("--") && w.len() > 3)
        .map(str::to_string)
        .collect();
    let mut modes = styles.theme.modes(shadcn::is_theme_color);
    if let Some(settings) = &settings {
        // `data-theme="party"` on a dark page would be two themes of the design at once.
        let themes: Vec<String> = design::themes(root, settings).iter().map(|name| format!("theme-{name}")).collect();
        modes.retain(|m| m.own().is_none_or(|own| own == m.name || !themes.iter().any(|t| t == own)));
    }
    // The design says what goes on top of a theme, whatever switches it on.
    let choices = settings.as_ref().map(|s| design::choices(root, s)).unwrap_or_default();
    let is_setting = |m: &Mode| {
        let is_choice = |own: &str| choices.iter().any(|c| own.strip_suffix(c.as_str()).is_some_and(|start| start.is_empty() || start.ends_with('-')));
        m.is_setting() || m.own().is_some_and(is_choice)
    };
    // Where a page starts dark, `contrast-more` is the same as `contrast-more-dark`. Then it is the light one that is left.
    if let Some(light) = modes.iter().find(|m| modes[0].is_dark() && m.own().is_none() && !m.is_dark()).cloned() {
        let both: BTreeSet<String> = modes.iter().filter_map(|m| m.name.strip_suffix("-dark").map(str::to_string)).collect();
        modes.iter_mut().filter(|m| is_setting(m) && both.contains(&m.name)).for_each(|m| *m = m.over(&light));
    }
    let unseen = unseen_modes(root, &styles, &modes, &is_setting, &sources, &facts);
    let mut themes: Vec<String> = modes.iter().map(|m| m.name.clone()).collect();
    let (mut keep, mut kept) = (BTreeSet::new(), String::new());
    let (mut faint, mut first) = (Vec::new(), None);
    let (pairs, mut findings, design) = if let Some(settings) = &settings {
        let named: Vec<design::Source> = sources.iter().map(|(n, _)| n.as_str()).zip(&facts).collect();
        let mut loaded = design::load(root, settings, &named, &unseen)?;
        if package.is_some() {
            loaded.findings.extend(missing_fonts(root, &loaded.fonts, &sources));
        } else {
            themes = loaded.themes;
        }
        // The stylesheet says so too when the setting changes a colour that shadcn has as well.
        themes.extend(loaded.settings.into_iter().filter(|name| !themes.iter().any(|t| t.starts_with(name.as_str()))).collect::<Vec<_>>());
        (keep, kept, faint, first) = (loaded.keep, loaded.kept, loaded.faint, loaded.first);
        design::say_where_from(settings, &mut loaded.findings);
        (loaded.pairs, loaded.findings, Some(loaded.design))
    } else {
        let (pairs, findings) = theme_findings(root, &styles, &modes, &unseen);
        (pairs, findings, None)
    };
    let version = tailwind.unwrap_or(4);
    let mut names3 = (version == 3).then(|| Names3::new(&config::all(root), styles.own.iter().map(|s| s.css.as_str())));
    // Classes can be in a stylesheet that nobody could look in.
    if let Some(names) = names3.as_mut().filter(|n| !styles.closed.is_empty() && n.gap.is_none()) {
        names.gap.clone_from(&styles.gap);
    }
    let gap = match tailwind {
        Some(3) => names3.as_ref().and_then(|n| n.gap.clone()),
        Some(_) => styles.gap,
        None => None,
    };
    let mut names = styles.names.filter(|_| version >= 4);
    for (_, text) in &sources {
        names.iter_mut().for_each(|n| n.add_selectors(text));
        names3.iter_mut().for_each(|n| n.add_selectors(text));
    }
    let files = Files::new(sources.iter().map(|(name, _)| name.as_str()).zip(&facts));
    let looked_up = facts.iter().flat_map(|f| f.looked_up.iter().cloned()).collect();
    let context = Context {
        unseen, theme: styles.theme, modes, variables, set_apart, looked_up, is_part: gap.is_some() || styles.has_two, variable_prefixes, files, tailwind: version,
        global_focus: styles.global_focus, names, names3, design,
    };
    let is_known = |name: &str| {
        context.variables.contains(name) || context.variable_prefixes.iter().any(|p| name.starts_with(p.as_str()))
            || rules::is_provided(name, version, &context.variables)
    };
    let (generated, own): (Vec<Sheet>, Vec<Sheet>) = styles.own.iter().flat_map(apart).partition(|s| s.css.contains(GENERATED_MARK));
    let tokens = std::iter::once(kept.as_str()).chain(generated.iter().map(|s| s.css.as_str()));
    let ours = settings.is_some().then(|| sheets::Ours::new(tokens, &context.theme, &keep));
    // A stylesheet that the main one does not import can come before or after it, so nobody knows which value wins.
    let reached: BTreeSet<&PathBuf> = styles.declared.iter().map(|(sheet, _)| &styles.own[*sheet].path).collect();
    let ours = |s: &Sheet| ours.as_ref().filter(|_| reached.contains(&s.path));
    let mut results: Vec<rules::FileResult> = own.iter().map(|s| sheets::check(&relative(root, &s.path), &s.css, ours(s), &is_known)).collect();
    results.par_extend(sources
        .par_iter()
        .zip(&facts)
        .map(|((name, src), f)| rules::check_with(name, src, f, &context, voice.as_ref().map(|v| v.check(f)).unwrap_or_default())));

    let animated = facts.iter().flat_map(|f| &f.texts).filter(|t| {
        crate::class::classes(&t.text).any(|c| c.base.starts_with("animate-") && !matches!(c.base, "animate-none" | "animate-spin"))
    }).count();
    let respects = styles.reduced_motion
        || facts.iter().any(|f| {
            f.texts.iter().any(|t| t.text.contains("motion-reduce:") || t.text.contains("motion-safe:") || t.text.contains("prefers-reduced-motion"))
        });
    if animated > 0 && !respects {
        findings.push(Finding {
            rule: "reduced-motion", level: Level::Warn, status: Status::New, file: "package.json".into(), line: 1, column: 1,
            found: format!("{animated} animated class lists"),
            message: "Nothing in this app reacts to the reduced motion setting.".into(),
            wcag: Some("2.3.3 AAA"), fix: Fix::by(By::Agent), contrast: None,
        });
    }
    let mut excepted = Vec::new();
    for r in results {
        findings.extend(r.findings);
        excepted.extend(r.excepted);
    }
    // Another page can need a line that does nothing on the ones with the tokens.
    let is_idle = |f: &&mut Finding| f.rule == "token-override" && f.message.ends_with(sheets::IDLE);
    if findings.iter_mut().any(|f| is_idle(&f)) {
        let brought: Vec<Sheet> = styles.own.iter().filter(|s| styles.brought.contains(&s.path)).cloned().collect();
        let main = brought.iter().find(|s| packages::has_tailwind(&s.css, version)).map(|s| relative(root, &s.path)).unwrap_or_default();
        for (sheet, by) in loaded_elsewhere(root, &brought, version) {
            let words = format!("does nothing on a page with the tokens. {} loads this file without {main}, so leave the line there, or load {main} instead.", relative(root, &by));
            for f in findings.iter_mut().filter(is_idle).filter(|f| f.file == relative(root, &sheet)) {
                f.message = f.message.replace(sheets::IDLE, &words);
            }
        }
    }
    // A file that nobody could look in can set any variable.
    let is_closed = !unreadable.is_empty();
    if is_closed {
        findings.retain(|f| f.rule != "unknown-token" || !f.found.starts_with("--"));
    }
    if let Some(package) = package.as_ref().filter(|_| findings.iter().any(|f| f.rule == "unknown-token")) {
        let none = BTreeMap::new();
        let finder = Finder::new(root, package, version, &none);
        elsewhere::App { root, finder: &finder, sources: &sources, facts: &facts, missing: &styles.missing }.settle(&mut findings);
    }
    leave_other_encodings(root, &sources, &mut findings);
    // The project says why it does this another way.
    if let Some(allow) = settings.as_ref().map(|s| &s.allow).filter(|a| !a.is_empty()) {
        excepted.extend(findings.extract_if(.., |f| allow.contains_key(f.rule)));
    }
    let design = root.join("design");
    unreadable.extend(sources.iter().zip(&facts).filter(|(_, f)| f.failed).map(|((n, _), _)| n.clone()));
    let read = styles.own.iter().map(|s| s.path.clone()).chain(walk(&design, false).map(DirEntry::into_path));
    let of_code = sources.iter().map(|(name, _)| name).chain(&unreadable).cloned();
    let files: BTreeSet<String> = read.map(|p| relative(root, &p)).chain(of_code).collect();
    let is_unmeasured = findings.iter().any(|f| f.rule == "token-invalid" || f.rule == "generated-stale" && f.file.starts_with("design/shared/"));
    // Of a package that is not installed here nobody knows the variables.
    let unsure: BTreeSet<Key> = findings.iter().filter(|f| f.rule == "unknown-token" && f.level == Level::Warn).map(baseline::key).collect();
    let has_names = context.names.is_some() || context.names3.as_ref().is_some_and(|n| n.gap.is_none());
    let is_unseen = |entry: &Key| {
        let (file, rule, found) = entry;
        let (is_contrast, is_unknown) = (rule.starts_with("contrast-"), rule == "unknown-token");
        let is_variable = is_unknown && found.starts_with("--");
        let is_guess = is_variable && rules::is_guess(found, version, &context.variables);
        unreadable.contains(file) || is_closed && is_variable || unsure.contains(entry) || is_unmeasured && is_contrast && file.starts_with("design/")
            || files.contains(file) && (is_guess || styles.is_part && is_contrast || !has_names && is_unknown && !is_variable)
    };
    let baseline = baseline.map(|b| {
        let mut b = b.clone();
        first.iter().for_each(|theme| b.first_theme(theme));
        (b.len(), b.apply(&mut findings, &files, &is_unseen))
    });
    // A text that fails on several backgrounds is one thing to repair, or two when only some of them are known.
    let mut told = BTreeSet::new();
    let mut is_worst = |f: &Finding| {
        let group = f.contrast.as_ref().and_then(|c| c.group.clone());
        group.is_none_or(|group| told.insert((f.level, f.status == Status::New, group)))
    };
    let (findings, others) = findings.into_iter().partition(|f| is_worst(f));
    Ok(Report {
        root: app.to_path_buf(),
        files: sources.len(),
        read: files,
        unreadable,
        tailwind,
        modes: themes,
        unseen: context.unseen,
        pairs,
        findings,
        others,
        excepted,
        faint,
        baseline,
        adopted: settings.is_some(),
        gap,
    })
}

impl Report {
    /// Everything that a baseline has to know, also what people see in the place of something worse.
    pub fn all(&self) -> impl Iterator<Item = &Finding> {
        self.findings.iter().chain(&self.others)
    }

    /// Faint pairs that nobody has to correct today, because the baseline knows them or because they only warn, such as the edge of
    /// a field. A component that shows one of them is not a new problem.
    pub fn known_pairs(&self) -> Vec<design::Faint> {
        let is_known = |p: &&design::Faint| {
            let of = self.all().find(|f| f.contrast.as_ref().is_some_and(|c| c.name.as_ref() == Some(&p.name)));
            of.is_some_and(|f| !f.blocks())
        };
        self.faint.iter().filter(is_known).cloned().collect()
    }
}
