//! What an app folder looks like: its packages, its folders and how its files import each other.

pub mod fonts;
pub mod styles;
pub mod tailwind3;
pub mod taken;

use crate::read_json;
use ignore::overrides::OverrideBuilder;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use trueline_check::project::{sheets_of_others, users};
use trueline_project::packages::{Finder, aliases, is_in, settings};
use trueline_tokens::css;

pub struct App {
    pub root: PathBuf,
    package: Value,
    /// `@/` with the folder it stands for, the one the app prefers first.
    aliases: Vec<(String, PathBuf)>,
    /// Settings of shadcn, which say where components live.
    shadcn: Value,
}

/// Folders below this one that have Trueline, as in the root of a repository with several apps.
pub fn adopted(root: &Path) -> Vec<String> {
    // Somebody can be anywhere, and to look through a whole disk takes long.
    let is_project = ["package.json", "pnpm-workspace.yaml", ".git"].iter().any(|name| root.join(name).exists());
    let below = if is_project { trueline_check::project::adopted(root) } else { Vec::new() };
    below.iter().map(|folder| relative(root, folder).trim_start_matches("./").to_string()).filter(|folder| !folder.is_empty()).collect()
}

/// The name that the code imports with, when the app has several for one folder, such as `@/` and `#/`.
fn most_used(root: &Path, aliases: &[(String, PathBuf)]) -> String {
    // `*` stands in front of every import, also of those from packages.
    let is_double = |(name, folder): &&(String, PathBuf)| !name.is_empty() && aliases.iter().any(|(other, to)| to == folder && other != name);
    let mut uses: Vec<(usize, &str)> = aliases.iter().filter(is_double).map(|(name, _)| (0, name.as_str())).collect();
    if !uses.is_empty() {
        for text in styles::files(root, &["tsx", "ts", "jsx", "js"]).iter().filter_map(|f| fs::read_to_string(f).ok()) {
            for (n, name) in &mut uses {
                *n += ['"', '\''].iter().map(|quote| text.matches(&format!("from {quote}{name}")).count()).sum::<usize>();
            }
        }
    }
    uses.into_iter().filter(|(n, _)| *n > 0).max_by_key(|(n, name)| (*n, *name == "@/")).map_or("@/", |(_, name)| name).to_string()
}

/// How to do things with a package manager.
struct Manager {
    /// The file that says which one a project uses.
    lock: &'static str,
    add: &'static str,
    /// Adds a package that only people who work on the project need.
    add_dev: &'static str,
    /// Starts a script of the project.
    run: &'static str,
    /// Starts a program from an installed package.
    start: &'static str,
}

/// The name on npm. The command it installs is only called `trueline`.
pub const PACKAGE: &str = "@strictnull/trueline";

const BUN: Manager = Manager { lock: "bun.lock", add: "bun add", add_dev: "bun add --dev", run: "bun run", start: "bunx" };
static MANAGERS: [Manager; 5] = [
    BUN,
    Manager { lock: "bun.lockb", ..BUN },
    Manager { lock: "pnpm-lock.yaml", add: "pnpm add", add_dev: "pnpm add --save-dev", run: "pnpm run", start: "pnpm exec" },
    Manager { lock: "yarn.lock", add: "yarn add", add_dev: "yarn add --dev", run: "yarn run", start: "yarn" },
    Manager { lock: "package-lock.json", add: "npm install", add_dev: "npm install --save-dev", run: "npm run", start: "npx" },
];

/// Programs that write code in the layout of a project: name, package, files with its settings, how to start it for some files.
const FORMATTERS: [(&str, &str, &str, &str); 2] =
    [("biome", "@biomejs/biome", "biome.json", "biome format --write"), ("prettier", "prettier", "prettier", "prettier --write")];
/// What Biome has a layout for. Prettier has one for everything that Trueline writes.
const BIOME: [&str; 12] = ["js", "jsx", "mjs", "cjs", "ts", "tsx", "mts", "cts", "json", "jsonc", "css", "graphql"];
/// A command with more names than this is no longer easy to read.
const NAMES: usize = 6;

/// What gives files the layout that a project wants.
#[derive(Debug, PartialEq)]
pub struct Format {
    pub command: String,
    /// Where to run it, when that is not the folder of the app.
    pub folder: Option<String>,
    /// How many files or folders it is for. None when it is a script of the project, which takes all code along.
    pub names: Option<usize>,
    /// Whether it is for one file.
    pub is_file: bool,
}

/// What to change in the settings of Biome.
#[derive(Debug, PartialEq)]
pub enum Allow {
    /// Tailwind's own syntax, which the main stylesheet can have now as well.
    Syntax { in_both: bool },
    /// The new stylesheet stays out, as the main one does: what to write, and in which list.
    Without(String, &'static str),
}

impl Format {
    /// Whether the command has the names of its files, or a script needs none.
    pub fn is_complete(&self) -> bool {
        self.names.is_none_or(|n| n <= NAMES)
    }
}

/// The settings of a program in a folder, such as `.prettierrc` or `biome.jsonc`.
fn settings_file(folder: &Path, start: &str) -> Option<PathBuf> {
    let mut all: Vec<PathBuf> = fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).collect();
    all.sort();
    all.into_iter().find(|path| path.file_name().is_some_and(|n| n.to_string_lossy().trim_start_matches('.').starts_with(start)))
}

