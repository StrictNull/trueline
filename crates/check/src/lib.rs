//! Checks React and Tailwind projects against design tokens and WCAG 2.2.

pub mod baseline;
pub mod class;
pub mod component;
#[cfg(feature = "fs")]
pub mod config;
mod deep;
#[cfg(feature = "fs")]
mod design;
#[cfg(feature = "fs")]
pub mod disk;
#[cfg(feature = "fs")]
mod elsewhere;
pub mod finding;
#[cfg(feature = "fs")]
pub mod fix;
#[cfg(feature = "fs")]
pub mod imports;
pub mod names;
#[cfg(feature = "fs")]
mod names3;
#[cfg(feature = "fs")]
pub mod project;
pub mod rules;
#[cfg(feature = "fs")]
mod sheets;
pub mod source;
pub mod snippet;
#[cfg(feature = "fs")]
mod voice;

#[cfg(feature = "fs")]
pub use design::Faint;
