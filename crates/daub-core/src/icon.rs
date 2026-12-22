use crate::canvas::{Canvas, Rect};
use crate::color::rgb;
use crate::raster::{self, ShapeKind, Stamp};

pub fn app_icon(size: i32) -> Canvas {
    let s = size as f64 / 64.0;
    let p = |x: f64, y: f64| ((x * s).round() as i32, (y * s).round() as i32);
    let r = |x0: f64, y0: f64, x1: f64, y1: f64| Rect::new((x0 * s).round() as i32, (y0 * s).round() as i32, (x1 * s).round() as i32, (y1 * s).round() as i32);
    let mut cv = Canvas::new(size, size, [0, 0, 0, 0]);
    let line_w = (2.0 * s).round().max(1.0) as i32;
    raster::render_shape_corner(&mut cv, ShapeKind::RoundRect, r(4.0, 4.0, 60.0, 60.0), (20.0 * s).round() as i32, Some((rgb(40, 40, 40), line_w)), Some(rgb(250, 248, 240)));
    let swatches = [rgb(230, 40, 40), rgb(250, 200, 0), rgb(40, 160, 70), rgb(30, 100, 230)];
    for (i, c) in swatches.iter().enumerate() {
        let x = 12.0 + i as f64 * 10.0;
        raster::render_shape(&mut cv, ShapeKind::Ellipse, r(x, 12.0, x + 8.0, 20.0), Some((rgb(40, 40, 40), (s * 0.75).round().max(1.0) as i32)), Some(*c));
    }
    let pts = raster::bezier_points(p(12.0, 50.0), p(22.0, 22.0), p(36.0, 62.0), p(52.0, 30.0));
    raster::stamp_path(&mut cv, &pts, &Stamp::disc((5.0 * s).round().max(1.0) as i32), rgb(30, 100, 230));
    raster::line(&mut cv, p(46.0, 54.0), p(58.0, 40.0), (4.0 * s).round().max(1.0) as i32, rgb(140, 80, 30));
    raster::line(&mut cv, p(43.0, 57.0), p(46.0, 54.0), (4.0 * s).round().max(1.0) as i32, rgb(40, 40, 40));
    cv
}
