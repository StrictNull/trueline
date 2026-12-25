//! `trueline init`

use crate::adopt::{Adopted, BREAKPOINT, Bounds, Look, adopt, differences, joined};
use crate::app::{Allow, App, relative, slashes};
use crate::parts::selectors;
use crate::project::{self, LOCK, Output, Settings, Target};
use crate::styles::{Origin, Sheet};
use crate::tailwind3::{PRESET, Settled, Tailwind3};
use crate::taken::{Code, Places, SPACING};
use crate::{count, read_json, restyle, styles, write_json};
use clap::Args;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use trueline_check::baseline::Baseline;
use trueline_check::class::{Class, classes};
use trueline_check::imports::{Import, imports};
use trueline_check::project::{is_ignored, loaded_elsewhere};
use trueline_export::tailwind::Tailwind;
use trueline_export::{guide, tailwind3};
use trueline_project::settings::{REACT, REACT3};
use trueline_recipe::Recipe;
use trueline_tokens::cascade::split;
use trueline_tokens::names::{NAMESPACES, namespace, other_name};
use trueline_tokens::{Color, css, dtcg};

#[derive(Args)]
pub struct InitArgs {
    /// A design: the code from the editor on the website, or the name of a preset such as gazette
    #[arg(long)]
    recipe: Option<String>,
    /// Show what would be written, and write nothing
    #[arg(long)]
    dry_run: bool,
}

/// For an app that has no colours of its own yet, so the tokens show right away.
const BASE: &str = "
@layer base {
  :root {
    color-scheme: light;
  }
  .light {
    color-scheme: light;
  }
  .dark {
    color-scheme: dark;
  }
  body {
    @apply bg-background text-foreground text-body-md;
  }
  ::selection {
    @apply bg-selection text-selection-foreground;
  }
}
";

/// The same where the dark colours follow the setting of the system.
fn base(system: bool) -> String {
    let (light, rest) = ("    color-scheme: light;\n  }\n", "  .light {\n    color-scheme: light;\n  }\n  .dark {\n    color-scheme: dark;\n  }\n");
    if system { BASE.replace(rest, "").replace(light, "    color-scheme: light dark;\n  }\n") } else { BASE.into() }
}

/// The stylesheet that gets the tokens, and what is known about an app on Tailwind 3. Or why this app cannot have them.
fn ready(app: &App) -> Result<(PathBuf, Option<Tailwind3>), String> {
    let design = app.root.join("design");
    if design.join("trueline.json").is_file() {
        return Err("this app uses Trueline already. Run `trueline sync` to update the generated files, or `trueline check` to see how it does".into());
    }
    // `trueline check --write-baseline` works before init, and leaves only this file. The other one is from the Finder.
    let others = fs::read_dir(&design).into_iter().flatten().flatten().any(|e| !["baseline.json", ".DS_Store"].iter().any(|name| e.file_name() == *name));
    if others {
        return Err("there is a design folder here already, and Trueline keeps its files in a folder with that name. Rename yours and try again".into());
    }
    styles::in_packages(app)?;
    if app.dependency("react").is_none() {
        return Err("this app does not use React. Trueline has components for React with Tailwind 4 today".into());
    }
    if let Some(three) = Tailwind3::find(app)? {
        return Ok((three.entry.clone(), Some(three)));
    }
    let version = styles::version(&app.root, "tailwindcss").or_else(|| app.dependency("tailwindcss").map(str::to_string));
    match styles::entry(&app.root, 4) {
        Err(_) if app.dependency("tailwindcss").is_none() => {
            Err("this app does not use Tailwind. Install Tailwind 4 first: https://tailwindcss.com/docs/installation".into())
        }
        Ok(_) if version.is_some_and(|v| v.starts_with("4.0.")) => {
            Err("this app has Tailwind 4.0, and Trueline needs 4.1 or later. Update Tailwind and its plugin, and try again".into())
        }
        entry => {
            let entry = entry?;
            if let Some(prefix) = fs::read_to_string(&entry).ok().as_deref().and_then(styles::prefix) {
                return Err(styles::prefixed(&format!("`{prefix}:`")));
            }
            Ok((entry, None))
        }
    }
}

/// Lets the class helper of shadcn use the generated one. Plain tailwind-merge takes `text-label-md` for a colour,
/// and drops it next to a real one.
fn share_helper(text: &str) -> Option<String> {
    let standard = "exportfunctioncn(...inputs:ClassValue[]){returntwMerge(clsx(inputs));}";
    let start = text.find("export function cn(")?;
    let end = start + text[start..].find('}')? + 1;
    let squeezed: String = text[start..end].split_whitespace().collect();
    // One that the app made with `extendTailwindMerge`, or that comes from another file, knows names of its own.
    let is_plain = |i: &Import| i.package == "tailwind-merge" && i.names.iter().any(|(name, own)| name == "twMerge" && own == name);
    if !imports(text).iter().any(is_plain) || squeezed.replace("))}", "));}") != standard {
        return None;
    }
    let ours = |text: &str| -> Vec<Import> { imports(text).into_iter().filter(|i| ["clsx", "tailwind-merge"].contains(&i.package.as_str())).collect() };
    // With the quotes and the semicolons of the app.
    let first = &text[ours(text).first()?.place.clone()];
    let (quote, semicolon) = (if first.contains('\'') { '\'' } else { '"' }, if first.ends_with(';') { ";" } else { "" });
    // `export … from` gives the name to other files only.
    let has_cn = |code: &str| code.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$'))).any(|word| word == "cn");
    let link = if has_cn(&text[..start]) || has_cn(&text[end..]) {
        format!("import {{ cn }} from {quote}./trueline{quote}{semicolon}\nexport {{ cn }}{semicolon}")
    } else {
        format!("export {{ cn }} from {quote}./trueline{quote}{semicolon}")
    };
    let out = format!("{}{link}{}", &text[..start], &text[end..]);
    // What an import brings in can be used further down. A type and a function can have an import each.
    let without = |gone: &dyn Fn(&Import) -> bool| {
        let mut left = out.clone();
        for import in ours(&out).iter().rev().filter(|i| gone(i)) {
            let rest = &out[import.place.end..];
            let line = rest.find('\n').map_or(rest.len(), |i| i + 1);
            // The line goes along when nothing else is in it.
            let end = if rest[..line].trim().is_empty() || rest[..line].trim_start().starts_with("//") { line } else { 0 };
            left.replace_range(import.place.start..import.place.end + end, "");
        }
        left
    };
    let code = without(&|_| true);
    let kept = without(&|import| !import.names.iter().any(|(_, own)| code.contains(own.as_str())));
    Some(format!("{}\n", kept.trim()))
}

/// `1 name stays`, `2 names stay`
fn stay(n: usize, one: &str) -> String {
    format!("{} {}", count(n, one), if n == 1 { "stays" } else { "stay" })
}

/// At most a few, so a long list does not hide the rest.
pub fn few(list: &[String], n: usize) -> String {
    let more = list.len().saturating_sub(n);
    let shown = list.iter().take(n).cloned().collect::<Vec<_>>().join(", ");
    if more > 0 { format!("{shown} and {more} more") } else { shown }
}

/// The word that the code has, with the name that the token got: `text-ui-success` for `text-success`.
fn renamed(word: &str, variable: &str) -> String {
    let name = namespace(variable).map_or(variable.trim_start_matches('-'), |(_, name)| name);
    word.rfind(name).map_or_else(|| other_name(variable), |i| format!("{}ui-{}", &word[..i], &word[i..]))
}

