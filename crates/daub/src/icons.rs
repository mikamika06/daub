use daub_core::canvas::{Canvas, Rect};
use daub_core::color::{Rgba, rgb};
use daub_core::editor::Tool;
use daub_core::raster::{self, ShapeKind, Stamp};

const FREE_SELECT: [&str; 16] = [
    "................",
    "......k.k.k.....",
    "....k.......k...",
    "..k...........k.",
    "................",
    ".k............k.",
    "................",
    "..k..........k..",
    "................",
    "...k........k...",
    "............k...",
    "..k.........k...",
    "...........k....",
    "...k.k.k.k......",
    "................",
    "................",
];

const SELECT: [&str; 16] = [
    "................",
    "................",
    ".kk.kk.kk.kk.k..",
    "................",
    ".k...........k..",
    ".k...........k..",
    "................",
    ".k...........k..",
    ".k...........k..",
    "................",
    ".k...........k..",
    ".k...........k..",
    "................",
    ".kk.kk.kk.kk.k..",
    "................",
    "................",
];

const ERASER: [&str; 16] = [
    "................",
    "................",
    "................",
    "........kkkkkkk.",
    ".......kwwwwwkk.",
    "......kwwwwwkpk.",
    ".....kwwwwwkppk.",
    "....kkkkkkkpppk.",
    "....kpppppkpppk.",
    "....kpppppkppk..",
    "....kpppppkpk...",
    "....kpppppkk....",
    "....kkkkkkk.....",
    "................",
    "................",
    "................",
];

const FILL: [&str; 16] = [
    "................",
    "......kk........",
    ".....kssk.......",
    ".....ks.kk......",
    "....kwk..sk.....",
    "...kwwwk..k.....",
    "..kwwwwwk.kk....",
    ".kwwwwwwwkkbk...",
    "kgwwwwwwwwkbbk..",
    ".kgwwwwwwwkbbk..",
    "..kgwwwwwk.kbbk.",
    "...kgwwwk..kbbk.",
    "....kgwk....kbk.",
    ".....kk......k..",
    "................",
    "................",
];

const PICKER: [&str; 16] = [
    "................",
    "...........kkk..",
    "..........kkkkk.",
    "..........kkkkk.",
    "........kkkkkk..",
    ".......kwkkkk...",
    "......kwwwkk....",
    ".....kwwwk......",
    "....kwwwk.......",
    "...kwwwk........",
    "..kwwwk.........",
    ".kwwwk..........",
    ".kwwk...........",
    "kkk.............",
    "k...............",
    "................",
];

const MAGNIFIER: [&str; 16] = [
    "................",
    "....kkkk........",
    "..kk....kk......",
    ".k..ww....k.....",
    ".k.ww.....k.....",
    "k.ww.......k....",
    "k.w........k....",
    "k..........k....",
    "k..........k....",
    ".k........k.....",
    ".k........k.....",
    "..kk....kkk.....",
    "....kkkk.kkk....",
    "..........kkk...",
    "...........kkk..",
    "............kk..",
];

const PENCIL: [&str; 16] = [
    "................",
    "............kk..",
    "...........kppk.",
    "..........kyppk.",
    ".........kyyyk..",
    "........kyyyk...",
    ".......kyyyk....",
    "......kyyyk.....",
    ".....kyyyk......",
    "....kyyyk.......",
    "...ktyyk........",
    "...kttk.........",
    "..kttk..........",
    "..kkk...........",
    "..k.............",
    "................",
];

const BRUSH: [&str; 16] = [
    "................",
    "............kk..",
    "...........kBBk.",
    "..........kBBk..",
    ".........kBBk...",
    "........kBBk....",
    ".......kssk.....",
    "......kssk......",
    ".....kkkk.......",
    "....kbbbk.......",
    "...kbbbk........",
    "...kbbk.........",
    "..kbbk..........",
    ".kbk............",
    ".k..............",
    "................",
];

const AIRBRUSH: [&str; 16] = [
    "................",
    "...b..b.........",
    ".b...b..b.......",
    "...b..b.........",
    ".b..b...........",
    "......kkkk......",
    "....kkksssk.....",
    "......kssssk....",
    "......kssssk....",
    "......kgsssk....",
    "......kgsssk....",
    "......kgsssk....",
    "......kgsssk....",
    "......kgsssk....",
    "......kkkkkk....",
    "................",
];

const TEXT: [&str; 16] = [
    "................",
    "................",
    ".......kk.......",
    ".......kk.......",
    "......kkkk......",
    "......k..k......",
    ".....kk..kk.....",
    ".....k....k.....",
    "....kkkkkkkk....",
    "....k......k....",
    "...kk......kk...",
    "...k........k...",
    "..kkk......kkk..",
    "................",
    "................",
    "................",
];

