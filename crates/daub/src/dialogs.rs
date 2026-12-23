use crate::app::{DARK, FACE, HI, NAVY, PaintApp, c32};
use daub_core::color::{Rgba, hsv_to_rgb, rgb, rgb_to_hsv, to_hex};
use daub_core::transform::Xform;
use eframe::egui::{self, Color32, Sense, Stroke, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    New,
    Open,
    OpenPending,
    Quit,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    Attributes { w: i32, h: i32 },
    FlipRotate { choice: u8, angle: u8 },
    StretchSkew { sx: f64, sy: f64, kx: f64, ky: f64 },
    EditColors { h: f32, s: f32, v: f32, slot: Option<usize>, hex: String },
    Zoom(i32),
    About,
    Agent,
    Confirm(After),
    Message(String, String),
}

impl Dialog {
    pub fn attributes(size: (i32, i32)) -> Dialog {
        Dialog::Attributes { w: size.0, h: size.1 }
    }

    pub fn flip_rotate() -> Dialog {
        Dialog::FlipRotate { choice: 0, angle: 0 }
    }

    pub fn stretch_skew() -> Dialog {
        Dialog::StretchSkew { sx: 100.0, sy: 100.0, kx: 0.0, ky: 0.0 }
    }

    pub fn edit_colors(c: Rgba, slot: Option<usize>) -> Dialog {
        let (h, s, v) = rgb_to_hsv(c);
        Dialog::EditColors { h, s, v, slot, hex: to_hex(c) }
    }
}

enum Outcome {
    Open,
    Ok,
    Cancel,
}

fn title_bar(ui: &mut egui::Ui, title: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().max(260.0), 20.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, NAVY);
    ui.painter().text(pos2(r.min.x + 6.0, r.center().y), egui::Align2::LEFT_CENTER, title, egui::FontId::proportional(13.0), HI);
    ui.add_space(6.0);
}

fn buttons(ui: &mut egui::Ui, ok: &str) -> Outcome {
    ui.add_space(8.0);
    let mut out = Outcome::Open;
    ui.horizontal(|ui| {
        if ui.add(egui::Button::new(ok).min_size(vec2(72.0, 22.0))).clicked() {
            out = Outcome::Ok;
        }
        if ui.add(egui::Button::new("Cancel").min_size(vec2(72.0, 22.0))).clicked() {
            out = Outcome::Cancel;
        }
    });
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        out = Outcome::Cancel;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        out = Outcome::Ok;
    }
    out
}

const BASIC_COLORS: [u32; 48] = [
    0xff8080, 0xffff80, 0x80ff80, 0x00ff80, 0x80ffff, 0x0080ff, 0xff80c0, 0xff80ff,
    0xff0000, 0xffff00, 0x80ff00, 0x00ff40, 0x00ffff, 0x0080c0, 0x8080c0, 0xff00ff,
    0x804040, 0xff8040, 0x00ff00, 0x008080, 0x004080, 0x8080ff, 0x800040, 0xff0080,
    0x800000, 0xff8000, 0x008000, 0x008040, 0x0000ff, 0x0000a0, 0x800080, 0x8000ff,
    0x400000, 0x804000, 0x004000, 0x004040, 0x000080, 0x000040, 0x400040, 0x400080,
    0x000000, 0x808000, 0x808040, 0x808080, 0x408080, 0xc0c0c0, 0x400040, 0xffffff,
];

