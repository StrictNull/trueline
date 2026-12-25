//! Puts every component, example and contract inside the program, so `trueline add` works offline.

use std::fmt::Write;
use std::path::Path;
use std::{env, fs};

fn main() {
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..").canonicalize().unwrap();
    let mut out = "pub static FILES: &[(&str, &str)] = &[\n".to_string();
    for (key, folder, end) in [
        ("components", "adapters/react-tailwind/components", "tsx"),
        ("examples", "adapters/react-tailwind/examples", "tsx"),
        ("contracts", "contracts", "yaml"),
    ] {
        let folder = root.join(folder);
        println!("cargo::rerun-if-changed={}", folder.display());
        let mut files: Vec<_> = fs::read_dir(&folder).unwrap().map(|e| e.unwrap().path()).collect();
        files.retain(|f| f.extension().is_some_and(|e| e == end));
        files.sort();
        for file in files {
            let name = file.file_name().unwrap().to_string_lossy();
            writeln!(out, "    ({:?}, include_str!({:?})),", format!("{key}/{name}"), file.display().to_string()).unwrap();
        }
    }
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("files.rs"), out + "];\n").unwrap();
}
