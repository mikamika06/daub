use daub_core::canvas::Canvas;
use daub_core::color::{BLACK, WHITE, rgb};
use daub_core::editor::{BRUSHES, Button, Editor, Event, Mods, Tool};
use daub_core::io;
use daub_core::raster::FillStyle;
use daub_core::{Action, parse_action};
use serde_json::json;
use std::path::PathBuf;

const L: Button = Button::Left;
const R: Button = Button::Right;
const NO: Mods = Mods { shift: false, ctrl: false };

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("golden")
}

fn check(name: &str, cv: &Canvas) {
    let path = golden_dir().join(format!("{name}.png"));
    let bless = std::env::var("DAUB_BLESS").is_ok();
    if bless || !path.exists() {
        io::save(cv, &path).unwrap();
        if !bless {
            panic!("golden {name} did not exist; wrote it, inspect and re-run");
        }
        return;
    }
    let want = io::load(&path).unwrap();
    if want != *cv {
        let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("target").join("golden-fail");
        std::fs::create_dir_all(&out).unwrap();
        io::save(cv, &out.join(format!("{name}.actual.png"))).unwrap();
        let diff = if want.size() == cv.size() { want.pixels().iter().zip(cv.pixels()).filter(|(a, b)| a != b).count() } else { usize::MAX };
        panic!("golden {name} differs: {diff} pixels (sizes {:?} vs {:?}); actual in target/golden-fail", want.size(), cv.size());
    }
}

fn ed(w: i32, h: i32) -> Editor {
    Editor::new(w, h)
}

fn drag(e: &mut Editor, pts: &[(i32, i32)], b: Button) {
    e.pointer_down(pts[0], b, NO, 1);
    for &p in &pts[1..] {
        e.pointer_move(p, NO);
    }
    e.pointer_up(*pts.last().unwrap(), NO);
}

fn drag_mods(e: &mut Editor, pts: &[(i32, i32)], b: Button, m: Mods) {
    e.pointer_down(pts[0], b, m, 1);
    for &p in &pts[1..] {
        e.pointer_move(p, m);
    }
    e.pointer_up(*pts.last().unwrap(), m);
}

fn click(e: &mut Editor, p: (i32, i32), b: Button) {
    e.pointer_down(p, b, NO, 1);
    e.pointer_up(p, NO);
}

fn act(e: &mut Editor, v: serde_json::Value) {
    let a: Action = parse_action(v).unwrap();
    e.run(&a).unwrap();
}

#[test]
fn pencil() {
    let mut e = ed(40, 30);
    e.set_tool(Tool::Pencil);
    drag(&mut e, &[(2, 2), (30, 5), (10, 25), (37, 27)], L);
    e.secondary = rgb(255, 0, 0);
    drag(&mut e, &[(2, 27), (20, 14)], R);
    check("pencil", &e.flattened());
}

#[test]
fn brush_shapes() {
    let mut e = ed(12 * 14 + 4, 40);
    e.set_tool(Tool::Brush);
    for i in 0..BRUSHES.len() {
        e.opts.brush = i;
        let x = 8 + i as i32 * 14;
        drag(&mut e, &[(x, 6), (x, 14), (x + 4, 18)], L);
        drag(&mut e, &[(x - 3, 26), (x + 3, 32)], L);
    }
    check("brush_shapes", &e.flattened());
}

#[test]
fn airbrush() {
    let mut e = ed(80, 40);
    e.set_tool(Tool::Airbrush);
    for (i, size) in [9, 16, 24].into_iter().enumerate() {
        e.opts.airbrush = size;
        let p = (14 + i as i32 * 26, 20);
        e.pointer_down(p, L, NO, 1);
        e.tick(0.25);
        e.pointer_up(p, NO);
    }
    check("airbrush", &e.flattened());
}

#[test]
fn fill_exact_four_connected() {
    let mut e = ed(48, 32);
    e.set_tool(Tool::Rect);
    drag(&mut e, &[(4, 4), (20, 26)], L);
    e.set_tool(Tool::Line);
    drag(&mut e, &[(26, 4), (44, 26)], L);
    e.set_tool(Tool::Fill);
    e.primary = rgb(0, 128, 255);
    click(&mut e, (10, 10), L);
    e.secondary = rgb(255, 255, 0);
    click(&mut e, (40, 6), R);
    check("fill_exact", &e.flattened());
}