fn basic_colors(ui: &mut egui::Ui, current: Rgba) -> Option<Rgba> {
    let mut picked = None;
    ui.vertical(|ui| {
        ui.label("Basic colors:");
        ui.add_space(2.0);
        let (grid, _) = ui.allocate_exact_size(vec2(8.0 * 22.0, 6.0 * 18.0), Sense::hover());
        let p = ui.painter().clone();
        for (i, &x) in BASIC_COLORS.iter().enumerate() {
            let c = rgb((x >> 16) as u8, (x >> 8) as u8, x as u8);
            let cell = egui::Rect::from_min_size(grid.min + vec2((i % 8) as f32 * 22.0, (i / 8) as f32 * 18.0), vec2(20.0, 16.0));
            let r = cell.shrink(2.0);
            p.rect_filled(r, 0.0, c32(c));
            p.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_gray(128)), egui::StrokeKind::Outside);
            if c == current {
                p.rect_stroke(cell, 0.0, Stroke::new(1.0, DARK), egui::StrokeKind::Inside);
            }
            if ui.interact(cell, ui.scope_id().with(("basic-color", i)), Sense::click()).clicked() {
                picked = Some(c);
            }
        }
    });
    picked
}

fn hs_field(ui: &mut egui::Ui, h: &mut f32, s: &mut f32, v: f32) -> bool {
    let size = vec2(200.0, 140.0);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let mut mesh = egui::Mesh::default();
    let (nx, ny) = (36, 8);
    for j in 0..=ny {
        for i in 0..=nx {
            let hh = i as f32 / nx as f32 * 360.0;
            let ss = 1.0 - j as f32 / ny as f32;
            let c = hsv_to_rgb(hh, ss, 1.0);
            mesh.colored_vertex(pos2(r.min.x + r.width() * i as f32 / nx as f32, r.min.y + r.height() * j as f32 / ny as f32), c32(c));
        }
    }
    for j in 0..ny {
        for i in 0..nx {
            let a = (j * (nx + 1) + i) as u32;
            let b = a + 1;
            let c = a + nx as u32 + 1;
            let d = c + 1;
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(b, d, c);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, DARK), egui::StrokeKind::Outside);
    let cx = r.min.x + *h / 360.0 * r.width();
    let cy = r.min.y + (1.0 - *s) * r.height();
    let ring = if v > 0.5 { DARK } else { HI };
    ui.painter().circle_stroke(pos2(cx, cy), 4.0, Stroke::new(1.5, ring));
    if let Some(p) = resp.interact_pointer_pos() {
        if resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on() {
            *h = ((p.x - r.min.x) / r.width() * 360.0).clamp(0.0, 359.9);
            *s = (1.0 - (p.y - r.min.y) / r.height()).clamp(0.0, 1.0);
            return true;
        }
    }
    false
}

fn v_slider(ui: &mut egui::Ui, h: f32, s: f32, v: &mut f32) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(18.0, 140.0), Sense::click_and_drag());
    let mut mesh = egui::Mesh::default();
    let top = c32(hsv_to_rgb(h, s, 1.0));
    mesh.colored_vertex(r.left_top(), top);
    mesh.colored_vertex(r.right_top(), top);
    mesh.colored_vertex(r.left_bottom(), Color32::BLACK);
    mesh.colored_vertex(r.right_bottom(), Color32::BLACK);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, DARK), egui::StrokeKind::Outside);
    let y = r.min.y + (1.0 - *v) * r.height();
    ui.painter().add(egui::Shape::convex_polygon(vec![pos2(r.max.x + 2.0, y), pos2(r.max.x + 8.0, y - 4.0), pos2(r.max.x + 8.0, y + 4.0)], DARK, Stroke::NONE));
    if let Some(p) = resp.interact_pointer_pos() {
        if resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on() {
            *v = (1.0 - (p.y - r.min.y) / r.height()).clamp(0.0, 1.0);
            return true;
        }
    }
    false
}

pub fn agent_config() -> String {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "daub".into());
    format!("{{\n  \"mcpServers\": {{\n    \"daub\": {{\n      \"command\": \"{exe}\",\n      \"args\": [\"--mcp\"]\n    }}\n  }}\n}}")
}

