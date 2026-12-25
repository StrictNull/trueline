//! Prints the default stylesheet or class helper: `cargo run -p trueline-export --example show -- css`
use trueline_export::{defaults, tailwind::Tailwind};
use trueline_tokens::resolver::Resolver;

fn main() {
    let doc = defaults::file("tokens.resolver.json");
    let resolver = Resolver::new(&doc, |f| Ok(defaults::file(f))).expect("bundled tokens are valid");
    let t = Tailwind::new(&resolver).expect("bundled modes agree");
    print!("{}", if std::env::args().nth(1).as_deref() == Some("ts") { t.helper() } else { t.stylesheet() });
}
