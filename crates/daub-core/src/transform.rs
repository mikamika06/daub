use crate::canvas::{Canvas, clamp_size};
use crate::color::{Rgba, invert};

#[derive(Clone, Debug, PartialEq)]
pub struct Grid<T> {
    pub w: usize,
    pub h: usize,
    pub data: Vec<T>,
}

impl<T: Copy> Grid<T> {
    pub fn new(w: usize, h: usize, data: Vec<T>) -> Self {
        assert_eq!(w * h, data.len());
        Grid { w, h, data }
    }

    pub fn flip_h(&self) -> Self {
        let mut out = Vec::with_capacity(self.data.len());
        for y in 0..self.h {
            let row = &self.data[y * self.w..(y + 1) * self.w];
            out.extend(row.iter().rev());
        }
        Grid::new(self.w, self.h, out)
    }

    pub fn flip_v(&self) -> Self {
        let mut out = Vec::with_capacity(self.data.len());
        for y in (0..self.h).rev() {
            out.extend_from_slice(&self.data[y * self.w..(y + 1) * self.w]);
        }
        Grid::new(self.w, self.h, out)
    }

    pub fn rot90(&self) -> Self {
        let (w, h) = (self.w, self.h);
        let mut out = Vec::with_capacity(self.data.len());
        for ny in 0..w {
            for nx in 0..h {
                out.push(self.data[(h - 1 - nx) * w + ny]);
            }
        }
        Grid::new(h, w, out)
    }

    pub fn rot180(&self) -> Self {
        let mut out = self.data.clone();
        out.reverse();
        Grid::new(self.w, self.h, out)
    }

    pub fn rot270(&self) -> Self {
        let (w, h) = (self.w, self.h);
        let mut out = Vec::with_capacity(self.data.len());
        for ny in 0..w {
            for nx in 0..h {
                out.push(self.data[nx * w + (w - 1 - ny)]);
            }
        }
        Grid::new(h, w, out)
    }

    pub fn resize(&self, nw: usize, nh: usize) -> Self {
        let nw = nw.max(1);
        let nh = nh.max(1);
        let mut out = Vec::with_capacity(nw * nh);
        for y in 0..nh {
            let sy = (y * self.h / nh).min(self.h - 1);
            for x in 0..nw {
                let sx = (x * self.w / nw).min(self.w - 1);
                out.push(self.data[sy * self.w + sx]);
            }
        }
        Grid::new(nw, nh, out)
    }

    pub fn skew(&self, h_deg: f64, v_deg: f64, bg: T) -> Self {
        let mut g = self.clone();
        let th = h_deg.clamp(-89.0, 89.0).to_radians().tan();
        if th.abs() > 1e-9 {
            let extra = ((g.h.saturating_sub(1)) as f64 * th.abs()).round() as usize;
            let nw = g.w + extra;
            let mut out = vec![bg; nw * g.h];
            for y in 0..g.h {
                let shift = if th >= 0.0 { ((g.h - 1 - y) as f64 * th).round() as usize } else { (y as f64 * -th).round() as usize };
                out[y * nw + shift..y * nw + shift + g.w].copy_from_slice(&g.data[y * g.w..(y + 1) * g.w]);
            }
            g = Grid::new(nw, g.h, out);
        }
        let tv = v_deg.clamp(-89.0, 89.0).to_radians().tan();
        if tv.abs() > 1e-9 {
            let extra = ((g.w.saturating_sub(1)) as f64 * tv.abs()).round() as usize;
            let nh = g.h + extra;
            let mut out = vec![bg; g.w * nh];
            for x in 0..g.w {
                let shift = if tv >= 0.0 { ((g.w - 1 - x) as f64 * tv).round() as usize } else { (x as f64 * -tv).round() as usize };
                for y in 0..g.h {
                    out[(y + shift) * g.w + x] = g.data[y * g.w + x];
                }
            }
            g = Grid::new(g.w, nh, out);
        }
        g
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flip {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Xform {
    FlipH,
    FlipV,
    Rot90,
    Rot180,
    Rot270,
    Resize(usize, usize),
    Skew(f64, f64),
}

impl Xform {
    pub fn apply<T: Copy>(&self, g: &Grid<T>, bg: T) -> Grid<T> {
        match *self {
            Xform::FlipH => g.flip_h(),
            Xform::FlipV => g.flip_v(),
            Xform::Rot90 => g.rot90(),
            Xform::Rot180 => g.rot180(),
            Xform::Rot270 => g.rot270(),
            Xform::Resize(w, h) => {
                let (w, h) = clamp_size(w as i32, h as i32);
                g.resize(w as usize, h as usize)
            }
            Xform::Skew(a, b) => g.skew(a, b, bg),
        }
    }

    pub fn result_size(&self, w: usize, h: usize) -> (usize, usize) {
        match *self {
            Xform::Rot90 | Xform::Rot270 => (h, w),
            Xform::Resize(nw, nh) => {
                let (a, b) = clamp_size(nw as i32, nh as i32);
                (a as usize, b as usize)
            }
            Xform::Skew(a, b) => {
                let th = a.clamp(-89.0, 89.0).to_radians().tan().abs();
                let w2 = w + ((h.saturating_sub(1)) as f64 * th).round() as usize;
                let tv = b.clamp(-89.0, 89.0).to_radians().tan().abs();
                (w2, h + ((w2.saturating_sub(1)) as f64 * tv).round() as usize)
            }
            _ => (w, h),
        }
    }
}

pub fn canvas_grid(cv: &Canvas) -> Grid<Rgba> {
    Grid::new(cv.width() as usize, cv.height() as usize, cv.pixels().to_vec())
}

pub fn grid_canvas(g: Grid<Rgba>) -> Canvas {
    Canvas::from_pixels(g.w as i32, g.h as i32, g.data)
}

pub fn transform_canvas(cv: &Canvas, x: Xform, bg: Rgba) -> Canvas {
    grid_canvas(x.apply(&canvas_grid(cv), bg))
}

pub fn invert_canvas(cv: &mut Canvas) {
    for p in cv.pixels_mut() {
        *p = invert(*p);
    }
}
