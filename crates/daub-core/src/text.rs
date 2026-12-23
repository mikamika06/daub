use crate::canvas::{Canvas, Rect};
use crate::color::Rgba;
use fontdb::{Database, Family, Query, Stretch, Style, Weight};
use fontdue::{Font, FontSettings};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TextStyle {
    pub family: String,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle { family: "sans-serif".into(), size: 24.0, bold: false, italic: false, underline: false }
    }
}

const SANS: [&str; 9] = ["Helvetica", "Arial", "DejaVu Sans", "Liberation Sans", "Noto Sans", "Ubuntu", "Cantarell", "FreeSans", "Segoe UI"];
const SERIF: [&str; 7] = ["Times", "Times New Roman", "DejaVu Serif", "Liberation Serif", "Noto Serif", "FreeSerif", "Georgia"];
const MONO: [&str; 8] = ["Menlo", "Consolas", "Courier New", "DejaVu Sans Mono", "Liberation Mono", "Noto Sans Mono", "Ubuntu Mono", "FreeMono"];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Sans,
    Serif,
    Mono,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub struct FontBook {
    db: Option<Database>,
    cache: HashMap<(String, bool, bool), Option<Arc<Font>>>,
    extra: Vec<std::path::PathBuf>,
    system: bool,
}

impl Default for FontBook {
    fn default() -> Self {
        FontBook { db: None, cache: HashMap::new(), extra: Vec::new(), system: true }
    }
}

fn covers_latin(f: &Font) -> bool {
    "Aa0".chars().all(|c| f.has_glyph(c))
}

fn bundled(kind: Kind) -> Option<Font> {
    let data = if kind == Kind::Mono { epaint_default_fonts::HACK_REGULAR } else { epaint_default_fonts::UBUNTU_LIGHT };
    Font::from_bytes(data, FontSettings::default()).ok()
}

impl FontBook {
    pub fn new() -> Self {
        FontBook::default()
    }

    pub fn without_system_fonts() -> Self {
        FontBook { system: false, ..FontBook::default() }
    }

    pub fn add_font_file(&mut self, p: std::path::PathBuf) {
        self.extra.push(p);
        self.db = None;
        self.cache.clear();
    }

    fn db(&mut self) -> &Database {
        if self.db.is_none() {
            let mut db = Database::new();
            #[cfg(not(target_arch = "wasm32"))]
            if self.system {
                db.load_system_fonts();
            }
            #[cfg(not(target_arch = "wasm32"))]
            for p in &self.extra {
                let _ = db.load_font_file(p);
            }
            if cfg!(target_os = "macos") {
                db.set_sans_serif_family("Helvetica");
                db.set_serif_family("Times");
                db.set_monospace_family("Menlo");
            }
            self.db = Some(db);
        }
        self.db.as_ref().unwrap()
    }

    pub fn families(&mut self) -> Vec<String> {
        let mut v: Vec<String> = self.db().faces().filter_map(|f| f.families.first().map(|x| x.0.clone())).filter(|n| !n.starts_with('.')).collect();
        v.sort_by_key(|s| s.to_lowercase());
        v.dedup();
        v
    }

    pub fn font(&mut self, family: &str, bold: bool, italic: bool) -> Option<Arc<Font>> {
        let key = (family.to_lowercase(), bold, italic);
        if let Some(f) = self.cache.get(&key) {
            return f.clone();
        }
        let (first, kind) = match key.0.as_str() {
            "" | "sans" | "sans-serif" | "sans serif" | "default" => (Family::SansSerif, Kind::Sans),
            "serif" => (Family::Serif, Kind::Serif),
            "mono" | "monospace" => (Family::Monospace, Kind::Mono),
            "cursive" => (Family::Cursive, Kind::Sans),
            "fantasy" => (Family::Fantasy, Kind::Sans),
            _ => (Family::Name(family), Kind::Sans),
        };
        let fallbacks: Vec<&str> = match kind {
            Kind::Sans => SANS.to_vec(),
            Kind::Serif => SERIF.iter().chain(SANS.iter()).copied().collect(),
            Kind::Mono => MONO.iter().chain(SANS.iter()).copied().collect(),
        };
        let weight = if bold { Weight::BOLD } else { Weight::NORMAL };
        let style = if italic { Style::Italic } else { Style::Normal };
        let db = self.db();
        let load = |fam: Family| -> Option<Font> {
            let id = db.query(&Query { families: &[fam], weight, stretch: Stretch::Normal, style })?;
            let f = db.with_face_data(id, |data, index| Font::from_bytes(data, FontSettings { collection_index: index, ..Default::default() }).ok()).flatten()?;
            covers_latin(&f).then_some(f)
        };
        let font = load(first).or_else(|| fallbacks.into_iter().find_map(|n| load(Family::Name(n)))).or_else(|| bundled(kind));
        let font = font.map(Arc::new);
        self.cache.insert(key, font.clone());
        font
    }
}

