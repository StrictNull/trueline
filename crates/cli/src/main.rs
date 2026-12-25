mod add;
mod adopt;
mod app;
mod check;
mod diff;
mod entries;
mod export;
mod extend;
mod fetch;
mod fonts;
mod init;
mod mcp;
mod merge;
mod new;
mod paint;
mod parts;
mod project;
mod purpose;
mod render;
mod restyle;
mod screen;
mod share;
mod shared;
mod styles;
mod sync;
mod tailwind3;
mod taken;
mod uses;
mod values;


use clap::{Parser, Subcommand};
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use trueline_tokens::dtcg::{self, Pair, Problem};
use trueline_tokens::resolver::{Input, Resolver};

/// The one in musl lets threads wait for each other, which makes `check` many times slower.
#[cfg(target_env = "musl")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[derive(Parser)]
#[command(name = "trueline", bin_name = "trueline", version, about = "A design system that agents build with and people adjust")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Set up Trueline in an app with React and Tailwind 4 or 3. Keeps the look the app has
    Init(init::InitArgs),
    /// Copy components into the project, with their contract and an example
    Add(add::AddArgs),
    /// Start a component of your own: a draft contract, and a brief for the agent that builds it
    New(new::NewArgs),
    /// Write the generated files again after a change in design/tokens or in a shared design
    Sync(sync::SyncArgs),
    /// Give the project another design. Every component follows, and tokens of your own stay
    Restyle(restyle::RestyleArgs),
    /// Build on a design that other projects use too. Keeps the look the app has, unless --replace is given
    Extend(extend::ExtendArgs),
    /// Put the design of this project in a new folder, for other projects to build on
    Share(share::ShareArgs),
    /// Show what changed in the design since a commit, and which components it touches
    Diff(diff::DiffArgs),
    /// Check apps against their tokens and WCAG 2.2. Reads only, unless --fix or --write-baseline is given.
    Check(check::CheckArgs),
    /// Write the tokens for another platform
    Export(export::ExportArgs),
    /// Show the contracts of the components
    Contracts(export::ContractsArgs),
    /// Let agents ask for tokens, contracts and checks through the Model Context Protocol
    Mcp(mcp::McpArgs),
    /// Turn an existing shadcn theme into token files
    Import {
        /// App folder
        app: PathBuf,
        /// Folder to write to. Prints to the screen when left out
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Validate token files and measure contrast in every mode
    Tokens {
        /// A .resolver.json file
        resolver: PathBuf,
        /// Machine-readable output, with every pair that was measured
        #[arg(long)]
        json: bool,
    },
}

/// `trueline init | head` closes the pipe before everything is printed, which is fine.
fn end_quietly_when_nobody_reads() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let text = info.payload().downcast_ref::<String>().map(String::as_str).unwrap_or_default();
        if text.starts_with("failed printing to stdout") {
            std::process::exit(0);
        }
        usual(info);
    }));
}

/// Files can be nested thousands of levels deep when a program wrote them, and what reads them calls itself for every level.
/// Only what is used of this takes memory.
const STACK: usize = 64 << 20;

fn main() -> ExitCode {
    end_quietly_when_nobody_reads();
    let command = Cli::parse().command;
    // The command itself runs on one of these threads too, because the first thread of a program has much less.
    match rayon::ThreadPoolBuilder::new().stack_size(STACK).build() {
        Ok(threads) => threads.install(|| run(command)),
        Err(_) => run(command),
    }
}

fn run(command: Command) -> ExitCode {
    let writes = matches!(command, Command::Add(_) | Command::Sync(_) | Command::Restyle(_) | Command::Extend(_));
    let _alone = writes.then(|| project::alone(Path::new(".")));
    let result = match command {
        Command::Init(args) => init::run(&args),
        Command::Add(args) => add::run(&args),
        Command::New(args) => new::run(&args),
        Command::Sync(args) => sync::run(&args),
        Command::Restyle(args) => restyle::run(&args),
        Command::Extend(args) => extend::run(&args),
        Command::Share(args) => share::run(&args),
        Command::Diff(args) => diff::run(&args),
        Command::Check(args) => check::run(&args),
        Command::Export(args) => export::export(&args),
        Command::Contracts(args) => export::contracts(&args),
        Command::Mcp(args) => mcp::run(&args),
        Command::Import { app, out } => import(&app, out.as_deref()),
        Command::Tokens { resolver, json } => tokens(&resolver, json),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(message) => {
            eprintln!("trueline: {}", commands(&message));
            ExitCode::from(2)
        }
    }
}

/// How this person starts the program. The npm package says it, because `trueline` alone is not found there.
pub fn me() -> String {
    std::env::var("TRUELINE_COMMAND").unwrap_or_else(|_| "trueline".into())
}