#[test]
fn fill_tolerance() {
    let mut cv = Canvas::new(40, 20, WHITE);
    for x in 0..40 {
        for y in 0..20 {
            let v = 200 + ((x * 7 + y * 3) % 11) as u8;
            cv.put(x, y, rgb(v, v, v));
        }
    }
    let mut a = Editor::with_doc(daub_core::Doc::from_canvas(cv.clone()));
    a.set_tool(Tool::Fill);
    a.primary = rgb(255, 0, 0);
    click(&mut a, (5, 5), L);
    let exact_changed = a.flattened().pixels().iter().filter(|p| **p == rgb(255, 0, 0)).count();
    let mut b = Editor::with_doc(daub_core::Doc::from_canvas(cv));
    b.set_tool(Tool::Fill);
    b.primary = rgb(255, 0, 0);
    b.opts.tolerance = 16;
    click(&mut b, (5, 5), L);
    let tol_changed = b.flattened().pixels().iter().filter(|p| **p == rgb(255, 0, 0)).count();
    assert!(exact_changed < 40 * 20 / 4, "exact fill should stop at the first different shade, changed {exact_changed}");
    assert_eq!(tol_changed, 40 * 20);
    check("fill_tolerance_exact", &a.flattened());
}

#[test]
fn eraser_and_color_eraser() {
    let mut e = ed(48, 32);
    e.opts.fill_style = FillStyle::Fill;
    e.set_tool(Tool::Rect);
    drag(&mut e, &[(2, 2), (22, 29)], L);
    e.primary = rgb(255, 0, 0);
    drag(&mut e, &[(25, 2), (45, 15)], L);
    e.primary = rgb(0, 0, 255);
    drag(&mut e, &[(25, 16), (45, 29)], L);
    e.set_tool(Tool::Eraser);
    e.opts.eraser = 4;
    drag(&mut e, &[(4, 6), (20, 26)], L);
    e.opts.eraser = 10;
    e.primary = rgb(255, 0, 0);
    e.secondary = rgb(0, 255, 0);
    drag(&mut e, &[(35, 0), (35, 31)], R);
    check("eraser", &e.flattened());
}

#[test]
fn picker_sets_colours_and_returns_to_tool() {
    let mut e = ed(20, 20);
    act(&mut e, json!({"tool": "fill", "x": 1, "y": 1, "color": "#123456"}));
    e.set_tool(Tool::Brush);
    e.set_tool(Tool::Picker);
    click(&mut e, (5, 5), L);
    assert_eq!(e.primary, rgb(0x12, 0x34, 0x56));
    assert_eq!(e.tool, Tool::Brush);
    e.set_tool(Tool::Picker);
    e.pointer_down((5, 5), R, NO, 1);
    let ev = e.pointer_up((5, 5), NO);
    assert_eq!(ev, Event::ColorPicked);
    assert_eq!(e.secondary, rgb(0x12, 0x34, 0x56));
}

#[test]
fn magnifier_asks_for_zoom() {
    let mut e = ed(20, 20);
    e.set_tool(Tool::Magnifier);
    e.opts.magnify = 8;
    assert_eq!(e.pointer_down((3, 4), L, NO, 1), Event::Zoom { level: 8, x: 3, y: 4 });
}

#[test]
fn lines_widths() {
    let mut e = ed(64, 40);
    e.set_tool(Tool::Line);
    for w in 1..=5 {
        e.opts.line_width = w;
        let x = 4 + (w - 1) * 12;
        drag(&mut e, &[(x, 3), (x + 8, 36)], L);
    }
    e.opts.line_width = 1;
    e.primary = rgb(255, 0, 0);
    drag_mods(&mut e, &[(2, 38), (61, 30)], L, Mods { shift: true, ctrl: false });
    check("lines", &e.flattened());
}

#[test]
fn curve_two_bends() {
    let mut e = ed(64, 40);
    e.set_tool(Tool::Curve);
    drag(&mut e, &[(4, 30), (60, 30)], L);
    drag(&mut e, &[(16, 2)], L);
    drag(&mut e, &[(48, 38)], L);
    e.opts.line_width = 3;
    e.primary = rgb(0, 128, 0);
    drag(&mut e, &[(4, 8), (60, 8)], L);
    drag(&mut e, &[(32, 26)], L);
    drag(&mut e, &[(32, 26)], L);
    check("curve", &e.flattened());
}

