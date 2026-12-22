use serde::{Deserialize, Serialize};

pub type Rgba = [u8; 4];

pub const fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    [r, g, b, 255]
}

pub const BLACK: Rgba = rgb(0, 0, 0);
pub const WHITE: Rgba = rgb(255, 255, 255);

pub const DEFAULT_PALETTE: [Rgba; 28] = [
    rgb(0, 0, 0),
    rgb(128, 128, 128),
    rgb(128, 0, 0),
    rgb(128, 128, 0),
    rgb(0, 128, 0),
    rgb(0, 128, 128),
    rgb(0, 0, 128),
    rgb(128, 0, 128),
    rgb(128, 128, 64),
    rgb(0, 64, 64),
    rgb(0, 128, 255),
    rgb(0, 64, 128),
    rgb(128, 0, 255),
    rgb(128, 64, 0),
    rgb(255, 255, 255),
    rgb(192, 192, 192),
    rgb(255, 0, 0),
    rgb(255, 255, 0),
    rgb(0, 255, 0),
    rgb(0, 255, 255),
    rgb(0, 0, 255),
    rgb(255, 0, 255),
    rgb(255, 255, 128),
    rgb(0, 255, 128),
    rgb(128, 255, 255),
    rgb(128, 128, 255),
    rgb(255, 0, 128),
    rgb(255, 128, 64),
];

const NAMED: &[(&str, Rgba)] = &[
    ("black", rgb(0, 0, 0)),
    ("white", rgb(255, 255, 255)),
    ("gray", rgb(128, 128, 128)),
    ("grey", rgb(128, 128, 128)),
    ("darkgray", rgb(64, 64, 64)),
    ("darkgrey", rgb(64, 64, 64)),
    ("lightgray", rgb(211, 211, 211)),
    ("lightgrey", rgb(211, 211, 211)),
    ("silver", rgb(192, 192, 192)),
    ("red", rgb(255, 0, 0)),
    ("darkred", rgb(128, 0, 0)),
    ("maroon", rgb(128, 0, 0)),
    ("yellow", rgb(255, 255, 0)),
    ("lightyellow", rgb(255, 255, 128)),
    ("gold", rgb(255, 215, 0)),
    ("olive", rgb(128, 128, 0)),
    ("lime", rgb(0, 255, 0)),
    ("green", rgb(0, 128, 0)),
    ("darkgreen", rgb(0, 100, 0)),
    ("lightgreen", rgb(144, 238, 144)),
    ("cyan", rgb(0, 255, 255)),
    ("aqua", rgb(0, 255, 255)),
    ("teal", rgb(0, 128, 128)),
    ("blue", rgb(0, 0, 255)),
    ("darkblue", rgb(0, 0, 139)),
    ("navy", rgb(0, 0, 128)),
    ("skyblue", rgb(135, 206, 235)),
    ("lightblue", rgb(173, 216, 230)),
    ("magenta", rgb(255, 0, 255)),
    ("fuchsia", rgb(255, 0, 255)),
    ("purple", rgb(128, 0, 128)),
    ("violet", rgb(238, 130, 238)),
    ("indigo", rgb(75, 0, 130)),
    ("orange", rgb(255, 165, 0)),
    ("darkorange", rgb(255, 140, 0)),
    ("brown", rgb(139, 69, 19)),
    ("tan", rgb(210, 180, 140)),
    ("beige", rgb(245, 245, 220)),
    ("pink", rgb(255, 192, 203)),
    ("hotpink", rgb(255, 105, 180)),
    ("salmon", rgb(250, 128, 114)),
    ("coral", rgb(255, 127, 80)),
    ("khaki", rgb(240, 230, 140)),
    ("turquoise", rgb(64, 224, 208)),
];