/// The first class with the name of a variable: `bg-primary` for `--color-primary`.
fn class(variable: &str) -> Option<String> {
    let (space, name) = namespace(variable)?;
    let (_, starts) = NAMESPACES.iter().find(|(start, _)| *start == space)?;
    Some(format!("{}{name}", starts.split(',').next()?))
}

/// Everything that init would write.
struct Draft {
    settings: Settings,
    tokens: BTreeMap<String, Value>,
    outputs: BTreeMap<String, Output>,
    /// Stylesheets of the app, as they will be.
    sheets: BTreeMap<PathBuf, String>,
    /// All stylesheets, in the order in which later rules win.
    after: Vec<styles::Sheet>,
    /// For an app that keeps its look.
    adopted: Option<Adopted>,
    /// For an app on Tailwind 3.
    config: Option<Settled>,
}

/// What is known about an app before anything is written.
struct Now<'n> {
    app: &'n App,
    /// The stylesheet with Tailwind in it.
    entry: &'n Path,
    look: &'n Look,
    code: &'n Code,
    three: Option<&'n Tailwind3>,
}

impl Draft {
    fn new(now: &Now, recipe: &Recipe, is_new: bool, bounds: &Bounds) -> Result<Self, String> {
        let Now { app, entry, look, code, three } = *now;
        let design = three.map_or_else(|| Ok(recipe.files()), |three| three.design(recipe.files(), is_new))?;
        let mut adopted = if is_new { None } else { Some(adopt(look, &design, bounds)?) };
        // With Tailwind 3 the variables are still in the stylesheet, and so are the comments.
        if let Some(a) = adopted.as_mut().filter(|_| three.is_none()) {
            date_words(app, a);
        }
        if let (Some(three), Some(a)) = (three, &mut adopted) {
            three.finish(&mut a.files, &mut a.moved)?;
            a.sheets.remove(&app.root.join(&three.file));
            a.left.retain(|name| three.is_in_a_stylesheet(name));
        }
        let (components, lib) = app.folders();
        let helper = format!("{lib}/trueline.ts");
        let mut target = match three {
            Some(_) => {
                let css = slashes(entry.strip_prefix(&app.root).unwrap_or(entry));
                Target { adapter: REACT3.into(), components, css, helper, preset: PRESET.into(), ..Target::default() }
            }
            None => Target { adapter: REACT.into(), components, css: "design/trueline.css".into(), helper, ..Target::default() },
        };
        let (tokens, mut sheets) = match &adopted {
            Some(a) => {
                target.clear = a.clear.clone();
                (a.files.clone(), a.sheets.clone())
            }
            None => (design, BTreeMap::new()),
        };
        let mut classes = BTreeSet::new();
        let (settings, outputs) = {
            let resolver = project::resolver(&tokens)?;
            if let Some(a) = &adopted {
                // What stays, and has the name of something that would be written.
                let css = Tailwind::unchecked(&resolver, three.is_some()).map_err(project::explain)?;
                let names = if three.is_some() { tailwind3::kept(&css) } else { css.names() };
                classes = tailwind3::classes(&css);
                let stay = a.left.iter().chain(&bounds.keep).chain(look.fonts_from_outside());
                target.keep = stay.filter(|n| names.contains(*n)).cloned().collect::<BTreeSet<_>>().into_iter().collect();
                // The new names follow the colours that the app has on a part of a page.
                let follow = |(part, sets): (String, BTreeSet<String>)| (part, css.followers(&sets, &|name| !look.sets(name)));
                let mut parts: BTreeMap<String, Vec<String>> = look.parts().into_iter().map(follow).collect();
                let all = parts.clone();
                for (part, names) in &mut parts {
                    // `.dark .festival` is a `.festival` too.
                    let is_in = |other: &str| !part.contains(',') && part.strip_suffix(other).is_some_and(|rest| rest.ends_with(' '));
                    names.retain(|name| !all.iter().any(|(other, names)| is_in(other) && names.contains(name)));
                }
                parts.retain(|_, names| !names.is_empty());
                target.parts = parts;
            }
            let command = Some(app.command()).filter(|c| c != "npx trueline").unwrap_or_default();
            let merge = app.major("tailwind-merge");
            let settings = Settings { name: app.name(), extends: Vec::new(), command, targets: vec![target.clone()], allow: Default::default(), merge };
            let outputs = settings.outputs(&resolver)?;
            (settings, outputs)
        };
        // For Tailwind 3 it has the place for the generated part already.
        let now = || look.sheets.iter().find(|s| s.path == entry).map(|s| s.css.clone()).ok_or_else(|| format!("{} cannot be read", entry.display()));
        let mut css = sheets.remove(entry).map_or_else(now, Ok)?;
        if is_new && !css::properties(&css).iter().any(|d| d.context.last().is_some_and(|c| c == "body")) {
            css = format!("{}\n{}", styles::finished(&css), base(three.is_some_and(Tailwind3::follows_system)));
        }
        if three.is_some() {
            css = outputs[&target.css].text(Some(&css));
        } else {
            css = styles::add_import(&css, &relative(entry.parent().unwrap_or(&app.root), &app.root.join(&target.css)));
        }
        sheets.insert(entry.to_path_buf(), css);
        let mut planned = sheets.clone();
        planned.extend(outputs.iter().filter(|(p, _)| three.is_none() || **p != target.css).map(|(p, output)| (app.root.join(p), output.text(None))));
        let after = styles::load(&app.root, entry, if three.is_some() { 3 } else { 4 }, &planned);
        let config = match (three, &adopted) {
            (Some(three), Some(a)) => Some(three.settle(&a.moved, &classes, &outputs[PRESET].text(None), &after, code)?),
            (Some(three), None) => Some(three.start(&outputs[PRESET].text(None))?),
            _ => None,
        };
        Ok(Self { settings, tokens, outputs, sheets, after, adopted, config })
    }

    /// What this draft would change: names that the app uses for something else, and what looks different.
    fn compare(&self, now: &Now, bounds: &mut Bounds) -> Trouble {
        let mut out = Trouble::default();
        let Some(adopted) = &self.adopted else { return out };
        if let Some(config) = &self.config {
            for wrong in &config.wrong {
                // A class with the name of a token goes on without one. A variable stays in the stylesheet.
                out.goes_on |= if wrong.is_class { bounds.avoid.insert(wrong.name.clone()) } else { bounds.narrow(now.look, &wrong.name, true) };
                out.wrong.entry(wrong.name.clone()).or_insert_with(|| wrong.what.clone());
            }
            // Of a name that something in the config may give, nobody can say that it means nothing.
            out.taken = config.taken.clone();
            out.taken.retain(|name, _| !config.decided.contains(name));
        } else {
            let after = now.look.with(&self.after);
            out.wrong = differences(now.look, &after);
            for name in out.wrong.keys() {
                out.goes_on |= bounds.narrow(now.look, name, adopted.names.contains(name));
            }
            out.taken = now.code.taken(&now.look.sheets, &now.look.theme, &after);
        }
        for name in out.taken.keys().filter(|n| *n != SPACING) {
            // One of the app itself, as in `@theme reference`, where `var()` does not know it, can stay where it is.
            out.goes_on |= bounds.avoid.insert(name.clone()) || now.look.sets(name) && bounds.keep.insert(name.clone());
        }
        // Nothing looks different with these. Only the words about the token would be wrong.
        out.decided.extend(self.config.iter().flat_map(|c| &c.decided).filter(|name| bounds.avoid.insert((*name).clone())).cloned());
        out
    }

