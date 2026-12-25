//! Component contracts: what a component is, without mentioning a framework.
//!
//! Turning a contract into JSON gives the same shape as the YAML file. The docs and the rendered
//! checks read that JSON.

mod contrast;
mod parse;
mod terms;
mod validate;
pub mod words;

pub use contrast::{Measured, Mode, Pair, modes};
pub use parse::{document, line};
pub use trueline_tokens::dtcg::Problem;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value};

/// Keeps the order of the file.
pub type Named<T> = IndexMap<String, T>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    /// Version of the format.
    pub contract: u32,
    pub name: String,
    pub summary: String,
    pub category: String,
    pub parts: Named<Part>,
    #[serde(default)]
    pub props: Named<Prop>,
    pub states: Vec<String>,
    /// Per part, then per property.
    pub tokens: Named<Named<Paths>>,
    pub accessibility: Accessibility,
    pub guidance: Guidance,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Part {
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown_when: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// An option: a fixed set of values, or a type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prop {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<String>>,
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Token paths of one property. May contain `{prop}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Paths {
    Always(String),
    PerState(Named<String>),
}

impl Paths {
    pub fn all(&self) -> Vec<&str> {
        match self {
            Self::Always(p) => vec![p],
            Self::PerState(m) => m.values().map(String::as_str).collect(),
        }
    }

    /// A state that is not listed looks like `rest`.
    pub fn in_state(&self, state: &str) -> Option<&str> {
        match self {
            Self::Always(p) => Some(p),
            Self::PerState(m) => m.get(state).or_else(|| m.get("rest")).map(String::as_str),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Accessibility {
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<Name>,
    /// Key, what it does.
    #[serde(default, skip_serializing_if = "Named::is_empty")]
    pub keys: Named<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<Focus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contrast: Vec<Contrast>,
    /// Anything only this component needs, such as `loading`.
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Name {
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Focus {
    pub visible: bool,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

/// Token paths of the smallest allowed size, with a mouse and with a finger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub min: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub touch: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contrast {
    /// A part, a property such as `focus-ring`, or a property of one part such as `root.border`.
    pub part: String,
    /// A part or a token path.
    pub on: String,
    #[serde(serialize_with = "whole")]
    pub min: f64,
    /// Only `rest` when left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub states: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Guidance {
    #[serde(rename = "do")]
    pub good: Vec<String>,
    pub avoid: Vec<String>,
}

/// `3`, not `3.0`, as in the file.
fn whole<S: Serializer>(n: &f64, s: S) -> Result<S::Ok, S::Error> {
    if n.fract() == 0.0 { s.serialize_i64(*n as i64) } else { s.serialize_f64(*n) }
}
