//! Which tokens fill the roles of Material 3, for Compose and Flutter.
//! The first token that exists is used. Without any of them the role keeps Material's own value.

use crate::model::Group;

pub const COLORS: [(&str, &[&str]); 35] = [
    ("primary", &["color.action.primary.bg"]),
    ("onPrimary", &["color.action.primary.fg"]),
    ("primaryContainer", &["color.surface.selected", "color.action.secondary.bg"]),
    ("onPrimaryContainer", &["color.text.on-selected", "color.action.secondary.fg"]),
    ("inversePrimary", &["color.text.on-inverse", "color.surface.page"]),
    ("secondary", &["color.text.muted", "color.text.default"]),
    ("onSecondary", &["color.surface.page"]),
    ("secondaryContainer", &["color.surface.selected", "color.action.secondary.bg"]),
    ("onSecondaryContainer", &["color.text.on-selected", "color.action.secondary.fg"]),
    ("tertiary", &["color.status.info.solid", "color.action.primary.bg"]),
    ("onTertiary", &["color.status.info.on-solid", "color.action.primary.fg"]),
    ("tertiaryContainer", &["color.status.info.bg", "color.action.secondary.bg"]),
    ("onTertiaryContainer", &["color.status.info.fg", "color.action.secondary.fg"]),
    ("error", &["color.action.danger.bg", "color.status.danger.solid"]),
    ("onError", &["color.action.danger.fg", "color.status.danger.on-solid"]),
    ("errorContainer", &["color.status.danger.bg", "color.action.danger.bg"]),
    ("onErrorContainer", &["color.status.danger.fg", "color.action.danger.fg"]),
    ("background", &["color.surface.page"]),
    ("onBackground", &["color.text.default"]),
    ("surface", &["color.surface.page"]),
    ("onSurface", &["color.text.default"]),
    ("surfaceVariant", &["color.surface.sunken", "color.surface.page"]),
    ("onSurfaceVariant", &["color.text.muted", "color.text.default"]),
    ("surfaceTint", &["color.surface.raised", "color.surface.page"]),
    ("inverseSurface", &["color.surface.inverse", "color.text.default"]),
    ("inverseOnSurface", &["color.text.on-inverse", "color.surface.page"]),
    ("outline", &["color.border.control", "color.border.default"]),
    ("outlineVariant", &["color.border.default"]),
    ("surfaceBright", &["color.surface.raised", "color.surface.page"]),
    ("surfaceDim", &["color.surface.sunken", "color.surface.page"]),
    ("surfaceContainerLowest", &["color.surface.page"]),
    ("surfaceContainerLow", &["color.surface.raised", "color.surface.page"]),
    ("surfaceContainer", &["color.surface.overlay", "color.surface.page"]),
    ("surfaceContainerHigh", &["color.surface.overlay", "color.surface.page"]),
    ("surfaceContainerHighest", &["color.surface.sunken", "color.surface.page"]),
];

pub const TEXT: [(&str, &[&str]); 15] = [
    ("displayLarge", &["type.display.lg", "type.display.md"]),
    ("displayMedium", &["type.display.md", "type.display.lg"]),
    ("displaySmall", &["type.display.sm", "type.title.lg"]),
    ("headlineLarge", &["type.title.lg", "type.title.md"]),
    ("headlineMedium", &["type.title.md", "type.title.lg"]),
    ("headlineSmall", &["type.title.md", "type.heading.md"]),
    ("titleLarge", &["type.heading.md", "type.title.md"]),
    ("titleMedium", &["type.heading.sm", "type.heading.md"]),
    ("titleSmall", &["type.label.md", "type.heading.sm"]),
    ("bodyLarge", &["type.body.md"]),
    ("bodyMedium", &["type.body.sm", "type.body.md"]),
    ("bodySmall", &["type.caption.md", "type.body.sm"]),
    ("labelLarge", &["type.label.md"]),
    ("labelMedium", &["type.label.sm", "type.label.md"]),
    ("labelSmall", &["type.caption.md", "type.label.sm"]),
];

/// The roles with the way to their token in code, such as `color.action.primary.bg`.
pub fn roles<'r>(table: &'r [(&'r str, &'r [&'r str])], tokens: &'r Group) -> impl Iterator<Item = (&'r str, String)> {
    table.iter().filter_map(|(role, paths)| Some((*role, paths.iter().find_map(|p| tokens.code(p))?)))
}
