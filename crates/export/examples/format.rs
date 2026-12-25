//! Rewrites token files in Trueline's own layout: `cargo run -p trueline-export --example format -- a.json b.json`
fn main() {
    for file in std::env::args().skip(1) {
        let text = std::fs::read_to_string(&file).expect("a readable file");
        let doc = serde_json::from_str(&text).expect("valid JSON");
        std::fs::write(&file, trueline_tokens::dtcg::format(&doc)).expect("a writable file");
    }
}