pub fn parse_color(s: &str) -> Option<Rgba> {
    let t = s.trim().to_ascii_lowercase();
    let t = t.as_str();
    let inner = t.strip_prefix("rgb(").and_then(|r| r.strip_suffix(')')).or_else(|| t.contains(',').then_some(t));
    if let Some(inner) = inner {
        let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
        if parts.len() != 3 {
            return None;
        }
        let mut c = [0u8; 3];
        for (i, p) in parts.iter().enumerate() {
            c[i] = p.parse::<u8>().ok()?;
        }
        return Some(rgb(c[0], c[1], c[2]));
    }
    if let Some((_, c)) = NAMED.iter().find(|(n, _)| *n == t.replace([' ', '_', '-'], "")) {
        return Some(*c);
    }
    let hex = t.strip_prefix('#').unwrap_or(t);
    if !hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return None;
    }
    match hex.len() {
        3 => {
            let v: Vec<u8> = hex.chars().map(|ch| ch.to_digit(16).unwrap() as u8 * 17).collect();
            Some(rgb(v[0], v[1], v[2]))
        }
        6 => {
            let n = u32::from_str_radix(hex, 16).ok()?;
            Some(rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
        }
        _ => None,
    }
}

pub fn to_hex(c: Rgba) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

pub fn invert(c: Rgba) -> Rgba {
    [255 - c[0], 255 - c[1], 255 - c[2], c[3]]
}

pub fn near(a: Rgba, b: Rgba, tol: u8) -> bool {
    a[0].abs_diff(b[0]) <= tol && a[1].abs_diff(b[1]) <= tol && a[2].abs_diff(b[2]) <= tol
}

pub fn blend(dst: Rgba, src: Rgba, cov: u8) -> Rgba {
    if cov == 255 {
        return [src[0], src[1], src[2], 255];
    }
    if cov == 0 {
        return dst;
    }
    let a = cov as u32;
    let ia = 255 - a;
    let mix = |d: u8, s: u8| ((d as u32 * ia + s as u32 * a + 127) / 255) as u8;
    [mix(dst[0], src[0]), mix(dst[1], src[1]), mix(dst[2], src[2]), 255]
}

pub fn rgb_to_hsv(c: Rgba) -> (f32, f32, f32) {
    let r = c[0] as f32 / 255.0;
    let g = c[1] as f32 / 255.0;
    let b = c[2] as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if max == 0.0 { 0.0 } else { d / max };
    (h, s, max)
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> Rgba {
    let h = h.rem_euclid(360.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let q = |f: f32| ((f + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    rgb(q(r), q(g), q(b))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ColorSpec {
    Text(String),
    Rgb([u8; 3]),
    Rgba([u8; 4]),
    Index(u32),
}

impl ColorSpec {
    pub fn resolve(&self, palette: &[Rgba]) -> Result<Rgba, String> {
        match self {
            ColorSpec::Text(s) if s.trim().len() <= 2 && s.trim().chars().all(|c| c.is_ascii_digit()) => {
                let i: usize = s.trim().parse().unwrap_or(usize::MAX);
                palette.get(i).copied().ok_or_else(|| format!("palette index {i} out of range 0-{}", palette.len().saturating_sub(1)))
            }
            ColorSpec::Text(s) => parse_color(s).ok_or_else(|| format!("unknown colour {s:?}: use #rrggbb, rgb(r,g,b), a name like \"red\", or a palette index 0-27")),
            ColorSpec::Rgb(c) => Ok(rgb(c[0], c[1], c[2])),
            ColorSpec::Rgba(c) => Ok(rgb(c[0], c[1], c[2])),
            ColorSpec::Index(i) => palette.get(*i as usize).copied().ok_or_else(|| format!("palette index {i} out of range 0-{}", palette.len().saturating_sub(1))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses() {
        assert_eq!(parse_color("#ff8000"), Some(rgb(255, 128, 0)));
        assert_eq!(parse_color("F80"), Some(rgb(255, 136, 0)));
        assert_eq!(parse_color("rgb(1, 2, 3)"), Some(rgb(1, 2, 3)));
        assert_eq!(parse_color("Sky Blue"), Some(rgb(135, 206, 235)));
        assert_eq!(parse_color("nope"), None);
        assert_eq!(to_hex(rgb(1, 2, 255)), "#0102ff");
    }

    #[test]
    fn hsv_round_trip() {
        for c in DEFAULT_PALETTE {
            let (h, s, v) = rgb_to_hsv(c);
            let back = hsv_to_rgb(h, s, v);
            assert!(near(c, back, 1), "{c:?} -> {back:?}");
        }
    }
}
