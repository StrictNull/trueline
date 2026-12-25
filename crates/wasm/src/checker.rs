//! Checks pasted code and contracts. Parsing TypeScript takes a lot of code, so this is a file of its own.

use crate::{Answer, text};
use serde_json::{Value, json};
use trueline_contracts::{Contract, Problem, line};
use trueline_export::defaults;
use trueline_tokens::resolver::{Input, Resolver};

pub fn command(name: &str, input: &Value) -> Option<Answer> {
    Some(match name {
        "check" => check(input),
        "contract" => contract(input),
        _ => return None,
    })
}

fn check(input: &Value) -> Answer {
    let found = trueline_check::snippet::check(text(input, "file")?, text(input, "source")?, text(input, "css")?)?;
    Ok(json!(found))
}

/// The contract as JSON, or what is wrong with it. Token names are checked against the default tokens,
/// because every recipe has the same names.
fn contract(input: &Value) -> Answer {
    let yaml = text(input, "yaml")?;
    let doc = defaults::file("tokens.resolver.json");
    let tokens = Resolver::new(&doc, |f| Ok(defaults::file(f))).and_then(|r| r.resolve(&Input::new()).map_err(|p| vec![p]));
    let checked = Contract::parse(yaml).and_then(|c| {
        let problems = c.validate(&tokens?);
        if problems.is_empty() { Ok(c) } else { Err(problems) }
    });
    let show = |p: Problem| json!({ "line": line(yaml, &p.path), "path": p.path, "message": p.message });
    Ok(match checked {
        Ok(c) => json!({ "contract": c }),
        Err(problems) => json!({ "problems": problems.into_iter().map(show).collect::<Vec<_>>() }),
    })
}
