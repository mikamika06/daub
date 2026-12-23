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
        Tool::RoundRect => drawn(|c| {
            for (a, b) in [((3, 3), (12, 3)), ((3, 12), (12, 12)), ((1, 5), (1, 10)), ((14, 5), (14, 10)), ((2, 4), (2, 4)), ((13, 4), (13, 4)), ((2, 11), (2, 11)), ((13, 11), (13, 11))] {
                raster::line(c, a, b, 1, k);
            }
        }),
    }
}
