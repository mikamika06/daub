use crate::dialogs::{After, Dialog};
use crate::icons;
#[cfg(not(target_arch = "wasm32"))]
use crate::mcp::Exec;
use daub_core::actions::{Action, Reply};
use daub_core::canvas::Canvas;
use daub_core::color::Rgba;
use daub_core::editor::{Button, Editor, Event as EdEvent, Mods, Tool};
use eframe::egui::{self, Color32, ColorImage, CursorIcon, Event, Key, KeyboardShortcut, Modifiers, PointerButton, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2, pos2, vec2};
use std::collections::VecDeque;
#[cfg(not(target_arch = "wasm32"))]
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, OnceLock};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

pub type ReplyTx = Sender<Result<Reply, String>>;

pub enum Command {
    Act(Action, Option<ReplyTx>),
    Screenshot(PathBuf, Option<ReplyTx>),
    Quit,
    Connected(String),
}

#[cfg(not(target_arch = "wasm32"))]
pub struct GuiExec {
    pub tx: Sender<Command>,
    pub ctx: Arc<OnceLock<egui::Context>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl GuiExec {
    fn wake(&self) {
        if let Some(c) = self.ctx.get() {
            c.request_repaint();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Exec for GuiExec {
    fn exec(&self, a: Action) -> Result<Reply, String> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.tx.send(Command::Act(a, Some(tx))).map_err(|_| "the Daub window is closed".to_string())?;
        self.wake();
        rx.recv().map_err(|_| "the Daub window is closed".to_string())?
    }

    fn connected(&self, client: &str) {
        let _ = self.tx.send(Command::Connected(client.to_string()));
        self.wake();
    }
}

pub struct Launch {
    pub file: Option<PathBuf>,
    pub rx: Option<Receiver<Command>>,
    pub ctx_slot: Arc<OnceLock<egui::Context>>,
    pub speed: f32,
    pub record: Option<(PathBuf, u32)>,
    pub probe: bool,
    pub agent_mode: bool,
    pub socket: Option<PathBuf>,
    pub root: PathBuf,
    pub size: Option<(f32, f32)>,
    pub canvas: Option<(i32, i32)>,
}

pub const FACE: Color32 = Color32::from_rgb(192, 192, 192);
pub const HI: Color32 = Color32::WHITE;
pub const LIGHT: Color32 = Color32::from_rgb(223, 223, 223);
pub const SHADOW: Color32 = Color32::from_rgb(128, 128, 128);
pub const DARK: Color32 = Color32::BLACK;
pub const WORKSPACE: Color32 = Color32::from_rgb(128, 128, 128);
pub const NAVY: Color32 = Color32::from_rgb(0, 0, 128);
pub const AGENT: Color32 = Color32::from_rgb(255, 128, 0);

pub fn c32(c: Rgba) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn fill(p: &egui::Painter, r: Rect, c: Color32) {
    let mut m = egui::Mesh::default();
    m.add_colored_rect(r, c);
    p.add(egui::Shape::mesh(m));
}

pub fn bevel(p: &egui::Painter, r: Rect, raised: bool) {
    let (a, b, c, d) = if raised { (HI, DARK, LIGHT, SHADOW) } else { (SHADOW, HI, DARK, LIGHT) };
    let edges = |r: Rect, tl: Color32, br: Color32| {
        fill(p, Rect::from_min_max(r.min, pos2(r.max.x - 1.0, r.min.y + 1.0)), tl);
        fill(p, Rect::from_min_max(r.min, pos2(r.min.x + 1.0, r.max.y - 1.0)), tl);
        fill(p, Rect::from_min_max(pos2(r.min.x, r.max.y - 1.0), r.max), br);
        fill(p, Rect::from_min_max(pos2(r.max.x - 1.0, r.min.y), r.max), br);
    };
    edges(r, a, b);
    edges(r.shrink(1.0), c, d);
}

pub fn dashed_rect(p: &egui::Painter, r: Rect) {
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.add(egui::Shape::line(pts.to_vec(), Stroke::new(1.0, HI)));
    p.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.0, DARK), 3.0, 3.0));
}

pub fn dashed_path(p: &egui::Painter, pts: &[Pos2]) {
    if pts.len() < 2 {
        return;
    }
    p.add(egui::Shape::line(pts.to_vec(), Stroke::new(1.0, HI)));
    p.extend(egui::Shape::dashed_line(pts, Stroke::new(1.0, DARK), 3.0, 3.0));
}

struct Anim {
    action: Action,
    reply: Option<ReplyTx>,
    start: f64,
    dur: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Handle {
    Right,
    Bottom,
    Corner,
}

#[cfg(not(target_arch = "wasm32"))]
struct Recorder {
    tx: Option<Sender<Option<Arc<ColorImage>>>>,
    join: Option<std::thread::JoinHandle<()>>,
    fps: u32,
}

#[cfg(target_arch = "wasm32")]
struct Recorder {
    tx: Option<Sender<Option<Arc<ColorImage>>>>,
    fps: u32,
}

#[cfg(target_arch = "wasm32")]
impl Recorder {
    fn start(_path: PathBuf, fps: u32) -> Recorder {
        Recorder { tx: None, fps }
    }