fn col(c: char) -> Option<Rgba> {
    Some(match c {
        'k' => rgb(0, 0, 0),
        'g' => rgb(128, 128, 128),
        's' => rgb(192, 192, 192),
        'w' => rgb(255, 255, 255),
        'r' => rgb(200, 0, 0),
        'y' => rgb(250, 210, 0),
        't' => rgb(222, 184, 135),
        'b' => rgb(0, 0, 255),
        'n' => rgb(0, 0, 128),
        'p' => rgb(240, 150, 170),
        'B' => rgb(140, 80, 30),
        _ => return None,
    })
}

fn from_art(art: &[&str; 16]) -> Vec<Rgba> {
    let mut out = vec![[0, 0, 0, 0]; 256];
    for (y, row) in art.iter().enumerate() {
        for (x, ch) in row.chars().take(16).enumerate() {
            if let Some(c) = col(ch) {
                out[y * 16 + x] = c;
            }
        }
    }
    out
}

fn from_canvas(cv: &Canvas) -> Vec<Rgba> {
    cv.pixels().iter().map(|p| if *p == rgb(255, 255, 255) { [0, 0, 0, 0] } else { *p }).collect()
}

fn drawn(f: impl FnOnce(&mut Canvas)) -> Vec<Rgba> {
    let mut cv = Canvas::new(16, 16, rgb(255, 255, 255));
    f(&mut cv);
    from_canvas(&cv)
}

pub fn tool_icon(t: Tool) -> Vec<Rgba> {
    let k = rgb(0, 0, 0);
    match t {
        Tool::FreeSelect => from_art(&FREE_SELECT),
        Tool::Select => from_art(&SELECT),
        Tool::Eraser => from_art(&ERASER),
        Tool::Fill => from_art(&FILL),
        Tool::Picker => from_art(&PICKER),
        Tool::Magnifier => from_art(&MAGNIFIER),
        Tool::Pencil => from_art(&PENCIL),
        Tool::Brush => from_art(&BRUSH),
        Tool::Airbrush => from_art(&AIRBRUSH),
        Tool::Text => from_art(&TEXT),
        Tool::Line => drawn(|c| raster::line(c, (2, 13), (13, 2), 1, k)),
        Tool::Curve => drawn(|c| {
            let pts = raster::bezier_points((1, 12), (6, -4), (10, 20), (14, 3));
            raster::stamp_path(c, &pts, &Stamp::dot(), k);
        }),
        Tool::Rect => drawn(|c| raster::render_shape(c, ShapeKind::Rect, Rect::new(1, 3, 15, 13), Some((k, 1)), None)),
        Tool::Polygon => drawn(|c| raster::render_polygon(c, &[(2, 4), (8, 2), (14, 6), (11, 13), (6, 9), (2, 12)], Some((k, 1)), None)),
        Tool::Ellipse => drawn(|c| raster::render_shape(c, ShapeKind::Ellipse, Rect::new(1, 3, 15, 13), Some((k, 1)), None)),
        Tool::RoundRect => drawn(|c| raster::render_shape(c, ShapeKind::RoundRect, Rect::new(1, 3, 15, 13), Some((k, 1)), None)),
    }
}

pub fn app_icon(size: i32) -> Canvas {
    let s = size as f64 / 64.0;
    let p = |x: f64, y: f64| ((x * s).round() as i32, (y * s).round() as i32);
    let r = |x0: f64, y0: f64, x1: f64, y1: f64| Rect::new((x0 * s).round() as i32, (y0 * s).round() as i32, (x1 * s).round() as i32, (y1 * s).round() as i32);
    let mut cv = Canvas::new(size, size, [0, 0, 0, 0]);
    let line_w = (2.0 * s).round().max(1.0) as i32;
    raster::render_shape(&mut cv, ShapeKind::RoundRect, r(4.0, 4.0, 60.0, 60.0), Some((rgb(40, 40, 40), line_w)), Some(rgb(250, 248, 240)));
    let swatches = [rgb(230, 40, 40), rgb(250, 200, 0), rgb(40, 160, 70), rgb(30, 100, 230)];
    for (i, c) in swatches.iter().enumerate() {
        let x = 12.0 + i as f64 * 10.0;
        raster::render_shape(&mut cv, ShapeKind::Ellipse, r(x, 12.0, x + 8.0, 20.0), Some((rgb(40, 40, 40), 1)), Some(*c));
    }
    let pts = raster::bezier_points(p(12.0, 50.0), p(22.0, 22.0), p(36.0, 62.0), p(52.0, 30.0));
    raster::stamp_path(&mut cv, &pts, &Stamp::disc((5.0 * s).round().max(1.0) as i32), rgb(30, 100, 230));
    raster::line(&mut cv, p(46.0, 54.0), p(58.0, 40.0), (4.0 * s).round().max(1.0) as i32, rgb(140, 80, 30));
    raster::line(&mut cv, p(43.0, 57.0), p(46.0, 54.0), (4.0 * s).round().max(1.0) as i32, rgb(40, 40, 40));
    cv
}
