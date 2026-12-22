use crate::canvas::{Canvas, Rect};
use crate::color::{DEFAULT_PALETTE, Rgba, WHITE, BLACK};
use crate::doc::Doc;
use crate::fill::flood_fill;
use crate::raster::{self, BrushShape, FillStyle, Pt, ShapeKind, Stamp};
use crate::select::Selection;
use crate::text::{FontBook, TextStyle, draw_text};
use crate::transform::{Xform, invert_canvas, transform_canvas};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    FreeSelect,
    Select,
    Eraser,
    Fill,
    Picker,
    Magnifier,
    Pencil,
    Brush,
    Airbrush,
    Text,
    Line,
    Curve,
    Rect,
    Polygon,
    Ellipse,
    RoundRect,
}

impl Tool {
    pub const ALL: [Tool; 16] = [
        Tool::FreeSelect,
        Tool::Select,
        Tool::Eraser,
        Tool::Fill,
        Tool::Picker,
        Tool::Magnifier,
        Tool::Pencil,
        Tool::Brush,
        Tool::Airbrush,
        Tool::Text,
        Tool::Line,
        Tool::Curve,
        Tool::Rect,
        Tool::Polygon,
        Tool::Ellipse,
        Tool::RoundRect,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tool::FreeSelect => "Free-Form Select",
            Tool::Select => "Select",
            Tool::Eraser => "Eraser/Color Eraser",
            Tool::Fill => "Fill With Color",
            Tool::Picker => "Pick Color",
            Tool::Magnifier => "Magnifier",
            Tool::Pencil => "Pencil",
            Tool::Brush => "Brush",
            Tool::Airbrush => "Airbrush",
            Tool::Text => "Text",
            Tool::Line => "Line",
            Tool::Curve => "Curve",
            Tool::Rect => "Rectangle",
            Tool::Polygon => "Polygon",
            Tool::Ellipse => "Ellipse",
            Tool::RoundRect => "Rounded Rectangle",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Tool::FreeSelect => "Selects a free-form part of the picture to move, copy, or edit.",
            Tool::Select => "Selects a rectangular part of the picture to move, copy, or edit.",
            Tool::Eraser => "Erases with the background color. Right-drag swaps the foreground color for the background color.",
            Tool::Fill => "Fills an area with the current drawing color.",
            Tool::Picker => "Picks up a color from the picture for drawing.",
            Tool::Magnifier => "Changes the magnification.",
            Tool::Pencil => "Draws a free-form line one pixel wide.",
            Tool::Brush => "Draws using a brush with the selected shape and size.",
            Tool::Airbrush => "Draws using an airbrush of the selected size.",
            Tool::Text => "Inserts text into the picture.",
            Tool::Line => "Draws a straight line with the selected line width.",
            Tool::Curve => "Draws a curved line: drag a line, then click or drag twice to bend it.",
            Tool::Rect => "Draws a rectangle with the selected fill style.",
            Tool::Polygon => "Draws a polygon: drag the first side, click for more corners, double-click to close.",
            Tool::Ellipse => "Draws an ellipse with the selected fill style.",
            Tool::RoundRect => "Draws a rounded rectangle with the selected fill style.",
        }
    }

    pub fn id(self) -> String {
        serde_json::to_value(self).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
    }

    pub fn from_id(s: &str) -> Option<Tool> {
        let t = s.trim().to_ascii_lowercase().replace(['-', ' '], "_");
        let alias = match t.as_str() {
            "free_form_select" | "freeform_select" | "lasso" => "free_select",
            "rectangle_select" | "rect_select" | "selection" => "select",
            "colour_eraser" | "color_eraser" | "erase" => "eraser",
            "bucket" | "fill_with_color" | "paint_bucket" => "fill",
            "pick_color" | "eyedropper" | "color_picker" | "pick" => "picker",
            "zoom" | "magnify" => "magnifier",
            "spray" | "spraycan" => "airbrush",
            "rectangle" => "rect",
            "rounded_rectangle" | "rounded_rect" | "roundrect" => "round_rect",
            "circle" | "oval" => "ellipse",
            other => other,
        };
        serde_json::from_value(serde_json::Value::String(alias.to_string())).ok()
    }

    pub fn is_select(self) -> bool {
        matches!(self, Tool::Select | Tool::FreeSelect)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
}

