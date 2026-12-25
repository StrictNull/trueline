//! Writes tokens for one platform: `cargo run -p trueline-native --example platform -- swiftui <folder> [tokens.resolver.json]`.
//! Without a resolver file it takes the default tokens.

use std::path::Path;
use trueline_export::defaults;
use trueline_tokens::resolver::Resolver;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, name, folder, own @ ..] = args.as_slice() else { panic!("give a format and a folder") };
    let format = trueline_native::FORMATS.iter().find(|f| f.name == name).expect("a format in FORMATS");
    let read = |path: &Path| serde_json::from_str(&std::fs::read_to_string(path).expect("a readable file")).expect("valid JSON");
    let own = own.first().map(Path::new);
    let doc = own.map_or_else(|| defaults::file("tokens.resolver.json"), read);
    let find = |f: &str| own.map_or_else(|| defaults::file(f), |o| read(&o.with_file_name(f)));
    let resolver = Resolver::new(&doc, |f| Ok(find(f))).unwrap_or_else(|p| panic!("{p:#?}"));
    for file in (format.run)(&resolver).unwrap_or_else(|p| panic!("{p:#?}")) {
        let path = Path::new(folder).join(file.path);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder can be created");
        std::fs::write(&path, file.text).expect("file can be written");
        println!("{}", path.display());
    }
}