fn shapes(tool: Tool, name: &str) {
    let mut e = ed(96, 64);
    e.primary = rgb(0, 0, 128);
    e.secondary = rgb(255, 255, 0);
    e.set_tool(tool);
    for (i, st) in [FillStyle::Outline, FillStyle::Both, FillStyle::Fill].into_iter().enumerate() {
        e.opts.fill_style = st;
        e.opts.line_width = 1;
        let x = 2 + i as i32 * 31;
        drag(&mut e, &[(x, 2), (x + 27, 25)], L);
        e.opts.line_width = 3;
        drag(&mut e, &[(x, 30), (x + 26, 61)], R);
    }
    check(name, &e.flattened());
}

#[test]
fn rectangles() {
    shapes(Tool::Rect, "rect");
}

#[test]
fn ellipses() {
    shapes(Tool::Ellipse, "ellipse");
}

#[test]
fn rounded_rectangles() {
    shapes(Tool::RoundRect, "round_rect");
}

#[test]
fn polygons() {
    let mut e = ed(96, 40);
    e.primary = rgb(128, 0, 0);
    e.secondary = rgb(0, 255, 255);
    e.set_tool(Tool::Polygon);
    for (i, st) in [FillStyle::Outline, FillStyle::Both, FillStyle::Fill].into_iter().enumerate() {
        e.opts.fill_style = st;
        let x = 2 + i as i32 * 31;
        drag(&mut e, &[(x + 14, 2), (x + 27, 36)], L);
        click(&mut e, (x, 14), L);
        click(&mut e, (x + 27, 14), L);
        e.pointer_down((x, 36), L, NO, 1);
        e.pointer_up((x, 36), NO);
        e.pointer_down((x, 36), L, NO, 2);
        e.pointer_up((x, 36), NO);
    }
    check("polygon", &e.flattened());
}

#[test]
fn ellipse_outline_is_symmetric_and_touches_box() {
    for (w, h) in [(5, 5), (6, 4), (17, 9), (30, 31), (64, 20), (3, 40), (3, 7), (4, 30), (40, 3), (40, 4), (100, 99), (1, 9), (9, 2)] {
        let mut cv = Canvas::new(w + 4, h + 4, WHITE);
        daub_core::raster::render_shape(&mut cv, daub_core::raster::ShapeKind::Ellipse, daub_core::Rect::xywh(2, 2, w, h), Some((BLACK, 1)), None);
        let set: Vec<(i32, i32)> = (0..cv.height()).flat_map(|y| (0..cv.width()).map(move |x| (x, y))).filter(|&(x, y)| cv.at(x, y) == BLACK).collect();
        let minx = set.iter().map(|p| p.0).min().unwrap();
        let maxx = set.iter().map(|p| p.0).max().unwrap();
        let miny = set.iter().map(|p| p.1).min().unwrap();
        let maxy = set.iter().map(|p| p.1).max().unwrap();
        assert_eq!((minx, miny, maxx, maxy), (2, 2, w + 1, h + 1), "{w}x{h}");
        for &(x, y) in &set {
            assert_eq!(cv.at(2 + w + 1 - x, y), BLACK, "{w}x{h} mirror x at {x},{y}");
            assert_eq!(cv.at(x, 2 + h + 1 - y), BLACK, "{w}x{h} mirror y at {x},{y}");
        }
    }
}

