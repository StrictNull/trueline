//! Design tokens: colours, the Design Tokens 2025.10 format, modes and contrast.
//!
//! Nothing here touches the file system, so the same code can run as WASM.

pub mod cascade;
pub mod color;
pub mod contrast;
pub mod css;
pub mod dtcg;
pub mod names;
pub mod resolver;
pub mod shadcn;

pub use color::Color;

/// Key used for Trueline data inside `$extensions`.
pub const EXTENSION: &str = "dev.strictnull.trueline";
