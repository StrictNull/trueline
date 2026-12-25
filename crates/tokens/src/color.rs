//! Colour parsing and conversion. All 14 colour spaces of the 2025.10 colour module are supported.
//! Matrices come from CSS Color Module Level 4.

use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Space {
    Srgb,
    SrgbLinear,
    Hsl,
    Hwb,
    Lab,
    Lch,
    Oklab,
    Oklch,
    DisplayP3,
    A98,
    ProPhoto,
    Rec2020,
    XyzD65,
    XyzD50,
}

impl Space {
    const NAMES: [(Space, &'static str); 14] = [
        (Space::Srgb, "srgb"),
        (Space::SrgbLinear, "srgb-linear"),
        (Space::Hsl, "hsl"),
        (Space::Hwb, "hwb"),
        (Space::Lab, "lab"),
        (Space::Lch, "lch"),
        (Space::Oklab, "oklab"),
        (Space::Oklch, "oklch"),
        (Space::DisplayP3, "display-p3"),
        (Space::A98, "a98-rgb"),
        (Space::ProPhoto, "prophoto-rgb"),
        (Space::Rec2020, "rec2020"),
        (Space::XyzD65, "xyz-d65"),
        (Space::XyzD50, "xyz-d50"),
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        Self::NAMES.iter().find(|(_, n)| *n == name).map(|(s, _)| *s)
    }

    pub fn name(self) -> &'static str {
        Self::NAMES.iter().find(|(s, _)| *s == self).map_or("srgb", |(_, n)| n)
    }
}

/// A colour in the space it was written in. Nothing is lost by reading and writing it again.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub space: Space,
    pub components: [f64; 3],
    pub alpha: f64,
}

type Mat = [[f64; 3]; 3];

const XYZ_TO_SRGB: Mat = [
    [12831.0 / 3959.0, -329.0 / 214.0, -1974.0 / 3959.0],
    [-851781.0 / 878810.0, 1648619.0 / 878810.0, 36519.0 / 878810.0],
    [705.0 / 12673.0, -2585.0 / 12673.0, 705.0 / 667.0],
];
const P3_TO_XYZ: Mat = [
    [608311.0 / 1250200.0, 189793.0 / 714400.0, 198249.0 / 1000160.0],
    [35783.0 / 156275.0, 247089.0 / 357200.0, 198249.0 / 2500400.0],
    [0.0, 32229.0 / 714400.0, 5220557.0 / 5000800.0],
];
const A98_TO_XYZ: Mat = [
    [573536.0 / 994567.0, 263643.0 / 1420810.0, 187206.0 / 994567.0],
    [591459.0 / 1989134.0, 6239551.0 / 9945670.0, 374412.0 / 4972835.0],
    [53769.0 / 1989134.0, 351524.0 / 4972835.0, 4929758.0 / 4972835.0],
];
const REC2020_TO_XYZ: Mat = [
    [63426534.0 / 99577255.0, 20160776.0 / 139408157.0, 47086771.0 / 278816314.0],
    [26158966.0 / 99577255.0, 472592308.0 / 697040785.0, 8267143.0 / 139408157.0],
    [0.0, 19567812.0 / 697040785.0, 295819943.0 / 278816314.0],
];
const PROPHOTO_TO_XYZ50: Mat = [
    [0.797_766_644_900_642_3, 0.135_181_297_400_533_08, 0.031_347_734_128_392_2],
    [0.288_074_828_819_401_3, 0.711_835_234_241_873, 0.000_089_936_938_725_64],
    [0.0, 0.0, 0.825_104_602_510_460_2],
];
const D50_TO_D65: Mat = [
    [0.955_473_421_488_075, -0.023_098_454_948_764_71, 0.063_259_243_200_570_72],
    [-0.028_369_709_333_863_7, 1.009_995_398_081_304_1, 0.021_041_441_191_917_323],
    [0.012_314_014_864_481_998, -0.020_507_649_298_898_964, 1.330_365_926_242_124],
];

fn mul(m: &Mat, v: [f64; 3]) -> [f64; 3] {
    m.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2])
}

