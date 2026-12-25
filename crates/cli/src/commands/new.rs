//! `trueline new`: a draft contract, and a brief for the agent that builds the component.

use crate::commands::add;
use crate::app::App;
use crate::design::project::{self, New, Project};
use clap::Args;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::path::Path;
use trueline_check::component::contract_name;
use trueline_contracts::Contract;
use trueline_contracts::words::{CATEGORIES, PROPERTIES, ROLES, STATES, UNFINISHED};
use trueline_export::guide;
use trueline_tokens::dtcg::Tokens;
use trueline_tokens::names::is_private;

#[derive(Args)]
pub struct NewArgs {
    /// Name of the component, such as `pricing-card`
    name: String,
}

const DRAFT: &str = "contract: 1
name: {{name}}
summary: {{summary}}
category: display

parts:
  root: { required: true }
  title: { required: true }

props: {}

states: [rest]

tokens:
  root:
    background: color.surface.raised
    color: color.text.on-raised
    border: color.border.default
    border-width: border.width.thin
    radius: radius.card
    padding: space.inset.lg
    gap: space.stack.md
  title:
    color: color.text.on-raised
    text: type.title.md

accessibility:
  role: none
  contrast:
    - { part: title, on: root, min: 4.5 }

guidance:
  do:
    - When to use it, and how.
  avoid:
    - A mistake that is easy to make.
";

/// What this command writes for a component. Until somebody changes it, `trueline add` can take its place.
pub fn draft(name: &str) -> String {
    DRAFT.replace("{{name}}", name).replace("{{summary}}", UNFINISHED)
}

/// Words that say something about what a component is.
fn words(text: &str) -> Vec<String> {
    const EMPTY: [&str; 14] = ["with", "that", "this", "from", "when", "what", "instead", "does", "your", "them", "they", "item", "used", "into"];
    let all = text.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase);
    all.filter(|w| w.len() > 3 && !EMPTY.contains(&w.as_str())).map(|w| w.trim_end_matches('s').to_string()).collect()
}

/// The components that look most like this one, by the words in their names and summaries.
fn closest<'c>(name: &str, summary: &str, known: &'c BTreeMap<String, Contract>) -> Vec<&'c Contract> {
    let (title, about) = (words(name), words(summary));
    let score = |c: &Contract| {
        let (other, text) = (words(&c.name), words(&c.summary));
        let shared = |a: &[String], b: &[String]| a.iter().filter(|w| b.contains(w)).count();
        6 * shared(&title, &other) + 3 * shared(&title, &text) + 3 * shared(&about, &other) + shared(&about, &text)
    };
    let mut all: Vec<(usize, &Contract)> = known.values().filter(|c| c.name != name).map(|c| (score(c), c)).filter(|(s, _)| *s > 0).collect();
    all.sort_by_key(|(s, c)| (std::cmp::Reverse(*s), c.name.clone()));
    all.into_iter().take(3).map(|(_, c)| c).collect()
}

/// Every token a component may use, with the class and what it is for.
fn permitted(tokens: &Tokens) -> String {
    let mut out = String::new();
    let mut group = "";
    for (path, token) in tokens.tokens.iter().filter(|(p, _)| !is_private(p)) {
        let Some(class) = guide::class(path, token) else { continue };
        let first = path.split('.').next().unwrap_or(path);
        if first != group {
            group = first;
            out.push('\n');
        }
        let about = token.description.as_deref().map(|d| format!(": {d}")).unwrap_or_default();
        _ = writeln!(out, "- `{path}` `{class}`{about}");
    }
    out
}