    fn target(&self) -> &Target {
        &self.settings.targets[0]
    }
}

/// Why a draft cannot be written.
#[derive(Default)]
struct Trouble {
    /// Names that the app uses for something else, with the words and their places.
    taken: BTreeMap<String, Places>,
    /// What would look different, by its name.
    wrong: BTreeMap<String, String>,
    /// Names of tokens that the config of Tailwind 3 decides, and that no draft went around yet.
    decided: BTreeSet<String>,
    /// There is another way to try.
    goes_on: bool,
}

/// What stands before the name of the stylesheet in a line. It can have its folders, or only its name as in a picture of them, and
/// another app can have a file with the same name.
fn before_sheet<'l>(line: &'l str, entry: &Path) -> Option<&'l str> {
    let sheet = entry.file_name()?.to_str()?;
    let starts = |c: char| c.is_ascii_whitespace() || "`'\"()[],:".contains(c);
    let goes_on = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '/');
    line.match_indices(sheet).find_map(|(at, _)| {
        let start = line[..at].rfind(starts).map_or(0, |i| i + 1);
        let end = at + sheet.len();
        let is_whole = !line[end..].trim_start_matches('.').starts_with(goes_on);
        (is_whole && entry.ends_with(line[start..end].trim_start_matches("./"))).then_some(&line[..start])
    })
}

/// A line with the name of a variable that is a token now.
fn has_moved(line: &str, moved: &BTreeSet<String>) -> bool {
    line.split(|c: char| !c.is_alphanumeric() && !matches!(c, '-' | '_')).any(|word| moved.contains(word))
}

/// A place in a file, as `src/styles.css:12`.
fn place(app: &App, file: &Path, text: &str, at: usize) -> String {
    format!("{}:{}", relative(&app.root, file).trim_start_matches("./"), text[..at].matches('\n').count() + 1)
}

/// The lines of a file that say something, as `README.md:5`. Each is asked about with the one before it, where its sentence can begin.
fn lines(app: &App, file: &Path, text: &str, speaks: impl Fn(&str, &str) -> bool) -> Vec<String> {
    let file = relative(&app.root, file).trim_start_matches("./").to_string();
    let before = [""].into_iter().chain(text.lines());
    before.zip(text.lines()).enumerate().filter(|(_, (before, l))| speaks(before, l)).map(|(i, _)| format!("{file}:{}", i + 1)).collect()
}

/// Lines in the project's own rules for agents that say where colours come from, and lines in its README that add a component from
/// elsewhere. In all of them also those about the theme in the stylesheet. They may say the opposite now.
fn other_rules(app: &App, entry: &Path, adopted: Option<&Adopted>) -> Vec<String> {
    let mut out = Vec::new();
    let none = BTreeSet::new();
    let moved = adopted.map_or(&none, |a| &a.moved);
    let shared: Vec<&Path> = adopted.iter().flat_map(|a| &a.shared).map(|s| s.path.as_path()).collect();
    let is_theme = |l: &str| ["theme", "colour", "color", "token", "palette"].iter().any(|word| l.to_lowercase().contains(word)) || has_moved(l, moved);
    for folder in app.root.ancestors() {
        for name in ["AGENTS.md", "CLAUDE.md", ".cursorrules", ".github/copilot-instructions.md", "README.md", "CONTRIBUTING.md", "DEVELOPMENT.md"] {
            let file = folder.join(name);
            let Ok(text) = fs::read_to_string(&file) else { continue };
            let names = [folder, app.root.as_path()].map(|f| entry.strip_prefix(f).map(slashes).unwrap_or_default());
            let is_place = |l: &str| names.iter().any(|n| !n.is_empty() && l.contains(n.as_str()));
            // Not `additional`, and also at the end of `npx shadcn add`.
            let adds = |l: &str| l.split(" add").skip(1).any(|rest| !rest.starts_with(char::is_alphanumeric));
            // These are for people, who read more in them than what to do.
            let is_for_people = ["README.md", "CONTRIBUTING.md", "DEVELOPMENT.md"].contains(&name);
            let speaks = |l: &str| l.contains("shadcn") && (!is_for_people || adds(l)) || !is_for_people && is_place(l);
            let names_sheet = |l: &str| [entry].iter().chain(&shared).any(|sheet| before_sheet(l, sheet).is_some());
            let goes_on = |l: &str| l.trim_end().ends_with(|c: char| c.is_alphanumeric() || c == ',');
            out.extend(lines(app, &file, &text, |before, l| speaks(l) || names_sheet(l) && (is_theme(l) || goes_on(before) && is_theme(before))));
        }
        if folder.join(".git").exists() {
            break;
        }
    }
    out
}

/// What a line of code says in a comment.
fn comment(line: &str) -> Option<&str> {
    if line.trim_start().starts_with('*') {
        return Some(line);
    }
    let start = line.match_indices("//").find(|(i, _)| !line[..*i].ends_with(':')).map(|(i, _)| i);
    Some(&line[line.find("/*").or(start)?..])
}

/// `the colours in ` and `The theme is in `, which stand before the name of a stylesheet. `.page-theme` is a class.
fn is_for_theme(before: &str) -> bool {
    let before = before.to_lowercase();
    let mut words = before.split(|c: char| !c.is_alphanumeric() && !matches!(c, '-' | '_' | '.')).filter(|w| !w.is_empty()).rev();
    let is_between = |w: &&str| ["is", "are", "live", "lives", "come", "comes", "set", "kept", "defined", "declared"].contains(w);
    matches!(words.next(), Some("in" | "from")) && words.find(|w| !is_between(w)).is_some_and(|w| ["theme", "tokens", "colours", "colors", "variables"].contains(&w))
}

/// The places outside of the app's own stylesheets that its theme came from, for comments that still send people there.
struct Elsewhere<'a> {
    /// Stylesheets of other packages, each with the name of its package.
    others: Vec<(&'a Path, Option<String>)>,
    moved: &'a BTreeSet<String>,
}

impl<'a> Elsewhere<'a> {
    fn new(app: &App, adopted: &'a Adopted) -> Self {
        let package = |path: &Path| path.ancestors().skip(1).take_while(|folder| *folder != app.root).find_map(|folder| read_json(&folder.join("package.json")).ok());
        let name = |path: &Path| package(path).and_then(|p| p["name"].as_str().map(str::to_string));
        Self { others: adopted.shared.iter().map(|s| (s.path.as_path(), name(&s.path))).collect(), moved: &adopted.moved }
    }

    fn is_about(&self, text: &str) -> bool {
        let is_word = |word: &str| ["theme", "token", "tokens", "colour", "colours", "color", "colors", "variables"].contains(&word);
        has_moved(text, self.moved) || text.contains("@theme") || text.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(is_word)
    }