struct Placed {
    ch: char,
    x: f32,
    w: f32,
    line: usize,
}

pub struct Layout {
    glyphs: Vec<Placed>,
    pub width: i32,
    pub height: i32,
    pub line_h: f32,
    pub ascent: f32,
    pub end_x: f32,
    pub end_line: usize,
}

pub struct Caret {
    pub x: i32,
    pub y: i32,
    pub h: i32,
}

pub fn caret(font: &Font, text: &str, size: f32, wrap: Option<i32>) -> Caret {
    let lay = layout(font, text, size, wrap);
    Caret { x: lay.end_x.round() as i32, y: (lay.end_line as f32 * lay.line_h).round() as i32, h: lay.line_h.round().max(size.round()).max(1.0) as i32 }
}

pub fn layout(font: &Font, text: &str, size: f32, wrap: Option<i32>) -> Layout {
    let lm = font.horizontal_line_metrics(size);
    let (ascent, line_h) = match lm {
        Some(m) => (m.ascent, m.new_line_size.max(size)),
        None => (size * 0.8, size * 1.2),
    };
    let adv = |c: char| font.metrics(c, size).advance_width;
    let mut glyphs = Vec::new();
    let mut line = 0usize;
    let mut maxw = 0f32;
    let mut end_x = 0f32;
    for (li, raw) in text.split('\n').enumerate() {
        if li > 0 {
            line += 1;
        }
        let mut x = 0f32;
        let mut prev: Option<char> = None;
        let words: Vec<&str> = raw.split_inclusive(' ').collect();
        for word in words {
            if let Some(wl) = wrap {
                let ww: f32 = word.trim_end().chars().map(adv).sum();
                if x > 0.0 && x + ww > wl as f32 {
                    line += 1;
                    x = 0.0;
                    prev = None;
                }
            }
            for ch in word.chars() {
                if ch == '\r' {
                    continue;
                }
                if let Some(p) = prev {
                    x += font.horizontal_kern(p, ch, size).unwrap_or(0.0);
                }
                let w = adv(ch);
                glyphs.push(Placed { ch, x, w, line });
                x += w;
                prev = Some(ch);
                maxw = maxw.max(x);
            }
        }
        end_x = x;
    }
    let lines = line + 1;
    Layout { glyphs, width: maxw.ceil() as i32, height: (lines as f32 * line_h).ceil() as i32, line_h, ascent, end_x, end_line: line }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_text(cv: &mut Canvas, font: &Font, x: i32, y: i32, text: &str, size: f32, fg: Rgba, bg: Option<Rgba>, wrap: Option<i32>, min_box: Option<Rect>, underline: bool) -> Rect {
    let lay = layout(font, text, size, wrap);
    let mut bx = Rect::xywh(x, y, lay.width.max(1), lay.height.max(1));
    if let Some(m) = min_box {
        bx = bx.union(&m);
    }
    if let Some(b) = bg {
        cv.fill_rect(bx, b);
    }
    for g in &lay.glyphs {
        if g.ch.is_whitespace() {
            continue;
        }
        let (m, bitmap) = font.rasterize(g.ch, size);
        if m.width == 0 || m.height == 0 {
            continue;
        }
        let baseline = y as f32 + lay.ascent + g.line as f32 * lay.line_h;
        let gx = (x as f32 + g.x).round() as i32 + m.xmin;
        let gy = baseline.round() as i32 - m.height as i32 - m.ymin;
        for row in 0..m.height {
            for col in 0..m.width {
                let cov = bitmap[row * m.width + col];
                if cov > 0 {
                    cv.blend_raw(gx + col as i32, gy + row as i32, fg, cov);
                }
            }
        }
        cv.mark(Rect::xywh(gx, gy, m.width as i32, m.height as i32));
    }
    if underline {
        let thick = (size / 14.0).round().max(1.0) as i32;
        let below = (size * 0.08).round().max(1.0) as i32;
        let lines = lay.glyphs.iter().map(|g| g.line).max().map_or(0, |l| l + 1);
        for li in 0..lines {
            let end = lay.glyphs.iter().filter(|g| g.line == li && g.ch != ' ').map(|g| g.x + g.w).fold(0f32, f32::max);
            if end <= 0.0 {
                continue;
            }
            let baseline = (y as f32 + lay.ascent + li as f32 * lay.line_h).round() as i32;
            let r = Rect::xywh(x, baseline + below, end.round() as i32, thick);
            cv.fill_rect(r, fg);
            bx = bx.union(&r);
        }
    }
    cv.mark(bx);
    bx
}