/// Whether the lists of files in one part of Biome's settings have a file. They are for this folder, and have the words of version 2, or
/// those of version 1.
fn is_in_biome(settings: &Value, part: &str, folder: &Path, file: &Path) -> bool {
    let mut all = OverrideBuilder::new(folder);
    let list = |key: &str| settings[part][key].as_array().into_iter().flatten().filter_map(Value::as_str);
    for glob in list("includes").chain(list("include")) {
        _ = all.add(&glob.replacen("!!", "!", 1));
    }
    for glob in list("ignore") {
        _ = all.add(&format!("!{glob}"));
    }
    let Ok(all) = all.build() else { return true };
    let mut above = file.ancestors().skip(1).take_while(|f| f.starts_with(folder) && *f != folder);
    !all.matched(file, false).is_ignore() && !above.any(|f| all.matched(f, true).is_ignore())
}

/// Whether Biome gives a file its layout. It has to know the language, and its settings can leave files out.
fn is_for_biome(settings: &Value, folder: &Path, file: &Path) -> bool {
    let is_known = file.extension().is_some_and(|e| BIOME.iter().any(|known| e == *known));
    is_known && settings["formatter"]["enabled"] != false && ["files", "formatter"].iter().all(|part| is_in_biome(settings, part, folder, file))
}

/// The package manager in the pipeline or the image of a repository, as `npm ci` on a line there. Nothing when there are two.
fn piped(folder: &Path) -> Option<&'static Manager> {
    let workflows = fs::read_dir(folder.join(".github/workflows")).into_iter().flatten().flatten().map(|entry| entry.path());
    let files = [".gitlab-ci.yml", "Dockerfile"].map(|name| folder.join(name)).into_iter().chain(workflows);
    let texts: Vec<String> = files.filter_map(|file| fs::read_to_string(file).ok()).collect();
    let commands: Vec<&str> = texts.iter().flat_map(|text| text.lines()).filter(|l| !l.trim_start().starts_with('#')).flat_map(|l| l.split(['&', ';', '|'])).collect();
    let installs = |command: &str, name: &str| {
        let words: Vec<&str> = command.split_whitespace().map(|word| word.trim_matches(['"', '\'', '[', ']', ','])).collect();
        let rest = words.iter().position(|word| *word == name).map(|at| &words[at + 1..]);
        // `npm install -g bun` only brings another one.
        rest.is_some_and(|rest| !rest.iter().any(|word| matches!(*word, "-g" | "--global")) && match rest.first() {
            Some(first) => matches!(*first, "ci" | "i" | "install") || name == "yarn" && first.starts_with("--"),
            None => name == "yarn",
        })
    };
    let mut all = MANAGERS.iter().filter(|m| commands.iter().any(|command| installs(command, m.add.split(' ').next().unwrap_or_default())));
    let first = all.next()?;
    all.all(|other| other.add == first.add).then_some(first)
}

/// The program that a word in a script starts: `prettier` for `prettier@3`, and `biome` for `./node_modules/.bin/biome` and `@biomejs/biome`.
fn program(word: &str) -> &str {
    let word = word.trim_matches(['"', '\'']);
    let word = word.rsplit_once('@').map_or(word, |(name, _)| if name.is_empty() { word } else { name });
    word.rsplit('/').next().unwrap_or(word)
}

/// The programs that a script starts, without what starts them.
fn programs(script: &str) -> impl Iterator<Item = &str> {
    const STARTS: [&str; 10] = ["npx", "bunx", "pnpx", "pnpm", "yarn", "bun", "exec", "dlx", "x", "cross-env"];
    script.split(['&', ';', '|']).filter(|command| !command.trim().is_empty()).map(|command| {
        let mut words = command.split_whitespace().skip_while(|word| STARTS.contains(word) || word.starts_with('-') || word.contains('='));
        words.next().map_or("", program)
    })
}

/// Whether a script does nothing but look after the code. One that also builds or publishes something is not for giving files a layout.
fn only_tidies(script: &str) -> bool {
    const TIDY: [&str; 8] = ["prettier", "biome", "oxfmt", "dprint", "tsc", "tsgo", "vue-tsc", "svelte-check"];
    programs(script).all(|name| TIDY.contains(&name))
}

/// Whether a script also starts a linter. That changes more than the layout, and can stop at a rule of the project.
fn lints(script: &str) -> bool {
    programs(script).any(|name| matches!(name, "eslint" | "stylelint" | "oxlint" | "tslint" | "xo" | "standard"))
}

/// The endings that Prettier is for in the scripts of a project, as `ts` and `tsx` in `prettier --write "**/*.{ts,tsx}"`. Nothing when
/// one of them takes every file, or when no script says it.
fn endings(scripts: &[(String, String)]) -> Option<Vec<String>> {
    let mut all = Vec::new();
    for (_, script) in scripts {
        // `||` and `&&` stand between commands, and `|` does not stand in a list of endings.
        for command in script.split(['&', ';', '|']) {
            let words: Vec<&str> = command.split_whitespace().map(|word| word.trim_matches(['"', '\''])).collect();
            let Some(at) = words.iter().position(|word| program(word) == "prettier") else { continue };
            for name in words[at + 1..].iter().filter(|word| !word.starts_with('-')) {
                let end = name.rsplit('/').next().unwrap_or(name);
                match end.strip_prefix("*.").or_else(|| end.strip_prefix("**.")) {
                    Some(list) if !list.contains('*') => all.extend(list.trim_matches(['{', '}']).split(',').map(|end| end.trim().to_string())),
                    // A folder, or a single file, which says nothing about others.
                    _ if end.contains('.') && !end.starts_with('.') => {}
                    _ => return None,
                }
            }
        }
    }
    (!all.is_empty()).then_some(all)
}