pub const BRUSHES: [(BrushShape, i32); 12] = [
    (BrushShape::Round, 7),
    (BrushShape::Round, 4),
    (BrushShape::Round, 1),
    (BrushShape::Square, 8),
    (BrushShape::Square, 5),
    (BrushShape::Square, 2),
    (BrushShape::Forward, 8),
    (BrushShape::Forward, 5),
    (BrushShape::Forward, 2),
    (BrushShape::Back, 8),
    (BrushShape::Back, 5),
    (BrushShape::Back, 2),
];
pub const ERASER_SIZES: [i32; 4] = [4, 6, 8, 10];
pub const AIRBRUSH_SIZES: [i32; 3] = [9, 16, 24];
pub const LINE_WIDTHS: [i32; 5] = [1, 2, 3, 4, 5];
pub const MAGNIFY_LEVELS: [i32; 4] = [1, 2, 6, 8];
pub const TOLERANCES: [u8; 3] = [0, 24, 64];

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub brush: usize,
    pub eraser: i32,
    pub airbrush: i32,
    pub line_width: i32,
    pub fill_style: FillStyle,
    pub transparent: bool,
    pub magnify: i32,
    pub tolerance: u8,
    pub text: TextStyle,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            brush: 1,
            eraser: 8,
            airbrush: 9,
            line_width: 1,
            fill_style: FillStyle::Outline,
            transparent: false,
            magnify: 6,
            tolerance: 0,
            text: TextStyle::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    None,
    Zoom { level: i32, x: i32, y: i32 },
    ColorPicked,
}

#[derive(Clone, Debug)]
enum Drag {
    None,
    Stroke { button: Button, last: Pt },
    Shape { button: Button, anchor: Pt },
    Marquee { anchor: Pt, cur: Pt },
    Lasso { pts: Vec<Pt> },
    MoveSel { grab: Pt, start: Pt, smear: bool },
    Pick { button: Button },
    TextBox { anchor: Pt, cur: Pt },
}

#[derive(Clone, Debug)]
struct CurveState {
    button: Button,
    a: Pt,
    b: Pt,
    c1: Option<Pt>,
    c2: Option<Pt>,
    phase: u8,
}

