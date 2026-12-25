//! Every contract that ships with Trueline, against the tokens a new project starts with.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use trueline_contracts::{Contract, line, modes};
use trueline_tokens::resolver::Resolver;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn token_file(name: &str) -> Result<Value, String> {
    let text = fs::read_to_string(root().join("templates").join(name)).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

#[test]
fn every_contract_is_valid_and_readable() {
    let doc = token_file("tokens.resolver.json").unwrap();
    let resolver = Resolver::new(&doc, token_file).ok().unwrap();
    let modes = modes(&resolver).unwrap();
    let mut wrong = Vec::new();
    for file in fs::read_dir(root().join("contracts")).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "yaml")) {
        let yaml = fs::read_to_string(&file).unwrap();
        let name = file.file_stem().unwrap().to_string_lossy().to_string();
        let mut report = |path: &str, message: &str| wrong.push(format!("contracts/{name}.yaml:{}  {path}: {message}", line(&yaml, path)));
        let contract = match Contract::parse(&yaml) {
            Ok(c) => c,
            Err(problems) => {
                problems.iter().for_each(|p| report(&p.path, &p.message));
                continue;
            }
        };
        if contract.name != name {
            report("name", &format!("`{}` is not the name of the file.", contract.name));
        }
        contract.validate(&modes[0].tokens).iter().for_each(|p| report(&p.path, &p.message));
        for m in modes.iter().flat_map(|m| contract.measure(m)).filter(|m| !m.passes()) {
            let p = &m.pair;
            report(&format!("accessibility.contrast.{}", p.entry), &format!(
                "{} on {} is {:.2}:1 in {} and needs {}:1 ({} {:?})", p.foreground, p.background, m.ratio, m.mode, p.min, p.state, p.props,
            ));
        }
    }
    wrong.sort();
    assert!(wrong.is_empty(), "{} problems\n{}", wrong.len(), wrong.join("\n"));
}