/// Scripts start Biome only to find mistakes, so its layout is not the one of this code.
fn only_lints(scripts: &[(String, String)]) -> bool {
    let words = scripts.iter().map(|(_, script)| script.split_whitespace().map(|word| word.trim_matches(['"', '\''])).collect::<Vec<_>>());
    let next: Vec<String> = words.flat_map(|words| {
        (0..words.len()).filter(|at| program(words[*at]) == "biome").map(|at| words.get(at + 1).map_or(String::new(), |next| next.to_string())).collect::<Vec<_>>()
    }).collect();
    next.iter().any(|word| word == "lint") && !next.iter().any(|word| matches!(word.as_str(), "format" | "check" | "ci"))
}

/// What a script does with one of these programs: whether it writes the layout, and whether it does that for all files. `biome lint` has
/// nothing to do with it, and `prettier --write src` leaves out what Trueline makes.
fn layouts(script: &str, name: &str) -> (bool, bool) {
    let of = |command: &str| {
        let words: Vec<&str> = command.split_whitespace().map(|word| word.trim_matches(['"', '\''])).collect();
        let at = words.iter().position(|word| program(word) == name)?;
        let (options, mut names): (Vec<&str>, Vec<&str>) = words[at + 1..].iter().partition(|word| word.starts_with('-'));
        let is_biome = name == "biome";
        if is_biome && !matches!(names.first(), Some(&("format" | "check"))) {
            return None;
        }
        names.drain(..usize::from(is_biome));
        let writes = options.iter().any(|option| matches!(*option, "--write" | "-w" | "--fix" | "--apply"));
        Some((writes, writes && (is_biome && names.is_empty() || names.iter().any(|name| matches!(*name, "." | "./" | "**/*" | "**")))))
    };
    let all: Vec<_> = script.split(['&', ';', '|']).filter_map(of).collect();
    (all.iter().any(|(writes, _)| *writes), all.iter().any(|(_, all)| *all))
}

/// A name as a shell takes it. `src/routes/$id.tsx` would lose a part otherwise.
fn quoted(name: &str) -> String {
    let is_plain = name.chars().all(|c| c.is_alphanumeric() || "/._-@+".contains(c));
    if is_plain { name.to_string() } else { format!("'{name}'") }
}