impl PaintApp {
    pub fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dialog.take() else { return };
        let mut done: Option<bool> = None;
        let modal = egui::Modal::new(egui::Id::unique("daub-dialog")).frame(egui::Frame::NONE.fill(FACE).stroke(Stroke::new(1.0, DARK)).inner_margin(egui::Margin { left: 0, right: 0, top: 0, bottom: 10 }));
        modal.show(ctx, |ui| {
            ui.set_min_width(280.0);
            ui.set_max_width(match &d {
                Dialog::Agent => 600.0,
                Dialog::EditColors { .. } => 470.0,
                _ => 340.0,
            });
            let title = match &d {
                Dialog::Attributes { .. } => "Attributes",
                Dialog::FlipRotate { .. } => "Flip and Rotate",
                Dialog::StretchSkew { .. } => "Stretch and Skew",
                Dialog::EditColors { .. } => "Edit Colors",
                Dialog::Zoom(_) => "Custom Zoom",
                Dialog::About => "About Daub",
                Dialog::Agent => "Let an Agent Draw",
                Dialog::Confirm(_) => "Daub",
                Dialog::Message(t, _) => t.as_str(),
            }
            .to_string();
            title_bar(ui, &title);
            egui::Frame::NONE.inner_margin(egui::Margin::symmetric(12, 0)).show(ui, |ui| {
                match &mut d {
                    Dialog::Attributes { w, h } => {
                        egui::Grid::new("attr").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                            ui.label("Width:");
                            ui.add(egui::DragValue::new(w).range(1..=daub_core::canvas::MAX_SIDE).suffix(" px"));
                            ui.end_row();
                            ui.label("Height:");
                            ui.add(egui::DragValue::new(h).range(1..=daub_core::canvas::MAX_SIDE).suffix(" px"));
                            ui.end_row();
                        });
                        if ui.button("Default (640 x 480)").clicked() {
                            *w = 640;
                            *h = 480;
                        }
                        match buttons(ui, "OK") {
                            Outcome::Ok => {
                                self.ed.set_canvas_size(*w, *h);
                                done = Some(true);
                            }
                            Outcome::Cancel => done = Some(false),
                            Outcome::Open => {}
                        }
                    }
                    Dialog::FlipRotate { choice, angle } => {
                        ui.radio_value(choice, 0, "Flip horizontal");
                        ui.radio_value(choice, 1, "Flip vertical");
                        ui.radio_value(choice, 2, "Rotate by angle");
                        ui.add_enabled_ui(*choice == 2, |ui| {
                            ui.indent("angles", |ui| {
                                ui.radio_value(angle, 0, "90°");
                                ui.radio_value(angle, 1, "180°");
                                ui.radio_value(angle, 2, "270°");
                            });
                        });
                        match buttons(ui, "OK") {
                            Outcome::Ok => {
                                let x = match (*choice, *angle) {
                                    (0, _) => Xform::FlipH,
                                    (1, _) => Xform::FlipV,
                                    (_, 0) => Xform::Rot90,
                                    (_, 1) => Xform::Rot180,
                                    _ => Xform::Rot270,
                                };
                                let _ = self.ed.transform(x);
                                done = Some(true);
                            }
                            Outcome::Cancel => done = Some(false),
                            Outcome::Open => {}
                        }
                    }
                    Dialog::StretchSkew { sx, sy, kx, ky } => {
                        ui.strong("Stretch");
                        egui::Grid::new("stretch").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                            ui.label("Horizontal:");
                            ui.add(egui::DragValue::new(sx).range(1.0..=500.0).suffix(" %"));
                            ui.end_row();
                            ui.label("Vertical:");
                            ui.add(egui::DragValue::new(sy).range(1.0..=500.0).suffix(" %"));
                            ui.end_row();
                        });
                        ui.add_space(6.0);
                        ui.strong("Skew");
                        egui::Grid::new("skew").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                            ui.label("Horizontal:");
                            ui.add(egui::DragValue::new(kx).range(-89.0..=89.0).suffix(" °"));
                            ui.end_row();
                            ui.label("Vertical:");
                            ui.add(egui::DragValue::new(ky).range(-89.0..=89.0).suffix(" °"));
                            ui.end_row();
                        });
                        match buttons(ui, "OK") {
                            Outcome::Ok => {
                                let (w, h) = match self.ed.doc.sel() {
                                    Some(s) => s.img.size(),
                                    None => self.ed.doc.canvas.size(),
                                };
                                let mut err = None;
                                if (*sx - 100.0).abs() > 1e-9 || (*sy - 100.0).abs() > 1e-9 {
                                    let nw = ((w as f64 * *sx / 100.0).round() as usize).max(1);
                                    let nh = ((h as f64 * *sy / 100.0).round() as usize).max(1);
                                    err = self.ed.transform(Xform::Resize(nw, nh)).err();
                                }
                                if err.is_none() && (kx.abs() > 1e-9 || ky.abs() > 1e-9) {
                                    err = self.ed.transform(Xform::Skew(*kx, *ky)).err();
                                }
                                done = Some(true);
                                if let Some(e) = err {
                                    self.status = e;
                                }
                            }
                            Outcome::Cancel => done = Some(false),
                            Outcome::Open => {}
                        }
                    }
                    Dialog::EditColors { h, s, v, slot, hex } => {
                        let mut changed = false;
                        ui.horizontal(|ui| {
                            if let Some(c) = basic_colors(ui, hsv_to_rgb(*h, *s, *v)) {
                                let (a, b2, c2) = rgb_to_hsv(c);
                                *h = a;
                                *s = b2;
                                *v = c2;
                                changed = true;
                            }
                            ui.add_space(10.0);
                            changed |= hs_field(ui, h, s, *v);
                            ui.add_space(4.0);
                            changed |= v_slider(ui, *h, *s, v);
                        });
                        let c = hsv_to_rgb(*h, *s, *v);
                        let mut rr = c[0];
                        let mut gg = c[1];
                        let mut bb = c[2];
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let (sw, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
                            ui.painter().rect_filled(sw, 0.0, c32(c));
                            ui.painter().rect_stroke(sw, 0.0, Stroke::new(1.0, DARK), egui::StrokeKind::Outside);
                            ui.vertical(|ui| {
                                let mut rgb_changed = false;
                                ui.horizontal(|ui| {
                                    ui.label("Red");
                                    rgb_changed |= ui.add(egui::DragValue::new(&mut rr).range(0..=255)).changed();
                                    ui.label("Green");
                                    rgb_changed |= ui.add(egui::DragValue::new(&mut gg).range(0..=255)).changed();
                                    ui.label("Blue");
                                    rgb_changed |= ui.add(egui::DragValue::new(&mut bb).range(0..=255)).changed();
                                });
                                if rgb_changed {
                                    let (a, b2, c2) = rgb_to_hsv(rgb(rr, gg, bb));
                                    *h = a;
                                    *s = b2;
                                    *v = c2;
                                    *hex = to_hex(rgb(rr, gg, bb));
                                }
                                ui.horizontal(|ui| {
                                    ui.label("Hex");
                                    let r = ui.add(egui::TextEdit::singleline(hex).desired_width(80.0));
                                    if r.changed() {
                                        if let Some(c) = daub_core::color::parse_color(hex) {
                                            let (a, b2, c2) = rgb_to_hsv(c);
                                            *h = a;
                                            *s = b2;
                                            *v = c2;
                                        }
                                    }
                                });
                            });
                        });
                        if changed {
                            *hex = to_hex(hsv_to_rgb(*h, *s, *v));
                        }
                        let c = hsv_to_rgb(*h, *s, *v);
                        let ok = if slot.is_some() { "Set palette color" } else { "Set primary color" };
                        match buttons(ui, ok) {
                            Outcome::Ok => {
                                if let Some(i) = slot {
                                    self.ed.palette[*i] = c;
                                }
                                self.ed.primary = c;
                                done = Some(true);
                            }
                            Outcome::Cancel => done = Some(false),
                            Outcome::Open => {}
                        }
                    }
                    Dialog::Zoom(z) => {
                        for (lvl, label) in [(1, "100%"), (2, "200%"), (4, "400%"), (6, "600%"), (8, "800%"), (16, "1600%")] {
                            ui.radio_value(z, lvl, label);
                        }
                        match buttons(ui, "OK") {
                            Outcome::Ok => {
                                let zz = *z;
                                self.set_zoom(zz, None, ctx);
                                done = Some(true);
                            }
                            Outcome::Cancel => done = Some(false),
                            Outcome::Open => {}
                        }
                    }
                    Dialog::About => {
                        ui.heading("Daub");
                        ui.label(format!("Version {}", crate::mcp::VERSION));
                        ui.label("Classic Paint, native on macOS and Linux.\nYour AI agent can draw in it: run `daub --mcp`.");
                        ui.add_space(4.0);
                        ui.label("MIT licence. Built with egui, image, fontdue and fontdb.\nThe icons are drawn for Daub; no Microsoft artwork is used.");
                        if ui.add(egui::Button::new("OK").min_size(vec2(72.0, 22.0))).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter)) {
                            done = Some(true);
                        }
                    }
                    Dialog::Agent => {
                        ui.label("Add Daub to your MCP client's config. The agent's drawing shows live in a Daub window:");
                        let cfg = agent_config();
                        let mut shown = cfg.clone();
                        ui.add(egui::TextEdit::multiline(&mut shown).font(egui::FontId::monospace(11.0)).desired_rows(8).desired_width(560.0));
                        ui.horizontal(|ui| {
                            if ui.button("Copy").clicked() {
                                ui.ctx().copy_text(cfg.clone());
                            }
                        });
                        ui.add_space(4.0);
                        if cfg!(target_arch = "wasm32") {
                            ui.label("Agents draw in the downloaded app. This page only replays one recorded session.");
                        } else {
                            match &self.socket {
                                Some(p) => ui.label(format!("This window also accepts agents on the socket {}.\nConnect with: daub --connect", p.display())),
                                None => ui.label("To let an agent draw in this window, start Daub with --listen,\nthen point the agent at: daub --connect"),
                            };
                            ui.label(format!("Agents open and save pictures only in {}.\nStart Daub with --root DIR to choose another folder.", self.root.display()));
                        }
                        if let Some(n) = &self.agent_name {
                            ui.label(format!("Connected now: {n}"));
                        }
                        if ui.add(egui::Button::new("Close").min_size(vec2(72.0, 22.0))).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            done = Some(true);
                        }
                    }
                    Dialog::Confirm(then) => {
                        let name = self.ed.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "untitled".into());
                        ui.label(format!("Save changes to {name}?"));
                        ui.add_space(8.0);
                        let then = *then;
                        ui.horizontal(|ui| {
                            if ui.add(egui::Button::new("Save").min_size(vec2(72.0, 22.0))).clicked() {
                                done = Some(true);
                                if self.save() {
                                    self.after(then);
                                }
                            }
                            if ui.add(egui::Button::new("Don't Save").min_size(vec2(72.0, 22.0))).clicked() {
                                done = Some(true);
                                self.after(then);
                            }
                            if ui.add(egui::Button::new("Cancel").min_size(vec2(72.0, 22.0))).clicked() {
                                done = Some(false);
                            }
                        });
                    }
                    Dialog::Message(_, text) => {
                        ui.label(text.as_str());
                        if ui.add(egui::Button::new("OK").min_size(vec2(72.0, 22.0))).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter)) {
                            done = Some(true);
                        }
                    }
                }
            });
        });
        if done.is_none() && self.dialog.is_none() {
            self.dialog = Some(d);
        }
    }
}
