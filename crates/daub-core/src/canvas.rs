use crate::color::Rgba;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Rect {
    pub const fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
        Rect { x0, y0, x1, y1 }
    }

    pub fn xywh(x: i32, y: i32, w: i32, h: i32) -> Rect {
        let (x0, x1) = if w >= 0 { (x, x + w) } else { (x + w, x) };
        let (y0, y1) = if h >= 0 { (y, y + h) } else { (y + h, y) };
        Rect::new(x0, y0, x1, y1)
    }

    pub fn corners(a: (i32, i32), b: (i32, i32)) -> Rect {
        Rect::new(a.0.min(b.0), a.1.min(b.1), a.0.max(b.0) + 1, a.1.max(b.1) + 1)
    }

    pub fn w(&self) -> i32 {
        self.x1 - self.x0
    }

    pub fn h(&self) -> i32 {
        self.y1 - self.y0
    }

    pub fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }

    pub fn area(&self) -> i64 {
        if self.is_empty() { 0 } else { self.w() as i64 * self.h() as i64 }
    }

    pub fn union(&self, o: &Rect) -> Rect {
        if self.is_empty() {
            return *o;
        }
        if o.is_empty() {
            return *self;
        }
        Rect::new(self.x0.min(o.x0), self.y0.min(o.y0), self.x1.max(o.x1), self.y1.max(o.y1))
    }

    pub fn intersect(&self, o: &Rect) -> Rect {
        Rect::new(self.x0.max(o.x0), self.y0.max(o.y0), self.x1.min(o.x1), self.y1.min(o.y1))
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }

    pub fn inset(&self, n: i32) -> Rect {
        Rect::new(self.x0 + n, self.y0 + n, self.x1 - n, self.y1 - n)
    }

    pub fn translate(&self, dx: i32, dy: i32) -> Rect {
        Rect::new(self.x0 + dx, self.y0 + dy, self.x1 + dx, self.y1 + dy)
    }
}

pub fn grow(acc: &mut Option<Rect>, r: Rect) {
    if r.is_empty() {
        return;
    }
    *acc = Some(match acc {
        Some(a) => a.union(&r),
        None => r,
    });
}

pub const MAX_SIDE: i32 = 16384;
pub const MAX_PIXELS: i64 = 120_000_000;

#[derive(Clone, Debug)]
pub struct Canvas {
    w: i32,
    h: i32,
    px: Vec<Rgba>,
    dirty: Option<Rect>,
    touched: Option<Rect>,
}

impl PartialEq for Canvas {
    fn eq(&self, o: &Canvas) -> bool {
        self.w == o.w && self.h == o.h && self.px == o.px
    }
}

pub fn clamp_size(w: i32, h: i32) -> (i32, i32) {
    let w = w.clamp(1, MAX_SIDE);
    let mut h = h.clamp(1, MAX_SIDE);
    if w as i64 * h as i64 > MAX_PIXELS {
        h = (MAX_PIXELS / w as i64) as i32;
    }
    (w, h)
}

impl Canvas {
    pub fn new(w: i32, h: i32, fill: Rgba) -> Canvas {
        let (w, h) = clamp_size(w, h);
        Canvas {
            w,
            h,
            px: vec![fill; (w * h) as usize],
            dirty: Some(Rect::new(0, 0, w, h)),
            touched: None,
        }
    }

    pub fn from_pixels(w: i32, h: i32, px: Vec<Rgba>) -> Canvas {
        assert_eq!(px.len(), (w as usize) * (h as usize));
        Canvas { w, h, px, dirty: Some(Rect::new(0, 0, w, h)), touched: None }
    }

    pub fn from_rgba_bytes(w: i32, h: i32, bytes: &[u8]) -> Canvas {
        let px = bytes.chunks_exact(4).map(|c| crate::color::blend(crate::color::WHITE, [c[0], c[1], c[2], 255], c[3])).collect();
        Canvas::from_pixels(w, h, px)
    }

    pub fn width(&self) -> i32 {
        self.w
    }

    pub fn height(&self) -> i32 {
        self.h
    }