pub fn slashes(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// `../components/ui/button` or `./button`, seen from a folder.
pub fn relative(from: &Path, to: &Path) -> String {
    let shared = from.components().zip(to.components()).take_while(|(a, b)| a == b).count();
    let up = from.components().count() - shared;
    let down: PathBuf = to.components().skip(shared).collect();
    format!("{}{}", if up == 0 { "./".to_string() } else { "../".repeat(up) }, slashes(&down))
}

fn numbers(version: &str) -> Option<Vec<u32>> {
    let numbers: Vec<u32> = version.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect();
    (!numbers.is_empty()).then_some(numbers)
}

impl App {
    pub fn open(folder: &Path) -> Result<Self, String> {
        let root = folder.canonicalize().map_err(|e| format!("{}: {e}", folder.display()))?;
        let file = root.join("package.json");
        if !file.is_file() {
            return Err("there is no package.json here. Run this in the folder of an app".into());
        }
        let package = read_json(&file)?;
        let shadcn = settings(&root.join("components.json"));
        let folders = aliases(&root, &package).into_iter().filter_map(|(from, to)| Some((from.strip_suffix('*')?.to_string(), to)));
        let mut aliases: Vec<(String, PathBuf)> = folders.collect();
        let preferred = shadcn["aliases"]["components"].as_str().map_or_else(|| most_used(&root, &aliases), str::to_string);
        // Every import starts with the name of `*`, which is empty.
        aliases.sort_by_key(|(from, _)| from.is_empty() || !preferred.starts_with(from.as_str()));
        Ok(Self { root, package, aliases, shadcn })
    }

    pub fn name(&self) -> String {
        let name = self.package["name"].as_str().filter(|n| !n.is_empty());
        name.map_or_else(|| self.root.file_name().unwrap_or_default().to_string_lossy().to_string(), str::to_string)
    }

    pub fn dependency(&self, name: &str) -> Option<&str> {
        ["dependencies", "devDependencies", "peerDependencies"].iter().find_map(|k| self.package[*k][name].as_str())
    }

    /// Whether shadcn brings components into this app.
    pub fn has_shadcn(&self) -> bool {
        self.shadcn.is_object()
    }

    /// Stylesheets of another package that this app uses, as when several apps have one theme.
    pub fn sheets_of_others(&self) -> BTreeSet<PathBuf> {
        sheets_of_others(&self.root, &Finder::new(&self.root, &self.package, 4, &BTreeMap::new()))
    }

    /// Folders of other packages in the repository that use a stylesheet of this one. Their code gets its classes there.
    pub fn users(&self) -> Vec<PathBuf> {
        users(&self.root)
    }

    /// The numbers of the version that is installed: `[3, 4, 17]`.
    pub fn installed(&self, name: &str) -> Option<Vec<u32>> {
        let file = self.root.ancestors().map(|a| a.join("node_modules").join(name).join("package.json")).find(|f| f.is_file())?;
        let found = numbers(read_json(&file).ok()?["version"].as_str()?);
        // A folder further up can hold a version for something else.
        found.filter(|f| self.asked(name).is_none_or(|a| a[0] == f[0]))
    }

    /// The numbers that package.json asks for. `^3.4.0` can also be a later one.
    pub fn asked(&self, name: &str) -> Option<Vec<u32>> {
        numbers(self.dependency(name)?)
    }

    /// The first number of a version, the same as for a check.
    pub fn major(&self, name: &str) -> Option<u32> {
        trueline_check::project::major(&self.root, &self.package, name)
    }

    /// `bun add clsx`, or nothing when every package is already there.
    pub fn install(&self, packages: impl IntoIterator<Item = impl AsRef<str>>) -> Option<String> {
        let missing: Vec<String> =
            packages.into_iter().map(|p| p.as_ref().to_string()).filter(|p| self.dependency(p).is_none()).collect();
        (!missing.is_empty()).then(|| format!("{} {}", self.manager().add, missing.join(" ")))
    }

    /// With the folder of its lock file. Where several left one, `packageManager` in package.json says which one counts, or else what
    /// the pipeline installs with.
    fn managed(&self) -> Option<(&Path, &'static Manager)> {
        self.root.ancestors().find_map(|folder| {
            let named = || {
                let package = read_json(&folder.join("package.json")).ok()?;
                let name = package["packageManager"].as_str()?.split('@').next()?.to_string();
                MANAGERS.iter().find(|m| m.add.split(' ').next() == Some(name.as_str()))
            };
            let all: Vec<&Manager> = MANAGERS.iter().filter(|m| folder.join(m.lock).is_file()).collect();
            let is_there = |one: &&'static Manager| all.is_empty() || all.iter().any(|m| m.add == one.add);
            let manager = if all.len() == 1 { None } else { named().filter(is_there) };
            let piped = || if all.len() > 1 { piped(folder).filter(is_there) } else { None };
            Some((folder, manager.or_else(piped).or(all.first().copied())?))
        })
    }

    fn manager(&self) -> &'static Manager {
        self.managed().map_or(&MANAGERS[4], |(_, manager)| manager)
    }

    /// The folder of the app and those around it, up to the root of the repository.
    pub fn folders_up(&self) -> impl Iterator<Item = &Path> {
        let last = self.root.ancestors().find(|f| f.join(".git").exists()).unwrap_or(&self.root);
        self.root.ancestors().take_while(move |f| f.starts_with(last))
    }

    /// How people start Trueline in this project, also when it is installed for the whole computer.
    pub fn command(&self) -> String {
        // `yarn trueline` only finds what package.json names. The first version knows no other way that keeps the options.
        let is_new = |folder: &Path| {
            folder.join(".yarnrc.yml").is_file() || fs::read_to_string(folder.join("yarn.lock")).is_ok_and(|text| text.contains("\n__metadata:"))
        };
        match self.managed() {
            Some((folder, manager)) if manager.lock == "yarn.lock" && is_new(folder) => "yarn exec trueline".into(),
            _ => format!("{} trueline", self.manager().start),
        }
    }

    /// Adds Trueline to the project, so everyone has the same version. Nothing when it is there.
    pub fn install_trueline(&self) -> Option<String> {
        let has = |folder: &Path| ["dependencies", "devDependencies"].iter().any(|k| !read_json(&folder.join("package.json")).unwrap_or_default()[*k][PACKAGE].is_null());
        (!self.folders_up().any(has)).then(|| format!("{} {PACKAGE}", self.manager().add_dev))
    }

    /// What to run after Trueline wrote files, such as "Run `bun run format` to give them the layout of your code." Whoever has code
    /// without that layout gets many other changes too, so it says that.
    pub fn layout(&self, files: &[&str]) -> Option<String> {
        let format = self.format(files)?;
        let place = format.folder.as_ref().map(|f| format!(" in {f}")).unwrap_or_default();
        let (which, them, more) = match format.names {
            None => ("", "them", " It formats the rest of your code too."),
            _ if format.is_file => ("", "that file", ""),
            _ if format.is_complete() => ("", "them", ""),
            _ => (" on the files that changed", "them", ""),
        };
        Some(format!("Run `{}`{place}{which} to give {them} the layout of your code.{more}", format.command))
    }

    /// The command that gives these files of the app the layout this project wants. Nothing when none of them has one.
    pub fn format(&self, files: &[&str]) -> Option<Format> {
        let packages: Vec<(&Path, Value)> = self.folders_up().map(|f| (f, read_json(&f.join("package.json")).unwrap_or_default())).collect();
        let place = |folder: &Path| (folder != self.root).then(|| relative(&self.root, folder).trim_end_matches('/').to_string());
        let scripts = |package: &Value| -> Vec<(String, String)> {
            package["scripts"].as_object().into_iter().flatten().filter_map(|(name, script)| Some((name.clone(), script.as_str()?.to_string()))).collect()
        };
        for (folder, package) in &packages {
            let all: Vec<_> = scripts(package).into_iter().filter(|(_, script)| !lints(script) && FORMATTERS.iter().any(|(name, ..)| layouts(script, name).1)).collect();
            let is_named = |(name, _): &&(String, String)| name.starts_with("format") || name.starts_with("fmt");
            if let Some((name, _)) = all.iter().find(is_named).or_else(|| all.iter().find(|(_, script)| only_tidies(script))) {
                return Some(Format { command: format!("{} {name}", self.manager().run), folder: place(folder), names: None, is_file: false });
            }
        }
        let has = |package: &str| packages.iter().any(|(_, p)| ["dependencies", "devDependencies"].iter().any(|k| !p[*k][package].is_null()));
        for (folder, own) in &packages {
            for (name, package, file, start) in FORMATTERS {
                let file = settings_file(folder, file);
                // A script for some of the files shows that the project has this layout too. Prettier can have its settings in package.json.
                let scripts = scripts(own);
                let is_known = file.is_some() || name == "prettier" && !own[name].is_null() || scripts.iter().any(|(_, script)| layouts(script, name).0);
                if !is_known || name == "biome" && only_lints(&scripts) {
                    continue;
                }
                let rules = file.filter(|_| name == "biome").map_or(Value::Null, |file| settings(&file));
                // Some projects leave their stylesheets and Markdown as people wrote them.
                let known = (name == "prettier").then(|| endings(&scripts)).flatten();
                let is_known = |path: &str| known.as_ref().is_none_or(|all| path.rsplit_once('.').is_some_and(|(_, end)| all.iter().any(|known| known == end)));
                let fits = |path: &&&str| if name == "biome" { is_for_biome(&rules, folder, &self.root.join(path)) } else { is_known(path) };
                let (ours, mut names): (Vec<&str>, Vec<&str>) = files.iter().filter(fits).partition(|path| path.starts_with("design/"));
                // Everything in there is of the design, so one name can stand for all of it.
                names.splice(0..0, if ours.len() > 1 { vec!["design"] } else { ours });
                if names.is_empty() {
                    continue;
                }
                let start = if has(package) { start.to_string() } else { start.replacen(name, package, 1) };
                let mut words = vec![self.manager().start.to_string(), start];
                if names.len() <= NAMES {
                    words.extend(names.iter().map(|path| quoted(relative(folder, &self.root.join(path)).trim_start_matches("./"))));
                }
                return Some(Format { command: words.join(" "), folder: place(folder), names: Some(names.len()), is_file: names.len() == 1 && names != ["design"] });
            }
        }
        None
    }

    /// What Biome needs in its settings now that the app has this stylesheet of Trueline. It stops at Tailwind's own syntax unless they
    /// allow that. `before` and `now` are the text of the main stylesheet. Whoever lets Biome read one with this syntax has solved it.
    pub fn allows(&self, entry: &Path, before: &str, now: &str, sheet: &str) -> Option<Allow> {
        let (folder, file) = self.folders_up().find_map(|folder| Some((folder, settings_file(folder, "biome.json")?)))?;
        let (rules, sheet) = (settings(&file), self.root.join(sheet));
        let reads = |file: &Path| is_in_biome(&rules, "files", folder, file);
        let has_syntax = |css: &str| {
            let css = css::without_comments(css);
            ["@theme", "@apply", "@utility", "@variant", "@custom-variant", "@source", "@plugin", "@config", "@reference"].iter().any(|word| css.contains(word))
        };
        // Another file can say more about it.
        if !rules["extends"].is_null() || rules["css"]["parser"]["tailwindDirectives"] == true || !reads(&sheet) {
            return None;
        }
        if reads(entry) {
            // The setting came with 2.3, so for an older version there is nothing to say.
            let is_old = self.installed("@biomejs/biome").or_else(|| self.asked("@biomejs/biome").filter(|asked| asked[0] < 2)).is_some_and(|version| version < vec![2, 3]);
            let in_both = has_syntax(now);
            return (!has_syntax(before) && !is_old).then_some(Allow::Syntax { in_both });
        }
        let name = relative(folder, &sheet).trim_start_matches("./").to_string();
        Some(if rules["files"]["ignore"].is_array() { Allow::Without(name, "files.ignore") } else { Allow::Without(format!("!{name}"), "files.includes") })
    }

    /// The folder behind one of shadcn's names, such as `@/components/ui`. Several apps can share those of another package, and
    /// then this app has no folder of that name.
    fn shadcn_folder(&self, name: &str) -> Option<PathBuf> {
        let alias = self.shadcn["aliases"][name].as_str()?;
        // `*` also fits `@acme/ui/components`, which is in a package.
        let fits = |(from, _): &&(String, PathBuf)| !from.is_empty() || !alias.starts_with('@');
        let folder = self.aliases.iter().filter(fits).find_map(|(from, to)| Some(to.join(alias.strip_prefix(from.as_str())?)))?;
        is_in(&self.root, &folder).then_some(folder)
    }

    /// Where components and helpers go, inside the app.
    pub fn folders(&self) -> (String, String) {
        // Without `src` it is what a short alias leads to: `~/*` is `app` in Remix, and `@/*` is `resources/js` in Laravel.
        let short = |(from, to): &&(String, PathBuf)| from.len() <= 2 && to.starts_with(&self.root) && to.is_dir();
        let alias = || self.aliases.iter().find(short).map(|(_, to)| to.clone());
        let code = Some(self.root.join("src")).filter(|f| f.is_dir()).or_else(alias).unwrap_or_else(|| self.root.clone());
        let ui = self.shadcn_folder("ui").or_else(|| Some(self.shadcn_folder("components")?.join("ui")));
        let lib = self.shadcn_folder("lib").or_else(|| Some(self.shadcn_folder("utils")?.parent()?.to_path_buf())).unwrap_or_else(|| code.join("lib"));
        let inside = |p: &Path| slashes(p.strip_prefix(&self.root).unwrap_or(p));
        (inside(&ui.unwrap_or_else(|| code.join("components/ui"))), inside(&lib))
    }

    /// How a file in `from` imports `to`: with the app's alias, or with a relative path. Both are paths inside the app.
    pub fn import(&self, from: &str, to: &str) -> String {
        let to = self.root.join(to);
        let to = to.with_extension("");
        let alias = self.aliases.iter().find_map(|(name, folder)| Some(format!("{name}{}", slashes(to.strip_prefix(folder).ok()?))));
        alias.unwrap_or_else(|| relative(&self.root.join(from), &to))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths() {
        let r = |a: &str, b: &str| relative(Path::new(a), Path::new(b));
        assert_eq!(r("/a/src/ui", "/a/src/lib/cn"), "../lib/cn");
        assert_eq!(r("/a/src", "/a/src/styles/x.css"), "./styles/x.css");
        assert_eq!(r("/a/design/examples", "/a/src/ui/button"), "../../src/ui/button");
    }

    #[test]
    fn the_commands_of_a_project() {
        let root = std::env::temp_dir().join(format!("trueline-commands-{}", std::process::id()));
        let app = |files: &[(&str, &str)]| {
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("apps/web")).unwrap();
            fs::create_dir_all(root.join(".git")).unwrap();
            fs::write(root.join("apps/web/package.json"), "{}").unwrap();
            files.iter().for_each(|(name, text)| fs::write(root.join(name), text).unwrap());
            App::open(&root.join("apps/web")).unwrap()
        };
        let one = app(&[("bun.lock", ""), ("package.json", r#"{ "scripts": { "check": "biome check .", "format": "biome format --write ." } }"#)]);
        assert_eq!((one.command(), one.install_trueline().unwrap()), ("bunx trueline".into(), "bun add --dev @strictnull/trueline".into()));
        let format = |app: &App| app.format(&["DESIGN.md", "design/trueline.css", "src/lib/trueline.ts"]).map(|f| (f.command, f.folder, f.names));
        assert_eq!(format(&one), Some(("bun run format".into(), Some("../..".into()), None)));
        let run = "Run `bun run format` in ../.. to give them the layout of your code. It formats the rest of your code too.";
        assert_eq!(one.layout(&["src/a.ts"]).unwrap(), run);
        let one = app(&[("pnpm-lock.yaml", ""), ("package.json", r#"{ "scripts": { "format": "biome format" }, "devDependencies": { "@biomejs/biome": "2", "@strictnull/trueline": "1" } }"#), ("apps/web/biome.json", "")]);
        assert_eq!((one.command(), one.install_trueline()), ("pnpm exec trueline".into(), None));
        // Nothing but the files that are asked for, and Biome has no Markdown.
        assert_eq!(format(&one), Some(("pnpm exec biome format --write design/trueline.css src/lib/trueline.ts".into(), None, Some(2))));
        let from_the_root = "npx @biomejs/biome format --write apps/web/design/trueline.css apps/web/src/lib/trueline.ts";
        assert_eq!(format(&app(&[("biome.json", "")])), Some((from_the_root.into(), Some("../..".into()), Some(2))));
        // It stops at Tailwind's own syntax, and this project leaves its stylesheet out for that.
        let (theme, plain) = ("@import \"tailwindcss\";\n@theme { --a: 1; }", "@import \"tailwindcss\"; /* no @theme */");
        let allows = |settings: &str, package: &str, before: &str, now: &str| {
            let one = app(&[("apps/web/biome.json", settings), ("apps/web/package.json", package)]);
            one.allows(&one.root.join("src/styles.css"), before, now, "design/trueline.css")
        };
        for (settings, want) in [
            (r#"{ "files": { "includes": ["**", "!**/src/styles.css"] } }"#, Some(("!design/trueline.css", "files.includes"))), (r#"{ "files": { "ignore": ["src/styles.css"] } }"#, Some(("design/trueline.css", "files.ignore"))),
            ("{}", None), (r#"{ "files": { "includes": ["**", "!**/*.css"] } }"#, None), (r#"{ "files": { "includes": ["src/**", "!src/styles.css"] } }"#, None),
            (r#"{ "files": { "includes": ["**", "!src/styles.css"] }, "css": { "parser": { "tailwindDirectives": true } } }"#, None),
        ] {
            assert_eq!(allows(settings, "{}", theme, plain), want.map(|(name, list)| Allow::Without(name.to_string(), list)), "{settings}");
        }
        // The first file with this syntax is a new one, so nobody had a reason to allow it.
        for (settings, package, before, now, want) in [
            ("{}", "{}", plain, plain, Some(false)), ("{}", "{}", plain, theme, Some(true)), ("{}", "{}", theme, theme, None),
            (r#"{ "css": { "parser": { "tailwindDirectives": true } } }"#, "{}", plain, theme, None), (r#"{ "extends": ["./base.json"] }"#, "{}", plain, theme, None),
            (r#"{ "files": { "includes": ["src/**"] } }"#, "{}", plain, theme, None), ("{}", r#"{ "devDependencies": { "@biomejs/biome": "^1.9.4" } }"#, plain, theme, None),
            ("{}", r#"{ "devDependencies": { "@biomejs/biome": "^2.0.0" } }"#, plain, theme, Some(true)),
        ] {
            assert_eq!(allows(settings, package, before, now), want.map(|in_both| Allow::Syntax { in_both }), "{settings} {package} {before} {now}");
        }
        // Biome only looks for mistakes here, and Prettier does the layout.
        let lints = app(&[("apps/web/biome.json", r#"{ "formatter": { "enabled": false } }"#), ("apps/web/.prettierrc", "{}")]);
        assert_eq!(format(&lints).unwrap().0, "npx prettier --write design/trueline.css DESIGN.md src/lib/trueline.ts");
        let one = app(&[("yarn.lock", ""), ("apps/web/.prettierrc", "")]);
        assert_eq!(format(&one), Some(("yarn prettier --write design/trueline.css DESIGN.md src/lib/trueline.ts".into(), None, Some(3))));
        assert_eq!(format(&app(&[])), None);
        // A script that leaves out what is new here does not help.
        for (script, is_for_all) in [
            ("prettier --write .", true), ("prettier . --write --ignore-path .gitignore && tsc", true), ("tsc && biome check --write", true), ("biome format --fix ./", true),
            ("npx prettier@3 --write .", true), ("npx --yes @biomejs/biome@2.4.5 check --write", true), ("NODE_ENV=test ./node_modules/.bin/prettier . -w", true),
            ("prettier --write src", false), ("biome format --write src", false),
            // A linter changes more than the layout, and can stop at a rule of the project.
            ("prettier . --write && eslint --fix", false), ("npx eslint . --fix && prettier . --write", false),
            // These do more than that, and nobody wants to publish something for the layout.
            ("prettier --write . && vite build && wrangler deploy", false), ("biome check --write && npm publish", false), ("prettier --write . && changeset publish", false),
            ("npm run build; prettier --write .", false),
        ] {
            let program = if script.contains("biome") { "npx @biomejs/biome format --write design/trueline.css src/lib/trueline.ts" } else { "npx prettier --write design/trueline.css DESIGN.md src/lib/trueline.ts" };
            let one = app(&[("apps/web/package.json", &format!("{{ \"scripts\": {{ \"tidy\": \"{script}\" }} }}"))]);
            assert_eq!(format(&one).unwrap().0, if is_for_all { "npm run tidy" } else { program }, "{script}");
        }
        // Whoever calls it that knows what it does.
        let named = app(&[("apps/web/package.json", r#"{ "scripts": { "release": "prettier --write . && npm publish", "format": "prettier --write . && git add ." } }"#)]);
        assert_eq!(format(&named).unwrap().0, "npm run format");
        // Unless a linter is part of it. And Prettier can be for some kinds of files only.
        let (sheet, guide, code) = ("design/trueline.css", "DESIGN.md", "src/lib/trueline.ts");
        for (scripts, names) in [
            (r#""format": "prettier --write . && eslint --fix .""#, &[sheet, guide, code][..]), (r#""format": "prettier --write \"**/*.{ts,tsx,js}\"""#, &[code]),
            (r#""format": "prettier --write 'src/**/*.ts' && prettier --write *.md""#, &[guide, code]), (r#""a": "prettier -w **/*.tsx", "b": "prettier -w **/*.css""#, &[sheet]),
            (r#""a": "prettier --write \"**/*.ts\"", "b": "prettier --check src""#, &[sheet, guide, code]), (r#""a": "prettier --write package.json **/*.{css,ts}""#, &[sheet, code]),
            (r#""a": "prettier --write \"src/**/*.*\"""#, &[sheet, guide, code]),
        ] {
            let one = app(&[("apps/web/package.json", &format!("{{ \"scripts\": {{ {scripts} }} }}"))]);
            assert_eq!(format(&one).unwrap().0, format!("npx prettier --write {}", names.join(" ")), "{scripts}");
        }
        assert_eq!(format(&app(&[("apps/web/package.json", r#"{ "scripts": { "format": "prettier --write \"**/*.{json,yml}\"" } }"#)])), None);
        let inside = app(&[("apps/web/package.json", r#"{ "prettier": { "semi": false } }"#)]);
        assert_eq!(format(&inside).unwrap().0, "npx prettier --write design/trueline.css DESIGN.md src/lib/trueline.ts");
        for script in ["biome lint --write .", "prettier --check .", "biome check .", "pretty-quick --staged", "eslint --fix"] {
            assert_eq!(format(&app(&[("apps/web/package.json", &format!("{{ \"scripts\": {{ \"lint\": \"{script}\" }} }}"))])), None, "{script}");
        }
        // One that only starts Biome to find mistakes has another layout, whatever its settings say.
        let with = |scripts: &str| format(&app(&[("apps/web/biome.json", "{}"), ("apps/web/package.json", &format!("{{ \"scripts\": {{ {scripts} }} }}"))])).is_some();
        assert!(!with(r#""lint": "npx --yes @biomejs/biome lint src""#) && with(r#""lint": "biome lint src", "ci": "biome ci .""#) && with(""));
        // The settings can leave files out, with the words of each version of Biome.
        for (settings, want) in [
            (r#"{ "files": { "includes": ["src/**"] } }"#, Some("src/lib/trueline.ts")),
            ("{\n  // Not ours.\n  \"files\": { \"includes\": [\"**\", \"!!**/design\", \"!src/lib\"] }\n}", None),
            (r#"{ "formatter": { "includes": ["**/*.css"] } }"#, Some("design/trueline.css")),
            (r#"{ "files": { "ignore": ["src/lib/**"] } }"#, Some("design/trueline.css")),
            (r#"{ "formatter": { "enabled": false } }"#, None),
        ] {
            let found = format(&app(&[("apps/web/biome.jsonc", settings)])).map(|(command, ..)| command);
            assert_eq!(found, want.map(|name| format!("npx @biomejs/biome format --write {name}")), "{settings}");
        }
        let one = app(&[("apps/web/biome.json", "{}")]);
        let line = one.layout(&["design/contracts/button.yaml", "design/lock.json", "design/examples/button.tsx", "src/routes/$id.tsx"]).unwrap();
        assert_eq!(line, "Run `npx @biomejs/biome format --write design 'src/routes/$id.tsx'` to give them the layout of your code.");
        assert_eq!(one.layout(&["DESIGN.md", "src/a.ts"]).unwrap(), "Run `npx @biomejs/biome format --write src/a.ts` to give that file the layout of your code.");
        assert_eq!(one.layout(&["DESIGN.md", "design/contracts/button.yaml"]), None);
        let folder = one.layout(&["DESIGN.md", "design/trueline.css", "design/lock.json"]).unwrap();
        assert_eq!(folder, "Run `npx @biomejs/biome format --write design` to give them the layout of your code.");
        let many: Vec<String> = (0..9).map(|n| format!("src/{n}.ts")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        let on = "Run `npx @biomejs/biome format --write` on the files that changed to give them the layout of your code.";
        assert_eq!(one.layout(&many).unwrap(), on);
        // With two of them package.json decides, and a file that is there says more than a name.
        for (files, command) in [
            (&[("bun.lock", ""), ("yarn.lock", ""), ("package.json", r#"{ "packageManager": "yarn@1.22.22" }"#)][..], "yarn trueline"),
            (&[("package.json", r#"{ "packageManager": "pnpm@10.1.0+sha512.0a" }"#)], "pnpm exec trueline"),
            (&[("bun.lock", ""), ("package.json", r#"{ "packageManager": "pnpm@10.1.0" }"#)], "bunx trueline"),
            // Or else what the pipeline installs with, unless that is more than one.
            (&[("bun.lock", ""), ("package-lock.json", "{}"), (".gitlab-ci.yml", "build:\n  script:\n    # bun install\n    - npm ci --cache .npm && npm run build\n")], "npx trueline"),
            (&[("bun.lock", ""), ("yarn.lock", ""), ("Dockerfile", "RUN npm install -g corepack\nRUN yarn --frozen-lockfile\n")], "yarn trueline"),
            (&[("bun.lock", ""), ("package-lock.json", "{}"), ("Dockerfile", "RUN npm ci\nRUN bun install\n")], "bunx trueline"),
            (&[("bun.lock", ""), ("package-lock.json", "{}"), ("Dockerfile", "RUN pnpm install\n")], "bunx trueline"),
        ] {
            assert_eq!(app(files).command(), command, "{files:?}");
        }
        for (files, want) in [
            (&[("yarn.lock", "# yarn lockfile v1\n")][..], "yarn trueline"),
            (&[("yarn.lock", "# This file is generated.\n\n__metadata:\n  version: 6\n")], "yarn exec trueline"),
            (&[("yarn.lock", ""), (".yarnrc.yml", "nodeLinker: node-modules\n")], "yarn exec trueline"),
        ] {
            let one = app(files);
            assert_eq!((one.command().as_str(), one.install_trueline().unwrap().as_str()), (want, "yarn add --dev @strictnull/trueline"));
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn imports_have_the_name_that_the_code_uses() {
        let root = std::env::temp_dir().join(format!("trueline-names-{}", std::process::id()));
        let import = |files: &[(&str, &str)]| {
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("src")).unwrap();
            fs::write(root.join("package.json"), r##"{ "imports": { "#/*": "./src/*" } }"##).unwrap();
            fs::write(root.join("tsconfig.json"), r#"{ "compilerOptions": { "paths": { "@/*": ["./src/*"], "~/*": ["./*"] } } }"#).unwrap();
            files.iter().for_each(|(name, text)| fs::write(root.join(name), text).unwrap());
            App::open(&root).unwrap().import("src/pages", "src/lib/trueline.ts")
        };
        assert_eq!(import(&[]), "@/lib/trueline");
        assert_eq!(import(&[("src/a.tsx", "import { A } from \"#/a\";\nimport { B } from '#/b';\nimport { C } from \"@/c\";")]), "#/lib/trueline");
        assert_eq!(import(&[("src/a.tsx", "import { A } from \"#/a\";\nimport { C } from \"@/c\";")]), "@/lib/trueline");
        assert_eq!(import(&[("src/a.tsx", "import { A } from \"#/a\";"), ("components.json", r#"{ "aliases": { "components": "@/components" } }"#)]), "@/lib/trueline");
        // `*` fits every import, also those from packages.
        for both in [r#""@/*": ["./src/*"], "*": ["./src/*"]"#, r#""*": ["./src/*"], "@/*": ["./src/*"]"#, r#""*": ["./types/*"], "@/*": ["./src/*"]"#] {
            let any = format!(r#"{{ "compilerOptions": {{ "paths": {{ {both} }} }} }}"#);
            assert_eq!(import(&[("tsconfig.json", &any), ("src/a.tsx", "import { A } from \"@/a\";\nimport { useState } from \"react\";\nimport { clsx } from \"clsx\";")]), "@/lib/trueline", "{both}");
        }
        fs::remove_dir_all(&root).unwrap();
    }
}