    /// A package can be called `ui`, which is also in `build`, and in the path of an import.
    fn names_other(&self, text: &str, says: impl Fn(&str) -> bool) -> bool {
        let is_named = |name: &str| text.match_indices(name).any(|(at, _)| {
            let goes_on = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '/');
            !text[..at].ends_with(|c| goes_on(c) || c == '@' || c == '.') && !text[at + name.len()..].starts_with(goes_on)
        });
        self.others.iter().any(|(_, name)| name.as_ref().is_some_and(|name| is_named(name) && says(name)))
    }

    fn is_meant_by(&self, text: &str) -> bool {
        let names_sheet = |l: &str| self.others.iter().any(|(path, _)| before_sheet(l, path).is_some());
        self.names_other(text, |name| name.starts_with('@') || self.is_about(text)) || text.lines().any(names_sheet)
    }
}

fn has_no_theme(sheet: &str) -> bool {
    !css::without_comments(sheet).contains("@theme")
}

/// A comment that came along to a token can say that the value comes from a stylesheet, or from another package. That was true when
/// somebody wrote it, and in the guide it would send people to the wrong place.
fn date_words(app: &App, adopted: &mut Adopted) {
    fn each(doc: &mut Value, change: &impl Fn(&str) -> Option<String>) {
        for (key, child) in doc.as_object_mut().into_iter().flatten() {
            match child.as_str().filter(|_| key == "$description").and_then(change) {
                Some(text) => *child = Value::String(text),
                None => each(child, change),
            }
        }
    }
    let mut files = std::mem::take(&mut adopted.files);
    let (is_gone, elsewhere) = (adopted.sheets.values().all(|text| has_no_theme(text)), Elsewhere::new(app, adopted));
    let change = |text: &str| (is_gone && text.contains("@theme") || elsewhere.is_meant_by(text)).then(|| {
        let end = if text.ends_with(['.', '!', '?', ':']) { "" } else { "." };
        format!("{text}{end} Written before the theme moved to design/tokens.")
    });
    files.values_mut().for_each(|doc| each(doc, &change));
    adopted.files = files;
}

/// Comments that say where the theme is, although it is in design/tokens now. In the code they name a stylesheet, often beside a copy
/// of a colour, and one about a rule that is still there says nothing wrong. In the stylesheets they speak of a `@theme` that is gone,
/// or of a file from another package that no longer decides here.
fn old_comments(app: &App, entry: &Path, now: &[Sheet], draft: &Draft, adopted: &Adopted, is_dry: bool) -> Vec<String> {
    let elsewhere = Elsewhere::new(app, adopted);
    let is_old = |l: &str, comment: &str| elsewhere.names_other(comment, |_| elsewhere.is_about(comment)) || {
        let mut all = [entry].into_iter().chain(elsewhere.others.iter().map(|(path, _)| *path)).filter_map(|sheet| before_sheet(comment, sheet));
        let is_block = [":root", ".dark", ".light", "@theme"].iter().any(|block| l.contains(block));
        all.any(|before| is_block || has_moved(l, &adopted.moved) || is_for_theme(before))
    };
    let mut out = Vec::new();
    for (path, new) in &draft.sheets {
        // Nothing is written in a dry run, so the lines are those of the file as it is. Those that go to the tokens get their words there.
        let text = if is_dry { now.iter().find(|s| s.path == *path).map_or(new, |s| &s.css) } else { new };
        let left: BTreeSet<&str> = css::comments(new).into_iter().map(|at| &new[at]).collect();
        let is_gone = has_no_theme(new);
        let old = now.iter().find(|s| s.path == *path).map_or("", |s| s.css.as_str());
        let is_old = |comment: &str| left.contains(comment) && (is_gone && comment.contains("@theme") || elsewhere.is_meant_by(comment) || was_about_colors(old, comment, &adopted.moved));
        out.extend(css::comments(text).into_iter().filter(|at| is_old(&text[at.clone()])).map(|at| place(app, path, text, at.start)));
    }
    let files = styles::files(&app.root, &["ts", "tsx", "js", "jsx"]).into_iter();
    out.extend(files.filter_map(|file| Some(lines(app, &file, &fs::read_to_string(&file).ok()?, |_, l| comment(l).is_some_and(|c| is_old(l, c))))).flatten());
    out
}

/// `/* The palette of our mobile app. */` right above a block, when all the colours in there have moved. The block itself is still there
/// for its other lines.
fn was_about_colors(sheet: &str, comment: &str, moved: &BTreeSet<String>) -> bool {
    let is_word = |word: &str| ["palette", "colour", "colours", "color", "colors"].contains(&word);
    if !comment.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(is_word) {
        return false;
    }
    let Some(end) = sheet.find(comment).map(|at| at + comment.len()) else { return false };
    let Some(open) = css::find(sheet, end, &['{', ';', '}']).filter(|at| sheet[*at..].starts_with('{')) else { return false };
    let close = css::find(sheet, open + 1, &['}']).unwrap_or(sheet.len());
    let is_color = |d: &css::Declaration| d.name.starts_with("--color-") || Color::parse_css(&d.value).is_some();
    let colors: Vec<_> = css::declarations(sheet).into_iter().filter(|d| (open..close).contains(&d.offset) && is_color(d)).collect();
    !colors.is_empty() && colors.iter().all(|d| moved.contains(&d.name))
}

/// A selector without its `:not(…)`. A plain button is none of the things that stand there.
fn without_not(selector: &str) -> String {
    let Some((start, rest)) = selector.split_once(":not(") else { return selector.into() };
    let mut depth = 1;
    let end = rest.find(|c| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        depth == 0
    });
    format!("{start}{}", without_not(end.map_or("", |end| &rest[end + 1..])))
}

/// The parts of a list of selectors, without the page around them.
fn one_by_one(selector: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for one in split(&without_not(selector), |c| c == ',') {
        match [":where(", ":is("].iter().find_map(|start| one.strip_prefix(start)?.split_once(')')) {
            Some((list, end)) => all.extend(split(list, |c| c == ',').into_iter().map(|part| format!("{part}{end}"))),
            None => all.push(one.into()),
        }
    }
    // Every element is somewhere in the page.
    let inner = |part: String| ["html ", "body ", ":root "].iter().find_map(|start| part.strip_prefix(start).map(str::to_string)).unwrap_or(part);
    all.into_iter().filter(|part| !part.is_empty()).map(inner).collect()
}

/// What a selector says about a plain button, once for each part that is about it: whether that asks for the focus.
fn on_button(selector: &str) -> Vec<bool> {
    let asks = |part: &String| {
        let rest = part.strip_suffix(":focus-visible").or_else(|| part.strip_suffix(":focus"));
        matches!(rest.unwrap_or(part), "" | "*" | "button").then_some(rest.is_some())
    };
    one_by_one(selector).iter().filter_map(asks).collect()
}

/// Outside a layer a rule wins from every class, also from those of a component.
fn wins(sheet: &Sheet, d: &css::Declaration) -> bool {
    d.important || !sheet.around.iter().chain(&d.context).any(|around| around.starts_with("@layer"))
}

fn is_outline_away(d: &css::Declaration) -> bool {
    match d.name.as_str() {
        "outline" => d.value.split_whitespace().any(|word| matches!(word, "none" | "0" | "0px" | "transparent")),
        "outline-style" | "outline-width" | "outline-color" => matches!(d.value.as_str(), "none" | "0" | "0px" | "transparent"),
        _ => false,
    }
}