#[test]
fn text_transparent_and_opaque() {
    let mut e = ed(160, 50);
    act(&mut e, json!({"tool": "draw_rect", "x": 0, "y": 0, "w": 160, "h": 50, "style": "fill", "color": "#c0c0c0"}));
    let before = e.flattened();
    act(&mut e, json!({"tool": "text", "x": 4, "y": 2, "text": "Hi there", "size": 20, "color": "black"}));
    let t = e.flattened();
    let changed: Vec<usize> = (0..t.pixels().len()).filter(|&i| t.pixels()[i] != before.pixels()[i]).collect();
    assert!(changed.len() > 40, "text drew {} pixels", changed.len());
    for &i in &changed {
        let p = t.pixels()[i];
        assert!(p[0] == p[1] && p[1] == p[2] && p[0] < 192, "transparent text pixel {p:?} should be a grey between black and silver");
    }
    act(&mut e, json!({"tool": "text", "x": 4, "y": 26, "text": "Opaque", "size": 18, "color": "blue", "opaque": true, "background": "yellow"}));
    let o = e.flattened();
    assert_eq!(o.at(5, 27), rgb(255, 255, 0));
    assert!(o.pixels().iter().any(|p| *p == rgb(0, 0, 255)));
}

#[test]
fn text_tool_typing() {
    let mut e = ed(120, 40);
    e.set_tool(Tool::Text);
    drag(&mut e, &[(2, 2), (110, 36)], L);
    e.text_insert("abc");
    e.text_backspace();
    e.text_insert("d");
    assert_eq!(e.text.as_ref().unwrap().text, "abd");
    e.set_tool(Tool::Pencil);
    assert!(e.text.is_none());
    assert!(e.flattened().pixels().iter().any(|p| *p == BLACK));
    assert!(e.doc.can_undo());
}

#[test]
fn text_falls_back_to_the_bundled_fonts_without_system_fonts() {
    for family in ["sans-serif", "serif", "monospace", "No Such Family"] {
        let mut e = ed(200, 40);
        e.fonts = daub_core::text::FontBook::without_system_fonts();
        assert!(e.fonts.families().is_empty());
        act(&mut e, json!({"tool": "text", "x": 4, "y": 4, "text": "Agent 42", "size": 24, "color": "black", "font": family}));
        let black = e.flattened().pixels().iter().filter(|p| **p == BLACK).count();
        assert!(black > 30, "{family}: only {black} black pixels");
    }
}

fn scene(e: &mut Editor) {
    act(e, json!({"tool": "draw_rect", "x": 4, "y": 4, "w": 20, "h": 16, "style": "fill", "color": "red"}));
    act(e, json!({"tool": "draw_ellipse", "x": 10, "y": 10, "w": 14, "h": 14, "style": "fill", "color": "blue"}));
}

#[test]
fn select_move_opaque_and_transparent() {
    let mut e = ed(64, 40);
    scene(&mut e);
    act(&mut e, json!({"tool": "draw_rect", "x": 30, "y": 8, "w": 34, "h": 32, "style": "fill", "color": "lime"}));
    e.set_tool(Tool::Select);
    drag(&mut e, &[(2, 2), (26, 26)], L);
    assert!(e.doc.sel().is_some());
    drag(&mut e, &[(10, 10), (40, 22)], L);
    e.set_tool(Tool::Pencil);
    let mut t = ed(64, 40);
    scene(&mut t);
    act(&mut t, json!({"tool": "draw_rect", "x": 30, "y": 8, "w": 34, "h": 32, "style": "fill", "color": "lime"}));
    t.opts.transparent = true;
    t.set_tool(Tool::Select);
    drag(&mut t, &[(2, 2), (26, 26)], L);
    drag(&mut t, &[(10, 10), (40, 22)], L);
    t.set_tool(Tool::Pencil);
    let mut both = Canvas::new(64, 82, rgb(128, 128, 128));
    both.write_rect(daub_core::Rect::xywh(0, 0, 64, 40), e.flattened().pixels());
    both.write_rect(daub_core::Rect::xywh(0, 42, 64, 40), t.flattened().pixels());
    check("select_move", &both);
}

#[test]
fn free_form_select_and_ctrl_copy() {
    let mut e = ed(64, 40);
    scene(&mut e);
    e.set_tool(Tool::FreeSelect);
    drag(&mut e, &[(4, 4), (24, 4), (24, 24), (4, 4)], L);
    assert!(e.doc.sel().unwrap().mask.is_some());
    drag_mods(&mut e, &[(18, 10), (52, 20)], L, Mods { shift: false, ctrl: true });
    e.set_tool(Tool::Pencil);
    check("free_select", &e.flattened());
}