    fn finish(&mut self) {}
}

#[cfg(not(target_arch = "wasm32"))]
impl Recorder {
    fn start(path: PathBuf, fps: u32) -> Recorder {
        let (tx, rx) = std::sync::mpsc::channel::<Option<Arc<ColorImage>>>();
        let join = std::thread::spawn(move || {
            let mut child: Option<(std::process::Child, [usize; 2])> = None;
            for img in rx {
                let Some(img) = img else { break };
                let size = img.resolution();
                if child.is_none() {
                    let spawned = std::process::Command::new("ffmpeg")
                        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", size[0], size[1]), "-r", &fps.to_string(), "-i", "-", "-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18", "-movflags", "+faststart"])
                        .arg(&path)
                        .stdin(std::process::Stdio::piped())
                        .spawn();
                    match spawned {
                        Ok(c) => child = Some((c, size)),
                        Err(e) => {
                            eprintln!("daub: cannot start ffmpeg for recording: {e}");
                            return;
                        }
                    }
                }
                if let Some((c, s)) = &mut child {
                    if *s == size {
                        if let Some(stdin) = c.stdin.as_mut() {
                            let _ = stdin.write_all(img.as_raw());
                        }
                    }
                }
            }
            if let Some((mut c, _)) = child {
                drop(c.stdin.take());
                let _ = c.wait();
            }
        });
        Recorder { tx: Some(tx), join: Some(join), fps }
    }