/// Rules of the app for every button, link or field that win from the classes of new components: what each one sets, and its place.
fn winners(app: &App, look: &Look, draft: &Draft, is_dry: bool) -> Vec<String> {
    const PLAIN: [&str; 5] = ["*", "button", "a", "input", "textarea"];
    // An outline that is clear shows again in a high contrast theme, and keeps the ring that the app draws itself.
    let sets = |d: &css::Declaration| match d.name.as_str() {
        "background" | "background-color" | "background-image" => Some("the background"),
        "color" => Some("the colour of the text"),
        "border" | "border-color" | "border-width" | "border-style" => Some("the edge"),
        "padding" | "padding-inline" | "padding-block" => Some("the space inside"),
        _ if is_outline_away(d) && !d.value.contains("transparent") => Some("the ring around what has the focus"),
        _ => None,
    };
    let mut out: Vec<(String, String, Vec<&str>)> = Vec::new();
    for sheet in look.sheets.iter().filter(|s| s.origin != Origin::Package) {
        let text = draft.sheets.get(&sheet.path).filter(|_| !is_dry).unwrap_or(&sheet.css);
        for d in css::properties(text).iter().filter(|d| wins(sheet, d)) {
            let Some(what) = sets(d) else { continue };
            let is_plain = |part: &String| PLAIN.contains(&part.split(":focus").next().unwrap_or_default()) || part.starts_with(":focus");
            let Some(on) = selectors(&d.context).iter().flat_map(|(selector, _)| one_by_one(selector)).find(is_plain) else { continue };
            match out.iter_mut().find(|(known, ..)| *known == on) {
                Some((.., list)) if list.contains(&what) => {}
                Some((.., list)) => list.push(what),
                None => out.push((on, place(app, &sheet.path, text, d.offset), vec![what])),
            }
        }
    }
    out.into_iter().map(|(on, place, what)| format!("`{on}` sets {} ({place})", joined(&what))).collect()
}

/// A rule of the app that draws a ring around whatever has the focus, with a shadow. New components have an outline for that, and show
/// both, unless a rule takes the outline away from them too.
fn ring(app: &App, look: &Look, draft: &Draft, is_dry: bool) -> Option<String> {
    // `@apply` has the form of a declaration then, and holds classes.
    let text = |sheet: &'_ Sheet| draft.sheets.get(&sheet.path).filter(|_| !is_dry).unwrap_or(&sheet.css).replace("@apply ", "--apply:");
    let all: Vec<(&Sheet, String)> = look.sheets.iter().map(|sheet| (sheet, text(sheet))).collect();
    let all: Vec<(&Sheet, &String, Vec<css::Declaration>)> = all.iter().map(|(sheet, text)| (*sheet, text, css::properties(text))).collect();
    // Nothing for a rule that only counts on paper or on some screens.
    let on = |d: &css::Declaration| selectors(&d.context).iter().flat_map(|(selector, _)| on_button(selector)).collect::<Vec<_>>();
    // Classes in a rule count for the focus when either of them asks for it.
    let applies = |d: &css::Declaration, is_it: &dyn Fn(&str) -> bool| {
        let in_focus = |c: &Class| matches!(c.variants.as_slice(), ["focus-visible" | "focus"]);
        d.name == "--apply" && classes(&d.value).any(|c| is_it(c.base) && (in_focus(&c) && !on(d).is_empty() || c.variants.is_empty() && on(d).contains(&true)))
    };
    let hides = |d: &css::Declaration| match d.name.as_str() {
        "--apply" => applies(d, &|base| matches!(base, "outline-none" | "outline-hidden" | "outline-0" | "outline-transparent")),
        _ => is_outline_away(d),
    };
    if all.iter().any(|(sheet, _, list)| list.iter().any(|d| hides(d) && wins(sheet, d) && !on(d).is_empty())) {
        return None;
    }
    all.iter().filter(|(sheet, ..)| sheet.origin != Origin::Package).find_map(|(sheet, text, list)| {
        let is_ring_class = |base: &str| base == "ring" || base.strip_prefix("ring-").is_some_and(|n| n != "0" && n.starts_with(|c: char| c.is_ascii_digit()) || n.starts_with('['));
        let is_ring = |d: &&css::Declaration| d.name == "box-shadow" && d.value != "none" && on(d).contains(&true) || applies(d, &is_ring_class);
        // The app wants both when its rule has an outline too.
        let is_outline_class = |base: &str| base == "outline" || base.strip_prefix("outline-").is_some_and(|n| n != "0" && n.starts_with(|c: char| c.is_ascii_digit()));
        let is_outline = |o: &css::Declaration| matches!(o.name.as_str(), "outline" | "outline-style") && !hides(o) || applies(o, &is_outline_class);
        let has_outline = |d: &css::Declaration| list.iter().any(|o| o.context == d.context && is_outline(o));
        Some(place(app, &sheet.path, text, list.iter().filter(is_ring).find(|d| !has_outline(d))?.offset))
    })
}