/// The commands in a message, in the way this person starts the program: `npx trueline check`.
pub fn commands(text: &str) -> String {
    text.replace("`trueline ", &format!("`{} ", me()))
}

/// A file of the app, such as package.json. For the ones of Trueline there is `project::read`.
pub fn read_json(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    trueline_project::plain(&text).map_err(|e| format!("{} is not valid JSON: {e}", path.display()))
}

pub fn write_json(path: &Path, value: &Value) -> Result<(), String> {
    project::write(path, &dtcg::format(value))
}

pub fn count(n: usize, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

/// `color.surface.page, custom.a and 3 more`
pub fn few(list: &[String], n: usize) -> String {
    let shown = list[..n.min(list.len())].join(", ");
    if list.len() > n { format!("{shown} and {} more", list.len() - n) } else { shown }
}

/// A list below a sentence. Only the start of a long one.
pub fn lines(list: &[String]) -> String {
    const MOST: usize = 6;
    let mut out: String = list.iter().take(MOST).map(|line| format!("    {line}\n")).collect();
    if list.len() > MOST {
        out += &format!("    and {} more\n", list.len() - MOST);
    }
    out
}

/// `trueline import . | head` closes the pipe early, which is fine.
fn print(text: &str) -> Result<(), String> {
    match writeln!(std::io::stdout(), "{text}") {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(e.to_string()),
        _ => Ok(()),
    }
}

fn import(app: &Path, out: Option<&Path>) -> Result<bool, String> {
    let import = trueline_check::project::import(app)?;
    if import.names.is_empty() {
        return Err(format!("no theme variables found in {}", app.display()));
    }
    match out {
        Some(dir) => {
            if let Some(name) = import.files.keys().find(|n| dir.join(n).exists()) {
                return Err(format!("{} already exists; nothing was written", dir.join(name).display()));
            }
            let files: project::New = import.files.iter().map(|(name, value)| (name.clone(), dtcg::format(value))).collect();
            project::write_all(dir, &files)?;
            println!("{} written to {}", count(files.len(), "file"), dir.display());
        }
        None => print(&serde_json::to_string_pretty(&json!(import.files)).map_err(|e| e.to_string())?)?,
    }
    for p in &import.skipped {
        eprintln!("skipped {}: {}", p.path, p.message);
    }
    Ok(true)
}

/// What a resolver file says. For the one of a project that is the whole design, with the shared ones it builds on.
fn resolver_file(file: &Path, folder: &Path) -> Result<Value, String> {
    let settings = folder.join("trueline.json");
    if !file.ends_with(project::RESOLVER) || !settings.is_file() {
        return project::read(file);
    }
    trueline_project::document(&project::Settings::read(project::read(&settings)?)?, |name| project::read_if_there(&folder.join(name)))
}

fn tokens(file: &Path, json: bool) -> Result<bool, String> {
    let folder = file.parent().unwrap_or(Path::new("."));
    let doc = resolver_file(file, folder)?;
    let resolver = match Resolver::new(&doc, |f| project::read(&folder.join(f))) {
        Ok(r) => r,
        Err(problems) => {
            for p in problems {
                println!("{}: {}", p.path, p.message);
            }
            return Ok(false);
        }
    };
    let (mut clean, mut modes) = (true, Vec::new());
    for input in resolver.inputs() {
        let tokens = resolver.resolve(&input).map_err(|p| format!("{}: {}", p.path, p.message))?;
        let (pairs, mut problems) = tokens.contrast("color.surface.page");
        problems.extend(tokens.problems.iter().cloned());
        clean &= problems.is_empty() && pairs.iter().all(|p| p.passes());
        if json {
            modes.push(json!({ "mode": input, "tokens": tokens.tokens.len(), "pairs": pairs, "problems": problems }));
        } else {
            print_mode(&input, tokens.tokens.len(), &pairs, &problems)?;
        }
    }
    if json {
        print(&serde_json::to_string_pretty(&modes).map_err(|e| e.to_string())?)?;
    }
    Ok(clean)
}

fn print_mode(input: &Input, tokens: usize, pairs: &[Pair], problems: &[Problem]) -> Result<(), String> {
    let name = input.values().cloned().collect::<Vec<_>>().join(", ");
    let name = if name.is_empty() { "default".to_string() } else { name };
    let failing: Vec<_> = pairs.iter().filter(|p| !p.passes()).collect();
    println!("{name}: {}, {} measured, {} failing", count(tokens, "token"), count(pairs.len(), "pair"), failing.len());
    for p in problems {
        println!("  {}: {}", p.path, p.message);
    }
    for p in &failing {
        println!("  {} on {} is {:.2}:1, needs {}:1", p.foreground, p.background, p.ratio, p.min);
        check::print_options(&mut std::io::stdout(), &p.options).map_err(|e| e.to_string())?;
    }
    Ok(())
}
