//! The tokens a new project starts with.

use serde_json::Value;

const FILES: [(&str, &str); 7] = [
    ("tokens.resolver.json", include_str!("../../../templates/tokens.resolver.json")),
    ("tokens/primitive.json", include_str!("../../../templates/tokens/primitive.json")),
    ("tokens/semantic.json", include_str!("../../../templates/tokens/semantic.json")),
    ("tokens/modes/dark.json", include_str!("../../../templates/tokens/modes/dark.json")),
    ("tokens/modes/more-contrast.json", include_str!("../../../templates/tokens/modes/more-contrast.json")),
    ("tokens/modes/compact.json", include_str!("../../../templates/tokens/modes/compact.json")),
    ("tokens/modes/reduced-motion.json", include_str!("../../../templates/tokens/modes/reduced-motion.json")),
];

/// One of the default files, by its path inside `design/`.
pub fn file(name: &str) -> Value {
    let text = FILES.iter().find(|(n, _)| *n == name).map(|(_, t)| *t).expect("a bundled file");
    serde_json::from_str(text).expect("bundled tokens are valid JSON")
}

pub fn files() -> impl Iterator<Item = (&'static str, &'static str)> {
    FILES.into_iter()
}