    pub fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.w, self.h)
    }

    pub fn pixels(&self) -> &[Rgba] {
        &self.px
    }

    pub fn bytes(&self) -> &[u8] {
        self.px.as_flattened()
    }

    pub fn into_pixels(self) -> Vec<Rgba> {
        self.px
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h
    }

    pub fn get(&self, x: i32, y: i32) -> Option<Rgba> {
        if self.in_bounds(x, y) { Some(self.px[(y * self.w + x) as usize]) } else { None }
    }

    pub fn at(&self, x: i32, y: i32) -> Rgba {
        self.px[(y * self.w + x) as usize]
    }

    pub fn row(&self, y: i32) -> &[Rgba] {
        let s = (y * self.w) as usize;
        &self.px[s..s + self.w as usize]
    }

    pub fn mark(&mut self, r: Rect) {
        let r = r.intersect(&self.bounds());
        grow(&mut self.dirty, r);
        grow(&mut self.touched, r);
    }

    pub fn mark_all(&mut self) {
        self.mark(self.bounds());
    }

    pub fn mark_display(&mut self, r: Rect) {
        let r = r.intersect(&self.bounds());
        grow(&mut self.dirty, r);
    }

    pub fn take_dirty(&mut self) -> Option<Rect> {
        self.dirty.take()
    }

    pub fn take_touched(&mut self) -> Option<Rect> {
        self.touched.take()
    }

    pub fn touched(&self) -> Option<Rect> {
        self.touched
    }

    pub fn put_raw(&mut self, x: i32, y: i32, c: Rgba) {
        if self.in_bounds(x, y) {
            self.px[(y * self.w + x) as usize] = c;
        }
    }

    pub fn put(&mut self, x: i32, y: i32, c: Rgba) {
        if self.in_bounds(x, y) {
            self.px[(y * self.w + x) as usize] = c;
            self.mark(Rect::new(x, y, x + 1, y + 1));
        }
    }

    pub fn blend_raw(&mut self, x: i32, y: i32, c: Rgba, cov: u8) {
        if self.in_bounds(x, y) {
            let i = (y * self.w + x) as usize;
            self.px[i] = crate::color::blend(self.px[i], c, cov);
        }
    }

    pub fn span_raw(&mut self, y: i32, xa: i32, xb: i32, c: Rgba) {
        if y < 0 || y >= self.h {
            return;
        }
        let a = xa.max(0);
        let b = xb.min(self.w - 1);
        if a > b {
            return;
        }
        let s = (y * self.w) as usize;
        self.px[s + a as usize..=s + b as usize].fill(c);
    }

    pub fn span(&mut self, y: i32, xa: i32, xb: i32, c: Rgba) {
        self.span_raw(y, xa, xb, c);
        self.mark(Rect::new(xa, y, xb + 1, y + 1));
    }

    pub fn fill_rect(&mut self, r: Rect, c: Rgba) {
        let r = r.intersect(&self.bounds());
        if r.is_empty() {
            return;
        }
        for y in r.y0..r.y1 {
            self.span_raw(y, r.x0, r.x1 - 1, c);
        }
        self.mark(r);
    }

    pub fn fill_all(&mut self, c: Rgba) {
        self.px.fill(c);
        self.mark_all();
    }

    pub fn read_rect(&self, r: Rect) -> Vec<Rgba> {
        let r = r.intersect(&self.bounds());
        let mut out = Vec::with_capacity(r.area().max(0) as usize);
        for y in r.y0..r.y1 {
            let s = (y * self.w + r.x0) as usize;
            out.extend_from_slice(&self.px[s..s + r.w() as usize]);
        }
        out
    }

    pub fn write_rect(&mut self, r: Rect, data: &[Rgba]) {
        assert!(r.intersect(&self.bounds()) == r);
        assert_eq!(data.len() as i64, r.area());
        let w = r.w() as usize;
        for (i, y) in (r.y0..r.y1).enumerate() {
            let s = (y * self.w + r.x0) as usize;
            self.px[s..s + w].copy_from_slice(&data[i * w..(i + 1) * w]);
        }
        self.mark(r);
    }

    pub fn swap_rect(&mut self, r: Rect, data: &mut [Rgba]) {
        assert!(r.intersect(&self.bounds()) == r);
        let w = r.w() as usize;
        for (i, y) in (r.y0..r.y1).enumerate() {
            let s = (y * self.w + r.x0) as usize;
            self.px[s..s + w].swap_with_slice(&mut data[i * w..(i + 1) * w]);
        }
        self.mark(r);
    }

    pub fn crop(&self, r: Rect) -> Canvas {
        let r = r.intersect(&self.bounds());
        if r.is_empty() {
            return Canvas::new(1, 1, crate::color::WHITE);
        }
        Canvas::from_pixels(r.w(), r.h(), self.read_rect(r))
    }

    pub fn resized_canvas(&self, w: i32, h: i32, bg: Rgba) -> Canvas {
        let mut out = Canvas::new(w, h, bg);
        let r = self.bounds().intersect(&out.bounds());
        if !r.is_empty() {
            let data = self.read_rect(r);
            out.write_rect(r, &data);
        }
        out.touched = None;
        out.dirty = Some(out.bounds());
        out
    }

    pub fn pixels_mut(&mut self) -> &mut [Rgba] {
        self.mark_all();
        &mut self.px
    }

    pub(crate) fn px_unmarked(&mut self) -> &mut [Rgba] {
        &mut self.px
    }

    pub fn clean_clone(&self) -> Canvas {
        Canvas { w: self.w, h: self.h, px: self.px.clone(), dirty: None, touched: None }
    }

    pub fn copy_from(&mut self, o: &Canvas) {
        if self.w == o.w && self.h == o.h {
            self.px.copy_from_slice(&o.px);
        } else {
            self.w = o.w;
            self.h = o.h;
            self.px = o.px.clone();
        }
        self.mark_all();
    }
}