fn srgb_decode(c: f64) -> f64 {
    let a = c.abs();
    if a <= 0.04045 { c / 12.92 } else { ((a + 0.055) / 1.055).powf(2.4).copysign(c) }
}

fn srgb_encode(c: f64) -> f64 {
    let a = c.abs();
    if a <= 0.003_130_8 { c * 12.92 } else { (1.055 * a.powf(1.0 / 2.4) - 0.055).copysign(c) }
}

fn rec2020_decode(c: f64) -> f64 {
    const A: f64 = 1.099_296_826_809_44;
    const B: f64 = 0.018_053_968_510_807;
    let a = c.abs();
    if a < B * 4.5 { c / 4.5 } else { ((a + A - 1.0) / A).powf(1.0 / 0.45).copysign(c) }
}

fn prophoto_decode(c: f64) -> f64 {
    let a = c.abs();
    if a <= 16.0 / 512.0 { c / 16.0 } else { a.powf(1.8).copysign(c) }
}

fn oklab_to_linear(l: f64, a: f64, b: f64) -> [f64; 3] {
    let l_ = (l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m_ = (l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s_ = (l - 0.089_484_177_5 * a - 1.291_485_548 * b).powi(3);
    [
        4.076_741_662_1 * l_ - 3.307_711_591_3 * m_ + 0.230_969_929_2 * s_,
        -1.268_438_004_6 * l_ + 2.609_757_401_1 * m_ - 0.341_319_396_5 * s_,
        -0.004_196_086_3 * l_ - 0.703_418_614_7 * m_ + 1.707_614_701 * s_,
    ]
}

fn linear_to_oklab(c: [f64; 3]) -> [f64; 3] {
    let l = (0.412_221_470_8 * c[0] + 0.536_332_536_3 * c[1] + 0.051_445_994_5 * c[2]).cbrt();
    let m = (0.211_903_498_2 * c[0] + 0.680_699_545_1 * c[1] + 0.107_396_956_6 * c[2]).cbrt();
    let s = (0.088_302_461_9 * c[0] + 0.281_718_837_6 * c[1] + 0.629_978_700_5 * c[2]).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s,
    ]
}

fn lab_to_linear(l: f64, a: f64, b: f64) -> [f64; 3] {
    const K: f64 = 24389.0 / 27.0;
    const E: f64 = 216.0 / 24389.0;
    let fy = (l + 16.0) / 116.0;
    let fx = a / 500.0 + fy;
    let fz = fy - b / 200.0;
    let cube = |f: f64| if f.powi(3) > E { f.powi(3) } else { (116.0 * f - 16.0) / K };
    let y = if l > K * E { fy.powi(3) } else { l / K };
    let xyz50 = [cube(fx) * 0.345_7 / 0.358_5, y, cube(fz) * (1.0 - 0.345_7 - 0.358_5) / 0.358_5];
    mul(&XYZ_TO_SRGB, mul(&D50_TO_D65, xyz50))
}

fn polar(c: f64, h: f64) -> (f64, f64) {
    (c * h.to_radians().cos(), c * h.to_radians().sin())
}

fn hsl_to_srgb(h: f64, s: f64, l: f64) -> [f64; 3] {
    let (s, l) = (s / 100.0, l / 100.0);
    let a = s * l.min(1.0 - l);
    [0.0, 8.0, 4.0].map(|n| {
        let k = (n + h.rem_euclid(360.0) / 30.0) % 12.0;
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    })
}

impl Color {
    pub fn new(space: Space, components: [f64; 3]) -> Self {
        Self { space, components, alpha: 1.0 }
    }

    pub const WHITE: Color = Color { space: Space::Srgb, components: [1.0; 3], alpha: 1.0 };
    pub const BLACK: Color = Color { space: Space::Srgb, components: [0.0; 3], alpha: 1.0 };

    /// Linear-light sRGB. Colours outside the sRGB gamut are clipped, as screens would do.
    pub fn linear(&self) -> [f64; 3] {
        self.unclipped().map(|v| v.clamp(0.0, 1.0))
    }

    /// Whether a screen with only sRGB shows this colour as it is.
    pub fn in_srgb(&self) -> bool {
        self.unclipped().iter().all(|v| (-1e-3..=1.0 + 1e-3).contains(v))
    }

    fn unclipped(&self) -> [f64; 3] {
        let [a, b, c] = self.components;
        match self.space {
            Space::Srgb => self.components.map(srgb_decode),
            Space::SrgbLinear => self.components,
            Space::Hsl => hsl_to_srgb(a, b, c).map(srgb_decode),
            Space::Hwb => {
                let (w, k) = (b / 100.0, c / 100.0);
                if w + k >= 1.0 {
                    [srgb_decode(w / (w + k)); 3]
                } else {
                    hsl_to_srgb(a, 100.0, 50.0).map(|v| srgb_decode(v * (1.0 - w - k) + w))
                }
            }
            Space::Lab => lab_to_linear(a, b, c),
            Space::Lch => {
                let (x, y) = polar(b, c);
                lab_to_linear(a, x, y)
            }
            Space::Oklab => oklab_to_linear(a, b, c),
            Space::Oklch => {
                let (x, y) = polar(b, c);
                oklab_to_linear(a, x, y)
            }
            Space::DisplayP3 => {
                mul(&XYZ_TO_SRGB, mul(&P3_TO_XYZ, self.components.map(srgb_decode)))
            }
            Space::A98 => {
                let l = self.components.map(|v| v.abs().powf(563.0 / 256.0).copysign(v));
                mul(&XYZ_TO_SRGB, mul(&A98_TO_XYZ, l))
            }
            Space::Rec2020 => {
                mul(&XYZ_TO_SRGB, mul(&REC2020_TO_XYZ, self.components.map(rec2020_decode)))
            }
            Space::ProPhoto => {
                let xyz50 = mul(&PROPHOTO_TO_XYZ50, self.components.map(prophoto_decode));
                mul(&XYZ_TO_SRGB, mul(&D50_TO_D65, xyz50))
            }
            Space::XyzD65 => mul(&XYZ_TO_SRGB, self.components),
            Space::XyzD50 => mul(&XYZ_TO_SRGB, mul(&D50_TO_D65, self.components)),
        }
    }

    /// Lightness, chroma and hue, used when a colour has to be adjusted.
    pub fn oklch(&self) -> [f64; 3] {
        if self.space == Space::Oklch {
            return self.components;
        }
        let [l, a, b] = linear_to_oklab(self.linear());
        [l, a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0)]
    }

    /// Red, green and blue from 0 to 1, as a screen gets them.
    pub fn srgb(&self) -> [f64; 3] {
        self.linear().map(srgb_encode)
    }

    pub fn hex(&self) -> String {
        let c = self.srgb().map(|v| (v * 255.0).round() as u8);
        if self.alpha < 1.0 {
            let a = (self.alpha * 255.0).round() as u8;
            format!("#{:02x}{:02x}{:02x}{a:02x}", c[0], c[1], c[2])
        } else {
            format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
        }
    }

    /// This colour painted over an opaque one. Browsers blend in gamma-encoded sRGB.
    pub fn over(&self, below: &Color) -> Color {
        if self.alpha >= 1.0 {
            return *self;
        }
        let (top, under) = (self.srgb(), below.srgb());
        let mix = |i: usize| top[i] * self.alpha + under[i] * (1.0 - self.alpha);
        Color::new(Space::Srgb, [mix(0), mix(1), mix(2)])
    }

    /// Reads a CSS colour. Also accepts the bare `222 84% 5%` form used by Tailwind 3 themes.
    pub fn parse_css(text: &str) -> Option<Color> {
        let t = text.trim();
        if let Some(h) = t.strip_prefix('#') {
            return parse_hex(h);
        }
        match t.to_ascii_lowercase().as_str() {
            "white" => return Some(Self::WHITE),
            "black" => return Some(Self::BLACK),
            "transparent" => return Some(Color { alpha: 0.0, ..Self::BLACK }),
            _ => {}
        }
        let Some((name, rest)) = t.split_once('(') else {
            return parse_bare_hsl(t);
        };
        let body = rest.strip_suffix(')')?;
        if body.contains('(') {
            return None;
        }
        let (main, slash) = match body.split_once('/') {
            Some((m, a)) => (m, Some(a)),
            None => (body, None),
        };
        let mut parts: Vec<&str> =
            main.split(|c: char| c == ',' || c.is_whitespace()).filter(|p| !p.is_empty()).collect();
        let name = name.trim().to_ascii_lowercase();
        let space = if name == "color" {
            if parts.is_empty() {
                return None;
            }
            match parts.remove(0) {
                "xyz" => Space::XyzD65,
                s => Space::from_name(s)?,
            }
        } else {
            match name.as_str() {
                "rgb" | "rgba" => Space::Srgb,
                "hsl" | "hsla" => Space::Hsl,
                "hwb" => Space::Hwb,
                "lab" => Space::Lab,
                "lch" => Space::Lch,
                "oklab" => Space::Oklab,
                "oklch" => Space::Oklch,
                _ => return None,
            }
        };
        let alpha = match (slash, parts.len()) {
            (Some(a), 3) => number(a.trim(), 1.0)?,
            (None, 4) => number(parts.pop()?, 1.0)?,
            (None, 3) => 1.0,
            _ => return None,
        };
        // What 100% means for each component, and what a plain number is divided by.
        let (full, divide) = match (space, name.as_str()) {
            (Space::Srgb, "rgb" | "rgba") => ([255.0; 3], 255.0),
            (Space::Hsl | Space::Hwb, _) => ([360.0, 100.0, 100.0], 1.0),
            (Space::Lab, _) => ([100.0, 125.0, 125.0], 1.0),
            (Space::Lch, _) => ([100.0, 150.0, 360.0], 1.0),
            (Space::Oklab, _) => ([1.0, 0.4, 0.4], 1.0),
            (Space::Oklch, _) => ([1.0, 0.4, 360.0], 1.0),
            _ => ([1.0; 3], 1.0),
        };
        let mut c = [0.0; 3];
        for i in 0..3 {
            c[i] = number(parts[i], full[i])? / divide;
        }
        Some(Color { space, components: c, alpha: alpha.clamp(0.0, 1.0) })
    }

    /// CSS text that gives exactly this colour.
    pub fn css(&self) -> String {
        let n = |v: f64| {
            let v = (v * 1e5).round() / 1e5;
            if v == 0.0 { "0".to_string() } else { v.to_string() }
        };
        let [a, b, c] = self.components;
        let alpha = if self.alpha < 1.0 { format!(" / {}", n(self.alpha)) } else { String::new() };
        match self.space {
            Space::Srgb => {
                let bytes = self.components.map(|v| v * 255.0);
                if alpha.is_empty() && bytes.iter().all(|v| (v - v.round()).abs() < 0.002) {
                    return self.hex();
                }
                let [r, g, b] = bytes.map(|v| n((v * 100.0).round() / 100.0));
                format!("rgb({r} {g} {b}{alpha})")
            }
            Space::Hsl => format!("hsl({} {}% {}%{alpha})", n(a), n(b), n(c)),
            Space::Hwb => format!("hwb({} {}% {}%{alpha})", n(a), n(b), n(c)),
            Space::Lab | Space::Lch | Space::Oklab | Space::Oklch => {
                format!("{}({} {} {}{alpha})", self.space.name(), n(a), n(b), n(c))
            }
            _ => format!("color({} {} {} {}{alpha})", self.space.name(), n(a), n(b), n(c)),
        }
    }

    /// `222.2 84% 4.9%`, as themes for Tailwind 3 have it in a variable, for inside `hsl()`.
    pub fn hsl_numbers(&self) -> String {
        let text = self.hsl().css();
        text["hsl(".len()..text.len() - 1].to_string()
    }

    /// In the space `hsl`, with as few decimals as give the same colour on a screen.
    fn hsl(&self) -> Color {
        if self.space == Space::Hsl {
            return *self;
        }
        let [r, g, b] = self.srgb();
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let (l, range) = ((max + min) / 2.0, max - min);
        let h = match max {
            _ if range < 1e-6 => 0.0,
            _ if max == r => (g - b) / range,
            _ if max == g => (b - r) / range + 2.0,
            _ => (r - g) / range + 4.0,
        };
        let s = if range < 1e-6 { 0.0 } else { range / (1.0 - (2.0 * l - 1.0).abs()) };
        let exact = [(h * 60.0).rem_euclid(360.0), s * 100.0, l * 100.0];
        let round = |digits: i32| {
            let [h, s, l] = exact.map(|v| (v * 10f64.powi(digits)).round() / 10f64.powi(digits));
            Color { space: Space::Hsl, components: [h % 360.0, s, l], alpha: self.alpha }
        };
        (0..5).map(round).find(|c| c.hex() == self.hex()).unwrap_or_else(|| round(5))
    }

    /// The same lightness and hue, with a part of its colour.
    fn paler(&self, part: f64) -> Color {
        let [l, a, b] = linear_to_oklab(self.unclipped());
        Color::new(Space::Oklab, [l, a * part, b * part])
    }

    /// The largest part of its colour that fits in sRGB.
    fn fitting(&self) -> f64 {
        let (mut least, mut most) = (0.0, 1.0);
        for _ in 0..20 {
            let half = (least + most) / 2.0;
            if self.paler(half).in_srgb() { least = half } else { most = half }
        }
        least
    }

    /// In the space of a token, with as few decimals as give the same colour on a screen.
    fn written_in(&self, space: Space) -> Color {
        let round = |v: [f64; 3], digits: i32| v.map(|v| (v * 10f64.powi(digits)).round() / 10f64.powi(digits));
        match space {
            Space::Hsl => self.hsl(),
            Space::Oklch => {
                let [l, c, h] = self.oklch();
                let with = |digits| Color::new(space, [round([l, c, h], digits)[0], round([l, c, h], digits)[1], round([l, c, h], digits - 1)[2]]);
                (3..8).map(with).find(|c| c.hex() == self.hex()).unwrap_or_else(|| with(8))
            }
            _ => Color::new(Space::Srgb, round(self.srgb(), 5)),
        }
    }

    /// `hex` is for programs that know no other space. When somebody changes only that one, the colour stays as it was.
    fn agrees(&self, hex: &Value) -> Result<(), String> {
        let said = hex.as_str().and_then(|h| parse_hex(h.strip_prefix('#')?)).ok_or("`hex` needs six digits, such as `#2563eb`")?;
        let far = |own: Color| {
            let (a, b) = (linear_to_oklab(own.linear()), linear_to_oklab(said.linear()));
            (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
        };
        // There is one way to write a colour that a screen can show. From another one programs take some of its colour, or all that
        // does not fit, and cut off the rest.
        let least = if self.in_srgb() { 1.0 } else { self.fitting() };
        if (0..=10).any(|n| far(self.paler(least + (1.0 - least) * f64::from(n) / 10.0)) < 0.02) {
            return Ok(());
        }
        let (own, said) = (Color { alpha: 1.0, ..*self }.hex(), Color { alpha: 1.0, ..said });
        let want = said.written_in(self.space);
        let [a, b, c] = want.components;
        let space = if want.space == self.space { String::new() } else { format!("\"colorSpace\": \"{}\", ", want.space.name()) };
        Err(format!("`hex` is {}, but `components` are {own}, and only those count. For {} write `{space}\"components\": [{a}, {b}, {c}]`", said.hex(), said.hex()))
    }

    /// Reads a colour value object from a token file.
    pub fn from_token(value: &Value) -> Result<Color, String> {
        let name = value["colorSpace"].as_str().ok_or("a colour needs a `colorSpace`")?;
        let space = Space::from_name(name).ok_or_else(|| format!("unknown colorSpace `{name}`"))?;
        let list = value["components"].as_array().ok_or("a colour needs `components`")?;
        if list.len() != 3 {
            return Err(format!("`components` needs 3 values, found {}", list.len()));
        }
        let mut components = [0.0; 3];
        for (slot, v) in components.iter_mut().zip(list) {
            *slot = match v {
                Value::String(s) if s == "none" => 0.0,
                v => v.as_f64().ok_or("`components` may only hold numbers or \"none\"")?,
            };
        }
        let alpha = match &value["alpha"] {
            Value::Null => 1.0,
            v => v.as_f64().filter(|a| (0.0..=1.0).contains(a)).ok_or("`alpha` must be 0 to 1")?,
        };
        let color = Color { space, components, alpha };
        if let Some(hex) = value.get("hex") {
            color.agrees(hex)?;
        }
        Ok(color)
    }

    pub fn to_token(&self) -> Value {
        let r = |v: f64| (v * 1e5).round() / 1e5;
        let mut out = json!({
            "colorSpace": self.space.name(),
            "components": self.components.map(r),
        });
        if self.alpha < 1.0 {
            out["alpha"] = json!(r(self.alpha));
        }
        out["hex"] = json!(Color { alpha: 1.0, ..*self }.hex());
        out
    }
}

fn number(text: &str, full: f64) -> Option<f64> {
    let t = text.trim();
    if t == "none" {
        return Some(0.0);
    }
    if let Some(p) = t.strip_suffix('%') {
        return Some(p.parse::<f64>().ok()? / 100.0 * full);
    }
    for (unit, scale) in [("deg", 1.0), ("grad", 0.9), ("rad", 180.0 / std::f64::consts::PI), ("turn", 360.0)] {
        if let Some(n) = t.strip_suffix(unit) {
            return Some(n.parse::<f64>().ok()? * scale);
        }
    }
    t.parse().ok()
}

fn parse_hex(h: &str) -> Option<Color> {
    if !h.is_ascii() {
        return None;
    }
    let wide: String = match h.len() {
        3 | 4 => h.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => h.to_string(),
        _ => return None,
    };
    let byte = |i: usize| u8::from_str_radix(&wide[i..i + 2], 16).ok().map(|v| f64::from(v) / 255.0);
    let alpha = if wide.len() == 8 { byte(6)? } else { 1.0 };
    Some(Color { space: Space::Srgb, components: [byte(0)?, byte(2)?, byte(4)?], alpha })
}

fn parse_bare_hsl(t: &str) -> Option<Color> {
    let (main, alpha) = match t.split_once('/') {
        Some((m, a)) => (m, number(a, 1.0)?),
        None => (t, 1.0),
    };
    let p: Vec<&str> = main.split_whitespace().collect();
    if p.len() != 3 || !p[1].ends_with('%') || !p[2].ends_with('%') {
        return None;
    }
    let components = [number(p[0], 360.0)?, number(p[1], 100.0)?, number(p[2], 100.0)?];
    Some(Color { space: Space::Hsl, components, alpha })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(css: &str) -> String {
        Color::parse_css(css).unwrap_or_else(|| panic!("did not parse {css}")).hex()
    }

    #[test]
    fn reads_every_css_notation() {
        assert_eq!(hex("#f97316"), "#f97316");
        assert_eq!(hex("#fff"), "#ffffff");
        assert_eq!(hex("#0008"), "#00000088");
        assert_eq!(hex("rgb(249, 115, 22)"), "#f97316");
        assert_eq!(hex("rgb(249 115 22 / 50%)"), "#f9731680");
        assert_eq!(hex("rgba(0,0,0,0.5)"), "#00000080");
        assert_eq!(hex("hsl(24.6 95% 53.1%)"), "#f97316");
        assert_eq!(hex("24.6 95% 53.1%"), "#f97316");
        assert_eq!(hex("hwb(0 0% 0%)"), "#ff0000");
        assert_eq!(hex("oklch(0.6 0.12 150)"), "#439458");
        assert_eq!(hex("oklch(60% 0.12 150deg)"), "#439458");
        assert_eq!(hex("oklch(1 0 none)"), "#ffffff");
    }

    // Reference values from CSS Color 4 and the WPT conversion tests: all are CSS `green`.
    #[test]
    fn converts_wide_spaces_to_srgb() {
        for css in [
            "lab(46.2775% -47.5621 48.5837)",
            "lch(46.2775% 67.9892 134.3912)",
            "oklab(51.975% -0.1403 0.10768)",
            "oklch(51.975% 0.17686 142.495)",
            "color(srgb-linear 0 0.21586 0)",
            "color(display-p3 0.21604 0.49418 0.13151)",
            "color(a98-rgb 0.281363 0.498012 0.116746)",
            "color(prophoto-rgb 0.230479 0.395789 0.129968)",
            "color(rec2020 0.235202 0.431704 0.085432)",
            "color(xyz 0.07719 0.15438 0.02573)",
            "color(xyz-d50 0.08314 0.15475 0.02096)",
        ] {
            assert_eq!(hex(css), "#008000", "{css}");
        }
    }

    #[test]
    fn knows_what_srgb_cannot_show() {
        for css in ["#ff0000", "oklch(0.6 0.12 150)", "oklch(51.975% 0.17686 142.495)", "oklch(1 0 0)", "hsl(0 100% 50% / 0.5)"] {
            assert!(Color::parse_css(css).unwrap().in_srgb(), "{css}");
        }
        for css in ["oklch(0.65 0.3 25)", "color(display-p3 1 0 0)", "color(rec2020 0 1 0)"] {
            assert!(!Color::parse_css(css).unwrap().in_srgb(), "{css}");
        }
    }

    #[test]
    fn rejects_what_it_cannot_read() {
        for css in ["", "red-500", "var(--x)", "color-mix(in srgb, red, blue)", "#12", "#ggg", "1 2 3", "rgb(1 2)", "#ééé"] {
            assert!(Color::parse_css(css).is_none(), "{css}");
        }
    }

    #[test]
    fn token_round_trip_keeps_the_space() {
        let c = Color::parse_css("oklch(0.6 0.12 150 / 0.5)").unwrap();
        let back = Color::from_token(&c.to_token()).unwrap();
        assert_eq!(c, back);
        assert_eq!(c.to_token()["hex"], "#439458");
    }

    #[test]
    fn a_colour_says_the_same_twice() {
        let read = |space: &str, components: [f64; 3], hex: &str| {
            Color::from_token(&json!({ "colorSpace": space, "components": components, "hex": hex })).map(|_| ())
        };
        // What Trueline writes itself, for every space.
        for css in [
            "#2563eb", "hsl(24.6 95% 53.1%)", "oklch(0.6 0.12 150 / 0.5)", "oklch(0.65 0.3 25)", "oklch(0.7 0.4 150)", "color(display-p3 1 0 0)",
            "color(display-p3 0 1 0)", "color(rec2020 0 1 0)", "lab(46.2775% -47.5621 48.5837)", "hwb(0 0% 0%)", "#000", "#fff",
        ] {
            assert!(Color::from_token(&Color::parse_css(css).unwrap().to_token()).is_ok(), "{css}");
        }
        // Rounded by another program, and made to fit in sRGB in another way than ours.
        assert_eq!(read("oklch", [0.546, 0.215, 262.9], "#2563EB"), Ok(()));
        assert_eq!(read("srgb", [0.145, 0.388, 0.922], "#2563eb"), Ok(()));
        let green = Color::parse_css("oklch(0.7 0.4 150)").unwrap();
        let paler = green.paler(green.fitting());
        assert_ne!(paler.hex(), green.hex());
        assert_eq!(read("oklch", [0.7, 0.4, 150.0], &paler.hex()), Ok(()));
        // Many of Tailwind's own colours are just outside sRGB, and another one is another one there too.
        for (components, hex, others) in [
            ([0.527, 0.154, 150.069], "#008236", ["#0f766e", "#1a4fb7", "#036a2e"]),
            ([0.577, 0.245, 27.325], "#e7000b", ["#ea580c", "#be123c", "#b91c1c"]),
            ([0.852, 0.199, 91.936], "#fcc800", ["#f59e0b", "#fde047", "#ffff00"]),
        ] {
            assert_eq!(read("oklch", components, hex), Ok(()));
            for other in others {
                assert!(read("oklch", components, other).is_err(), "{other} is not {hex}");
            }
        }

        let says = |space: &str, components: [f64; 3], hex: &str| read(space, components, hex).unwrap_err();
        assert_eq!(
            says("oklch", [0.58, 0.17, 45.0], "#2563eb"),
            "`hex` is #2563eb, but `components` are #c84f00, and only those count. For #2563eb write `\"components\": [0.546, 0.215, 262.88]`"
        );
        assert!(says("srgb", [1.0, 1.0, 1.0], "#2563eb").ends_with("write `\"components\": [0.1451, 0.38824, 0.92157]`"));
        assert!(says("hsl", [0.0, 0.0, 100.0], "#f97316").ends_with("write `\"components\": [24.6, 95, 53.1]`"));
        assert!(says("display-p3", [1.0, 0.0, 0.0], "#2563eb").ends_with("write `\"colorSpace\": \"srgb\", \"components\": [0.1451, 0.38824, 0.92157]`"));
        for hex in ["2563eb", "blue", "#25"] {
            assert_eq!(says("srgb", [0.145, 0.388, 0.922], hex), "`hex` needs six digits, such as `#2563eb`", "{hex}");
        }
        // The numbers in the message are the colour.
        for hex in ["#2563eb", "#c44f00", "#010203", "#fefefe", "#7f8081", "#00ff00", "#ff00ff"] {
            for space in [Space::Srgb, Space::Hsl, Space::Oklch, Space::Lab] {
                assert_eq!(Color::parse_css(hex).unwrap().written_in(space).hex(), hex, "{space:?}");
            }
        }
    }

    #[test]
    fn numbers_for_tailwind_3() {
        let numbers = |css: &str| Color::parse_css(css).unwrap().hsl_numbers();
        // What was written this way stays exactly the same.
        for text in ["24.6 95% 53.1%", "222.2 84% 4.9%", "0 0% 100%", "12 6.5% 15.1% / 0.4"] {
            assert_eq!(numbers(text), text);
        }
        for (css, want) in [("#ffffff", "0 0% 100%"), ("#f97316", "24.6 95% 53.1%"), ("oklch(0.145 0 0)", "0 0% 4%"), ("rgb(0 0 0 / 0.5)", "0 0% 0% / 0.5")] {
            assert_eq!(numbers(css), want, "{css}");
        }
        assert_eq!(numbers("rgb(253.98 205.02 205.3)"), "0 96% 90%", "not 360");
        for css in ["#010203", "#7f8081", "#fe0102", "oklch(0.6 0.12 150)", "oklch(0.97 0.013 17.38 / 0.3)", "color(display-p3 0 1 0)"] {
            let (color, again) = (Color::parse_css(css).unwrap(), Color::parse_css(&numbers(css)).unwrap());
            assert_eq!(color.hex(), again.hex(), "{css} became {}", numbers(css));
        }
    }

    #[test]
    fn oklch_round_trip() {
        let [l, c, h] = Color::parse_css("#f97316").unwrap().oklch();
        assert_eq!(Color::new(Space::Oklch, [l, c, h]).hex(), "#f97316");
    }

    #[test]
    fn blends_like_a_browser() {
        let black = Color::parse_css("rgb(0 0 0 / 0.6)").unwrap();
        assert_eq!(black.over(&Color::WHITE).hex(), "#666666");
    }

    #[test]
    fn css_gives_the_same_colour_back() {
        for text in [
            "#f97316", "rgb(1 2 3 / 0.4)", "hsl(24.6 95% 53.1%)", "hwb(200 10% 20%)", "oklch(0.6 0.12 150)",
            "oklch(1 0 0 / 0.1)", "lab(50 20 -30)", "color(display-p3 0.2 0.4 0.6)",
        ] {
            let c = Color::parse_css(text).unwrap();
            let again = Color::parse_css(&c.css()).unwrap_or_else(|| panic!("{text} became {}", c.css()));
            assert_eq!((c.hex(), c.alpha), (again.hex(), again.alpha), "{text} became {}", c.css());
        }
        assert_eq!(Color::parse_css("#f97316").unwrap().css(), "#f97316");
        assert_eq!(Color::parse_css("rgba(94, 106, 210, 0.12)").unwrap().css(), "rgb(94 106 210 / 0.12)");
        assert_eq!(Color::parse_css("oklch(0.6 0.12 150)").unwrap().css(), "oklch(0.6 0.12 150)");
    }
}