#[derive(Clone, Debug)]
struct PolyState {
    button: Button,
    pts: Vec<Pt>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextState {
    pub rect: Rect,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overlay {
    pub marquee: Option<Rect>,
    pub lasso: Vec<Pt>,
    pub text_box: Option<Rect>,
    pub sel_rect: Option<Rect>,
    pub picked: Option<Rgba>,
}

pub struct Editor {
    pub doc: Doc,
    pub tool: Tool,
    pub prev_tool: Tool,
    pub primary: Rgba,
    pub secondary: Rgba,
    pub palette: Vec<Rgba>,
    pub opts: Options,
    pub fonts: FontBook,
    pub text: Option<TextState>,
    pub rng: u64,
    pub status: String,
    pub path: Option<PathBuf>,
    pub saved_revision: u64,
    pub clip: Option<Canvas>,
    drag: Drag,
    curve: Option<CurveState>,
    poly: Option<PolyState>,
    picked: Option<Rgba>,
    spray_acc: f32,
    hover: Pt,
}

fn dist2(a: Pt, b: Pt) -> i64 {
    let dx = (a.0 - b.0) as i64;
    let dy = (a.1 - b.1) as i64;
    dx * dx + dy * dy
}

impl Editor {
    pub fn new(w: i32, h: i32) -> Editor {
        Editor::with_doc(Doc::new(w, h, WHITE))
    }

    pub fn with_doc(doc: Doc) -> Editor {
        Editor {
            doc,
            tool: Tool::Pencil,
            prev_tool: Tool::Pencil,
            primary: BLACK,
            secondary: WHITE,
            palette: DEFAULT_PALETTE.to_vec(),
            opts: Options::default(),
            fonts: FontBook::new(),
            text: None,
            rng: 0x5EED_1234_ABCD_0001,
            status: String::new(),
            path: None,
            saved_revision: 0,
            clip: None,
            drag: Drag::None,
            curve: None,
            poly: None,
            picked: None,
            spray_acc: 0.0,
            hover: (0, 0),
        }
    }

    pub fn modified(&self) -> bool {
        self.doc.revision != self.saved_revision
    }

    pub fn key(&self) -> Option<Rgba> {
        if self.opts.transparent { Some(self.secondary) } else { None }
    }

    pub fn colors(&self, b: Button) -> (Rgba, Rgba) {
        match b {
            Button::Left => (self.primary, self.secondary),
            Button::Right => (self.secondary, self.primary),
        }
    }

    pub fn busy(&self) -> bool {
        !matches!(self.drag, Drag::None)
    }

    pub fn overlay(&self) -> Overlay {
        let mut o = Overlay { sel_rect: self.doc.sel().map(|s| s.rect()), picked: self.picked, ..Default::default() };
        match &self.drag {
            Drag::Marquee { anchor, cur } => o.marquee = Some(Rect::corners(*anchor, *cur)),
            Drag::Lasso { pts } => o.lasso = pts.clone(),
            Drag::TextBox { anchor, cur } => o.text_box = Some(Rect::corners(*anchor, *cur)),
            _ => {}
        }
        if let Some(t) = &self.text {
            o.text_box = Some(t.rect);
        }
        o
    }

    pub fn set_tool(&mut self, t: Tool) {
        if t == self.tool {
            return;
        }
        self.finish_interaction();
        if !t.is_select() {
            self.drop_selection();
        }
        self.prev_tool = self.tool;
        self.tool = t;
    }

    pub fn finish_interaction(&mut self) {
        if !matches!(self.drag, Drag::None) {
            self.drag = Drag::None;
            self.doc.revert();
        }
        if self.curve.is_some() {
            self.curve = None;
            self.doc.commit("Curve");
        }
        if self.poly.is_some() {
            self.close_polygon();
        }
        if self.text.is_some() {
            self.commit_text();
        }
    }

    pub fn cancel(&mut self) {
        self.drag = Drag::None;
        self.curve = None;
        self.poly = None;
        self.text = None;
        self.picked = None;
        self.doc.revert();
    }

    pub fn drop_selection(&mut self) {
        if self.doc.sel().is_none() {
            return;
        }
        let key = self.key();
        if let Some(s) = self.doc.take_sel() {
            if s.floating {
                s.stamp(&mut self.doc.canvas, key);
                self.doc.commit("Deselect");
            } else {
                self.doc.settle_selection();
            }
        }
    }

    fn stroke_seg(&mut self, a: Pt, b: Pt, button: Button) {
        let (fg, _) = self.colors(button);
        match self.tool {
            Tool::Pencil => raster::stamp_line(&mut self.doc.canvas, a, b, &Stamp::dot(), fg),
            Tool::Brush => {
                let (shape, size) = BRUSHES[self.opts.brush.min(BRUSHES.len() - 1)];
                raster::stamp_line(&mut self.doc.canvas, a, b, &Stamp::brush(shape, size), fg);
            }
            Tool::Eraser => {
                let st = Stamp::square(self.opts.eraser);
                match button {
                    Button::Left => {
                        let bg = self.secondary;
                        raster::stamp_line(&mut self.doc.canvas, a, b, &st, bg);
                    }
                    Button::Right => {
                        let (from, to) = (self.primary, self.secondary);
                        let cv = &mut self.doc.canvas;
                        raster::bresenham(a, b, |x, y| {
                            for &(dx, dy) in &st.offsets {
                                if cv.get(x + dx, y + dy) == Some(from) {
                                    cv.put_raw(x + dx, y + dy, to);
                                }
                            }
                            cv.mark(st.bbox.translate(x, y));
                        });
                    }
                }
            }
            Tool::Airbrush => {
                let d = self.opts.airbrush;
                let n = (d as u32).max(4) / 2;
                raster::spray(&mut self.doc.canvas, b.0, b.1, d, n, fg, &mut self.rng);
            }
            _ => {}
        }
    }

    fn shape_kind(t: Tool) -> Option<ShapeKind> {
        match t {
            Tool::Rect => Some(ShapeKind::Rect),
            Tool::Ellipse => Some(ShapeKind::Ellipse),
            Tool::RoundRect => Some(ShapeKind::RoundRect),
            _ => None,
        }
    }

    pub fn style_colors(&self, button: Button, style: FillStyle) -> (Option<(Rgba, i32)>, Option<Rgba>) {
        let (fg, bg) = self.colors(button);
        let w = self.opts.line_width.max(1);
        match style {
            FillStyle::Outline => (Some((fg, w)), None),
            FillStyle::Both => (Some((fg, w)), Some(bg)),
            FillStyle::Fill => (None, Some(fg)),
        }
    }

    fn draw_drag_shape(&mut self, button: Button, anchor: Pt, p: Pt, m: Mods) {
        self.doc.revert();
        match self.tool {
            Tool::Line => {
                let p = if m.shift { raster::constrain_45(anchor, p) } else { p };
                let (fg, _) = self.colors(button);
                raster::line(&mut self.doc.canvas, anchor, p, self.opts.line_width, fg);
            }
            t => {
                if let Some(kind) = Self::shape_kind(t) {
                    let p = if m.shift { raster::constrain_square(anchor, p) } else { p };
                    let (stroke, fill) = self.style_colors(button, self.opts.fill_style);
                    raster::render_shape(&mut self.doc.canvas, kind, Rect::corners(anchor, p), stroke, fill);
                }
            }
        }
    }

    fn draw_curve(&mut self) {
        let Some(cs) = self.curve.clone() else { return };
        self.doc.revert();
        let (fg, _) = self.colors(cs.button);
        let w = self.opts.line_width;
        let pts = match (cs.c1, cs.c2) {
            (None, _) => vec![cs.a, cs.b],
            (Some(c1), None) => raster::bezier_points(cs.a, c1, c1, cs.b),
            (Some(c1), Some(c2)) => raster::bezier_points(cs.a, c1, c2, cs.b),
        };
        raster::stamp_path(&mut self.doc.canvas, &pts, &Stamp::disc(w), fg);
    }

    fn draw_poly_preview(&mut self) {
        let Some(ps) = self.poly.clone() else { return };
        self.doc.revert();
        let (fg, _) = self.colors(ps.button);
        raster::stamp_path(&mut self.doc.canvas, &ps.pts, &Stamp::disc(self.opts.line_width), fg);
    }

    fn close_polygon(&mut self) {
        let Some(mut ps) = self.poly.take() else { return };
        self.doc.revert();
        ps.pts.dedup();
        if ps.pts.len() >= 2 {
            let (stroke, fill) = self.style_colors(ps.button, self.opts.fill_style);
            if ps.pts.len() >= 3 {
                raster::render_polygon(&mut self.doc.canvas, &ps.pts, stroke, fill);
            } else {
                let (fg, _) = self.colors(ps.button);
                raster::line(&mut self.doc.canvas, ps.pts[0], ps.pts[1], self.opts.line_width, fg);
            }
        }
        self.doc.commit("Polygon");
    }

    pub fn render_text_preview(&mut self) {
        let Some(t) = self.text.clone() else { return };
        self.doc.revert();
        let style = self.opts.text.clone();
        let fg = self.primary;
        let bg = if self.opts.transparent { None } else { Some(self.secondary) };
        if let Some(font) = self.fonts.font(&style.family, style.bold, style.italic) {
            let r = draw_text(&mut self.doc.canvas, &font, t.rect.x0, t.rect.y0, &t.text, style.size, fg, bg, Some(t.rect.w().max(8)), bg.map(|_| t.rect), style.underline);
            if let Some(tt) = &mut self.text {
                tt.rect = tt.rect.union(&Rect::new(r.x0, r.y0, tt.rect.x1, r.y1));
            }
        }
    }

    pub fn text_caret(&mut self) -> Option<Rect> {
        let t = self.text.as_ref()?;
        let style = self.opts.text.clone();
        let font = self.fonts.font(&style.family, style.bold, style.italic)?;
        let c = crate::text::caret(&font, &t.text, style.size, Some(t.rect.w().max(8)));
        Some(Rect::xywh(t.rect.x0 + c.x, t.rect.y0 + c.y, 1, c.h))
    }

    pub fn commit_text(&mut self) {
        if let Some(t) = self.text.clone() {
            if t.text.is_empty() {
                self.doc.revert();
            } else {
                self.render_text_preview();
                self.doc.commit("Text");
            }
        }
        self.text = None;
    }

    pub fn text_insert(&mut self, s: &str) {
        if let Some(t) = &mut self.text {
            t.text.push_str(s);
            self.render_text_preview();
        }
    }

    pub fn text_backspace(&mut self) {
        if let Some(t) = &mut self.text {
            t.text.pop();
            self.render_text_preview();
        }
    }

    pub fn pointer_down(&mut self, p: Pt, b: Button, m: Mods, clicks: u8) -> Event {
        self.hover = p;
        match self.tool {
            Tool::Pencil | Tool::Brush | Tool::Eraser | Tool::Airbrush => {
                self.doc.revert();
                self.drag = Drag::Stroke { button: b, last: p };
                self.spray_acc = 0.0;
                self.stroke_seg(p, p, b);
            }
            Tool::Fill => {
                let (fg, _) = self.colors(b);
                flood_fill(&mut self.doc.canvas, p.0, p.1, fg, self.opts.tolerance);
                self.doc.commit("Fill With Color");
            }
            Tool::Picker => {
                self.drag = Drag::Pick { button: b };
                self.picked = self.doc.flattened(self.key()).get(p.0, p.1);
            }
            Tool::Magnifier => {
                return Event::Zoom { level: self.opts.magnify, x: p.0, y: p.1 };
            }
            Tool::Line | Tool::Rect | Tool::Ellipse | Tool::RoundRect => {
                self.drag = Drag::Shape { button: b, anchor: p };
                self.draw_drag_shape(b, p, p, m);
            }
            Tool::Curve => {
                match &mut self.curve {
                    None => self.curve = Some(CurveState { button: b, a: p, b: p, c1: None, c2: None, phase: 0 }),
                    Some(cs) => {
                        if cs.phase == 1 {
                            cs.c1 = Some(p);
                        } else {
                            cs.c2 = Some(p);
                        }
                    }
                }
                self.drag = Drag::Shape { button: b, anchor: p };
                self.draw_curve();
            }
            Tool::Polygon => {
                match &mut self.poly {
                    None => self.poly = Some(PolyState { button: b, pts: vec![p, p] }),
                    Some(ps) => {
                        if clicks >= 2 || (ps.pts.len() >= 3 && dist2(p, ps.pts[0]) <= 9) {
                            self.close_polygon();
                            return Event::None;
                        }
                        ps.pts.push(p);
                    }
                }
                self.drag = Drag::Shape { button: b, anchor: p };
                self.draw_poly_preview();
            }
            Tool::Text => {
                if let Some(t) = &self.text {
                    if t.rect.contains(p.0, p.1) {
                        return Event::None;
                    }
                    self.commit_text();
                }
                self.drag = Drag::TextBox { anchor: p, cur: p };
            }
            Tool::Select | Tool::FreeSelect => {
                let inside = self.doc.sel().map(|s| s.inside(p.0, p.1) && s.masked(p.0 - s.x, p.1 - s.y)).unwrap_or(false);
                if inside {
                    let bg = self.secondary;
                    let mut lift = None;
                    if let Some(s) = self.current_sel() {
                        if !s.floating {
                            lift = Some(s);
                        }
                    }
                    if let Some(s) = lift {
                        if !m.ctrl {
                            s.clear_origin(&mut self.doc.canvas, bg);
                        }
                        if let Some(sm) = self.doc.sel_mut() {
                            sm.floating = true;
                        }
                    } else if m.ctrl {
                        let key = self.key();
                        if let Some(s) = self.doc.sel() {
                            let s = s.clone();
                            s.stamp(&mut self.doc.canvas, key);
                        }
                    }
                    let s = self.doc.sel().unwrap();
                    self.drag = Drag::MoveSel { grab: p, start: (s.x, s.y), smear: m.shift };
                } else {
                    self.drop_selection();
                    self.drag = if self.tool == Tool::Select { Drag::Marquee { anchor: p, cur: p } } else { Drag::Lasso { pts: vec![p] } };
                }
            }
        }
        Event::None
    }

    pub fn pointer_move(&mut self, p: Pt, m: Mods) {
        self.hover = p;
        match self.drag.clone() {
            Drag::None => {}
            Drag::Stroke { button, last } => {
                if last != p {
                    self.stroke_seg(last, p, button);
                    self.drag = Drag::Stroke { button, last: p };
                }
            }
            Drag::Shape { button, anchor } => match self.tool {
                Tool::Curve => {
                    if let Some(cs) = &mut self.curve {
                        match cs.phase {
                            0 => cs.b = p,
                            1 => cs.c1 = Some(p),
                            _ => cs.c2 = Some(p),
                        }
                    }
                    self.draw_curve();
                }
                Tool::Polygon => {
                    if let Some(ps) = &mut self.poly {
                        let n = ps.pts.len();
                        let q = if m.shift && n >= 2 { raster::constrain_45(ps.pts[n - 2], p) } else { p };
                        ps.pts[n - 1] = q;
                    }
                    self.draw_poly_preview();
                }
                _ => self.draw_drag_shape(button, anchor, p, m),
            },
            Drag::Marquee { anchor, .. } => self.drag = Drag::Marquee { anchor, cur: p },
            Drag::Lasso { mut pts } => {
                if pts.last() != Some(&p) {
                    pts.push(p);
                }
                self.drag = Drag::Lasso { pts };
            }
            Drag::MoveSel { grab, start, smear } => {
                if smear {
                    let key = self.key();
                    if let Some(s) = self.doc.sel() {
                        let s = s.clone();
                        s.stamp(&mut self.doc.canvas, key);
                    }
                }
                if let Some(s) = self.doc.sel_mut() {
                    s.x = start.0 + p.0 - grab.0;
                    s.y = start.1 + p.1 - grab.1;
                }
                self.doc.canvas.mark_display(Rect::new(0, 0, 0, 0));
            }
            Drag::Pick { .. } => {
                self.picked = self.doc.flattened(self.key()).get(p.0, p.1).or(self.picked);
            }
            Drag::TextBox { anchor, .. } => self.drag = Drag::TextBox { anchor, cur: p },
        }
    }

    pub fn pointer_up(&mut self, p: Pt, m: Mods) -> Event {
        self.pointer_move(p, m);
        let drag = std::mem::replace(&mut self.drag, Drag::None);
        match drag {
            Drag::None => {}
            Drag::Stroke { .. } => {
                let label = self.tool.label();
                self.doc.commit(label);
            }
            Drag::Shape { button, anchor } => match self.tool {
                Tool::Curve => {
                    let done = if let Some(cs) = &mut self.curve {
                        cs.phase += 1;
                        cs.phase >= 3
                    } else {
                        false
                    };
                    if done {
                        self.draw_curve();
                        self.curve = None;
                        self.doc.commit("Curve");
                    }
                }
                Tool::Polygon => {}
                _ => {
                    self.draw_drag_shape(button, anchor, p, m);
                    let label = self.tool.label();
                    self.doc.commit(label);
                }
            },
            Drag::Marquee { anchor, cur } => {
                let r = Rect::corners(anchor, cur);
                if r.w() > 1 || r.h() > 1 {
                    self.select_rect(r);
                }
            }
            Drag::Lasso { pts } => {
                if pts.len() >= 3 {
                    self.select_free(&pts);
                }
            }
            Drag::MoveSel { .. } => {
                self.doc.commit("Move Selection");
            }
            Drag::Pick { button } => {
                if let Some(c) = self.picked.take() {
                    match button {
                        Button::Left => self.primary = c,
                        Button::Right => self.secondary = c,
                    }
                }
                let back = if self.prev_tool == Tool::Picker { Tool::Pencil } else { self.prev_tool };
                self.tool = back;
                self.prev_tool = Tool::Picker;
                return Event::ColorPicked;
            }
            Drag::TextBox { anchor, cur } => {
                let mut r = Rect::corners(anchor, cur);
                if r.w() < 16 || r.h() < 8 {
                    let lh = (self.opts.text.size * 1.25).ceil() as i32;
                    r = Rect::xywh(anchor.0, anchor.1, r.w().max(200), r.h().max(lh));
                }
                self.text = Some(TextState { rect: r, text: String::new() });
                self.render_text_preview();
            }
        }
        Event::None
    }

    pub fn tick(&mut self, dt: f32) {
        if self.tool != Tool::Airbrush {
            return;
        }
        if let Drag::Stroke { button, last } = self.drag {
            let d = self.opts.airbrush;
            let area = (d * d) as f32 * 0.785;
            self.spray_acc += area * 2.0 * dt;
            let n = self.spray_acc.floor() as u32;
            if n > 0 {
                self.spray_acc -= n as f32;
                let (fg, _) = self.colors(button);
                raster::spray(&mut self.doc.canvas, last.0, last.1, d, n, fg, &mut self.rng);
            }
        }
    }

    pub fn select_rect(&mut self, r: Rect) -> bool {
        self.finish_interaction();
        self.drop_selection();
        match Selection::lift_from(&self.doc.canvas, r, None, r) {
            Some(s) => {
                self.doc.set_sel(Some(s));
                self.doc.commit("Select");
                true
            }
            None => false,
        }
    }

    pub fn select_free(&mut self, pts: &[Pt]) -> bool {
        self.finish_interaction();
        self.drop_selection();
        let Some((bb, mask)) = raster::path_mask(pts) else { return false };
        match Selection::lift_from(&self.doc.canvas, bb, Some(mask), bb) {
            Some(s) => {
                self.doc.set_sel(Some(s));
                self.doc.commit("Free-Form Select");
                true
            }
            None => false,
        }
    }

    pub fn select_all(&mut self) {
        if self.tool != Tool::Select {
            self.set_tool(Tool::Select);
        }
        let b = self.doc.canvas.bounds();
        self.select_rect(b);
    }

    pub fn move_selection_to(&mut self, x: i32, y: i32, copy: bool) -> bool {
        self.finish_interaction();
        let bg = self.secondary;
        let key = self.key();
        let Some(s) = self.current_sel() else { return false };
        if !s.floating {
            if !copy {
                s.clear_origin(&mut self.doc.canvas, bg);
            }
        } else if copy {
            s.stamp(&mut self.doc.canvas, key);
        }
        if let Some(sm) = self.doc.sel_mut() {
            sm.floating = true;
            sm.x = x;
            sm.y = y;
        }
        self.doc.commit("Move Selection");
        true
    }

    pub fn delete_selection(&mut self) -> bool {
        self.finish_interaction();
        let bg = self.secondary;
        let Some(s) = self.doc.take_sel() else { return false };
        if !s.floating {
            s.clear_origin(&mut self.doc.canvas, bg);
        }
        self.doc.commit("Clear Selection");
        true
    }

    pub fn copy_selection(&self) -> Option<Canvas> {
        self.current_sel().map(|s| s.flattened(self.secondary))
    }

    pub fn cut_selection(&mut self) -> Option<Canvas> {
        let c = self.copy_selection()?;
        self.delete_selection();
        Some(c)
    }

    pub fn paste(&mut self, img: Canvas, at: Pt) {
        self.finish_interaction();
        self.drop_selection();
        if !self.tool.is_select() {
            self.prev_tool = self.tool;
            self.tool = Tool::Select;
        }
        let (w, h) = img.size();
        let mut img = img;
        img.take_touched();
        let s = Selection { x: at.0, y: at.1, img, mask: None, floating: true, origin: Rect::xywh(at.0, at.1, w, h) };
        self.doc.set_sel(Some(s));
        self.doc.commit("Paste");
    }

    pub fn crop_to_selection(&mut self) -> bool {
        self.finish_interaction();
        let Some(s) = self.current_sel() else { return false };
        let img = s.flattened(self.secondary);
        self.doc.set_sel(None);
        self.doc.replace_canvas(img);
        self.doc.commit("Crop");
        true
    }

    pub fn transform(&mut self, x: Xform) -> Result<(), String> {
        self.finish_interaction();
        let bg = self.secondary;
        if let Some(s) = self.current_sel() {
            let (nw, nh) = x.result_size(s.img.width() as usize, s.img.height() as usize);
            if (nw as i64) * (nh as i64) > crate::canvas::MAX_PIXELS || nw as i32 > crate::canvas::MAX_SIDE || nh as i32 > crate::canvas::MAX_SIDE {
                return Err("result would be too large".into());
            }
            if !s.floating {
                s.clear_origin(&mut self.doc.canvas, bg);
            }
            let t = s.transformed(x, bg);
            self.doc.set_sel(Some(t));
        } else {
            let (w, h) = self.doc.canvas.size();
            let (nw, nh) = x.result_size(w as usize, h as usize);
            if (nw as i64) * (nh as i64) > crate::canvas::MAX_PIXELS || nw as i32 > crate::canvas::MAX_SIDE || nh as i32 > crate::canvas::MAX_SIDE {
                return Err("result would be too large".into());
            }
            let c = transform_canvas(&self.doc.canvas, x, bg);
            self.doc.replace_canvas(c);
        }
        let label = match x {
            Xform::FlipH => "Flip Horizontal",
            Xform::FlipV => "Flip Vertical",
            Xform::Rot90 | Xform::Rot180 | Xform::Rot270 => "Rotate",
            Xform::Resize(..) => "Stretch",
            Xform::Skew(..) => "Skew",
        };
        self.doc.commit(label);
        Ok(())
    }

    pub fn invert_colors(&mut self) {
        self.finish_interaction();
        if let Some(mut s) = self.current_sel() {
            if !s.floating {
                s.clear_origin(&mut self.doc.canvas, self.secondary);
                s.floating = true;
            }
            invert_canvas(&mut s.img);
            self.doc.set_sel(Some(s));
        } else {
            invert_canvas(&mut self.doc.canvas);
        }
        self.doc.commit("Invert Colors");
    }

    pub fn set_canvas_size(&mut self, w: i32, h: i32) {
        self.finish_interaction();
        self.drop_selection();
        let c = self.doc.canvas.resized_canvas(w, h, self.secondary);
        self.doc.replace_canvas(c);
        self.doc.commit("Attributes");
    }

    pub fn clear_image(&mut self) {
        self.finish_interaction();
        self.doc.set_sel(None);
        let bg = self.secondary;
        self.doc.canvas.fill_all(bg);
        self.doc.commit("Clear Image");
    }

    pub fn undo(&mut self) -> Option<String> {
        self.drag = Drag::None;
        self.curve = None;
        self.poly = None;
        self.text = None;
        self.doc.undo()
    }

    pub fn redo(&mut self) -> Option<String> {
        self.drag = Drag::None;
        self.curve = None;
        self.poly = None;
        self.text = None;
        self.doc.redo()
    }

    pub fn new_image(&mut self, w: i32, h: i32, bg: Rgba) {
        self.cancel();
        self.doc = Doc::new(w, h, bg);
        self.path = None;
        self.saved_revision = self.doc.revision;
    }

    pub fn load(&mut self, cv: Canvas, path: Option<PathBuf>) {
        self.cancel();
        self.doc = Doc::from_canvas(cv);
        self.path = path;
        self.saved_revision = self.doc.revision;
    }

    pub fn flattened(&self) -> Canvas {
        self.doc.flattened(self.key())
    }

    pub fn mark_saved(&mut self, path: PathBuf) {
        self.path = Some(path);
        self.saved_revision = self.doc.revision;
    }

    pub fn current_sel(&self) -> Option<Selection> {
        self.doc.sel().map(|s| s.refreshed(&self.doc.canvas))
    }

    pub fn hover(&self) -> Pt {
        self.hover
    }
}
