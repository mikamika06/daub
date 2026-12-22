use crate::canvas::{Canvas, Rect};
use crate::color::Rgba;
use crate::transform::{Grid, Xform, canvas_grid, grid_canvas};

#[derive(Clone, Debug, PartialEq)]
pub struct Selection {
    pub x: i32,
    pub y: i32,
    pub img: Canvas,
    pub mask: Option<Vec<bool>>,
    pub floating: bool,
    pub origin: Rect,
}

impl Selection {
    pub fn rect(&self) -> Rect {
        Rect::xywh(self.x, self.y, self.img.width(), self.img.height())
    }

    pub fn inside(&self, x: i32, y: i32) -> bool {
        self.rect().contains(x, y)
    }

    pub fn masked(&self, ix: i32, iy: i32) -> bool {
        match &self.mask {
            Some(m) => m[(iy * self.img.width() + ix) as usize],
            None => true,
        }
    }

    pub fn lift_from(cv: &Canvas, r: Rect, mask: Option<Vec<bool>>, mask_rect: Rect) -> Option<Selection> {
        let clip = r.intersect(&cv.bounds());
        if clip.is_empty() {
            return None;
        }
        let img = cv.crop(clip);
        let mask = mask.map(|m| {
            let mw = mask_rect.w();
            let mut out = Vec::with_capacity(clip.area() as usize);
            for y in clip.y0..clip.y1 {
                for x in clip.x0..clip.x1 {
                    out.push(m[((y - mask_rect.y0) * mw + (x - mask_rect.x0)) as usize]);
                }
            }
            out
        });
        if let Some(m) = &mask {
            if !m.iter().any(|&b| b) {
                return None;
            }
        }
        Some(Selection { x: clip.x0, y: clip.y0, img, mask, floating: false, origin: clip })
    }

    pub fn refreshed(&self, cv: &Canvas) -> Selection {
        let mut s = self.clone();
        if !self.floating {
            let img = cv.crop(self.origin);
            if img.size() == self.img.size() {
                s.img = img;
            }
        }
        s
    }

    pub fn clear_origin(&self, cv: &mut Canvas, bg: Rgba) {
        let r = self.origin;
        match &self.mask {
            None => cv.fill_rect(r, bg),
            Some(m) => {
                let w = r.w();
                for y in 0..r.h() {
                    for x in 0..w {
                        if m[(y * w + x) as usize] {
                            cv.put_raw(r.x0 + x, r.y0 + y, bg);
                        }
                    }
                }
                cv.mark(r);
            }
        }
    }

    pub fn stamp(&self, cv: &mut Canvas, key: Option<Rgba>) {
        let w = self.img.width();
        let h = self.img.height();
        for iy in 0..h {
            let cy = self.y + iy;
            if cy < 0 || cy >= cv.height() {
                continue;
            }
            for ix in 0..w {
                if !self.masked(ix, iy) {
                    continue;
                }
                let c = self.img.at(ix, iy);
                if Some(c) == key {
                    continue;
                }
                cv.put_raw(self.x + ix, cy, c);
            }
        }
        cv.mark(self.rect());
    }

    pub fn flattened(&self, bg: Rgba) -> Canvas {
        match &self.mask {
            None => self.img.clean_clone(),
            Some(m) => {
                let px = self.img.pixels().iter().zip(m).map(|(&c, &k)| if k { c } else { bg }).collect();
                Canvas::from_pixels(self.img.width(), self.img.height(), px)
            }
        }
    }

    pub fn transformed(&self, x: Xform, bg: Rgba) -> Selection {
        let img = grid_canvas(x.apply(&canvas_grid(&self.img), bg));
        let mask = match &self.mask {
            Some(m) => Some(x.apply(&Grid::new(self.img.width() as usize, self.img.height() as usize, m.clone()), false).data),
            None => match x {
                Xform::Skew(_, _) => {
                    let g = Grid::new(self.img.width() as usize, self.img.height() as usize, vec![true; self.img.pixels().len()]);
                    Some(x.apply(&g, false).data)
                }
                _ => None,
            },
        };
        Selection { x: self.x, y: self.y, img, mask, floating: true, origin: self.origin }
    }
}
