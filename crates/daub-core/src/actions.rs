use crate::canvas::{Canvas, Rect};
use crate::color::{ColorSpec, Rgba, WHITE, to_hex};
use crate::editor::{BRUSHES, Editor, Tool};
use crate::fill::flood_fill;
use crate::io;
use crate::raster::{self, BrushShape, FillStyle, Pt, ShapeKind, Stamp};
use crate::text::draw_text;
use crate::transform::Xform;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PointSpec {
    Arr([f64; 2]),
    Obj { x: f64, y: f64 },
}

impl PointSpec {
    pub fn pt(&self) -> Pt {
        match self {
            PointSpec::Arr(a) => (a[0].round() as i32, a[1].round() as i32),
            PointSpec::Obj { x, y } => (x.round() as i32, y.round() as i32),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Which {
    #[default]
    Primary,
    Secondary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelOp {
    Move,
    Duplicate,
    Delete,
    Copy,
    Cut,
    Paste,
    Crop,
    Deselect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageOp {
    FlipHorizontal,
    FlipVertical,
    #[serde(rename = "rotate_90")]
    Rotate90,
    #[serde(rename = "rotate_180")]
    Rotate180,
    #[serde(rename = "rotate_270")]
    Rotate270,
    Stretch,
    Skew,
    Invert,
    CanvasSize,
    Clear,
}

fn n(v: f64) -> i32 {
    v.round() as i32
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum Action {
    NewCanvas {
        width: i32,
        height: i32,
        color: Option<ColorSpec>,
    },
    SetColor {
        color: ColorSpec,
        which: Option<Which>,
    },
    SetTool {
        name: String,
        width: Option<i32>,
        size: Option<i32>,
        brush: Option<BrushShape>,
        fill_style: Option<FillStyle>,
        transparent: Option<bool>,
        font: Option<String>,
        font_size: Option<f32>,
        tolerance: Option<u8>,
    },
    DrawLine {
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        color: Option<ColorSpec>,
        width: Option<i32>,
    },
    DrawPolyline {
        points: Vec<PointSpec>,
        color: Option<ColorSpec>,
        width: Option<i32>,
        brush: Option<BrushShape>,
        closed: Option<bool>,
    },
    DrawCurve {
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        cx1: f64,
        cy1: f64,
        cx2: Option<f64>,
        cy2: Option<f64>,
        color: Option<ColorSpec>,
        width: Option<i32>,
    },
    DrawRect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        color: Option<ColorSpec>,
        fill: Option<ColorSpec>,
        style: Option<FillStyle>,
        width: Option<i32>,
        rounded: Option<bool>,
    },
    DrawEllipse {
        x: Option<f64>,
        y: Option<f64>,
        w: Option<f64>,
        h: Option<f64>,
        cx: Option<f64>,
        cy: Option<f64>,
        rx: Option<f64>,
        ry: Option<f64>,
        color: Option<ColorSpec>,
        fill: Option<ColorSpec>,
        style: Option<FillStyle>,
        width: Option<i32>,
    },
    DrawPolygon {
        points: Vec<PointSpec>,
        color: Option<ColorSpec>,
        fill: Option<ColorSpec>,
        style: Option<FillStyle>,
        width: Option<i32>,
    },
    Fill {
        x: f64,
        y: f64,
        color: Option<ColorSpec>,
        tolerance: Option<u8>,
    },
    Airbrush {
        x: f64,
        y: f64,
        size: Option<i32>,
        count: Option<u32>,
        color: Option<ColorSpec>,
    },
    Erase {
        points: Vec<PointSpec>,
        size: Option<i32>,
        color_only: Option<bool>,
    },
    Text {
        x: f64,
        y: f64,
        text: String,
        size: Option<f32>,
        font: Option<String>,
        color: Option<ColorSpec>,
        bold: Option<bool>,
        italic: Option<bool>,
        opaque: Option<bool>,
        background: Option<ColorSpec>,
        wrap: Option<i32>,
    },
    Select {
        x: Option<f64>,
        y: Option<f64>,
        w: Option<f64>,
        h: Option<f64>,
        points: Option<Vec<PointSpec>>,
        all: Option<bool>,
    },
    Selection {
        op: SelOp,
        x: Option<f64>,
        y: Option<f64>,
        dx: Option<f64>,
        dy: Option<f64>,
        transparent: Option<bool>,
    },
    Image {
        op: ImageOp,
        percent_x: Option<f64>,
        percent_y: Option<f64>,
        width: Option<i32>,
        height: Option<i32>,
        degrees_x: Option<f64>,
        degrees_y: Option<f64>,
        color: Option<ColorSpec>,
    },
    Undo {
        steps: Option<u32>,
    },
    Redo {
        steps: Option<u32>,
    },
    Save {
        path: String,
    },
    Open {
        path: String,
    },
    GetCanvasPng {
        x: Option<i32>,
        y: Option<i32>,
        w: Option<i32>,
        h: Option<i32>,
        scale: Option<u32>,
        grid: Option<i32>,
    },
    GetState {
        x: Option<i32>,
        y: Option<i32>,
    },
    Wait {
        ms: u64,
    },
}

#[derive(Clone, Debug, Default)]
pub struct Reply {
    pub text: String,
    pub png: Option<Vec<u8>>,
}

impl Reply {
    fn text(s: impl Into<String>) -> Reply {
        Reply { text: s.into(), png: None }
    }
}

pub fn parse_action(v: serde_json::Value) -> Result<Action, String> {
    serde_json::from_value(v).map_err(|e| e.to_string())
}

pub fn parse_script(src: &str) -> Result<Vec<Action>, String> {
    let v: serde_json::Value = serde_json::from_str(src).map_err(|e| format!("script is not JSON: {e}"))?;
    let list = match v {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(mut o) => match o.remove("actions") {
            Some(serde_json::Value::Array(a)) => a,
            _ => return Err("script must be a JSON array of actions or {\"actions\": [...]}".into()),
        },
        _ => return Err("script must be a JSON array of actions".into()),
    };
    list.into_iter()
        .enumerate()
        .map(|(i, mut a)| {
            if let Some(o) = a.as_object_mut() {
                if !o.contains_key("tool") {
                    if let Some(name) = o.remove("name").or_else(|| o.remove("action")) {
                        o.insert("tool".into(), name);
                    }
                }
                if let Some(serde_json::Value::Object(args)) = o.remove("args").or_else(|| o.remove("arguments")) {
                    for (k, v) in args {
                        o.insert(k, v);
                    }
                }
            }
            parse_action(a).map_err(|e| format!("action {i}: {e}"))
        })
        .collect()
}

fn prefix(pts: &[Pt], t: f32) -> Vec<Pt> {
    if t >= 1.0 || pts.len() < 2 {
        return pts.to_vec();
    }
    let seg = |a: Pt, b: Pt| (((b.0 - a.0) as f32).powi(2) + ((b.1 - a.1) as f32).powi(2)).sqrt();
    let total: f32 = pts.windows(2).map(|w| seg(w[0], w[1])).sum();
    let mut left = total * t.max(0.0);
    let mut out = vec![pts[0]];
    for w in pts.windows(2) {
        let l = seg(w[0], w[1]);
        if left >= l {
            out.push(w[1]);
            left -= l;
        } else {
            let f = if l > 0.0 { left / l } else { 0.0 };
            out.push((w[0].0 + ((w[1].0 - w[0].0) as f32 * f).round() as i32, w[0].1 + ((w[1].1 - w[0].1) as f32 * f).round() as i32));
            break;
        }
    }
    out
}

fn path_len(pts: &[Pt]) -> f32 {
    pts.windows(2).map(|w| (((w[1].0 - w[0].0) as f32).powi(2) + ((w[1].1 - w[0].1) as f32).powi(2)).sqrt()).sum()
}

impl Action {
    pub fn name(&self) -> String {
        serde_json::to_value(self).ok().and_then(|v| v.get("tool").and_then(|t| t.as_str()).map(String::from)).unwrap_or_default()
    }

    pub fn end_point(&self) -> Option<Pt> {
        let r = |v: f64| v.round() as i32;
        match self {
            Action::DrawLine { x1, y1, .. } | Action::DrawCurve { x1, y1, .. } => Some((r(*x1), r(*y1))),
            Action::DrawPolyline { points, .. } | Action::DrawPolygon { points, .. } | Action::Erase { points, .. } => points.last().map(|p| p.pt()),
            Action::DrawRect { x, y, w, h, .. } => Some((r(x + w), r(y + h))),
            Action::DrawEllipse { x, y, w, h, cx, cy, rx, ry, .. } => match (x, y, w, h, cx, cy) {
                (Some(x), Some(y), Some(w), Some(h), _, _) => Some((r(x + w), r(y + h))),
                (_, _, _, _, Some(cx), Some(cy)) => {
                    let rx = rx.or(*ry).unwrap_or(0.0);
                    let ry = ry.or(Some(rx)).unwrap_or(0.0);
                    Some((r(cx + rx * 0.7), r(cy + ry * 0.7)))
                }
                _ => None,
            },
            Action::Fill { x, y, .. } | Action::Airbrush { x, y, .. } => Some((r(*x), r(*y))),
            Action::Text { x, y, .. } => Some((r(*x), r(*y))),
            _ => None,
        }
    }

    pub fn is_drawing(&self) -> bool {
        matches!(
            self,
            Action::DrawLine { .. }
                | Action::DrawPolyline { .. }
                | Action::DrawCurve { .. }
                | Action::DrawRect { .. }
                | Action::DrawEllipse { .. }
                | Action::DrawPolygon { .. }
                | Action::Fill { .. }
                | Action::Airbrush { .. }
                | Action::Erase { .. }
                | Action::Text { .. }
        )
    }

    pub fn display_tool(&self) -> Option<Tool> {
        Some(match self {
            Action::DrawLine { .. } => Tool::Line,
            Action::DrawPolyline { width, brush, .. } => {
                if brush.is_some() || width.unwrap_or(1) > 1 {
                    Tool::Brush
                } else {
                    Tool::Pencil
                }
            }
            Action::DrawCurve { .. } => Tool::Curve,
            Action::DrawRect { rounded, .. } => {
                if rounded.unwrap_or(false) {
                    Tool::RoundRect
                } else {
                    Tool::Rect
                }
            }
            Action::DrawEllipse { .. } => Tool::Ellipse,
            Action::DrawPolygon { .. } => Tool::Polygon,
            Action::Fill { .. } => Tool::Fill,
            Action::Airbrush { .. } => Tool::Airbrush,
            Action::Erase { .. } => Tool::Eraser,
            Action::Text { .. } => Tool::Text,
            Action::Select { points: Some(_), .. } => Tool::FreeSelect,
            Action::Select { .. } => Tool::Select,
            _ => return None,
        })
    }
}

impl Editor {
    fn col(&self, c: &Option<ColorSpec>, def: Rgba) -> Result<Rgba, String> {
        match c {
            Some(s) => s.resolve(&self.palette),
            None => Ok(def),
        }
    }

    fn width_or(&self, w: Option<i32>) -> i32 {
        w.unwrap_or(self.opts.line_width).clamp(1, 64)
    }

    fn shape_colors(&self, color: &Option<ColorSpec>, fill: &Option<ColorSpec>, style: Option<FillStyle>, width: Option<i32>) -> Result<(Option<(Rgba, i32)>, Option<Rgba>), String> {
        let style = style.unwrap_or(if fill.is_some() { FillStyle::Both } else { FillStyle::Outline });
        let w = self.width_or(width);
        let stroke = self.col(color, self.primary)?;
        Ok(match style {
            FillStyle::Outline => (Some((stroke, w)), None),
            FillStyle::Both => (Some((stroke, w)), Some(self.col(fill, self.secondary)?)),
            FillStyle::Fill => (None, Some(match fill {
                Some(_) => self.col(fill, self.primary)?,
                None => stroke,
            })),
        })
    }

    fn ellipse_rect(x: Option<f64>, y: Option<f64>, w: Option<f64>, h: Option<f64>, cx: Option<f64>, cy: Option<f64>, rx: Option<f64>, ry: Option<f64>) -> Result<Rect, String> {
        if let (Some(cx), Some(cy), Some(rx)) = (cx, cy, rx) {
            let ry = ry.unwrap_or(rx);
            return Ok(Rect::new(n(cx - rx), n(cy - ry), n(cx + rx) + 1, n(cy + ry) + 1));
        }
        match (x, y, w, h) {
            (Some(x), Some(y), Some(w), Some(h)) => Ok(Rect::xywh(n(x), n(y), n(w), n(h))),
            _ => Err("give x, y, w, h (bounding box) or cx, cy, rx, ry (centre and radii)".into()),
        }
    }

    fn curve_points(x0: f64, y0: f64, x1: f64, y1: f64, cx1: f64, cy1: f64, cx2: Option<f64>, cy2: Option<f64>) -> Vec<Pt> {
        let c1 = (n(cx1), n(cy1));
        let c2 = match (cx2, cy2) {
            (Some(a), Some(b)) => (n(a), n(b)),
            _ => c1,
        };
        raster::bezier_points((n(x0), n(y0)), c1, c2, (n(x1), n(y1)))
    }

    pub fn anim_length(&self, a: &Action) -> f32 {
        match a {
            Action::DrawLine { x0, y0, x1, y1, .. } => ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt() as f32,
            Action::DrawPolyline { points, closed, .. } => {
                let mut p: Vec<Pt> = points.iter().map(|p| p.pt()).collect();
                if closed.unwrap_or(false) && !p.is_empty() {
                    p.push(p[0]);
                }
                path_len(&p)
            }
            Action::Erase { points, .. } => path_len(&points.iter().map(|p| p.pt()).collect::<Vec<_>>()),
            Action::DrawCurve { x0, y0, x1, y1, cx1, cy1, cx2, cy2, .. } => path_len(&Self::curve_points(*x0, *y0, *x1, *y1, *cx1, *cy1, *cx2, *cy2)),
            Action::DrawRect { w, h, .. } => (w.abs() + h.abs()) as f32,
            Action::DrawEllipse { x, y, w, h, cx, cy, rx, ry, .. } => Self::ellipse_rect(*x, *y, *w, *h, *cx, *cy, *rx, *ry).map(|r| (r.w() + r.h()) as f32).unwrap_or(0.0),
            Action::DrawPolygon { points, .. } => {
                let mut p: Vec<Pt> = points.iter().map(|p| p.pt()).collect();
                if !p.is_empty() {
                    p.push(p[0]);
                }
                path_len(&p)
            }
            Action::Text { text, .. } => text.chars().count() as f32 * 12.0,
            Action::Airbrush { count, .. } => count.unwrap_or(60) as f32 * 2.0,
            Action::Fill { .. } => 60.0,
            _ => 0.0,
        }
    }

    pub fn preview(&mut self, a: &Action, t: f32) -> Option<Pt> {
        if !a.is_drawing() {
            return None;
        }
        self.doc.revert();
        self.render_action(a, t.clamp(0.0, 1.0)).ok().and_then(|(p, _)| p)
    }

    pub fn begin_action(&mut self, a: &Action) {
        self.finish_interaction();
        if let Some(t) = a.display_tool() {
            self.set_tool(t);
        }
    }

    fn render_action(&mut self, a: &Action, t: f32) -> Result<(Option<Pt>, &'static str), String> {
        match a {
            Action::DrawLine { x0, y0, x1, y1, color, width } => {
                let c = self.col(color, self.primary)?;
                let pts = prefix(&[(n(*x0), n(*y0)), (n(*x1), n(*y1))], t);
                let st = Stamp::disc(self.width_or(*width));
                raster::stamp_path(&mut self.doc.canvas, &pts, &st, c);
                Ok((pts.last().copied(), "Line"))
            }
            Action::DrawPolyline { points, color, width, brush, closed } => {
                let c = self.col(color, self.primary)?;
                let mut all: Vec<Pt> = points.iter().map(|p| p.pt()).collect();
                if all.is_empty() {
                    return Err("points is empty".into());
                }
                if closed.unwrap_or(false) {
                    all.push(all[0]);
                }
                let w = width.unwrap_or(1).clamp(1, 64);
                let st = match brush {
                    Some(b) => Stamp::brush(*b, w),
                    None => Stamp::disc(w),
                };
                let pts = prefix(&all, t);
                raster::stamp_path(&mut self.doc.canvas, &pts, &st, c);
                Ok((pts.last().copied(), if w == 1 && brush.is_none() { "Pencil" } else { "Brush" }))
            }
            Action::DrawCurve { x0, y0, x1, y1, cx1, cy1, cx2, cy2, color, width } => {
                let c = self.col(color, self.primary)?;
                let all = Self::curve_points(*x0, *y0, *x1, *y1, *cx1, *cy1, *cx2, *cy2);
                let pts = prefix(&all, t);
                let st = Stamp::disc(self.width_or(*width));
                raster::stamp_path(&mut self.doc.canvas, &pts, &st, c);
                Ok((pts.last().copied(), "Curve"))
            }
            Action::DrawRect { x, y, w, h, color, fill, style, width, rounded } => {
                let (stroke, fillc) = self.shape_colors(color, fill, *style, *width)?;
                let full = Rect::xywh(n(*x), n(*y), n(*w), n(*h));
                let r = grow_rect(full, n(*x), n(*y), t);
                let kind = if rounded.unwrap_or(false) { ShapeKind::RoundRect } else { ShapeKind::Rect };
                raster::render_shape(&mut self.doc.canvas, kind, r, stroke, fillc);
                Ok((Some(far_corner(r, n(*x), n(*y))), if kind == ShapeKind::RoundRect { "Rounded Rectangle" } else { "Rectangle" }))
            }
            Action::DrawEllipse { x, y, w, h, cx, cy, rx, ry, color, fill, style, width } => {
                let (stroke, fillc) = self.shape_colors(color, fill, *style, *width)?;
                let full = Self::ellipse_rect(*x, *y, *w, *h, *cx, *cy, *rx, *ry)?;
                let r = grow_rect(full, full.x0, full.y0, t);
                raster::render_shape(&mut self.doc.canvas, ShapeKind::Ellipse, r, stroke, fillc);
                Ok((Some((r.x1 - 1, r.y1 - 1)), "Ellipse"))
            }
            Action::DrawPolygon { points, color, fill, style, width } => {
                let (stroke, fillc) = self.shape_colors(color, fill, *style, *width)?;
                let pts: Vec<Pt> = points.iter().map(|p| p.pt()).collect();
                if pts.len() < 2 {
                    return Err("a polygon needs at least 3 points".into());
                }
                if t < 1.0 {
                    let mut closed = pts.clone();
                    closed.push(pts[0]);
                    let part = prefix(&closed, t);
                    let (c, w) = stroke.unwrap_or((fillc.unwrap_or(self.primary), 1));
                    raster::stamp_path(&mut self.doc.canvas, &part, &Stamp::disc(w), c);
                    return Ok((part.last().copied(), "Polygon"));
                }
                raster::render_polygon(&mut self.doc.canvas, &pts, stroke, fillc);
                Ok((Some(pts[0]), "Polygon"))
            }
            Action::Fill { x, y, color, tolerance } => {
                let c = self.col(color, self.primary)?;
                let p = (n(*x), n(*y));
                if !self.doc.canvas.in_bounds(p.0, p.1) {
                    return Err(format!("({}, {}) is outside the {}x{} canvas", p.0, p.1, self.doc.canvas.width(), self.doc.canvas.height()));
                }
                if t >= 1.0 {
                    flood_fill(&mut self.doc.canvas, p.0, p.1, c, tolerance.unwrap_or(self.opts.tolerance));
                }
                Ok((Some(p), "Fill With Color"))
            }
            Action::Airbrush { x, y, size, count, color } => {
                let c = self.col(color, self.primary)?;
                let d = size.unwrap_or(self.opts.airbrush).clamp(2, 200);
                let total = count.unwrap_or(60).min(100_000);
                let k = ((total as f32) * t).round() as u32;
                let mut rng = self.rng;
                raster::spray(&mut self.doc.canvas, n(*x), n(*y), d, k, c, &mut rng);
                if t >= 1.0 {
                    self.rng = rng;
                }
                Ok((Some((n(*x), n(*y))), "Airbrush"))
            }
            Action::Erase { points, size, color_only } => {
                let all: Vec<Pt> = points.iter().map(|p| p.pt()).collect();
                if all.is_empty() {
                    return Err("points is empty".into());
                }
                let pts = prefix(&all, t);
                let st = Stamp::square(size.unwrap_or(self.opts.eraser).clamp(1, 200));
                let (from, to) = (self.primary, self.secondary);
                if color_only.unwrap_or(false) {
                    let cv = &mut self.doc.canvas;
                    let mut last = pts[0];
                    for &p in &pts {
                        raster::bresenham(last, p, |x, y| {
                            for &(dx, dy) in &st.offsets {
                                if cv.get(x + dx, y + dy) == Some(from) {
                                    cv.put_raw(x + dx, y + dy, to);
                                }
                            }
                            cv.mark(st.bbox.translate(x, y));
                        });
                        last = p;
                    }
                } else {
                    raster::stamp_path(&mut self.doc.canvas, &pts, &st, to);
                }
                Ok((pts.last().copied(), "Eraser"))
            }
            Action::Text { x, y, text, size, font, color, bold, italic, opaque, background, wrap } => {
                let c = self.col(color, self.primary)?;
                let bg = if opaque.unwrap_or(false) || background.is_some() { Some(self.col(background, self.secondary)?) } else { None };
                let style = &self.opts.text;
                let fam = font.clone().unwrap_or_else(|| style.family.clone());
                let sz = size.unwrap_or(style.size).clamp(4.0, 400.0);
                let f = self.fonts.font(&fam, bold.unwrap_or(style.bold), italic.unwrap_or(style.italic)).ok_or("no usable system font found")?;
                let count = text.chars().count();
                let k = ((count as f32) * t).ceil() as usize;
                let shown: String = text.chars().take(k).collect();
                let r = draw_text(&mut self.doc.canvas, &f, n(*x), n(*y), &shown, sz, c, bg, *wrap, None);
                Ok((Some((r.x1, r.y0 + r.h() / 2)), "Text"))
            }
            _ => Err("not a drawing action".into()),
        }
    }

    pub fn run(&mut self, a: &Action) -> Result<Reply, String> {
        if a.is_drawing() {
            self.begin_action(a);
            self.doc.revert();
            let res = self.render_action(a, 1.0);
            match res {
                Ok((_, label)) => {
                    self.doc.commit(label);
                    let msg = format!("ok: {}", a.name());
                    self.status = msg.clone();
                    return Ok(Reply::text(msg));
                }
                Err(e) => {
                    self.doc.revert();
                    return Err(e);
                }
            }
        }
        let r = self.run_other(a);
        if let Ok(rep) = &r {
            self.status = rep.text.lines().next().unwrap_or("").chars().take(120).collect();
        }
        r
    }

    fn run_other(&mut self, a: &Action) -> Result<Reply, String> {
        match a {
            Action::NewCanvas { width, height, color } => {
                let bg = self.col(color, WHITE)?;
                if *width < 1 || *height < 1 || *width > crate::canvas::MAX_SIDE || *height > crate::canvas::MAX_SIDE {
                    return Err(format!("width and height must be 1..={}", crate::canvas::MAX_SIDE));
                }
                self.new_image(*width, *height, bg);
                let (w, h) = self.doc.canvas.size();
                Ok(Reply::text(format!("ok: new {w}x{h} canvas filled with {}", to_hex(bg))))
            }
            Action::SetColor { color, which } => {
                let c = color.resolve(&self.palette)?;
                match which.unwrap_or_default() {
                    Which::Primary => self.primary = c,
                    Which::Secondary => self.secondary = c,
                }
                Ok(Reply::text(format!("ok: {} colour is {}", if which.unwrap_or_default() == Which::Primary { "primary" } else { "secondary" }, to_hex(c))))
            }
            Action::SetTool { name, width, size, brush, fill_style, transparent, font, font_size, tolerance } => {
                let t = Tool::from_id(name).ok_or_else(|| format!("unknown tool {name:?}; tools: {}", Tool::ALL.iter().map(|t| t.id()).collect::<Vec<_>>().join(", ")))?;
                self.finish_interaction();
                self.set_tool(t);
                if let Some(w) = width {
                    self.opts.line_width = (*w).clamp(1, 64);
                }
                if let Some(s) = size {
                    match t {
                        Tool::Eraser => self.opts.eraser = (*s).clamp(1, 200),
                        Tool::Airbrush => self.opts.airbrush = (*s).clamp(2, 200),
                        Tool::Magnifier => self.opts.magnify = (*s).clamp(1, 32),
                        Tool::Brush => {
                            let shape = brush.unwrap_or(BRUSHES[self.opts.brush].0);
                            self.opts.brush = nearest_brush(shape, *s);
                        }
                        _ => self.opts.line_width = (*s).clamp(1, 64),
                    }
                } else if let Some(b) = brush {
                    self.opts.brush = nearest_brush(*b, BRUSHES[self.opts.brush].1);
                }
                if let Some(f) = fill_style {
                    self.opts.fill_style = *f;
                }
                if let Some(tr) = transparent {
                    self.opts.transparent = *tr;
                }
                if let Some(f) = font {
                    self.opts.text.family = f.clone();
                }
                if let Some(s) = font_size {
                    self.opts.text.size = s.clamp(4.0, 400.0);
                }
                if let Some(tl) = tolerance {
                    self.opts.tolerance = *tl;
                }
                Ok(Reply::text(format!("ok: tool is {}", t.id())))
            }
            Action::Select { x, y, w, h, points, all } => {
                self.begin_action(a);
                if all.unwrap_or(false) {
                    self.select_all();
                    let (cw, ch) = self.doc.canvas.size();
                    return Ok(Reply::text(format!("ok: selected the whole {cw}x{ch} canvas")));
                }
                if let Some(p) = points {
                    let pts: Vec<Pt> = p.iter().map(|q| q.pt()).collect();
                    if pts.len() < 3 {
                        return Err("free-form select needs at least 3 points".into());
                    }
                    if !self.select_free(&pts) {
                        return Err("the shape does not touch the canvas".into());
                    }
                } else {
                    let (Some(x), Some(y), Some(w), Some(h)) = (x, y, w, h) else {
                        return Err("give x, y, w, h, or points, or all: true".into());
                    };
                    if !self.select_rect(Rect::xywh(n(*x), n(*y), n(*w), n(*h))) {
                        return Err("the rectangle does not touch the canvas".into());
                    }
                }
                let r = self.doc.sel().map(|s| s.rect()).unwrap_or_default();
                Ok(Reply::text(format!("ok: selected {}x{} at ({}, {})", r.w(), r.h(), r.x0, r.y0)))
            }
            Action::Selection { op, x, y, dx, dy, transparent } => {
                self.finish_interaction();
                if let Some(t) = transparent {
                    self.opts.transparent = *t;
                }
                match op {
                    SelOp::Move | SelOp::Duplicate => {
                        let s = self.doc.sel().map(|s| (s.x, s.y)).ok_or("nothing is selected; call select first")?;
                        let tx = x.map(n).unwrap_or(s.0) + dx.map(n).unwrap_or(0);
                        let ty = y.map(n).unwrap_or(s.1) + dy.map(n).unwrap_or(0);
                        if !self.tool.is_select() {
                            self.tool = Tool::Select;
                        }
                        self.move_selection_to(tx, ty, *op == SelOp::Duplicate);
                        Ok(Reply::text(format!("ok: selection at ({tx}, {ty})")))
                    }
                    SelOp::Delete => {
                        if !self.delete_selection() {
                            return Err("nothing is selected".into());
                        }
                        Ok(Reply::text("ok: selection cleared to the secondary colour"))
                    }
                    SelOp::Copy => {
                        let c = self.copy_selection().ok_or("nothing is selected")?;
                        let msg = format!("ok: copied {}x{}", c.width(), c.height());
                        self.clip = Some(c);
                        Ok(Reply::text(msg))
                    }
                    SelOp::Cut => {
                        let c = self.cut_selection().ok_or("nothing is selected")?;
                        let msg = format!("ok: cut {}x{}", c.width(), c.height());
                        self.clip = Some(c);
                        Ok(Reply::text(msg))
                    }
                    SelOp::Paste => {
                        let c = self.clip.clone().ok_or("the clipboard is empty; copy or cut first")?;
                        let at = (x.map(n).unwrap_or(0), y.map(n).unwrap_or(0));
                        self.paste(c, at);
                        Ok(Reply::text(format!("ok: pasted at ({}, {}); it floats until you deselect", at.0, at.1)))
                    }
                    SelOp::Crop => {
                        if !self.crop_to_selection() {
                            return Err("nothing is selected".into());
                        }
                        let (w, h) = self.doc.canvas.size();
                        Ok(Reply::text(format!("ok: canvas cropped to {w}x{h}")))
                    }
                    SelOp::Deselect => {
                        self.drop_selection();
                        Ok(Reply::text("ok: deselected"))
                    }
                }
            }
            Action::Image { op, percent_x, percent_y, width, height, degrees_x, degrees_y, color } => {
                self.finish_interaction();
                let target = if self.doc.sel().is_some() { "selection" } else { "image" };
                match op {
                    ImageOp::FlipHorizontal => self.transform(Xform::FlipH)?,
                    ImageOp::FlipVertical => self.transform(Xform::FlipV)?,
                    ImageOp::Rotate90 => self.transform(Xform::Rot90)?,
                    ImageOp::Rotate180 => self.transform(Xform::Rot180)?,
                    ImageOp::Rotate270 => self.transform(Xform::Rot270)?,
                    ImageOp::Stretch => {
                        let (w, h) = match self.doc.sel() {
                            Some(s) => s.img.size(),
                            None => self.doc.canvas.size(),
                        };
                        let nw = width.unwrap_or_else(|| (w as f64 * percent_x.unwrap_or(100.0) / 100.0).round() as i32).max(1);
                        let nh = height.unwrap_or_else(|| (h as f64 * percent_y.unwrap_or(100.0) / 100.0).round() as i32).max(1);
                        self.transform(Xform::Resize(nw as usize, nh as usize))?;
                    }
                    ImageOp::Skew => self.transform(Xform::Skew(degrees_x.unwrap_or(0.0), degrees_y.unwrap_or(0.0)))?,
                    ImageOp::Invert => self.invert_colors(),
                    ImageOp::CanvasSize => {
                        let (w, h) = self.doc.canvas.size();
                        self.set_canvas_size(width.unwrap_or(w), height.unwrap_or(h));
                    }
                    ImageOp::Clear => {
                        if let Some(c) = color {
                            let c = c.resolve(&self.palette)?;
                            let keep = self.secondary;
                            self.secondary = c;
                            self.clear_image();
                            self.secondary = keep;
                        } else {
                            self.clear_image();
                        }
                    }
                }
                let (w, h) = self.doc.canvas.size();
                let t = if matches!(op, ImageOp::CanvasSize | ImageOp::Clear) { "image" } else { target };
                Ok(Reply::text(format!("ok: {} applied to the {t}; canvas is {w}x{h}", serde_json::to_value(op).unwrap().as_str().unwrap())))
            }
            Action::Undo { steps } => {
                let mut done = Vec::new();
                for _ in 0..steps.unwrap_or(1).max(1) {
                    match self.undo() {
                        Some(l) => done.push(l),
                        None => break,
                    }
                }
                if done.is_empty() {
                    return Err("nothing to undo".into());
                }
                Ok(Reply::text(format!("ok: undid {}", done.join(", "))))
            }
            Action::Redo { steps } => {
                let mut done = Vec::new();
                for _ in 0..steps.unwrap_or(1).max(1) {
                    match self.redo() {
                        Some(l) => done.push(l),
                        None => break,
                    }
                }
                if done.is_empty() {
                    return Err("nothing to redo".into());
                }
                Ok(Reply::text(format!("ok: redid {}", done.join(", "))))
            }
            Action::Save { path } => {
                self.finish_interaction();
                let p = expand(path);
                io::save(&self.flattened(), &p)?;
                self.mark_saved(p.clone());
                Ok(Reply::text(format!("ok: saved {}", p.display())))
            }
            Action::Open { path } => {
                let p = expand(path);
                let c = io::load(&p)?;
                let (w, h) = c.size();
                self.load(c, Some(p.clone()));
                Ok(Reply::text(format!("ok: opened {} ({w}x{h})", p.display())))
            }
            Action::GetCanvasPng { x, y, w, h, scale, grid } => {
                let flat = self.flattened();
                let (cw, ch) = flat.size();
                let r = Rect::xywh(x.unwrap_or(0), y.unwrap_or(0), w.unwrap_or(cw), h.unwrap_or(ch)).intersect(&flat.bounds());
                if r.is_empty() {
                    return Err("that region is outside the canvas".into());
                }
                let mut img = flat.crop(r);
                let mut s = scale.unwrap_or(1).clamp(1, 16) as i32;
                while s > 1 && (img.width() as i64 * s as i64) * (img.height() as i64 * s as i64) > 16_000_000 {
                    s -= 1;
                }
                if s > 1 {
                    img = crate::transform::transform_canvas(&img, Xform::Resize((img.width() * s) as usize, (img.height() * s) as usize), WHITE);
                }
                if let Some(g) = grid {
                    if *g >= 4 {
                        draw_grid(&mut img, *g, s, r.x0, r.y0);
                    }
                }
                let png = io::encode_png(&img);
                Ok(Reply {
                    text: format!("canvas {cw}x{ch}; this image shows x {}..{}, y {}..{} at scale {s}{}", r.x0, r.x1, r.y0, r.y1, if grid.is_some() { format!("; grid lines every {} px", grid.unwrap()) } else { String::new() }),
                    png: Some(png),
                })
            }
            Action::GetState { x, y } => {
                let (w, h) = self.doc.canvas.size();
                let sel = self.doc.sel().map(|s| {
                    let r = s.rect();
                    json!({"x": r.x0, "y": r.y0, "w": r.w(), "h": r.h(), "floating": s.floating, "free_form": s.mask.is_some()})
                });
                let mut v = json!({
                    "width": w,
                    "height": h,
                    "tool": self.tool.id(),
                    "primary": to_hex(self.primary),
                    "secondary": to_hex(self.secondary),
                    "line_width": self.opts.line_width,
                    "fill_style": self.opts.fill_style,
                    "transparent_selection": self.opts.transparent,
                    "selection": sel,
                    "can_undo": self.doc.can_undo(),
                    "can_redo": self.doc.can_redo(),
                    "file": self.path.as_ref().map(|p| p.display().to_string()),
                    "modified": self.modified(),
                });
                if let (Some(px), Some(py)) = (x, y) {
                    let c = self.flattened().get(*px, *py).ok_or("that pixel is outside the canvas")?;
                    v["pixel"] = json!({"x": px, "y": py, "color": to_hex(c)});
                }
                Ok(Reply::text(serde_json::to_string_pretty(&v).unwrap()))
            }
            Action::Wait { ms } => Ok(Reply::text(format!("ok: waited {ms} ms"))),
            _ => Err("unsupported action".into()),
        }
    }
}

fn grow_rect(full: Rect, ax: i32, ay: i32, t: f32) -> Rect {
    if t >= 1.0 {
        return full;
    }
    let ex = if ax == full.x0 { full.x1 - 1 } else { full.x0 };
    let ey = if ay == full.y0 { full.y1 - 1 } else { full.y0 };
    let ax = if ax == full.x0 { full.x0 } else { full.x1 - 1 };
    let ay = if ay == full.y0 { full.y0 } else { full.y1 - 1 };
    let cx = ax + ((ex - ax) as f32 * t).round() as i32;
    let cy = ay + ((ey - ay) as f32 * t).round() as i32;
    Rect::corners((ax, ay), (cx, cy))
}

fn far_corner(r: Rect, ax: i32, ay: i32) -> Pt {
    (if ax == r.x0 { r.x1 - 1 } else { r.x0 }, if ay == r.y0 { r.y1 - 1 } else { r.y0 })
}

fn nearest_brush(shape: BrushShape, size: i32) -> usize {
    BRUSHES.iter().enumerate().filter(|(_, b)| b.0 == shape).min_by_key(|(_, b)| (b.1 - size).abs()).map(|(i, _)| i).unwrap_or(1)
}

fn expand(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") {
        if let Some(h) = std::env::var_os("HOME") {
            return PathBuf::from(h).join(rest);
        }
    }
    PathBuf::from(p)
}

fn draw_grid(img: &mut Canvas, step: i32, scale: i32, ox: i32, oy: i32) {
    let (w, h) = img.size();
    let tint = [255, 0, 160, 255];
    for x in 0..w {
        let cx = ox + x / scale;
        if cx % step == 0 && x % scale == 0 {
            for y in 0..h {
                img.blend_raw(x, y, tint, 90);
            }
        }
    }
    for y in 0..h {
        let cy = oy + y / scale;
        if cy % step == 0 && y % scale == 0 {
            for x in 0..w {
                img.blend_raw(x, y, tint, 90);
            }
        }
    }
}