pub fn run(args: &InitArgs) -> Result<bool, String> {
    let app = App::open(Path::new("."))?;
    if let Some(code) = args.recipe.as_ref().filter(|_| app.root.join("design/trueline.json").is_file()) {
        return Err(format!("this app uses Trueline already. Run `trueline restyle {code}` to give it this design"));
    }
    let (entry, mut three) = ready(&app)?;
    let version = if three.is_some() { 3 } else { 4 };
    let mut sheets = styles::load(&app.root, &entry, version, &BTreeMap::new());
    styles::readable(&app.root, &sheets)?;
    styles::complete(&app.root, &sheets, version)?;
    let elsewhere = loaded_elsewhere(&app.root, &sheets, version);
    let of_three = three.iter_mut().flat_map(|three| &mut three.sheets);
    sheets.iter_mut().chain(of_three).filter(|s| elsewhere.contains_key(&s.path)).for_each(|s| s.origin = Origin::Workspace);
    let inside = |p: &Path| slashes(p.strip_prefix(&app.root).unwrap_or(p));
    let tailwind = styles::tailwind(&app.root);
    // Tailwind 3 has one theme, which is known.
    let is_installed = tailwind.is_some() || three.is_some();
    let (config, outside) = three.as_ref().map_or_else(|| (None, app.users()), |three| (Some(three.file.as_str()), three.outside.clone()));
    let look = match &three {
        Some(three) => three.look()?,
        None => Look::new(sheets, tailwind, &outside),
    };

    let recipe = match &args.recipe {
        Some(code) => {
            let chosen = restyle::recipe(code)?;
            // The main colour of an app wins from the one of the design, and design/lock.json should say what is there. One
            // that cannot be read stays as well, and most of those have white text on them.
            match look.brand().or_else(|| look.has_main().then(|| look.recipe().brand)).filter(|_| look.has_theme()) {
                Some(brand) => Recipe { brand, accent: None, ..chosen },
                None => chosen,
            }
        }
        None => look.recipe(),
    };
    let code = Code::read(&app.root, &look.sheets, config, &outside);
    // An app that is built already keeps its look, also when that is only Tailwind's own or comes from a few rules. A
    // design that someone names is for an app without one.
    let is_new = !look.has_theme() && (args.recipe.is_some() || !look.has_look && code.known(&look.theme) < 12);
    let mut bounds = Bounds::new(&look, &code);
    let now = Now { app: &app, entry: &entry, look: &look, code: &code, three: three.as_ref() };
    let (mut in_use, mut why): (BTreeMap<String, Places>, BTreeMap<String, String>) = Default::default();
    let mut of_config: BTreeSet<String> = BTreeSet::new();
    let draft = loop {
        let draft = Draft::new(&now, &recipe, is_new, &bounds)?;
        // The next draft is made around everything that this one would change.
        let Trouble { taken, wrong, decided, goes_on } = draft.compare(&now, &mut bounds);
        if taken.is_empty() && wrong.is_empty() && decided.is_empty() {
            break draft;
        }
        let goes_on = goes_on || !decided.is_empty();
        of_config.extend(decided);
        in_use.extend(taken.clone());
        wrong.iter().for_each(|(name, reason)| _ = why.entry(name.clone()).or_insert_with(|| reason.clone()));
        if !goes_on {
            let new = |(name, words): (String, Places)| match words.iter().next() {
                Some((word, places)) if name == SPACING => {
                    let more = if words.len() > 1 { format!(" and {} more", words.len() - 1) } else { String::new() };
                    format!("`{word}` ({}){more} would start to work, because your theme has no `{SPACING}` and the components need it. Add it to `@theme`, or take these classes out", few(places, 2))
                }
                _ => format!("{name} would start to mean something"),
            };
            let list: Vec<String> = wrong.into_values().chain(taken.into_iter().map(new)).collect();
            return Err(format!("something would look different, so nothing was written\n  {}", list.join("\n  ")));
        }
    };

    let mut said = String::new();
    let mut say = |text: String| writeln!(said, "{}", crate::commands(&text)).map_err(|e| e.to_string());
    if let Some(adopted) = &draft.adopted {
        let modes = look.mode_names();
        let modes = if modes.len() > 1 { format!(", in {}", joined(&modes)) } else { String::new() };
        let from_config = draft.config.as_ref().map_or(0, |c| c.moved);
        let variables = adopted.moved.iter().filter(|name| three.as_ref().is_none_or(|t| t.is_in_a_stylesheet(name))).count();
        let file = three.as_ref().map_or("", |t| &t.file);
        let parts = [(variables, "variable", "your stylesheet"), (from_config, "name", file)];
        let parts: Vec<String> = parts.iter().filter(|(n, ..)| *n > 0).map(|(n, one, from)| format!("{} from {from}", count(*n, one))).collect();
        if !parts.is_empty() {
            let [moved, is] = if args.dry_run { ["would move", "would be"] } else { ["moved", "is"] };
            say(format!("{} {moved} to design/tokens. Every value {is} the same as before{modes}.", parts.join(" and ")))?;
        } else if adopted.shared.is_empty() {
            let why = if adopted.left.is_empty() { "Your stylesheet has no variables of its own" } else { "No variable of your stylesheet could move" };
            say(format!("{why}, so the tokens have Tailwind's corners, fonts and letter spacing. Nothing looks different."))?;
        }
        for s in &adopted.shared {
            let (are, they, stay) = if s.moved == 1 { ("is a token", "It", "stays") } else { ("are tokens", "They", "stay") };
            let all = if s.left.is_empty() { count(s.moved, "variable") } else { format!("{} of the {} variables", s.moved, s.moved + s.left.len()) };
            let file = relative(&app.root, &s.path).trim_start_matches("./").to_string();
            say(match elsewhere.get(&s.path).map(|by| relative(&app.root, by).trim_start_matches("./").to_string()) {
                Some(by) => format!("{all} from {file} {are} now, with the same value{modes}. {they} also {stay} in that file, because {by} loads it without \
{main}. When it loads {main} instead, it follows the tokens too.", main = inside(&entry)),
                None => format!("{all} from {file} {are} here too, with the same value{modes}. A change in that file no longer reaches this app, so make it in design/tokens as well."),
            })?;
            if !s.left.is_empty() {
                let come = if s.left.len() == 1 { "comes" } else { "come" };
                say(format!("  Only {} still {come} from there, because tokens cannot say exactly the same.", few(&s.left, 8)))?;
            }
        }
        for (why, names) in draft.config.iter().flat_map(|c| &c.left) {
            say(format!("{} in {file}: {}. {why}.", stay(names.len(), "name"), few(names, 8)))?;
        }
        if !adopted.left.is_empty() {
            say(format!("{} in your stylesheet: {}. Tokens cannot say exactly the same.", stay(adopted.left.len(), "variable"), few(&adopted.left, 8)))?;
            // Someone who tries it first may want to know more.
            for reason in adopted.left.iter().filter_map(|n| why.get(n)).filter(|_| args.dry_run) {
                say(format!("  {reason}"))?;
            }
        }
        let parts: Vec<String> = draft.settings.targets.iter().flat_map(|t| t.parts.keys()).map(|part| format!("`{part}`")).collect();
        if !parts.is_empty() {
            let (gives, stays, s) = if parts.len() == 1 { ("gives a part of a page colours or sizes of its", "Its rule stays", "") } else { ("give parts of a page colours or sizes of their", "Their rules stay", "s") };
            say(format!("{} in your stylesheet {gives} own. {stays} there, and new components follow the selector{s} listed in design/trueline.json.", few(&parts, 5)))?;
        }
        let mut purposes = adopted.purposes.clone();
        if args.recipe.is_none() && recipe.pill {
            purposes.insert(0, "buttons are fully round".into());
        }
        if !purposes.is_empty() {
            say(format!("New components follow what your code does. Correct it in design/tokens/semantic.json where it is wrong:\n  {}", purposes.join("\n  ")))?;
        }
        for (variable, class) in look.fonts_on_body() {
            say(format!("New titles do not get {variable} yet: `{class}` is on `<body>`, and the tokens are on `<html>`. Put it on `<html>`."))?;
        }
        let as_words = |of: &BTreeMap<String, Places>| -> Vec<String> {
            of.values().flatten().map(|(word, places)| format!("`{word}` ({})", few(places, 2))).collect::<BTreeSet<_>>().into_iter().collect()
        };
        let (sizes, in_use): (BTreeMap<_, _>, BTreeMap<_, _>) = in_use.into_iter().partition(|(name, _)| name.starts_with(BREAKPOINT));
        let words = as_words(&sizes);
        if !words.is_empty() {
            let names: Vec<&str> = sizes.keys().map(|n| &n[BREAKPOINT.len()..]).collect();
            let (s, them) = if names.len() == 1 { ("", "it") } else { ("s", "them") };
            say(format!("Your theme has no breakpoint{s} {}. With {them}, {} would look different, so there is no token for {them}.", joined(&names), few(&words, 3)))?;
        }
        if let Some((name, word)) = in_use.iter().find_map(|(name, words)| Some((name, words.keys().next()?))) {
            let words = as_words(&in_use);
            say(format!("Your code uses names that your theme does not set: {}. They do what they did before. The tokens with such a name have `ui-` in front of it, as in `{}`.",
                few(&words, 5), renamed(word, name)))?;
        }
        let classes: Vec<(String, &String)> = of_config.iter().filter_map(|name| Some((class(name)?, name))).collect();
        if let Some((one, name)) = classes.first() {
            let all: Vec<String> = classes.iter().map(|(class, _)| format!("`{class}`")).collect();
            say(format!("Some classes are for {file} and its plugins to decide: {}. The tokens with such a name have `ui-` in front of it, as in `{}`.",
                few(&all, 3), renamed(one, name)))?;
        }
        if !is_installed && !look.sets("--font-sans") {
            say("Tailwind is not installed here, and its default font depends on the version. The one of 4.3 was used. \
If the app has an older version, install the packages first and run init on a clean copy.".into())?;
        }
        if let Some(code) = args.recipe.as_ref().filter(|_| look.has_colors()) {
            say(format!("The app has colours of its own, so it kept them. `trueline restyle {code}` replaces them with that design."))?;
        }
    } else {
        let around = if recipe.brand == Recipe::default().brand || args.recipe.is_some() { "" } else { ", made around the colour of your buttons" };
        say(format!("The app had no theme of its own, so it starts with a complete one in design/tokens{around}. \
Every page gets its background, text colour and font."))?;
    }
    if let Some((size, pixels)) = styles::rem(&look.sheets) {
        let way = if pixels < 16.0 { "smaller" } else { "larger" };
        // The heights of its own buttons are right on such a page.
        let heights = if draft.adopted.is_some() && look.has_heights() { "" } else { "`size.control` and " };
        say(format!("`html` has a font size of {size}, so 1rem is {pixels}px here. New components have their sizes in rem, and come out {way} than usual. \
Correct {heights}the text styles in design/tokens/semantic.json before you add any."))?;
    }
    let rules = other_rules(&app, &entry, draft.adopted.as_ref());
    if !rules.is_empty() {
        say(format!("Your own instructions also say something about colours or components: {}. See if they still fit.", few(&rules, 5)))?;
    }
    // With Tailwind 3 the variables are still in the stylesheet.
    let comments = draft.adopted.as_ref().filter(|a| three.is_none() && !(a.moved.is_empty() && a.shared.is_empty())).map(|a| old_comments(&app, &entry, &look.sheets, &draft, a, args.dry_run)).unwrap_or_default();
    if !comments.is_empty() {
        say(format!("The theme is in design/tokens now, and some of your comments say that it is somewhere else: {}. See if they still fit.", few(&comments, 5)))?;
    }
    if let Some(place) = ring(&app, &look, &draft, args.dry_run).filter(|_| three.is_none()) {
        say(format!("Your rule for the focus ({place}) draws a ring with `box-shadow`. New components have an `outline` for that, so they show both. \
To keep only yours, set `outline: 2px solid transparent` for `:focus-visible`, outside `@layer`."))?;
    }
    let winners = if three.is_none() { winners(&app, &look, &draft, args.dry_run) } else { Vec::new() };
    if !winners.is_empty() {
        let (rules, they, them) = if winners.len() == 1 { ("A rule of yours stands", "it sets", "it") } else { ("Some rules of yours stand", "they set", "them") };
        say(format!("{rules} outside `@layer`, so new components cannot change what {they}: {}. Put {them} in `@layer base`, and look at your own pages after that.", few(&winners, 5)))?;
    }

    let before = look.sheets.iter().find(|s| s.path == entry).map_or("", |s| s.css.as_str());
    let after = draft.sheets.get(&entry).map_or(before, String::as_str);
    match app.allows(&entry, before, after, "design/trueline.css").filter(|_| three.is_none()) {
        Some(Allow::Without(name, list)) => {
            say(format!("Your settings for Biome leave out {}, and design/trueline.css has the same syntax of Tailwind. Leave that out too, with `{name}` in `{list}`.", inside(&entry)))?;
        }
        Some(Allow::Syntax { in_both }) => {
            let (which, has) = if in_both { (format!("design/trueline.css and {}", inside(&entry)), "have") } else { ("design/trueline.css".into(), "has") };
            say(format!("Biome stops at the syntax of Tailwind that {which} {has} now. Set `css.parser.tailwindDirectives` to `true` in its settings."))?;
        }
        None => {}
    }

    let mut files: BTreeMap<String, String> = draft.tokens.iter().map(|(path, v)| (format!("design/{path}"), dtcg::format(v))).collect();
    files.insert("design/trueline.json".into(), dtcg::format(&serde_json::to_value(&draft.settings).map_err(|e| e.to_string())?));
    if three.is_none() {
        files.insert("design/contracts/.gitkeep".into(), String::new());
    }
    files.insert("design/voice.yaml".into(), include_str!("../../../templates/voice.yaml").into());
    // The class helper needs two packages. An app that does not have them gets it with its first component.
    let is_old = draft.settings.merge.is_some_and(|v| v < 2);
    if is_old {
        let command = app.install([format!("tailwind-merge@{}", if three.is_some() { 2 } else { 3 })]).unwrap_or_default();
        say(format!("This app has tailwind-merge 1, and the class helper of Trueline needs a later version, so it was left out. Run `{command}` and `trueline sync` to get it."))?;
    }
    let has_packages = !is_old && ["clsx", "tailwind-merge"].iter().all(|p| app.dependency(p).is_some());
    let mut outputs = draft.outputs.clone();
    project::free(&app.root, &outputs, &Value::Null).map_err(project::unwritten)?;
    outputs.retain(|path, _| has_packages || *path != draft.target().helper);
    // With this, `trueline restyle` can tell what the project changed by hand.
    let mut lock = project::lock(&outputs);
    lock["recipe"] = json!({ "code": recipe.code(), "version": env!("CARGO_PKG_VERSION") });
    files.insert(LOCK.into(), dtcg::format(&lock));
    for (path, output) in &outputs {
        if let Output::File(text) = output {
            files.insert(path.clone(), text.clone());
        }
    }
    files.extend(draft.sheets.iter().map(|(path, text)| (inside(path), text.clone())));
    files.extend(three.iter().zip(&draft.config).map(|(three, settled)| (three.file.clone(), settled.config.clone())));
    let resolver = project::resolver(&draft.tokens)?;
    let section = draft.settings.words(&guide::agents_section(&resolver, draft.settings.tailwind()).map_err(project::explain)?);
    files.extend([project::agents(&app.root, &section).map_err(project::unwritten)?]);
    files.extend(project::claude(&app.root).map_err(project::unwritten)?);
    let helper = draft.target().helper.replace("/trueline.ts", "/utils.ts");
    if let Ok(text) = fs::read_to_string(app.root.join(&helper)).map(|t| if has_packages { t } else { String::new() }) {
        let other = code.merged_differently(&look.own_utilities());
        match share_helper(&text) {
            Some(_) if !other.is_empty() => {
                say(format!("{helper} keeps its own `cn`, because the one in {} knows your names and would give {} another look in places. New code can use the new one.",
                    draft.target().helper, few(&other, 3)))?;
            }
            Some(new) => _ = files.insert(helper, new),
            None if ["twMerge", "tailwind-merge"].iter().any(|w| text.contains(w)) => {
                say(format!("{helper} merges classes in its own way. Let it use `cn` from ./trueline, or names such as text-label-md get lost."))?;
            }
            None => {}
        }
    }

    let differs = |(path, text): &(&String, &String)| fs::read_to_string(app.root.join(path)).ok().as_ref() != Some(text);
    let written = files.iter().filter(differs).map(|(path, _)| path.clone());
    let (new, changed): (Vec<_>, Vec<_>) = written.partition(|p| !app.root.join(p).exists());
    let mut end = String::new();
    if args.dry_run {
        println!("A dry run. Nothing was written.\n");
    } else {
        project::write_all(&app.root, files.iter().filter(|(p, _)| new.contains(p) || changed.contains(p)))?;
        println!("Trueline is set up in {}.\n", draft.settings.name);
        end = existing_problems(&app.root)?;
    }
    print!("{said}{end}");
    let list = |title: &str, paths: &[String]| {
        let tokens = paths.iter().filter(|p| p.starts_with("design/")).count();
        println!("\n{title}");
        if tokens > 0 {
            let inside = if three.is_some() { "tokens, settings and words" } else { "tokens, settings, words and room for contracts" };
            println!("  design/  ({}: {inside})", count(tokens, "file"));
        }
        paths.iter().filter(|p| !p.starts_with("design/")).for_each(|p| println!("  {p}"));
    };
    let words = if args.dry_run { ("Would be made", "Would change") } else { ("Made", "Changed") };
    list(words.0, &new);
    if !changed.is_empty() {
        list(words.1, &changed);
    }
    let ignored: Vec<String> = new.iter().filter(|path| is_ignored(&app.root, path)).cloned().collect();
    if !ignored.is_empty() {
        let them = if ignored.len() == 1 { "it" } else { "them" };
        let names = if ignored.len() > 3 { few(&ignored, 3) } else { joined(&ignored) };
        println!("\nGit ignores {names}, so nobody else gets {them}. `git add --force` adds {them} anyway.");
    }
    if is_new {
        let tokens = resolver.resolve(&resolver.inputs()[0]).map_err(|p| project::explain(vec![p]))?;
        restyle::say_fonts(Some(&app), &tokens);
    }
    println!("\nNext");
    let me = crate::me();
    let mut lines = Vec::new();
    lines.extend(app.install_trueline().map(|command| (command, "gives everyone who works here the same version".into())));
    let written: Vec<&str> = new.iter().map(String::as_str).collect();
    lines.extend(app.format(&written).map(|format| {
        let place = format.folder.as_ref().map(|f| format!("in {f}, ")).unwrap_or_default();
        let how = if format.is_complete() { "" } else { "on the new files, " };
        let more = if format.names.is_none() { ". It formats the rest of your code too" } else { "" };
        let them = if format.is_file { "that file" } else { "the new files" };
        (format.command, format!("{place}{how}gives {them} the layout of your code{more}"))
    }));
    // The components need Tailwind 4.
    if three.is_none() {
        let (folder, _) = app.folders();
        let is_free = |name: &&str| crate::add::component(&app.root, &folder, name).is_none();
        let some: Vec<&str> = ["button", "field", "input", "select", "table", "tabs", "combobox", "number-field", "empty-state"].into_iter().filter(is_free).take(3).collect();
        let what = if some.is_empty() { "--list".into() } else { some.join(" ") };
        lines.push((format!("{me} add {what}"), if some.is_empty() { "shows the components to copy".into() } else { format!("copies components. `{me} add --list` shows them all") }));
    }
    lines.extend([
        (format!("{me} check"), format!("finds what does not follow the design{}", if app.has_shadcn() { ", also in what `shadcn add` brings" } else { "" })),
        ("design/tokens/semantic.json".into(), format!("is where you change a colour or a size. Run `{me} sync` after it")),
    ]);
    // A long command only pushes its own words away.
    let width = lines.iter().map(|(what, _)| what.len()).filter(|n| *n <= 48).max().unwrap_or_default();
    for (what, why) in lines {
        println!("  {what:width$}  {why}");
    }
    Ok(true)
}

