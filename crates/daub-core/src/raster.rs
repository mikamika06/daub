use crate::canvas::{Canvas, Rect};
use crate::color::Rgba;
use serde::{Deserialize, Serialize};

pub type Pt = (i32, i32);

pub fn bresenham(a: Pt, b: Pt, mut f: impl FnMut(i32, i32)) {
    let (mut x0, mut y0) = a;
    let (x1, y1) = b;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        f(x0, y0);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

pub fn bresenham4(a: Pt, b: Pt, mut f: impl FnMut(i32, i32)) {
    let (mut x0, mut y0) = a;
    let (x1, y1) = b;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    f(x0, y0);
    while x0 != x1 || y0 != y1 {
        let e2 = 2 * err;
        if e2 - dy > dx - e2 {
            err += dy;
            x0 += sx;
        } else {
            err += dx;
            y0 += sy;
        }
        f(x0, y0);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BrushShape {
    #[default]
    Round,
    Square,
    Forward,
    Back,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stamp {
    pub offsets: Vec<Pt>,
    pub bbox: Rect,
    pub four: bool,
}

impl Stamp {
    pub fn from_offsets(offsets: Vec<Pt>, four: bool) -> Stamp {
        let mut bbox = Rect::default();
        for &(x, y) in &offsets {
            bbox = bbox.union(&Rect::new(x, y, x + 1, y + 1));
        }
        Stamp { offsets, bbox, four }
    }

    pub fn dot() -> Stamp {
        Stamp::from_offsets(vec![(0, 0)], false)
    }

    pub fn square(n: i32) -> Stamp {
        let n = n.max(1);
        let s = -(n / 2);
        let mut v = Vec::new();
        for y in s..s + n {
            for x in s..s + n {
                v.push((x, y));
            }
        }
        Stamp::from_offsets(v, false)
    }

    pub fn disc(d: i32) -> Stamp {
        let d = d.max(1);
        let r = d as f64 / 2.0;
        let s = -(d / 2);
        let mut v = Vec::new();
        for y in 0..d {
            for x in 0..d {
                let fx = x as f64 + 0.5 - r;
                let fy = y as f64 + 0.5 - r;
                if fx * fx + fy * fy <= r * r + 0.3 {
                    v.push((x + s, y + s));
                }
            }
        }
        Stamp::from_offsets(v, false)
    }

    pub fn slash(n: i32, forward: bool) -> Stamp {
        let n = n.max(1);
        let s = -(n / 2);
        let v = (0..n).map(|i| if forward { (s + i, -(s + i)) } else { (s + i, s + i) }).collect();
        Stamp::from_offsets(v, true)
    }

    pub fn brush(shape: BrushShape, size: i32) -> Stamp {
        match shape {
            BrushShape::Round => Stamp::disc(size),
            BrushShape::Square => Stamp::square(size),
            BrushShape::Forward => Stamp::slash(size, true),
            BrushShape::Back => Stamp::slash(size, false),
        }
    }

    pub fn draw(&self, cv: &mut Canvas, x: i32, y: i32, c: Rgba) {
        for &(dx, dy) in &self.offsets {
            cv.put_raw(x + dx, y + dy, c);
        }
        cv.mark(self.bbox.translate(x, y));
    }
}

pub fn stamp_line(cv: &mut Canvas, a: Pt, b: Pt, stamp: &Stamp, c: Rgba) {
    if stamp.offsets.len() == 1 && stamp.offsets[0] == (0, 0) {
        bresenham(a, b, |x, y| cv.put_raw(x, y, c));
        cv.mark(Rect::corners(a, b));
        return;
    }
    if stamp.four {
        bresenham4(a, b, |x, y| stamp.draw(cv, x, y, c));
    } else {
        bresenham(a, b, |x, y| stamp.draw(cv, x, y, c));
    }
}

pub fn stamp_path(cv: &mut Canvas, pts: &[Pt], stamp: &Stamp, c: Rgba) {
    match pts.len() {
        0 => {}
        1 => stamp.draw(cv, pts[0].0, pts[0].1, c),
        _ => {
            for w in pts.windows(2) {
                stamp_line(cv, w[0], w[1], stamp, c);
            }
        }
    }
}

pub fn line(cv: &mut Canvas, a: Pt, b: Pt, width: i32, c: Rgba) {
    stamp_line(cv, a, b, &Stamp::disc(width), c);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FillStyle {
    #[default]
    Outline,
    Both,
    Fill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    Rect,
    Ellipse,
    RoundRect,
}

pub const ROUND_CORNER: i32 = 16;

pub type Row = (i32, i32, i32);

fn ellipse_outline(x0: i64, y0: i64, x1: i64, y1: i64, mut plot: impl FnMut(i64, i64)) {
    let (mut x0, mut y0, mut x1, mut y1) = (x0, y0, x1, y1);
    let mut a = (x1 - x0).abs();
    let b = (y1 - y0).abs();
    let mut b1 = b & 1;
    let mut dx = 4 * (1 - a) * b * b;
    let mut dy = 4 * (b1 + 1) * a * a;
    let mut err = dx + dy + b1 * a * a;
    if x0 > x1 {
        x0 = x1;
        x1 += a;
    }
    if y0 > y1 {
        y0 = y1;
    }
    y0 += (b + 1) / 2;
    y1 = y0 - b1;
    a *= 8 * a;
    b1 = 8 * b * b;
    loop {
        plot(x1, y0);
        plot(x0, y0);
        plot(x0, y1);
        plot(x1, y1);
        let e2 = 2 * err;
        if e2 <= dy {
            y0 += 1;
            y1 -= 1;
            dy += a;
            err += dy;
        }
        if e2 >= dx || 2 * err > dy {
            x0 += 1;
            x1 -= 1;
            dx += b1;
            err += dx;
        }
        if x0 > x1 {
            break;
        }
    }
    while y0 - y1 <= b {
        plot(x0 - 1, y0);
        plot(x1 + 1, y0);
        y0 += 1;
        plot(x0 - 1, y1);
        plot(x1 + 1, y1);
        y1 -= 1;
    }
}

fn ellipse_rows(r: Rect) -> Vec<Row> {
    if r.is_empty() {
        return Vec::new();
    }
    if r.w() <= 2 || r.h() <= 2 {
        return rect_rows(r);
    }
    let h = r.h() as usize;
    let mut lo = vec![i32::MAX; h];
    let mut hi = vec![i32::MIN; h];
    ellipse_outline(r.x0 as i64, r.y0 as i64, (r.x1 - 1) as i64, (r.y1 - 1) as i64, |x, y| {
        let iy = y - r.y0 as i64;
        if iy >= 0 && (iy as usize) < h {
            let i = iy as usize;
            lo[i] = lo[i].min(x as i32);
            hi[i] = hi[i].max(x as i32);
        }
    });
    let mut rows = Vec::with_capacity(h);
    for i in 0..h {
        if lo[i] <= hi[i] {
            rows.push((r.y0 + i as i32, lo[i].max(r.x0), hi[i].min(r.x1 - 1)));
        }
    }
    rows
}

fn rect_rows(r: Rect) -> Vec<Row> {
    if r.is_empty() {
        return Vec::new();
    }
    (r.y0..r.y1).map(|y| (y, r.x0, r.x1 - 1)).collect()
}

fn round_rect_rows(r: Rect, corner: i32) -> Vec<Row> {
    if r.is_empty() {
        return Vec::new();
    }
    let d = corner.min(r.w()).min(r.h());
    if d <= 2 {
        return rect_rows(r);
    }
    let er = ellipse_rows(Rect::new(0, 0, d, d));
    let mut table = vec![(0, d - 1); d as usize];
    for &(y, a, b) in &er {
        table[y as usize] = (a, b);
    }
    let half = d / 2;
    let mut rows = Vec::with_capacity(r.h() as usize);
    for y in r.y0..r.y1 {
        let top = y - r.y0;
        let bottom = r.y1 - 1 - y;
        let ey = if top < half {
            Some(top)
        } else if bottom < half {
            Some(d - 1 - bottom)
        } else {
            None
        };
        match ey {
            Some(ey) => {
                let (a, b) = table[ey as usize];
                rows.push((y, r.x0 + a, r.x1 - 1 - (d - 1 - b)));
            }
            None => rows.push((y, r.x0, r.x1 - 1)),
        }
    }
    rows
}

pub fn shape_rows(kind: ShapeKind, r: Rect, corner: i32) -> Vec<Row> {
    match kind {
        ShapeKind::Rect => rect_rows(r),
        ShapeKind::Ellipse => ellipse_rows(r),
        ShapeKind::RoundRect => round_rect_rows(r, corner),
    }
}

pub fn boundary_rows(rows: &[Row]) -> Vec<Row> {
    let mut out = Vec::new();
    for (i, &(y, a, b)) in rows.iter().enumerate() {
        let prev = if i > 0 && rows[i - 1].0 == y - 1 { Some(rows[i - 1]) } else { None };
        let next = if i + 1 < rows.len() && rows[i + 1].0 == y + 1 { Some(rows[i + 1]) } else { None };
        match (prev, next) {
            (Some(p), Some(n)) => {
                let ia = (a + 1).max(p.1).max(n.1);
                let ib = (b - 1).min(p.2).min(n.2);
                if ia > ib {
                    out.push((y, a, b));
                } else {
                    out.push((y, a, ia - 1));
                    out.push((y, ib + 1, b));
                }
            }
            _ => out.push((y, a, b)),
        }
    }
    out
}

fn rows_bbox(rows: &[Row]) -> Rect {
    let mut r = Rect::default();
    for &(y, a, b) in rows {
        if a <= b {
            r = r.union(&Rect::new(a, y, b + 1, y + 1));
        }
    }
    r
}

pub fn paint_rows(cv: &mut Canvas, rows: &[Row], c: Rgba) {
    for &(y, a, b) in rows {
        cv.span_raw(y, a, b, c);
    }
    cv.mark(rows_bbox(rows));
}

fn ring_rows(outer: &[Row], inner: &[Row]) -> Vec<Row> {
    let mut out = Vec::new();
    let first = inner.first().map(|r| r.0).unwrap_or(0);
    for &(y, a, b) in outer {
        let idx = y - first;
        let ir = if !inner.is_empty() && idx >= 0 && (idx as usize) < inner.len() && inner[idx as usize].0 == y { Some(inner[idx as usize]) } else { None };
        match ir {
            Some((_, ia, ib)) if ia <= ib => {
                if a <= ia - 1 {
                    out.push((y, a, ia - 1));
                }
                if ib + 1 <= b {
                    out.push((y, ib + 1, b));
                }
            }
            _ => out.push((y, a, b)),
        }
    }
    out
}

pub fn render_shape(cv: &mut Canvas, kind: ShapeKind, r: Rect, stroke: Option<(Rgba, i32)>, fill: Option<Rgba>) {
    render_shape_corner(cv, kind, r, ROUND_CORNER, stroke, fill);
}

pub fn render_shape_corner(cv: &mut Canvas, kind: ShapeKind, r: Rect, corner: i32, stroke: Option<(Rgba, i32)>, fill: Option<Rgba>) {
    if r.is_empty() {
        return;
    }
    if let Some(fc) = fill {
        let rows = shape_rows(kind, r, corner);
        paint_rows(cv, &rows, fc);
    }
    if let Some((sc, w)) = stroke {
        let outer = shape_rows(kind, r, corner);
        let edge = boundary_rows(&outer);
        paint_rows(cv, &edge, sc);
        if w > 1 {
            let inner = shape_rows(kind, r.inset(w), (corner - 2 * w).max(0));
            let ring = ring_rows(&outer, &inner);
            paint_rows(cv, &ring, sc);
        }
    }
}

pub fn polygon_rows(pts: &[Pt]) -> Vec<Row> {
    if pts.len() < 3 {
        return Vec::new();
    }
    let ymin = pts.iter().map(|p| p.1).min().unwrap();
    let ymax = pts.iter().map(|p| p.1).max().unwrap();
    let mut rows = Vec::new();
    let mut xs: Vec<f64> = Vec::new();
    for y in ymin..=ymax {
        let cy = y as f64 + 0.5;
        xs.clear();
        for i in 0..pts.len() {
            let (ax, ay) = (pts[i].0 as f64 + 0.5, pts[i].1 as f64 + 0.5);
            let j = (i + 1) % pts.len();
            let (bx, by) = (pts[j].0 as f64 + 0.5, pts[j].1 as f64 + 0.5);
            if (ay > cy) != (by > cy) {
                xs.push(ax + (cy - ay) * (bx - ax) / (by - ay));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for pair in xs.chunks_exact(2) {
            let a = (pair[0] - 0.5).ceil() as i32;
            let b = (pair[1] - 0.5).floor() as i32;
            if a <= b {
                rows.push((y, a, b));
            }
        }
    }
    rows
}

pub fn render_polygon(cv: &mut Canvas, pts: &[Pt], stroke: Option<(Rgba, i32)>, fill: Option<Rgba>) {
    if pts.is_empty() {
        return;
    }
    if let Some(fc) = fill {
        let rows = polygon_rows(pts);
        paint_rows(cv, &rows, fc);
        if stroke.is_none() {
            let mut closed = pts.to_vec();
            closed.push(pts[0]);
            stamp_path(cv, &closed, &Stamp::dot(), fc);
        }
    }
    if let Some((sc, w)) = stroke {
        let mut closed = pts.to_vec();
        closed.push(pts[0]);
        stamp_path(cv, &closed, &Stamp::disc(w), sc);
    }
}

pub fn bezier_points(p0: Pt, p1: Pt, p2: Pt, p3: Pt) -> Vec<Pt> {
    let f = |p: Pt| (p.0 as f64, p.1 as f64);
    let (a, b, c, d) = (f(p0), f(p1), f(p2), f(p3));
    let dist = |u: (f64, f64), v: (f64, f64)| ((u.0 - v.0).powi(2) + (u.1 - v.1).powi(2)).sqrt();
    let len = dist(a, b) + dist(b, c) + dist(c, d);
    let n = ((len / 2.0).ceil() as usize).clamp(2, 4000);
    let mut out: Vec<Pt> = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f64 / n as f64;
        let u = 1.0 - t;
        let x = u * u * u * a.0 + 3.0 * u * u * t * b.0 + 3.0 * u * t * t * c.0 + t * t * t * d.0;
        let y = u * u * u * a.1 + 3.0 * u * u * t * b.1 + 3.0 * u * t * t * c.1 + t * t * t * d.1;
        let p = (x.round() as i32, y.round() as i32);
        if out.last() != Some(&p) {
            out.push(p);
        }
    }
    out
}

pub fn rng_next(state: &mut u64) -> u64 {
    let mut x = *state;
    if x == 0 {
        x = 0x9E37_79B9_7F4A_7C15;
    }
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

pub fn spray(cv: &mut Canvas, cx: i32, cy: i32, diameter: i32, count: u32, c: Rgba, rng: &mut u64) {
    let r = (diameter.max(1) / 2).max(1);
    let span = (2 * r + 1) as u64;
    for _ in 0..count {
        loop {
            let dx = (rng_next(rng) % span) as i32 - r;
            let dy = (rng_next(rng) % span) as i32 - r;
            if dx * dx + dy * dy <= r * r {
                cv.put_raw(cx + dx, cy + dy, c);
                break;
            }
        }
    }
    cv.mark(Rect::new(cx - r, cy - r, cx + r + 1, cy + r + 1));
}

pub fn constrain_45(a: Pt, p: Pt) -> Pt {
    let dx = p.0 - a.0;
    let dy = p.1 - a.1;
    let (adx, ady) = (dx.abs(), dy.abs());
    if adx * 2 < ady {
        (a.0, p.1)
    } else if ady * 2 < adx {
        (p.0, a.1)
    } else {
        let m = adx.max(ady);
        (a.0 + m * dx.signum(), a.1 + m * dy.signum())
    }
}

pub fn constrain_square(a: Pt, p: Pt) -> Pt {
    let dx = p.0 - a.0;
    let dy = p.1 - a.1;
    let m = dx.abs().max(dy.abs());
    let sx = if dx < 0 { -1 } else { 1 };
    let sy = if dy < 0 { -1 } else { 1 };
    (a.0 + m * sx, a.1 + m * sy)
}

pub fn path_mask(pts: &[Pt]) -> Option<(Rect, Vec<bool>)> {
    if pts.is_empty() {
        return None;
    }
    let mut bb = Rect::default();
    for &(x, y) in pts {
        bb = bb.union(&Rect::new(x, y, x + 1, y + 1));
    }
    let (w, h) = (bb.w() as usize, bb.h() as usize);
    let mut mask = vec![false; w * h];
    for (y, a, b) in polygon_rows(pts) {
        let row = (y - bb.y0) as usize * w;
        for x in a..=b {
            mask[row + (x - bb.x0) as usize] = true;
        }
    }
    let mut closed = pts.to_vec();
    closed.push(pts[0]);
    for win in closed.windows(2) {
        bresenham(win[0], win[1], |x, y| {
            mask[(y - bb.y0) as usize * w + (x - bb.x0) as usize] = true;
        });
    }
    Some((bb, mask))
}