    fn finish(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(None);
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

pub struct PaintApp {
    pub ed: Editor,
    tex: Option<TextureHandle>,
    tex_size: (i32, i32),
    sel_tex: Option<TextureHandle>,
    sel_key: Option<(usize, usize, bool, Option<Rgba>)>,
    pub tool_tex: Vec<TextureHandle>,
    pub dither: TextureHandle,
    pub zoom: i32,
    pub grid: bool,
    pub show_tools: bool,
    pub show_colors: bool,
    pub show_status: bool,
    pub show_text_bar: bool,
    pub dialog: Option<Dialog>,
    rx: Option<Receiver<Command>>,
    queue: VecDeque<Command>,
    anim: Option<Anim>,
    wait_until: Option<(f64, Option<ReplyTx>)>,
    agent: Option<((i32, i32), f64)>,
    pub agent_name: Option<String>,
    pub agent_mode: bool,
    pub socket: Option<PathBuf>,
    pub root: PathBuf,
    speed: f32,
    press: Option<Button>,
    last_press: Option<(f64, (i32, i32))>,
    pub last_swatch: Option<(usize, f64)>,
    resize: Option<(Handle, (i32, i32))>,
    pub hover_px: Option<(i32, i32)>,
    scroll_to: Option<Vec2>,
    viewport: Rect,
    offset: Vec2,
    recorder: Option<Recorder>,
    frame_no: u64,
    start: Instant,
    probe: bool,
    title: String,
    pub fonts: Option<Vec<String>>,
    pub allow_close: bool,
    quit_now: bool,
    pub status: String,
    pub hover_status: Option<String>,
    pub shown_hover: Option<String>,
    pending_open: Option<PathBuf>,
    pub recent: Vec<PathBuf>,
    last_time: f64,
    pub caret_t0: f64,
}

fn tex_opts() -> TextureOptions {
    TextureOptions::NEAREST
}

fn color_image(w: usize, h: usize, px: &[Rgba]) -> ColorImage {
    ColorImage::new([w, h], px.iter().map(|p| Color32::from_rgba_premultiplied(p[0], p[1], p[2], p[3])).collect())
}

impl PaintApp {
    pub fn new(cc: &eframe::CreationContext<'_>, l: Launch) -> PaintApp {
        let ctx = &cc.egui_ctx;
        crate::chrome::apply_style(ctx);
        let tool_tex = Tool::ALL.iter().map(|t| ctx.load_texture(format!("tool-{}", t.id()), color_image(16, 16, &icons::tool_icon(*t)), tex_opts())).collect();
        let dither_px: Vec<Rgba> = vec![[255, 255, 255, 255], [192, 192, 192, 255], [192, 192, 192, 255], [255, 255, 255, 255]];
        let dither = ctx.load_texture(
            "dither",
            color_image(2, 2, &dither_px),
            TextureOptions { magnification: egui::TextureFilter::Nearest, minification: egui::TextureFilter::Nearest, wrap_mode: egui::TextureWrapMode::Repeat, mipmap_mode: None },
        );
        let (cw, ch) = l.canvas.unwrap_or((640, 480));
        let mut ed = Editor::new(cw, ch);
        let mut status = String::new();
        let mut recent = crate::recent::load();
        if let Some(p) = &l.file {
            match daub_core::io::load(p) {
                Ok(c) => {
                    ed.load(c, Some(p.clone()));
                    if !l.agent_mode {
                        crate::recent::remember(&mut recent, p);
                    }
                }
                Err(e) => status = e,
            }
        }
        let recorder = l.record.map(|(p, fps)| Recorder::start(p, fps));
        PaintApp {
            ed,
            tex: None,
            tex_size: (0, 0),
            sel_tex: None,
            sel_key: None,
            tool_tex,
            dither,
            zoom: 1,
            grid: false,
            show_tools: true,
            show_colors: true,
            show_status: true,
            show_text_bar: true,
            dialog: None,
            rx: l.rx,
            queue: VecDeque::new(),
            anim: None,
            wait_until: None,
            agent: None,
            agent_name: None,
            agent_mode: l.agent_mode,
            socket: l.socket,
            root: l.root,
            speed: l.speed,
            press: None,
            last_press: None,
            last_swatch: None,
            resize: None,
            hover_px: None,
            scroll_to: None,
            viewport: Rect::NOTHING,
            offset: Vec2::ZERO,
            recorder,
            frame_no: 0,
            start: Instant::now(),
            probe: l.probe,
            title: String::new(),
            fonts: None,
            allow_close: false,
            quit_now: false,
            status,
            caret_t0: 0.0,
            hover_status: None,
            shown_hover: None,
            pending_open: None,
            recent,
            last_time: 0.0,
        }
    }

    fn now(&self, ctx: &egui::Context) -> f64 {
        match &self.recorder {
            Some(r) => self.frame_no as f64 / r.fps as f64,
            None => ctx.input(|i| i.time),
        }
    }

    pub fn zoom_points(&self, ctx: &egui::Context) -> f32 {
        let ppp = ctx.pixels_per_point();
        let base = ppp.round().max(1.0);
        self.zoom as f32 * base / ppp
    }

    pub fn set_zoom(&mut self, z: i32, focus: Option<(i32, i32)>, ctx: &egui::Context) {
        let old = self.zoom_points(ctx);
        self.zoom = z.clamp(1, 16);
        let zp = self.zoom_points(ctx);
        self.scroll_to = Some(match focus {
            Some(f) => {
                let vw = self.viewport.width().max(100.0);
                let vh = self.viewport.height().max(100.0);
                vec2((f.0 as f32 * zp - vw / 2.0).max(0.0), (f.1 as f32 * zp - vh / 2.0).max(0.0))
            }
            None => self.offset * (zp / old),
        });
    }

    fn pump(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.rx {
            while let Ok(c) = rx.try_recv() {
                self.queue.push_back(c);
            }
        }
        let now = self.now(ctx);
        for _ in 0..10_000 {
            if let Some(a) = &self.anim {
                let t = ((now - a.start) / a.dur) as f32;
                if t >= 1.0 {
                    let a = self.anim.take().unwrap();
                    let r = self.ed.run(&a.action);
                    self.after_agent(&a.action, &r, now);
                    if let Some(tx) = a.reply {
                        let _ = tx.send(r);
                    }
                    continue;
                }
                let action = a.action.clone();
                if let Some(p) = self.ed.preview(&action, t) {
                    self.agent = Some((p, now));
                }
                ctx.request_repaint();
                break;
            }
            if let Some((until, _)) = &self.wait_until {
                if now < *until {
                    ctx.request_repaint();
                    break;
                }
                let (_, tx) = self.wait_until.take().unwrap();
                if let Some(tx) = tx {
                    let _ = tx.send(Ok(Reply { text: "ok".into(), png: None }));
                }
                continue;
            }
            let Some(cmd) = self.queue.pop_front() else { break };
            match cmd {
                Command::Act(a, tx) => {
                    self.press = None;
                    self.resize = None;
                    if let Action::Wait { ms } = a {
                        self.wait_until = Some((now + ms as f64 / 1000.0, tx));
                        continue;
                    }
                    if a.is_drawing() && self.speed > 0.0 {
                        let len = self.ed.anim_length(&a);
                        let dur = (len / self.speed).clamp(0.15, 1.6) as f64;
                        self.ed.begin_action(&a);
                        self.anim = Some(Anim { action: a, reply: tx, start: now, dur });
                        continue;
                    }
                    let r = self.ed.run(&a);
                    self.after_agent(&a, &r, now);
                    if let Some(tx) = tx {
                        let _ = tx.send(r);
                    }
                }
                Command::Screenshot(path, tx) => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                        let px: Vec<Rgba> = img.pixels().iter().map(|c| [c.r(), c.g(), c.b(), 255]).collect();
                        let cv = Canvas::from_pixels(img.width() as i32, img.height() as i32, px);
                        let r = daub_core::io::save(&cv, &path).map(|_| Reply { text: format!("ok: screenshot {}", path.display()), png: None });
                        if let Some(tx) = tx {
                            let _ = tx.send(r);
                        }
                    })));
                    ctx.request_repaint();
                    break;
                }
                Command::Quit => {
                    self.allow_close = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Command::Connected(name) => {
                    self.status = format!("{name} connected. It can draw here now.");
                    self.agent_name = Some(name);
                }
            }
        }
    }

    fn after_agent(&mut self, a: &Action, r: &Result<Reply, String>, now: f64) {
        let who = self.agent_name.clone().unwrap_or_else(|| "Agent".into());
        self.status = match r {
            Ok(_) => format!("{who}: {}", describe(a)),
            Err(e) => format!("{who}: {} failed: {e}", a.name()),
        };
        let animated = self.speed > 0.0 && a.is_drawing() && !matches!(a, Action::Fill { .. } | Action::Airbrush { .. });
        match (animated, a.end_point(), self.agent) {
            (false, Some(p), _) => self.agent = Some((p, now)),
            (_, _, Some((p, _))) if a.is_drawing() => self.agent = Some((p, now)),
            _ => {}
        }
    }

    fn sync_textures(&mut self, ctx: &egui::Context) {
        let cv = &mut self.ed.doc.canvas;
        let size = cv.size();
        let dirty = cv.take_dirty();
        if self.tex.is_none() || self.tex_size != size {
            let img = color_image(size.0 as usize, size.1 as usize, cv.pixels());
            match &mut self.tex {
                Some(t) => t.set(img, tex_opts()),
                None => self.tex = Some(ctx.load_texture("canvas", img, tex_opts())),
            }
            self.tex_size = size;
        } else if let Some(r) = dirty {
            let r = r.intersect(&cv.bounds());
            if !r.is_empty() {
                let px = cv.read_rect(r);
                let img = color_image(r.w() as usize, r.h() as usize, &px);
                if let Some(t) = &mut self.tex {
                    t.set_partial([r.x0 as usize, r.y0 as usize], img, tex_opts());
                }
            }
        }
        let key = self.ed.key();
        match self.ed.doc.sel() {
            Some(s) if s.floating => {
                let k = (s.img.pixels().as_ptr() as usize, s.img.pixels().len(), s.mask.is_some(), key);
                if self.sel_key != Some(k) || self.sel_tex.is_none() {
                    let px: Vec<Rgba> = s
                        .img
                        .pixels()
                        .iter()
                        .enumerate()
                        .map(|(i, &c)| {
                            let inside = s.mask.as_ref().map(|m| m[i]).unwrap_or(true);
                            if !inside || Some(c) == key { [0, 0, 0, 0] } else { c }
                        })
                        .collect();
                    let img = color_image(s.img.width() as usize, s.img.height() as usize, &px);
                    match &mut self.sel_tex {
                        Some(t) => t.set(img, tex_opts()),
                        None => self.sel_tex = Some(ctx.load_texture("selection", img, tex_opts())),
                    }
                    self.sel_key = Some(k);
                }
            }
            _ => self.sel_key = None,
        }
    }

    pub fn ed_event(&mut self, ev: EdEvent, ctx: &egui::Context) {
        if let EdEvent::Zoom { level, x, y } = ev {
            if self.zoom > 1 {
                self.set_zoom(1, Some((x, y)), ctx);
            } else {
                self.set_zoom(level.max(2), Some((x, y)), ctx);
            }
        }
    }

    pub fn select_tool(&mut self, t: Tool) {
        if self.anim.is_some() {
            return;
        }
        self.press = None;
        self.ed.set_tool(t);
        self.status.clear();
    }

    fn canvas_area(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let zp = self.zoom_points(&ctx);
        let (cw, ch) = self.ed.doc.canvas.size();
        let margin = 4.0;
        let content = vec2(cw as f32 * zp + margin * 2.0 + 8.0, ch as f32 * zp + margin * 2.0 + 8.0);
        {
            let v = ui.visuals_mut();
            v.extreme_bg_color = LIGHT;
            v.widgets.inactive.bg_fill = FACE;
            v.widgets.hovered.bg_fill = Color32::from_rgb(170, 170, 170);
            v.widgets.active.bg_fill = SHADOW;
        }
        let mut sa = egui::ScrollArea::both().auto_shrink(false);
        if let Some(off) = self.scroll_to.take() {
            sa = sa.scroll_offset(off);
        }
        let out = sa.show(ui, |ui| {
            let (rect, resp) = ui.allocate_exact_size(content, Sense::click_and_drag());
            let o = rect.min + vec2(margin, margin);
            let origin = pos2((o.x * ppp).round() / ppp, (o.y * ppp).round() / ppp);
            let crect = Rect::from_min_size(origin, vec2(cw as f32 * zp, ch as f32 * zp));
            self.canvas_input(ui, &resp, origin, zp, crect);
            self.sync_textures(&ctx);
            let p = ui.painter().clone();
            fill(&p, Rect::from_min_size(origin + vec2(2.0, 2.0), crect.size()), Color32::from_rgb(64, 64, 64));
            if let Some(t) = &self.tex {
                p.image(t.id(), crect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            let to_screen = |x: i32, y: i32| pos2(origin.x + x as f32 * zp, origin.y + y as f32 * zp);
            if let (Some(s), Some(t)) = (self.ed.doc.sel(), &self.sel_tex) {
                if s.floating && self.sel_key.is_some() {
                    let r = Rect::from_min_max(to_screen(s.x, s.y), to_screen(s.x + s.img.width(), s.y + s.img.height()));
                    let clip = p.with_clip_rect(crect.intersect(p.clip_rect()));
                    clip.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
            }
            if self.grid && zp >= 4.0 {
                let clip = p.clip_rect().intersect(crect);
                let line = Color32::from_rgb(128, 128, 128);
                let x0 = ((clip.min.x - origin.x) / zp).floor().max(0.0) as i32;
                let x1 = ((clip.max.x - origin.x) / zp).ceil().min(cw as f32) as i32;
                let y0 = ((clip.min.y - origin.y) / zp).floor().max(0.0) as i32;
                let y1 = ((clip.max.y - origin.y) / zp).ceil().min(ch as f32) as i32;
                let w = 1.0 / ppp;
                for x in x0..=x1 {
                    let sx = origin.x + x as f32 * zp;
                    fill(&p, Rect::from_min_max(pos2(sx, clip.min.y), pos2(sx + w, clip.max.y)), line);
                }
                for y in y0..=y1 {
                    let sy = origin.y + y as f32 * zp;
                    fill(&p, Rect::from_min_max(pos2(clip.min.x, sy), pos2(clip.max.x, sy + w)), line);
                }
            }
            let ov = self.ed.overlay();
            let half = 0.5;
            let srect = |r: daub_core::Rect| Rect::from_min_max(to_screen(r.x0, r.y0) + vec2(half, half), to_screen(r.x1, r.y1) - vec2(half, half));
            if let Some(r) = ov.sel_rect {
                dashed_rect(&p, srect(r));
            }
            if let Some(r) = ov.marquee {
                dashed_rect(&p, srect(r));
            }
            if let Some(r) = ov.text_box {
                dashed_rect(&p, srect(r));
            }
            if let Some(c) = self.ed.text_caret() {
                let since = self.now(&ctx) - self.caret_t0;
                if since % 1.06 < 0.53 {
                    let w = (zp.max(1.0) * ppp).round().max(1.0) / ppp;
                    let top = to_screen(c.x0, c.y0);
                    let r = Rect::from_min_size(top, vec2(w, c.h() as f32 * zp)).intersect(crect);
                    fill(&p, r, c32(self.ed.primary));
                }
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(0.53 - since % 0.53 + 0.005));
            }
            if !ov.lasso.is_empty() {
                let pts: Vec<Pos2> = ov.lasso.iter().map(|&(x, y)| to_screen(x, y) + vec2(zp / 2.0, zp / 2.0)).collect();
                dashed_path(&p, &pts);
            }
            if self.ed.doc.sel().is_none() && !self.ed.busy() {
                for h in [Handle::Right, Handle::Bottom, Handle::Corner] {
                    fill(&p, handle_rect(h, crect), NAVY);
                }
            }
            if let Some((h, cur)) = self.resize {
                let (nw, nh) = resize_target(h, cur, (cw, ch));
                dashed_rect(&p, Rect::from_min_size(origin, vec2(nw as f32 * zp, nh as f32 * zp)));
            }
            if let (Some(px), true) = (self.hover_px, resp.hovered()) {
                if self.ed.tool == Tool::Eraser && !self.ed.busy() {
                    let s = self.ed.opts.eraser;
                    let o = -(s / 2);
                    let r = Rect::from_min_max(to_screen(px.0 + o, px.1 + o), to_screen(px.0 + o + s, px.1 + o + s));
                    p.rect_stroke(r, 0.0, Stroke::new(1.0, DARK), egui::StrokeKind::Inside);
                }
            }
            let now = self.now(&ctx);
            if let Some((ap, t)) = self.agent {
                let age = now - t;
                if age < 1.8 {
                    let tip = to_screen(ap.0, ap.1) + vec2(zp / 2.0, zp / 2.0);
                    agent_cursor(&p, tip, self.agent_name.as_deref());
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                } else {
                    self.agent = None;
                }
            }
            crect
        });
        self.viewport = out.inner_rect;
        self.offset = out.state.clamped_offset();
    }

    fn canvas_input(&mut self, ui: &egui::Ui, resp: &egui::Response, origin: Pos2, zp: f32, crect: Rect) {
        let ctx = ui.ctx().clone();
        let events = ui.input(|i| i.events.clone());
        let time = ui.input(|i| i.time);
        let any_down = ui.input(|i| i.pointer.any_down());
        let to_px = |p: Pos2| (((p.x - origin.x) / zp).floor() as i32, ((p.y - origin.y) / zp).floor() as i32);
        let hovered = resp.hovered();
        let blocked = self.anim.is_some() || self.dialog.is_some();
        let mods_of = |m: Modifiers| Mods { shift: m.shift, ctrl: m.command || m.ctrl || m.alt };
        if hovered && !blocked {
            let icon = match self.ed.tool {
                Tool::Text => CursorIcon::Text,
                Tool::Select | Tool::FreeSelect => {
                    let inside = self.hover_px.and_then(|h| self.ed.doc.sel().map(|s| s.inside(h.0, h.1))).unwrap_or(false);
                    if inside { CursorIcon::Move } else { CursorIcon::Crosshair }
                }
                Tool::Magnifier => CursorIcon::ZoomIn,
                _ => CursorIcon::Crosshair,
            };
            let on_handle = self.hover_screen(ui).and_then(|pos| [Handle::Right, Handle::Bottom, Handle::Corner].into_iter().find(|h| handle_rect(*h, crect).expand(2.0).contains(pos)));
            let icon = match on_handle {
                Some(Handle::Right) if self.ed.doc.sel().is_none() => CursorIcon::ResizeHorizontal,
                Some(Handle::Bottom) if self.ed.doc.sel().is_none() => CursorIcon::ResizeVertical,
                Some(Handle::Corner) if self.ed.doc.sel().is_none() => CursorIcon::ResizeNwSe,
                _ => icon,
            };
            ctx.set_cursor_icon(icon);
        }
        for ev in events {
            match ev {
                Event::PointerMoved(pos) => {
                    let px = to_px(pos);
                    if hovered || self.press.is_some() {
                        self.hover_px = Some(px);
                    }
                    if let Some((h, _)) = self.resize {
                        self.resize = Some((h, px));
                        continue;
                    }
                    if self.press.is_some() && !blocked {
                        let m = ui.input(|i| i.modifiers);
                        self.ed.pointer_move(px, mods_of(m));
                    }
                }
                Event::PointerButton { pos, button, pressed: true, modifiers } if hovered && self.press.is_none() && !blocked => {
                    let b = match button {
                        PointerButton::Primary => {
                            if cfg!(target_os = "macos") && modifiers.ctrl && !modifiers.command {
                                Button::Right
                            } else {
                                Button::Left
                            }
                        }
                        PointerButton::Secondary => Button::Right,
                        _ => continue,
                    };
                    if self.ed.doc.sel().is_none() && !self.ed.busy() && b == Button::Left {
                        if let Some(h) = [Handle::Right, Handle::Bottom, Handle::Corner].into_iter().find(|h| handle_rect(*h, crect).expand(2.0).contains(pos)) {
                            self.resize = Some((h, to_px(pos)));
                            self.press = Some(b);
                            continue;
                        }
                    }
                    let px = to_px(pos);
                    let clicks = match self.last_press {
                        Some((t, p)) if time - t < 0.4 && (p.0 - px.0).abs() <= 2 && (p.1 - px.1).abs() <= 2 => 2,
                        _ => 1,
                    };
                    self.last_press = Some((time, px));
                    let m = Mods { shift: modifiers.shift, ctrl: if cfg!(target_os = "macos") { modifiers.command || modifiers.alt } else { modifiers.ctrl || modifiers.alt } };
                    let ev = self.ed.pointer_down(px, b, m, clicks);
                    self.press = Some(b);
                    self.ed_event(ev, &ctx);
                }
                Event::PointerButton { pos, pressed: false, modifiers, .. } if self.press.is_some() => {
                    self.finish_press(to_px(pos), mods_of(modifiers), &ctx);
                }
                _ => {}
            }
        }
        if !hovered && self.press.is_none() && self.resize.is_none() {
            self.hover_px = None;
        }
        if self.press.is_some() && !any_down {
            let px = self.hover_px.unwrap_or((0, 0));
            self.finish_press(px, Mods::default(), &ctx);
        }
        if self.press.is_some() && self.ed.tool == Tool::Airbrush {
            let dt = (time - self.last_time).clamp(0.0, 0.1) as f32;
            self.ed.tick(dt);
            ctx.request_repaint();
        }
        self.last_time = time;
    }

    fn hover_screen(&self, ui: &egui::Ui) -> Option<Pos2> {
        ui.input(|i| i.pointer.hover_pos())
    }

    fn finish_press(&mut self, px: (i32, i32), m: Mods, ctx: &egui::Context) {
        self.press = None;
        if let Some((h, cur)) = self.resize.take() {
            let (nw, nh) = resize_target(h, cur, self.ed.doc.canvas.size());
            if (nw, nh) != self.ed.doc.canvas.size() {
                self.ed.set_canvas_size(nw, nh);
            }
            return;
        }
        let ev = self.ed.pointer_up(px, m);
        self.ed_event(ev, ctx);
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let typing = self.ed.text.is_some();
        let focused = ctx.memory(|m| m.focused().is_some());
        let events = ctx.input(|i| i.events.clone());
        if self.dialog.is_none() {
            for ev in &events {
                match ev {
                    Event::Copy => self.copy(),
                    Event::Cut => self.cut(),
                    #[cfg(target_arch = "wasm32")]
                    Event::Paste(s) if typing && s == crate::clip::MARK => {}
                    Event::Paste(s) if typing => {
                        self.ed.text_insert(s);
                        self.caret_t0 = self.now(ctx);
                    }
                    Event::Paste(_) => self.paste(ctx),
                    Event::PasteImage(img) => {
                        let bytes: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
                        let cv = Canvas::from_rgba_bytes(img.width() as i32, img.height() as i32, &bytes);
                        self.paste_canvas(cv);
                    }
                    Event::Text(s) if typing => {
                        self.ed.text_insert(s);
                        self.caret_t0 = self.now(ctx);
                    }
                    Event::Key { key: Key::Enter, pressed: true, .. } if typing => {
                        self.ed.text_insert("\n");
                        self.caret_t0 = self.now(ctx);
                    }
                    Event::Key { key: Key::Backspace, pressed: true, .. } if typing => {
                        self.ed.text_backspace();
                        self.caret_t0 = self.now(ctx);
                    }
                    _ => {}
                }
            }
        }
        if focused || self.dialog.is_some() {
            return;
        }
        let cmd = Modifiers::COMMAND;
        let sc = |ctx: &egui::Context, m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)));
        if sc(ctx, cmd | Modifiers::SHIFT, Key::Z) || sc(ctx, cmd, Key::Y) {
            self.redo();
        }
        if sc(ctx, cmd, Key::Z) {
            self.undo();
        }
        if sc(ctx, cmd | Modifiers::SHIFT, Key::S) {
            self.save_as();
        }
        if sc(ctx, cmd, Key::S) {
            self.save();
        }
        if sc(ctx, cmd | Modifiers::SHIFT, Key::N) {
            self.ed.clear_image();
        }
        if sc(ctx, cmd, Key::N) {
            self.guard(After::New);
        }
        if sc(ctx, cmd, Key::O) {
            self.guard(After::Open);
        }
        if sc(ctx, cmd, Key::Q) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if sc(ctx, cmd, Key::A) {
            self.ed.select_all();
        }
        if sc(ctx, cmd, Key::R) {
            self.dialog = Some(Dialog::flip_rotate());
        }
        if sc(ctx, cmd, Key::W) {
            self.dialog = Some(Dialog::stretch_skew());
        }
        if sc(ctx, cmd, Key::I) {
            self.ed.invert_colors();
        }
        if sc(ctx, cmd, Key::E) {
            self.dialog = Some(Dialog::attributes(self.ed.doc.canvas.size()));
        }
        if sc(ctx, cmd, Key::T) {
            self.show_tools = !self.show_tools;
        }
        if sc(ctx, cmd, Key::L) {
            self.show_colors = !self.show_colors;
        }
        if sc(ctx, cmd, Key::G) {
            self.grid = !self.grid;
        }
        if sc(ctx, cmd, Key::PageUp) || sc(ctx, cmd, Key::Num0) {
            self.set_zoom(1, None, ctx);
        }
        if sc(ctx, cmd, Key::PageDown) {
            self.set_zoom(4, None, ctx);
        }
        if sc(ctx, cmd, Key::Equals) || sc(ctx, cmd, Key::Plus) {
            let z = next_zoom(self.zoom, true);
            self.set_zoom(z, self.hover_px, ctx);
        }
        if sc(ctx, cmd, Key::Minus) {
            let z = next_zoom(self.zoom, false);
            self.set_zoom(z, self.hover_px, ctx);
        }
        if !typing {
            if sc(ctx, Modifiers::NONE, Key::Delete) || sc(ctx, Modifiers::NONE, Key::Backspace) {
                self.ed.delete_selection();
            }
        }
        if !egui::Popup::is_any_open(ctx) && sc(ctx, Modifiers::NONE, Key::Escape) {
            if typing {
                self.ed.commit_text();
            } else if self.ed.busy() {
                self.press = None;
                self.ed.cancel();
            } else {
                self.ed.drop_selection();
            }
        }
    }

    pub fn undo(&mut self) {
        if self.anim.is_none() {
            self.press = None;
            self.ed.undo();
        }
    }

    pub fn redo(&mut self) {
        if self.anim.is_none() {
            self.press = None;
            self.ed.redo();
        }
    }

    pub fn copy(&mut self) {
        if self.ed.text.is_some() {
            return;
        }
        if let Some(c) = self.ed.copy_selection() {
            crate::clip::put(&c);
            self.ed.clip = Some(c);
        }
    }

    pub fn cut(&mut self) {
        if self.ed.text.is_some() {
            return;
        }
        if let Some(c) = self.ed.cut_selection() {
            crate::clip::put(&c);
            self.ed.clip = Some(c);
        }
    }

    pub fn paste(&mut self, _ctx: &egui::Context) {
        let c = match crate::clip::get() {
            crate::clip::Content::Image(c) => Some(c),
            crate::clip::Content::Other => None,
            crate::clip::Content::Unavailable => self.ed.clip.clone(),
        };
        match c {
            Some(c) => self.paste_canvas(c),
            None => self.status = "The clipboard holds no picture.".into(),
        }
    }

    pub fn paste_canvas(&mut self, c: Canvas) {
        let (cw, ch) = self.ed.doc.canvas.size();
        let (w, h) = c.size();
        if w > cw || h > ch {
            let nw = cw.max(w);
            let nh = ch.max(h);
            self.ed.set_canvas_size(nw, nh);
        }
        self.ed.paste(c, (0, 0));
    }

    pub fn guard(&mut self, then: After) {
        if self.ed.modified() && !self.agent_mode {
            self.dialog = Some(Dialog::Confirm(then));
        } else {
            self.after(then);
        }
    }

    pub fn after(&mut self, then: After) {
        match then {
            After::New => {
                let (w, h) = self.ed.doc.canvas.size();
                self.ed.new_image(w, h, daub_core::color::WHITE);
            }
            After::Open => self.open(),
            After::OpenPending => {
                if let Some(p) = self.pending_open.take() {
                    self.open_path(p);
                }
                #[cfg(target_arch = "wasm32")]
                self.open_dropped();
            }
            After::Quit => {
                self.allow_close = true;
                self.quit_now = true;
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(&mut self) {
        let picked = rfd::FileDialog::new().set_title("Open").add_filter("Pictures", &["png", "jpg", "jpeg", "bmp", "gif"]).add_filter("All files", &["*"]).pick_file();
        if let Some(p) = picked {
            self.open_path(p);
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn agent_busy(&self) -> bool {
        self.anim.is_some() || !self.queue.is_empty()
    }

    #[cfg(target_arch = "wasm32")]
    pub fn hurry(&mut self) {
        self.speed = 0.0;
        if let Some(a) = &mut self.anim {
            a.start = f64::NEG_INFINITY;
        }
    }

    pub fn open_later(&mut self, p: PathBuf) {
        self.pending_open = Some(p);
        self.guard(After::OpenPending);
    }

    pub fn open_path(&mut self, p: PathBuf) {
        match daub_core::io::load(&p) {
            Ok(c) => {
                crate::recent::remember(&mut self.recent, &p);
                self.ed.load(c, Some(p));
                self.zoom = 1;
            }
            Err(e) => {
                if !p.exists() {
                    crate::recent::forget(&mut self.recent, &p);
                }
                self.dialog = Some(Dialog::Message("Open".into(), e));
            }
        }
    }

    pub fn save(&mut self) -> bool {
        match self.ed.path.clone() {
            Some(p) if daub_core::io::Format::from_path(&p).is_some() => self.save_to(p),
            _ => self.save_as(),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn save_as(&mut self) -> bool {
        let name = self.ed.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "untitled.png".into());
        let picked = rfd::FileDialog::new().set_title("Save As").set_file_name(name).add_filter("PNG", &["png"]).add_filter("JPEG", &["jpg", "jpeg"]).add_filter("Bitmap", &["bmp"]).add_filter("GIF", &["gif"]).save_file();
        match picked {
            Some(mut p) => {
                if daub_core::io::Format::from_path(&p).is_none() {
                    p.set_extension("png");
                }
                self.save_to(p)
            }
            None => false,
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn save_to(&mut self, p: PathBuf) -> bool {
        self.ed.finish_interaction();
        match daub_core::io::save(&self.ed.flattened(), &p) {
            Ok(()) => {
                crate::recent::remember(&mut self.recent, &p);
                self.ed.mark_saved(p);
                true
            }
            Err(e) => {
                self.dialog = Some(Dialog::Message("Save".into(), e));
                false
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn copy_to(&mut self) {
        let Some(c) = self.ed.copy_selection() else { return };
        if let Some(mut p) = rfd::FileDialog::new().set_title("Copy To").set_file_name("selection.png").save_file() {
            if daub_core::io::Format::from_path(&p).is_none() {
                p.set_extension("png");
            }
            if let Err(e) = daub_core::io::save(&c, &p) {
                self.dialog = Some(Dialog::Message("Copy To".into(), e));
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn paste_from(&mut self) {
        if let Some(p) = rfd::FileDialog::new().set_title("Paste From").add_filter("Pictures", &["png", "jpg", "jpeg", "bmp", "gif"]).pick_file() {
            match daub_core::io::load(&p) {
                Ok(c) => self.paste_canvas(c),
                Err(e) => self.dialog = Some(Dialog::Message("Paste From".into(), e)),
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn file_drop(&mut self, ctx: &egui::Context) {
        let (hovering, dropped) = ctx.input(|i| (!i.raw.hovered_files.is_empty(), i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).find(|p| !p.as_os_str().is_empty())));
        if hovering {
            self.hover_status = Some("Drop the picture to open it.".into());
        }
        if let Some(p) = dropped {
            if self.dialog.is_none() && self.anim.is_none() {
                self.open_later(p);
            }
        }
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let name = self.ed.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "untitled".into());
        let t = format!("{name} - Daub");
        if t != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(t.clone()));
            self.title = t;
        }
    }
}

fn describe(a: &Action) -> String {
    match a {
        Action::DrawLine { .. } => "drew a line".into(),
        Action::DrawPolyline { .. } => "drew a stroke".into(),
        Action::DrawCurve { .. } => "drew a curve".into(),
        Action::DrawRect { rounded: Some(true), .. } => "drew a rounded rectangle".into(),
        Action::DrawRect { .. } => "drew a rectangle".into(),
        Action::DrawEllipse { .. } => "drew an ellipse".into(),
        Action::DrawPolygon { .. } => "drew a polygon".into(),
        Action::Fill { .. } => "filled an area".into(),
        Action::Airbrush { .. } => "sprayed the airbrush".into(),
        Action::Erase { .. } => "erased".into(),
        Action::Text { text, .. } => format!("wrote \"{}\"", text.chars().take(40).collect::<String>()),
        Action::GetCanvasPng { .. } => "looked at the picture".into(),
        Action::GetState { .. } => "read the state".into(),
        Action::SetColor { .. } => "picked a colour".into(),
        Action::SetTool { name, .. } => format!("picked the {name} tool"),
        Action::NewCanvas { width, height, .. } => format!("started a new {width}x{height} picture"),
        Action::Undo { .. } => "undid".into(),
        Action::Redo { .. } => "redid".into(),
        Action::Save { path } => format!("saved {path}"),
        Action::Open { path } => format!("opened {path}"),
        other => other.name().replace('_', " "),
    }
}

fn next_zoom(z: i32, up: bool) -> i32 {
    let levels = [1, 2, 3, 4, 6, 8, 12, 16];
    if up {
        levels.iter().copied().find(|&l| l > z).unwrap_or(16)
    } else {
        levels.iter().rev().copied().find(|&l| l < z).unwrap_or(1)
    }
}

fn handle_rect(h: Handle, c: Rect) -> Rect {
    let s = 4.0;
    match h {
        Handle::Right => Rect::from_min_size(pos2(c.max.x, c.center().y - s / 2.0), vec2(s, s)),
        Handle::Bottom => Rect::from_min_size(pos2(c.center().x - s / 2.0, c.max.y), vec2(s, s)),
        Handle::Corner => Rect::from_min_size(c.max, vec2(s, s)),
    }
}

fn resize_target(h: Handle, cur: (i32, i32), size: (i32, i32)) -> (i32, i32) {
    let w = cur.0.clamp(1, daub_core::canvas::MAX_SIDE);
    let hh = cur.1.clamp(1, daub_core::canvas::MAX_SIDE);
    match h {
        Handle::Right => (w, size.1),
        Handle::Bottom => (size.0, hh),
        Handle::Corner => (w, hh),
    }
}

fn agent_cursor(p: &egui::Painter, tip: Pos2, name: Option<&str>) {
    let s = 1.1;
    let pts: Vec<Pos2> = [(0.0, 0.0), (0.0, 15.0), (4.0, 11.5), (7.0, 17.5), (9.5, 16.5), (6.5, 10.5), (11.5, 10.5)].iter().map(|&(x, y)| tip + vec2(x * s, y * s)).collect();
    p.add(egui::Shape::convex_polygon(pts[..3].to_vec(), AGENT, Stroke::NONE));
    p.add(egui::Shape::convex_polygon(vec![pts[0], pts[2], pts[5], pts[6]], AGENT, Stroke::NONE));
    p.add(egui::Shape::convex_polygon(vec![pts[2], pts[3], pts[4], pts[5]], AGENT, Stroke::NONE));
    let mut outline = pts.clone();
    outline.push(pts[0]);
    p.add(egui::Shape::line(outline, Stroke::new(1.0, DARK)));
    let label = match name {
        Some(n) if !n.is_empty() => n.to_string(),
        _ => "agent".to_string(),
    };
    let font = egui::FontId::proportional(11.0);
    let galley = p.layout_no_wrap(label, font, DARK);
    let at = tip + vec2(13.0, 16.0);
    let bg = Rect::from_min_size(at - vec2(3.0, 1.0), galley.size() + vec2(6.0, 2.0));
    p.rect_filled(bg, 2.0, Color32::from_rgb(255, 236, 200));
    p.rect_stroke(bg, 2.0, Stroke::new(1.0, AGENT), egui::StrokeKind::Inside);
    p.galley(at, galley, DARK);
}

impl eframe::App for PaintApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.frame_no += 1;
        self.shown_hover = self.hover_status.take();
        let had_dialog = self.dialog.is_some();
        if self.probe && self.frame_no == 2 {
            let ms = self.start.elapsed().as_secs_f64() * 1000.0;
            let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
            eprintln!("DAUB_FIRST_FRAME main_ms={ms:.1} unix={unix:.4}");
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.probe && self.frame_no == 1 {
            ctx.request_repaint();
        }
        self.pump(&ctx);
        #[cfg(target_arch = "wasm32")]
        self.web_inbox();
        #[cfg(target_arch = "wasm32")]
        self.web_demo(&ctx);
        self.shortcuts(&ctx);
        self.file_drop(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close && self.ed.modified() && !self.agent_mode && self.recorder.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.dialog = Some(Dialog::Confirm(After::Quit));
        }
        egui::Panel::top("menu").frame(egui::Frame::NONE.fill(FACE).inner_margin(egui::Margin::symmetric(2, 1))).show(ui, |ui| self.menu_bar(ui));
        if self.show_status {
            egui::Panel::bottom("status").frame(egui::Frame::NONE.fill(FACE).inner_margin(egui::Margin::symmetric(2, 2))).exact_size(24.0).show(ui, |ui| self.status_bar(ui));
        }
        if self.show_colors {
            egui::Panel::bottom("colors").frame(egui::Frame::NONE.fill(FACE)).exact_size(46.0).show(ui, |ui| self.color_box(ui));
        }
        if self.show_tools {
            egui::Panel::left("tools").frame(egui::Frame::NONE.fill(FACE)).resizable(false).exact_size(60.0).show(ui, |ui| self.tool_box(ui));
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(WORKSPACE)).show(ui, |ui| self.canvas_area(ui));
        if self.ed.tool == Tool::Text && self.show_text_bar {
            self.fonts_window(&ctx);
        }
        self.dialogs(&ctx);
        if !had_dialog && self.dialog.is_some() {
            egui::Popup::close_all(&ctx);
        }
        if self.hover_status != self.shown_hover {
            ctx.request_repaint();
        }
        if std::mem::take(&mut self.quit_now) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.update_title(&ctx);
        if let Some(r) = &self.recorder {
            if let Some(tx) = r.tx.clone() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                    let _ = tx.send(Some(img));
                })));
                ctx.request_repaint();
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(r) = &mut self.recorder {
            r.finish();
        }
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        FACE.to_normalized_gamma_f32()
    }
}
