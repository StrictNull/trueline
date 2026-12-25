use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize, Serializer};
use trueline_tokens::contrast::Option_;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Block,
    Warn,
}

/// Every rule, for a list and to catch a typing mistake in `--rule`.
pub const RULES: [&str; 37] = [
    "body-size", "contract-invalid", "contract-missing", "contract-props", "contract-states", "contract-tokens", "contrast-text", "contrast-ui",
    "control-name", "dynamic-class", "exception-reason", "field-label", "focus-removed", "font-count", "font-missing", "generated-edited", "generated-stale",
    "image-alt", "palette-class", "physical-direction", "private-token", "raw-color", "raw-size", "reduced-motion", "reflow", "small-text", "static-click",
    "tab-order", "target-size", "text-size", "thin-text", "token-invalid", "token-override", "token-syntax", "unknown-token", "voice-case", "voice-word",
];

/// Rules that need a real browser: `check --render`. Some of the others run there as well.
pub const RENDERED: [&str; 21] = [
    "axe", "contract-keys", "contract-role", "disabled-state", "focus-inside", "focus-return", "focus-start", "focus-trap",
    "focus-visible", "forced-colors", "heading-order", "invalid-state", "line-length", "loading-state", "main-action", "page-behind", "read-only-state", "render-error",
    "right-to-left", "text-spacing", "zoom",
];

/// Who can make the correction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    /// The result looks and works the same, so Trueline can apply it.
    Trueline,
    /// Needs an understanding of the code, not of the brand.
    Agent,
    /// Changes how the product looks or what it means.
    Person,
}

#[derive(Debug, Clone, Serialize)]
pub struct Fix {
    pub by: By,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replace: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<Option_>,
}

impl Fix {
    pub fn replace(by: By, with: impl Into<String>) -> Option<Self> {
        Some(Self { by, replace: Some(with.into()), options: Vec::new() })
    }

    pub fn by(by: By) -> Option<Self> {
        Some(Self { by, replace: None, options: Vec::new() })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    New,
    /// Recorded when the project adopted Trueline.
    Existing,
}

/// What was measured, for a finding about contrast.
#[derive(Debug, Clone)]
pub struct Contrast {
    pub ratio: f64,
    /// For two colours of the theme: the text and the mode. A text that fails on several backgrounds is one thing to repair, so
    /// people see the worst of them.
    pub group: Option<String>,
    /// The name of the pair in the baseline, where that is not the text that was found.
    pub name: Option<String>,
}

impl Contrast {
    pub fn of(ratio: f64) -> Option<Self> {
        Some(Self { ratio, group: None, name: None })
    }
}

#[derive(Debug, Clone)]
pub struct Finding {
    pub rule: &'static str,
    pub level: Level,
    pub status: Status,
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub found: String,
    pub message: String,
    pub wcag: Option<&'static str>,
    pub fix: Option<Fix>,
    pub contrast: Option<Contrast>,
}

impl Serialize for Finding {
    /// The baseline only holds what blocks. Nobody knows whether a warning was there before, so it has no status.
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let status = (self.level == Level::Block).then_some(self.status);
        let some = [status.is_some(), self.wcag.is_some(), self.fix.is_some()];
        let mut out = to.serialize_struct("Finding", 7 + some.iter().filter(|s| **s).count())?;
        out.serialize_field("rule", self.rule)?;
        out.serialize_field("level", &self.level)?;
        match status {
            Some(status) => out.serialize_field("status", &status)?,
            None => out.skip_field("status")?,
        }
        out.serialize_field("file", &self.file)?;
        out.serialize_field("line", &self.line)?;
        out.serialize_field("column", &self.column)?;
        out.serialize_field("found", &self.found)?;
        out.serialize_field("message", &self.message)?;
        match self.wcag {
            Some(wcag) => out.serialize_field("wcag", wcag)?,
            None => out.skip_field("wcag")?,
        }
        match &self.fix {
            Some(fix) => out.serialize_field("fix", fix)?,
            None => out.skip_field("fix")?,
        }
        out.end()
    }
}

impl Finding {
    pub fn blocks(&self) -> bool {
        self.level == Level::Block && self.status == Status::New
    }
}