pub fn run(args: &NewArgs) -> Result<bool, String> {
    let name = &args.name;
    let mut project = Project::open(Path::new("."))?;
    let target = project.settings.target()?.clone();
    if !name.starts_with(|c: char| c.is_ascii_lowercase()) || name.contains(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')) {
        let better = Some(contract_name(name)).filter(|better| better.starts_with(|c: char| c.is_ascii_lowercase())).unwrap_or("pricing-card".into());
        return Err(format!("`{name}` is not a good name. Use small letters, digits and dashes, such as `{better}`"));
    }
    let there = add::component(&project.root, &target.components, name);
    if add::names().contains(&name.as_str()) && there.is_none() {
        eprintln!("{}\n", crate::commands(&format!("There is a ready-made {name}. `trueline add {name}` copies it into the project.")));
    }

    // Everything there is, where the version of this project counts.
    let mut known: BTreeMap<String, Contract> = add::names().into_iter().filter_map(|n| Some((n.to_string(), add::contract(n)?))).collect();
    let folder = project.root.join("design/contracts");
    for file in fs::read_dir(&folder).into_iter().flatten().flatten().map(|e| e.path()) {
        if let Some(Ok(c)) = fs::read_to_string(&file).ok().map(|t| Contract::parse(&t)) {
            known.insert(c.name.clone(), c);
        }
    }
    let path = format!("design/contracts/{name}.yaml");
    let exists = project.root.join(&path).exists();
    let summary = known.get(name).map(|c| c.summary.clone()).unwrap_or_default();

    let component = format!("{}/{name}.tsx", target.components);
    let helper = if there.is_none() { add::helper(&mut project)? } else { None };
    let resolver = project.resolver()?;
    let tokens = resolver.resolve(&resolver.inputs()[0]).map_err(|p| project::explain(vec![p]))?;
    let mut near = String::new();
    for c in closest(name, &summary, &known) {
        let file = format!("{}/{}.tsx", target.components, c.name);
        let place = if project.root.join(&file).exists() { format!("`{file}`") } else { format!("`trueline add {}`", c.name) };
        _ = writeln!(near, "- **{}** ({place}): {}", c.name, c.summary);
    }
    if near.is_empty() {
        near = "None of the components share a word with this name. `trueline add --list` shows them all.\n".into();
    }
    let example = format!("Write a small example in `design/examples/{name}.tsx` with real words in it.");
    let app = App::open(&project.root)?;
    let install = app.install(add::HELPED_BY).map(|command| format!(" It needs packages that are not here yet: `{command}`.")).unwrap_or_default();
    let (title, steps) = match there {
        Some(file) => ("Describe", format!(
            "1. Read `{file}`. The component is there already, so leave it as it is.
2. Complete the contract so that it describes that file. Say what it is for, which parts and options it has, and which token each part uses.
3. {example}
4. Run `trueline check`. Where the contract and the file differ, correct the contract."
        )),
        None => ("Build", format!(
            "1. Look at the components below. When one of them does the job, use it, delete `{path}` and stop.
2. Complete the contract. Say what it is for, which parts and options it has, and which token each part uses.
3. Write `{component}` from the contract. Import `cn` from `{}`.{install}
4. {example}
5. Run `trueline check` and fix everything it finds. It reads the contract too.",
            app.import(&target.components, &target.helper),
        )),
    };
    let brief = format!(
        "# {title} {name}\n
{}\n
{steps}\n
## Closest components\n\n{near}
## The contract\n
- Categories: {}
- States: {}
- What a part can take from the tokens: {}
- Roles: {}
- A token can depend on an option, `color.action.{{variant}}.bg`, or on a state, `{{ rest: color.border.default, hover: color.border.strong }}`.
- Under `accessibility.contrast`, name every text (4.5) and every icon or edge that carries meaning (3).
- The contract is also read for other platforms, so do not mention HTML, CSS or class names in it.\n
## Rules\n\n{}
## Tokens\n
Use these and nothing else. The class is an example: a colour works with `bg-`, `text-` and `border-`.\n{}",
        (if exists { format!("The contract is in `{path}`.") } else { format!("A draft of the contract is in `{path}`.") })
            + &helper.as_ref().map(|(file, _)| format!(" `{file}` is new too, with the `cn` that components use.")).unwrap_or_default(),
        CATEGORIES.join(", "), STATES.join(", "), PROPERTIES.join(", "), ROLES.join(", "),
        guide::rules(&tokens, 4), permitted(&tokens),
    );
    let mut new: New = helper.into_iter().collect();
    let has_helper = !new.is_empty();
    if !exists {
        new.insert(path, draft(name));
    }
    if has_helper { project.write(&new)? } else { project::write_all(&project.root, &new)? }
    println!("{}", crate::commands(&brief));
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use trueline_export::defaults;
    use trueline_tokens::resolver::Resolver;

    #[test]
    fn the_draft_is_valid() {
        let contract = Contract::parse(&draft("pricing-card")).unwrap_or_else(|p| panic!("{p:#?}"));
        let doc = defaults::file("tokens.resolver.json");
        let r = Resolver::new(&doc, |f| Ok(defaults::file(f))).ok().unwrap();
        let problems = contract.validate(&r.resolve(&r.inputs()[0]).ok().unwrap());
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn finds_components_that_look_alike() {
        let known: BTreeMap<String, Contract> = add::names().into_iter().filter_map(|n| Some((n.to_string(), add::contract(n)?))).collect();
        let names = |name: &str| closest(name, "", &known).iter().map(|c| c.name.clone()).collect::<Vec<_>>();
        assert_eq!(names("confirm-dialog").iter().filter(|n| n.contains("dialog")).count(), 2);
        assert!(names("zebra").is_empty());
    }
}