#[test]
fn copy_paste_crop() {
    let mut e = ed(64, 40);
    scene(&mut e);
    act(&mut e, json!({"tool": "select", "x": 4, "y": 4, "w": 20, "h": 20}));
    act(&mut e, json!({"tool": "selection", "op": "copy"}));
    act(&mut e, json!({"tool": "selection", "op": "paste", "x": 40, "y": 18}));
    act(&mut e, json!({"tool": "selection", "op": "deselect"}));
    check("copy_paste", &e.flattened());
    act(&mut e, json!({"tool": "select", "x": 30, "y": 10, "w": 34, "h": 30}));
    act(&mut e, json!({"tool": "selection", "op": "crop"}));
    assert_eq!(e.doc.canvas.size(), (34, 30));
    check("crop", &e.flattened());
}

#[test]
fn image_transforms() {
    let mut base = ed(24, 16);
    act(&mut base, json!({"tool": "draw_polygon", "points": [[1, 1], [14, 1], [1, 12]], "style": "fill", "color": "red"}));
    act(&mut base, json!({"tool": "draw_line", "x0": 16, "y0": 2, "x1": 22, "y1": 14, "color": "blue", "width": 2}));
    let mut tiles = Vec::new();
    for op in ["flip_horizontal", "flip_vertical", "rotate_90", "rotate_180", "rotate_270", "invert"] {
        let mut e = ed(24, 16);
        e.load(base.flattened(), None);
        act(&mut e, json!({"tool": "image", "op": op}));
        tiles.push(e.flattened());
    }
    let mut e = ed(24, 16);
    e.load(base.flattened(), None);
    act(&mut e, json!({"tool": "image", "op": "stretch", "percent_x": 150, "percent_y": 50}));
    assert_eq!(e.doc.canvas.size(), (36, 8));
    tiles.push(e.flattened());
    let mut e = ed(24, 16);
    e.load(base.flattened(), None);
    act(&mut e, json!({"tool": "image", "op": "skew", "degrees_x": 30}));
    assert_eq!(e.doc.canvas.size(), (24 + 9, 16));
    tiles.push(e.flattened());
    let mut sheet = Canvas::new(8 * 38, 26, rgb(128, 128, 128));
    for (i, t) in tiles.iter().enumerate() {
        sheet.write_rect(daub_core::Rect::xywh(i as i32 * 38, 0, t.width(), t.height()), t.pixels());
    }
    check("transforms", &sheet);
}

#[test]
fn selection_transform_and_invert() {
    let mut e = ed(48, 32);
    scene(&mut e);
    act(&mut e, json!({"tool": "select", "x": 4, "y": 4, "w": 20, "h": 20}));
    act(&mut e, json!({"tool": "image", "op": "rotate_90"}));
    act(&mut e, json!({"tool": "selection", "op": "move", "x": 26, "y": 6}));
    act(&mut e, json!({"tool": "image", "op": "invert"}));
    act(&mut e, json!({"tool": "selection", "op": "deselect"}));
    check("selection_transform", &e.flattened());
}

#[test]
fn undo_redo_round_trip() {
    let mut e = ed(64, 40);
    let blank = e.flattened();
    scene(&mut e);
    let drawn = e.flattened();
    act(&mut e, json!({"tool": "image", "op": "rotate_90"}));
    assert_eq!(e.doc.canvas.size(), (40, 64));
    act(&mut e, json!({"tool": "undo"}));
    assert_eq!(e.flattened(), drawn);
    act(&mut e, json!({"tool": "undo", "steps": 2}));
    assert_eq!(e.flattened(), blank);
    act(&mut e, json!({"tool": "redo", "steps": 3}));
    assert_eq!(e.doc.canvas.size(), (40, 64));
    act(&mut e, json!({"tool": "undo"}));
    act(&mut e, json!({"tool": "select", "x": 0, "y": 0, "w": 30, "h": 30}));
    act(&mut e, json!({"tool": "selection", "op": "move", "x": 20, "y": 5}));
    let moved = e.flattened();
    act(&mut e, json!({"tool": "undo"}));
    assert_eq!(e.flattened(), drawn);
    act(&mut e, json!({"tool": "redo"}));
    assert_eq!(e.flattened(), moved);
    e.set_tool(Tool::Pencil);
    drag(&mut e, &[(0, 0), (63, 39)], L);
    assert!(!e.doc.can_redo());
}

