//! Tokens for other platforms. Only needed when someone opens an export, so this is a file of its own.

use crate::design::{explain, recipe, resolver};
use crate::{Answer, text};
use serde_json::{Value, json};
use trueline_export::{Format, GENERATED, GENERATED_MARK};

pub fn command(name: &str, input: &Value) -> Option<Answer> {
    Some(match name {
        "export" => export(input),
        "formats" => Ok(formats().map(|f| json!({ "name": f.name, "title": f.title, "language": f.language })).collect()),
        _ => return None,
    })
}

fn formats() -> impl Iterator<Item = &'static Format> {
    trueline_export::FORMATS.iter().chain(trueline_native::FORMATS)
}

fn export(input: &Value) -> Answer {
    let name = text(input, "format")?;
    let format = formats().find(|f| f.name == name).ok_or_else(|| {
        let names: Vec<&str> = formats().map(|f| f.name).collect();
        format!("there is no format `{name}`. Use one of {}", names.join(", "))
    })?;
    let files = recipe(input)?.files();
    let out = (format.run)(&resolver(&files)?).map_err(explain)?;
    // Whoever has these files has no tokens in the project to change.
    let text = |text: &str| text.replace(GENERATED, &format!("{GENERATED_MARK} {HOW}"));
    Ok(out.into_iter().map(|f| json!({ "path": f.path, "text": text(&f.text) })).collect())
}

const HOW: &str = "Change the design in the editor and download this file again instead of editing it.";