/// Problems the app already had should not stop anyone today.
fn existing_problems(root: &Path) -> Result<String, String> {
    let report = trueline_check::project::check(root, None)?;
    let baseline = Baseline::record(report.all());
    let file = root.join("design/baseline.json");
    if baseline.is_empty() {
        if file.is_file() {
            fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        return Ok(String::new());
    }
    write_json(&file, &baseline.to_json())?;
    let n = report.findings.iter().filter(|f| f.blocks()).count();
    let (n, they) = (count(n, "problem"), if n == 1 { "It is" } else { "They are" });
    let said = format!("Trueline finds {n} in the app. {they} recorded in design/baseline.json, so only new ones count. `trueline check` shows the rest.\n");
    Ok(crate::commands(&said))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_with_the_name_of_the_token() {
        for (word, variable, want) in [
            ("text-destructive-foreground", "--color-destructive-foreground", "text-ui-destructive-foreground"),
            ("hover:rounded-t-card", "--radius-card", "hover:rounded-t-ui-card"),
            ("--info-border", "--info-border", "--ui-info-border"),
            ("z-sticky", "--z-index-sticky", "z-ui-sticky"),
        ] {
            assert_eq!(renamed(word, variable), want);
        }
    }

    #[test]
    fn only_the_standard_helper_is_replaced() {
        let standard = "import { clsx, type ClassValue } from 'clsx'\nimport { twMerge } from \"tailwind-merge\"\n\n\
export function cn(...inputs: ClassValue[]) {\n  return twMerge(clsx(inputs))\n}\n";
        assert_eq!(share_helper(standard).unwrap(), "export { cn } from './trueline'\n");
        let split = standard.replace("import { clsx, type ClassValue } from 'clsx'", "import type { ClassValue } from \"clsx\";\nimport { clsx } from \"clsx\";");
        assert_eq!(share_helper(&split).unwrap(), "export { cn } from \"./trueline\";\n", "a type can have a line of its own");
        // Words in a comment are no import, and an apostrophe in one is no text.
        let note = "/*\nimport helpers for class names\n*/\n";
        assert_eq!(share_helper(&format!("{note}{standard}")).unwrap(), format!("{note}\nexport {{ cn }} from './trueline'\n"));
        let noted = standard.replace("{ clsx, type ClassValue }", "{\n  clsx, // don't rename\n  type ClassValue,\n}");
        assert_eq!(share_helper(&format!("{noted}// It's the only helper here\n")).unwrap(), "export { cn } from './trueline'\n// It's the only helper here\n");
        // An import can take several lines, and other code in the file can call `cn`.
        let long = standard.replace("{ twMerge }", "{\n  twMerge,\n}").replace("{ clsx, type ClassValue }", "{\n  clsx,\n  type ClassValue,\n}");
        assert_eq!(share_helper(&long).unwrap(), "export { cn } from './trueline'\n");
        let ring = "export function ring(more?: string) {\n  return cn(\"focus-visible:ring-2\", more)\n}\n";
        assert_eq!(share_helper(&format!("{long}\n{ring}")).unwrap(), format!("import {{ cn }} from './trueline'\nexport {{ cn }}\n\n{ring}"));
        let more = format!("{standard}\nexport const join = (a: string) => clsx(a);\n");
        let out = share_helper(&more).unwrap();
        assert!(out.contains("from 'clsx'") && !out.contains("tailwind-merge") && out.contains("export const join"), "{out}");
        assert_eq!(share_helper(&standard.replace("clsx(inputs)", "clsx(inputs, \"x\")")), None);
        // These know names that the generated one does not.
        let made = "import { extendTailwindMerge } from \"tailwind-merge\"\n\nconst twMerge = extendTailwindMerge({ extend: {} })";
        for other in [made, "import { twMerge } from \"./tw-merge\"", "import { extendTailwindMerge as twMerge } from \"tailwind-merge\""] {
            assert_eq!(share_helper(&standard.replace("import { twMerge } from \"tailwind-merge\"", other)), None, "{other}");
        }
        let both = format!("{}\nexport const other = extendTailwindMerge({{}})\n", standard.replace("{ twMerge }", "{ extendTailwindMerge, twMerge }"));
        assert!(share_helper(&both).unwrap().contains("import { extendTailwindMerge, twMerge }"), "a name that is still used keeps its import");
    }
}