#[test]
fn shape_preview_does_not_leave_trails() {
    let mut e = ed(64, 40);
    e.set_tool(Tool::Ellipse);
    e.pointer_down((2, 2), L, NO, 1);
    for x in 3..60 {
        e.pointer_move((x, 30), NO);
    }
    e.pointer_move((20, 20), NO);
    e.pointer_up((20, 20), NO);
    let mut f = ed(64, 40);
    f.set_tool(Tool::Ellipse);
    drag(&mut f, &[(2, 2), (20, 20)], L);
    assert_eq!(e.flattened(), f.flattened());
}

#[test]
fn file_round_trips() {
    let mut e = ed(50, 30);
    scene(&mut e);
    act(&mut e, json!({"tool": "airbrush", "x": 40, "y": 15, "size": 16, "count": 80, "color": "green"}));
    let cv = e.flattened();
    let dir = std::env::temp_dir().join(format!("daub-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for ext in ["png", "bmp"] {
        let p = dir.join(format!("a.{ext}"));
        io::save(&cv, &p).unwrap();
        assert_eq!(io::load(&p).unwrap(), cv, "{ext} must be lossless");
    }
    for ext in ["jpg", "gif"] {
        let p = dir.join(format!("a.{ext}"));
        io::save(&cv, &p).unwrap();
        let back = io::load(&p).unwrap();
        assert_eq!(back.size(), cv.size());
        let far = back.pixels().iter().zip(cv.pixels()).filter(|(a, b)| !daub_core::color::near(**a, **b, 48)).count();
        assert!(far < cv.pixels().len() / 50, "{ext}: {far} pixels far off");
    }
    act(&mut e, json!({"tool": "save", "path": dir.join("s.png").to_str().unwrap()}));
    let mut f = ed(10, 10);
    act(&mut f, json!({"tool": "open", "path": dir.join("s.png").to_str().unwrap()}));
    assert_eq!(f.flattened(), cv);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn right_button_uses_secondary_and_palette_has_28() {
    assert_eq!(daub_core::color::DEFAULT_PALETTE.len(), 28);
    let mut e = ed(20, 20);
    e.primary = rgb(255, 0, 0);
    e.secondary = rgb(0, 0, 255);
    e.set_tool(Tool::Pencil);
    drag(&mut e, &[(1, 1), (5, 1)], R);
    assert_eq!(e.flattened().at(3, 1), rgb(0, 0, 255));
    drag(&mut e, &[(1, 3), (5, 3)], L);
    assert_eq!(e.flattened().at(3, 3), rgb(255, 0, 0));
    act(&mut e, json!({"tool": "set_color", "color": 16}));
    assert_eq!(e.primary, rgb(255, 0, 0));
    act(&mut e, json!({"tool": "set_color", "color": [1, 2, 3], "which": "secondary"}));
    assert_eq!(e.secondary, rgb(1, 2, 3));
}

#[test]
fn actions_match_scene_golden() {
    let mut e = ed(120, 80);
    let script = r##"[
        {"tool": "image", "op": "clear", "color": "#87ceeb"},
        {"tool": "draw_rect", "x": 0, "y": 56, "w": 120, "h": 24, "style": "fill", "color": "#3c9a3c"},
        {"tool": "draw_ellipse", "cx": 96, "cy": 18, "rx": 10, "style": "fill", "color": "yellow"},
        {"tool": "draw_rect", "x": 20, "y": 30, "w": 40, "h": 30, "color": "black", "fill": "#c86432"},
        {"tool": "draw_polygon", "points": [[16, 30], [40, 10], [64, 30]], "color": "black", "fill": "#a00000"},
        {"tool": "draw_rect", "x": 34, "y": 42, "w": 12, "h": 18, "style": "fill", "color": "#603010"},
        {"tool": "draw_curve", "x0": 70, "y0": 70, "x1": 116, "y1": 70, "cx1": 80, "cy1": 50, "cx2": 106, "cy2": 90, "color": "blue", "width": 2},
        {"tool": "fill", "x": 2, "y": 2, "color": "#6fa8dc"}
    ]"##;
    for a in daub_core::parse_script(script).unwrap() {
        e.run(&a).unwrap();
    }
    check("scene", &e.flattened());
}
