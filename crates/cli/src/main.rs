mod adopt;
mod app;
mod commands;
mod design;
mod look;

use clap::{Parser, Subcommand};
use commands::{add, check, diff, export, extend, import, init, mcp, new, restyle, share, sync, tokens};
use design::project;
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use trueline_tokens::dtcg;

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
        Command::Import { app, out } => import::run(&app, out.as_deref()),
        Command::Tokens { resolver, json } => tokens::run(&resolver, json),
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
