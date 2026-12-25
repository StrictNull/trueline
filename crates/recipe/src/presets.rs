//! Six starting points. Each is a whole character, not one design in six colours.

use crate::{Border, Contrast, Density, Lines, MainAction, Motion, Neutral, Paint, Recipe, Shadow, Surfaces, Type};

pub struct Preset {
    /// For commands and links, such as `gazette`.
    pub name: &'static str,
    pub title: &'static str,
    /// Who it suits.
    pub description: &'static str,
    pub recipe: Recipe,
}

fn paint(css: &str) -> Paint {
    Paint::parse(css).expect("presets use valid colours")
}

fn fonts(text: &str, heading: Option<&str>, code: Option<&str>) -> Type {
    let own = |s: &str| Some(s.to_string());
    Type { text: own(text), heading: heading.and_then(own), code: code.and_then(own), ..Default::default() }
}

pub fn presets() -> [Preset; 6] {
    [
        Preset {
            name: "ledger",
            title: "Ledger",
            description: "For tools people use all day: small steps, tight tables and no decoration.",
            recipe: Recipe {
                brand: paint("#0f766e"),
                neutral: Neutral { hue: Some(230.0), strength: 0.35 },
                main_action: MainAction::Ink,
                surfaces: Surfaces::Layered,
                radius: 6.0,
                density: Density::Compact,
                typography: Type { base: 14.0, ratio: 1.2, ..fonts("Inter", None, None) },
                shadow: Shadow::Crisp,
                ..Default::default()
            },
        },
        Preset {
            name: "gazette",
            title: "Gazette",
            description: "For magazines, newsletters and anything meant to be read: serif headings, warm paper and plenty of room.",
            recipe: Recipe {
                brand: paint("#9f2b1f"),
                neutral: Neutral { hue: Some(85.0), strength: 0.8 },
                main_action: MainAction::Ink,
                surfaces: Surfaces::Layered,
                radius: 0.0,
                density: Density::Spacious,
                typography: Type { base: 18.0, ratio: 1.333, weight: 500, ..fonts("Source Sans 3", Some("Newsreader"), None) },
                border: Border { width: 1.0, lines: Lines::Strong },
                shadow: Shadow::None,
                motion: Motion::Calm,
                ..Default::default()
            },
        },
        Preset {
            name: "poster",
            title: "Poster",
            description: "For small brands that want to be remembered: thick black lines, hard shadows and one loud colour.",
            recipe: Recipe {
                brand: paint("#ffd400"),
                accent: Some(paint("#ff5c8a")),
                radius: 4.0,
                typography: Type { ratio: 1.333, weight: 800, ..fonts("Space Grotesk", Some("Bricolage Grotesque"), Some("Space Mono")) },
                border: Border { width: 2.0, lines: Lines::Ink },
                shadow: Shadow::Hard,
                ..Default::default()
            },
        },
        Preset {
            name: "pebble",
            title: "Pebble",
            description: "For apps people open on the sofa: round shapes, soft colour and a little bounce.",
            recipe: Recipe {
                brand: paint("#7c4dff"),
                accent: Some(paint("#ff8a5b")),
                neutral: Neutral { hue: None, strength: 0.5 },
                surfaces: Surfaces::Tinted,
                radius: 24.0,
                pill: true,
                density: Density::Spacious,
                typography: Type { weight: 700, ..fonts("Nunito", None, None) },
                border: Border { width: 1.0, lines: Lines::Faint },
                motion: Motion::Springy,
                ..Default::default()
            },
        },
        Preset {
            name: "console",
            title: "Console",
            description: "For developer tools: monospaced headings, cool greys and a signal green. Made for dark mode first.",
            recipe: Recipe {
                brand: paint("#3ddc84"),
                neutral: Neutral { hue: Some(260.0), strength: 0.6 },
                radius: 8.0,
                density: Density::Compact,
                typography: Type { base: 15.0, ratio: 1.2, weight: 500, ..fonts("Geist", Some("Geist Mono"), Some("Geist Mono")) },
                shadow: Shadow::None,
                ..Default::default()
            },
        },
        Preset {
            name: "civic",
            title: "Civic",
            description: "For public services, health and banks: large text, strong contrast and nothing that moves.",
            recipe: Recipe {
                brand: paint("#0b4f9e"),
                neutral: Neutral { hue: Some(250.0), strength: 0.2 },
                surfaces: Surfaces::Layered,
                radius: 10.0,
                density: Density::Spacious,
                typography: Type { base: 18.0, ratio: 1.2, weight: 700, ..fonts("Atkinson Hyperlegible Next", None, None) },
                border: Border { width: 1.5, lines: Lines::Strong },
                shadow: Shadow::None,
                motion: Motion::None,
                contrast: Contrast::High,
                ..Default::default()
            },
        },
    ]
}
