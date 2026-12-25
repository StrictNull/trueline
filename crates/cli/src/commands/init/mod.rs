//! `trueline init`

mod advice;
mod draft;
mod files;
mod focus;
mod report;
#[cfg(test)]
mod tests;

use self::advice::Trouble;
use self::draft::{Draft, Now};
use self::files::files;
use self::report::{Story, next_steps, say_advice, say_design};
use crate::adopt::{Bounds, Look, joined};
use crate::app::styles::Origin;
use crate::app::styles;
use crate::app::tailwind3::Tailwind3;
use crate::app::taken::{Code, Places, SPACING};
use crate::app::App;
use crate::commands::restyle;
use crate::design::project;
use crate::{count, write_json};
use clap::Args;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use trueline_check::baseline::Baseline;
use trueline_check::imports::{Import, imports};
use trueline_check::project::{is_ignored, loaded_elsewhere};
use trueline_recipe::Recipe;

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
    let story = Story { args, now: &now, draft: &draft, recipe: &recipe, elsewhere: &elsewhere, why: &why, in_use, of_config: &of_config, is_installed };
    say_design(story, &mut say)?;
    say_advice(&now, &draft, args.dry_run, &mut say)?;
    let resolver = project::resolver(&draft.tokens)?;
    let files = files(&now, &draft, &recipe, &resolver, &mut say)?;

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
    next_steps(&app, &new, three.is_some());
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
