use crate::app::{DARK, FACE, HI, NAVY, PaintApp, SHADOW, bevel, c32, fill};
use crate::dialogs::{After, Dialog};
use daub_core::editor::{AIRBRUSH_SIZES, BRUSHES, ERASER_SIZES, LINE_WIDTHS, MAGNIFY_LEVELS, TOLERANCES, Tool};
use daub_core::raster::{FillStyle, Stamp};
use eframe::egui::{self, Color32, CornerRadius, Key, KeyboardShortcut, Modifiers, Rect, Sense, Stroke, pos2, vec2};

pub fn apply_style(ctx: &egui::Context) {
    let mut v = egui::Visuals::light();
    v.panel_fill = FACE;
    v.window_fill = FACE;
    v.faint_bg_color = FACE;
    v.extreme_bg_color = Color32::WHITE;
    v.window_corner_radius = CornerRadius::ZERO;
    v.menu_corner_radius = CornerRadius::ZERO;
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow { offset: [2, 2], blur: 0, spread: 0, color: Color32::from_black_alpha(90) };
    v.window_stroke = Stroke::new(1.0, DARK);
    v.selection.bg_fill = NAVY;
    v.selection.stroke = Stroke::new(1.0, HI);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::ZERO;
        w.expansion = 0.0;
    }
    v.widgets.noninteractive.bg_fill = FACE;
    v.widgets.noninteractive.weak_bg_fill = FACE;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, SHADOW);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, DARK);
    v.widgets.inactive.bg_fill = Color32::WHITE;
    v.widgets.inactive.weak_bg_fill = FACE;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, SHADOW);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, DARK);
    v.widgets.hovered.bg_fill = Color32::WHITE;
    v.widgets.hovered.weak_bg_fill = FACE;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, DARK);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, DARK);
    v.widgets.active.bg_fill = Color32::WHITE;
    v.widgets.active.weak_bg_fill = crate::app::LIGHT;
    v.widgets.active.bg_stroke = Stroke::new(1.0, DARK);
    v.widgets.active.fg_stroke = Stroke::new(1.0, DARK);
    v.widgets.open.weak_bg_fill = NAVY;
    v.widgets.open.bg_fill = NAVY;
    v.widgets.open.fg_stroke = Stroke::new(1.0, HI);
    v.override_text_color = None;
    ctx.set_theme(egui::ThemePreference::Light);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    if let Some(z) = std::env::var("DAUB_UI_SCALE").ok().and_then(|v| v.parse::<f32>().ok()) {
        ctx.set_zoom_factor(z);
    }
    ctx.all_styles_mut(|s| {
        s.visuals = v.clone();
        s.spacing.item_spacing = vec2(6.0, 3.0);
        s.spacing.button_padding = vec2(6.0, 2.0);
        s.spacing.menu_margin = egui::Margin::same(2);
        s.interaction.selectable_labels = false;
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.spacing.scroll.bar_width = 14.0;
        s.spacing.scroll.fade.strength = 0.0;
    });
}

pub fn menu_look(ui: &mut egui::Ui) {
    let w = &mut ui.visuals_mut().widgets;
    for st in [&mut w.hovered, &mut w.active] {
        st.weak_bg_fill = NAVY;
        st.bg_fill = NAVY;
        st.fg_stroke = Stroke::new(1.0, HI);
    }
}

fn item(ui: &mut egui::Ui, label: &str, sc: Option<KeyboardShortcut>) -> bool {
    let mut b = egui::Button::new(label);
    if let Some(s) = sc {
        b = b.shortcut_text(ui.ctx().format_shortcut(&s));
    }
    ui.add(b).clicked()
}

fn check(ui: &mut egui::Ui, label: &str, on: bool, sc: Option<KeyboardShortcut>) -> bool {
    let mut b = egui::Button::new(format!("     {label}"));
    if let Some(s) = sc {
        b = b.shortcut_text(ui.ctx().format_shortcut(&s));
    }
    let resp = ui.add(b);
    if on {
        let c = if resp.hovered() { HI } else { DARK };
        let r = resp.rect;
        let x = r.min.x + 6.0;
        let y = r.center().y;
        ui.painter().add(egui::Shape::line(vec![pos2(x, y), pos2(x + 3.0, y + 3.0), pos2(x + 9.0, y - 4.0)], Stroke::new(2.0, c)));
    }
    resp.clicked()
}

const CMD: Modifiers = Modifiers::COMMAND;

const FONT_SIZES: [u32; 16] = [8, 9, 10, 11, 12, 14, 16, 18, 20, 22, 24, 26, 28, 36, 48, 72];

fn toggle(text: egui::RichText, on: bool) -> egui::Button<'static> {
    egui::Button::new(text.color(DARK)).fill(if on { crate::app::LIGHT } else { FACE }).stroke(Stroke::new(1.0, if on { DARK } else { SHADOW })).min_size(vec2(24.0, 22.0))
}

fn k(m: Modifiers, key: Key) -> Option<KeyboardShortcut> {
    Some(KeyboardShortcut::new(m, key))
}

impl PaintApp {
    pub fn menu_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        egui::MenuBar::new().ui(ui, |ui| {
            menu_look(ui);
            ui.menu_button("File", |ui| {
                menu_look(ui);
                if item(ui, "New", k(CMD, Key::N)) {
                    self.guard(After::New);
                }
                if item(ui, "Open…", k(CMD, Key::O)) {
                    self.guard(After::Open);
                }
                if item(ui, "Save", k(CMD, Key::S)) {
                    self.save();
                }
                if !cfg!(target_arch = "wasm32") {
                    if item(ui, "Save As…", k(CMD | Modifiers::SHIFT, Key::S)) {
                        self.save_as();
                    }
                    if !self.recent.is_empty() {
                        ui.separator();
                        let mut pick = None;
                        for (i, p) in self.recent.iter().enumerate() {
                            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.display().to_string());
                            if item(ui, &format!("{} {name}", i + 1), None) {
                                pick = Some(p.clone());
                            }
                        }
                        if let Some(p) = pick {
                            self.open_later(p);
                        }
                    }
                    ui.separator();
                    if item(ui, "Exit", k(CMD, Key::Q)) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            });
            ui.menu_button("Edit", |ui| {
                menu_look(ui);
                let undo = match self.ed.doc.undo_label() {
                    Some(l) => format!("Undo {l}"),
                    None => "Undo".into(),
                };
                if ui.add_enabled(self.ed.doc.can_undo(), egui::Button::new(undo).shortcut_text(ctx.format_shortcut(&KeyboardShortcut::new(CMD, Key::Z)))).clicked() {
                    self.undo();
                }
                if ui.add_enabled(self.ed.doc.can_redo(), egui::Button::new("Repeat").shortcut_text(ctx.format_shortcut(&KeyboardShortcut::new(CMD, Key::Y)))).clicked() {
                    self.redo();
                }
                ui.separator();
                let has_sel = self.ed.doc.sel().is_some();
                if ui.add_enabled(has_sel, egui::Button::new("Cut").shortcut_text(ctx.format_shortcut(&KeyboardShortcut::new(CMD, Key::X)))).clicked() {
                    self.cut();
                }
                if ui.add_enabled(has_sel, egui::Button::new("Copy").shortcut_text(ctx.format_shortcut(&KeyboardShortcut::new(CMD, Key::C)))).clicked() {
                    self.copy();
                }
                if item(ui, "Paste", k(CMD, Key::V)) {
                    self.paste(&ctx);
                }
                if ui.add_enabled(has_sel, egui::Button::new("Clear Selection").shortcut_text("Del")).clicked() {
                    self.ed.delete_selection();
                }
                if item(ui, "Select All", k(CMD, Key::A)) {
                    self.ed.select_all();
                }
                ui.separator();
                if ui.add_enabled(has_sel, egui::Button::new("Copy To…")).clicked() {
                    self.copy_to();
                }
                if item(ui, "Paste From…", None) {
                    self.paste_from();
                }
            });
            ui.menu_button("View", |ui| {
                menu_look(ui);
                if check(ui, "Tool Box", self.show_tools, k(CMD, Key::T)) {
                    self.show_tools = !self.show_tools;
                }
                if check(ui, "Color Box", self.show_colors, k(CMD, Key::L)) {
                    self.show_colors = !self.show_colors;
                }
                if check(ui, "Status Bar", self.show_status, None) {
                    self.show_status = !self.show_status;
                }
                if check(ui, "Text Toolbar", self.show_text_bar, None) {
                    self.show_text_bar = !self.show_text_bar;
                }
                ui.separator();
                ui.menu_button("Zoom", |ui| {
                    menu_look(ui);
                    if item(ui, "Normal Size", k(CMD, Key::PageUp)) {
                        self.set_zoom(1, None, &ctx);
                    }
                    if item(ui, "Large Size", k(CMD, Key::PageDown)) {
                        self.set_zoom(4, None, &ctx);
                    }
                    if item(ui, "Zoom In", k(CMD, Key::Equals)) {
                        let z = (self.zoom * 2).min(16);
                        self.set_zoom(z, None, &ctx);
                    }
                    if item(ui, "Zoom Out", k(CMD, Key::Minus)) {
                        let z = (self.zoom / 2).max(1);
                        self.set_zoom(z, None, &ctx);
                    }
                    if item(ui, "Custom…", None) {
                        self.dialog = Some(Dialog::Zoom(self.zoom));
                    }
                    ui.separator();
                    if check(ui, "Show Grid", self.grid, k(CMD, Key::G)) {
                        self.grid = !self.grid;
                    }
                });
            });
            ui.menu_button("Image", |ui| {
                menu_look(ui);
                if item(ui, "Flip/Rotate…", k(CMD, Key::R)) {
                    self.dialog = Some(Dialog::flip_rotate());
                }
                if item(ui, "Stretch/Skew…", k(CMD, Key::W)) {
                    self.dialog = Some(Dialog::stretch_skew());
                }
                if item(ui, "Invert Colors", k(CMD, Key::I)) {
                    self.ed.invert_colors();
                }
                if item(ui, "Attributes…", k(CMD, Key::E)) {
                    self.dialog = Some(Dialog::attributes(self.ed.doc.canvas.size()));
                }
                if item(ui, "Clear Image", k(CMD | Modifiers::SHIFT, Key::N)) {
                    self.ed.clear_image();
                }
                if ui.add_enabled(self.ed.doc.sel().is_some(), egui::Button::new("Crop to Selection")).clicked() {
                    self.ed.crop_to_selection();
                }
                if check(ui, "Draw Opaque", !self.ed.opts.transparent, None) {
                    self.ed.opts.transparent = !self.ed.opts.transparent;
                }
            });
            ui.menu_button("Colors", |ui| {
                menu_look(ui);
                if item(ui, "Edit Colors…", None) {
                    let slot = self.ed.palette.iter().position(|c| *c == self.ed.primary);
                    self.dialog = Some(Dialog::edit_colors(self.ed.primary, slot));
                }
                if item(ui, "Reset Palette", None) {
                    self.ed.palette = daub_core::color::DEFAULT_PALETTE.to_vec();
                }
            });
            ui.menu_button("Help", |ui| {
                menu_look(ui);
                if item(ui, "Let an Agent Draw…", None) {
                    self.dialog = Some(Dialog::Agent);
                }
                if item(ui, "About Daub", None) {
                    self.dialog = Some(Dialog::About);
                }
            });
        });
    }

    pub fn tool_box(&mut self, ui: &mut egui::Ui) {
        let p = ui.painter().clone();
        let top = ui.max_rect().min + vec2(5.0, 6.0);
        for (i, t) in Tool::ALL.iter().enumerate() {
            let r = Rect::from_min_size(top + vec2((i % 2) as f32 * 25.0, (i / 2) as f32 * 25.0), vec2(25.0, 25.0));
            let resp = ui.interact(r, ui.scope_id().with(("tool", i)), Sense::click()).on_hover_text(t.label());
            let sel = self.ed.tool == *t;
            if sel {
                p.image(self.dither.id(), r.shrink(2.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(r.width() / 2.0, r.height() / 2.0)), Color32::WHITE);
                bevel(&p, r, false);
            } else {
                fill(&p, r, FACE);
                bevel(&p, r, true);
            }
            let off = if sel { vec2(1.0, 1.0) } else { vec2(0.0, 0.0) };
            let ir = Rect::from_center_size(r.center() + off, vec2(16.0, 16.0));
            let ir = Rect::from_min_size(pos2(ir.min.x.round(), ir.min.y.round()), ir.size());
            p.image(self.tool_tex[i].id(), ir, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            if resp.clicked() {
                self.select_tool(*t);
            }
            if resp.hovered() {
                self.hover_status = Some(t.hint().to_string());
            }
        }
        let ob = Rect::from_min_size(top + vec2(3.0, 8.0 * 25.0 + 6.0), vec2(44.0, 68.0));
        bevel(&p, ob, false);
        self.options_box(ui, ob.shrink(3.0));
    }

    fn option_cells(&mut self, ui: &mut egui::Ui, area: Rect, cols: usize, rows: usize, selected: usize, draw: impl Fn(&egui::Painter, Rect, usize, bool)) -> Option<usize> {
        let p = ui.painter().clone();
        let cw = area.width() / cols as f32;
        let ch = area.height() / rows as f32;
        let mut clicked = None;
        for i in 0..cols * rows {
            let r = Rect::from_min_size(area.min + vec2((i % cols) as f32 * cw, (i / cols) as f32 * ch), vec2(cw, ch));
            let r = Rect::from_min_max(pos2(r.min.x.round(), r.min.y.round()), pos2(r.max.x.round(), r.max.y.round()));
            let on = i == selected;
            if on {
                fill(&p, r, NAVY);
            }
            draw(&p, r, i, on);
            if ui.interact(r, ui.scope_id().with(("opt", i)), Sense::click()).clicked() {
                clicked = Some(i);
            }
        }
        clicked
    }

    fn options_box(&mut self, ui: &mut egui::Ui, area: Rect) {
        let fg = |on: bool| if on { HI } else { DARK };
        match self.ed.tool {
            Tool::Select | Tool::FreeSelect | Tool::Text => {
                let sel = if self.ed.opts.transparent { 1 } else { 0 };
                let r = self.option_cells(ui, area, 1, 2, sel, |p, r, i, on| {
                    let c = r.center();
                    let bx = Rect::from_center_size(c, vec2(30.0, 22.0));
                    if i == 0 {
                        fill(p, bx, Color32::WHITE);
                    }
                    p.rect_stroke(bx, 0.0, Stroke::new(1.0, fg(on)), egui::StrokeKind::Inside);
                    p.circle_filled(c + vec2(-5.0, 2.0), 6.0, Color32::from_rgb(0, 160, 160));
                    fill(p, Rect::from_center_size(c + vec2(6.0, -2.0), vec2(10.0, 10.0)), Color32::from_rgb(200, 0, 0));
                });
                if let Some(i) = r {
                    self.ed.opts.transparent = i == 1;
                    if self.ed.text.is_some() {
                        self.ed.render_text_preview();
                    }
                }
            }
            Tool::Eraser => {
                let sel = ERASER_SIZES.iter().position(|&s| s == self.ed.opts.eraser).unwrap_or(9);
                if let Some(i) = self.option_cells(ui, area, 1, 4, sel, |p, r, i, on| {
                    let s = ERASER_SIZES[i] as f32;
                    fill(p, Rect::from_center_size(r.center(), vec2(s, s)), fg(on));
                }) {
                    self.ed.opts.eraser = ERASER_SIZES[i];
                }
            }
            Tool::Fill => {
                let sel = TOLERANCES.iter().position(|&t| t == self.ed.opts.tolerance).unwrap_or(9);
                if let Some(i) = self.option_cells(ui, area, 1, 3, sel, |p, r, i, on| {
                    let label = ["exact", "near", "loose"][i];
                    p.text(r.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(10.0), fg(on));
                }) {
                    self.ed.opts.tolerance = TOLERANCES[i];
                }
            }
            Tool::Magnifier => {
                let sel = MAGNIFY_LEVELS.iter().position(|&m| m == self.ed.opts.magnify).unwrap_or(9);
                if let Some(i) = self.option_cells(ui, area, 1, 4, sel, |p, r, i, on| {
                    p.text(r.center(), egui::Align2::CENTER_CENTER, format!("{}x", MAGNIFY_LEVELS[i]), egui::FontId::proportional(11.0), fg(on));
                }) {
                    let z = MAGNIFY_LEVELS[i];
                    self.ed.opts.magnify = z;
                    let ctx = ui.ctx().clone();
                    self.set_zoom(z, None, &ctx);
                }
            }
            Tool::Brush => {
                let sel = self.ed.opts.brush;
                if let Some(i) = self.option_cells(ui, area, 3, 4, sel, |p, r, i, on| {
                    let (shape, size) = BRUSHES[i];
                    let st = Stamp::brush(shape, size);
                    let c = r.center();
                    for &(dx, dy) in &st.offsets {
                        fill(p, Rect::from_min_size(pos2(c.x.round() + dx as f32, c.y.round() + dy as f32), vec2(1.0, 1.0)), fg(on));
                    }
                }) {
                    self.ed.opts.brush = i;
                }
            }
            Tool::Airbrush => {
                let sel = AIRBRUSH_SIZES.iter().position(|&s| s == self.ed.opts.airbrush).unwrap_or(9);
                if let Some(i) = self.option_cells(ui, area, 1, 3, sel, |p, r, i, on| {
                    let d = AIRBRUSH_SIZES[i];
                    let mut rng = 7u64 + i as u64;
                    let rad = d / 2;
                    let c = r.center();
                    for _ in 0..(d * 2) {
                        let dx = (daub_core::raster::rng_next(&mut rng) % (2 * rad as u64 + 1)) as i32 - rad;
                        let dy = (daub_core::raster::rng_next(&mut rng) % (2 * rad as u64 + 1)) as i32 - rad;
                        if dx * dx + dy * dy <= rad * rad {
                            let s = 18.0 / 24.0;
                            fill(p, Rect::from_min_size(pos2((c.x + dx as f32 * s).round(), (c.y + dy as f32 * s * 0.8).round()), vec2(1.0, 1.0)), fg(on));
                        }
                    }
                }) {
                    self.ed.opts.airbrush = AIRBRUSH_SIZES[i];
                }
            }
            Tool::Line | Tool::Curve => {
                let sel = LINE_WIDTHS.iter().position(|&w| w == self.ed.opts.line_width).unwrap_or(9);
                if let Some(i) = self.option_cells(ui, area, 1, 5, sel, |p, r, i, on| {
                    let w = LINE_WIDTHS[i] as f32;
                    fill(p, Rect::from_min_size(pos2(r.min.x + 5.0, (r.center().y - w / 2.0).round()), vec2(r.width() - 10.0, w)), fg(on));
                }) {
                    self.ed.opts.line_width = LINE_WIDTHS[i];
                }
            }
            Tool::Rect | Tool::Ellipse | Tool::RoundRect | Tool::Polygon => {
                let styles = [FillStyle::Outline, FillStyle::Both, FillStyle::Fill];
                let sel = styles.iter().position(|&s| s == self.ed.opts.fill_style).unwrap_or(0);
                if let Some(i) = self.option_cells(ui, area, 1, 3, sel, |p, r, i, on| {
                    let b = Rect::from_center_size(r.center(), vec2(28.0, 12.0));
                    let b = Rect::from_min_size(pos2(b.min.x.round(), b.min.y.round()), b.size());
                    match i {
                        0 => {
                            p.rect_stroke(b, 0.0, Stroke::new(1.0, fg(on)), egui::StrokeKind::Inside);
                        }
                        1 => {
                            fill(p, b, Color32::from_rgb(128, 128, 128));
                            p.rect_stroke(b, 0.0, Stroke::new(1.0, fg(on)), egui::StrokeKind::Inside);
                        }
                        _ => {
                            fill(p, b, Color32::from_rgb(128, 128, 128));
                        }
                    }
                }) {
                    self.ed.opts.fill_style = styles[i];
                }
            }
            Tool::Pencil | Tool::Picker => {}
        }
    }

    fn repeat_click(&mut self, key: usize, now: f64) -> bool {
        let again = matches!(self.last_swatch, Some((k, t)) if k == key && now - t < 0.4);
        self.last_swatch = if again { None } else { Some((key, now)) };
        again
    }

    pub fn color_box(&mut self, ui: &mut egui::Ui) {
        let p = ui.painter().clone();
        let top = ui.max_rect().min + vec2(5.0, 5.0);
        let cur = Rect::from_min_size(top, vec2(32.0, 32.0));
        p.image(self.dither.id(), cur, Rect::from_min_max(pos2(0.0, 0.0), pos2(16.0, 16.0)), Color32::WHITE);
        bevel(&p, cur, false);
        let sec = Rect::from_min_size(top + vec2(13.0, 13.0), vec2(14.0, 14.0));
        let pri = Rect::from_min_size(top + vec2(5.0, 5.0), vec2(14.0, 14.0));
        bevel(&p, sec, true);
        fill(&p, sec.shrink(2.0), c32(self.ed.secondary));
        bevel(&p, pri, true);
        fill(&p, pri.shrink(2.0), c32(self.ed.primary));
        let now = ui.input(|i| i.time);
        if ui.interact(cur, ui.scope_id().with("current"), Sense::click()).on_hover_text("Left button: primary colour. Right button: secondary colour.").clicked() && self.repeat_click(usize::MAX, now) {
            self.dialog = Some(Dialog::edit_colors(self.ed.primary, None));
        }
        let x0 = top.x + 36.0;
        let n = self.ed.palette.len();
        let cols = n.div_ceil(2);
        for i in 0..n {
            let r = Rect::from_min_size(pos2(x0 + (i % cols) as f32 * 16.0, top.y + (i / cols) as f32 * 16.0), vec2(16.0, 16.0));
            bevel(&p, r, false);
            fill(&p, r.shrink(2.0), c32(self.ed.palette[i]));
            let resp = ui.interact(r, ui.scope_id().with(("swatch", i)), Sense::click());
            if resp.clicked() && self.repeat_click(i, now) {
                self.dialog = Some(Dialog::edit_colors(self.ed.palette[i], Some(i)));
            } else if resp.clicked() {
                self.ed.primary = self.ed.palette[i];
                if self.ed.text.is_some() {
                    self.ed.render_text_preview();
                }
            } else if resp.secondary_clicked() {
                self.ed.secondary = self.ed.palette[i];
                if self.ed.text.is_some() {
                    self.ed.render_text_preview();
                }
            }
            if resp.hovered() {
                let c = self.ed.palette[i];
                self.hover_status = Some(format!("{}: click for primary, right-click for secondary, double-click to edit", daub_core::color::to_hex(c)));
            }
        }
    }

    pub fn status_bar(&mut self, ui: &mut egui::Ui) {
        let p = ui.painter().clone();
        let full = ui.max_rect();
        let w2 = 110.0;
        let r1 = Rect::from_min_max(full.min, pos2(full.max.x - 2.0 * w2 - 4.0, full.max.y));
        let r2 = Rect::from_min_max(pos2(r1.max.x + 2.0, full.min.y), pos2(r1.max.x + 2.0 + w2, full.max.y));
        let r3 = Rect::from_min_max(pos2(r2.max.x + 2.0, full.min.y), full.max);
        for r in [r1, r2, r3] {
            let r = Rect::from_min_max(pos2(r.min.x.round(), r.min.y.round()), pos2(r.max.x.round(), r.max.y.round()));
            p.rect_filled(r, 0.0, FACE);
            p.rect_stroke(r, 0.0, Stroke::new(1.0, SHADOW), egui::StrokeKind::Inside);
        }
        let font = egui::FontId::proportional(12.0);
        let text = match &self.shown_hover {
            Some(h) => h.clone(),
            None if self.status.is_empty() => self.ed.tool.hint().to_string(),
            None => self.status.clone(),
        };
        let clip = p.with_clip_rect(r1.shrink(2.0));
        clip.text(pos2(r1.min.x + 5.0, r1.center().y), egui::Align2::LEFT_CENTER, text, font.clone(), DARK);
        if let Some((x, y)) = self.hover_px {
            let (w, h) = self.ed.doc.canvas.size();
            if x >= 0 && y >= 0 && x < w && y < h {
                p.text(pos2(r2.min.x + 6.0, r2.center().y), egui::Align2::LEFT_CENTER, format!("{x}, {y}"), font.clone(), DARK);
            }
        }
        let size = self.ed.overlay().marquee.or(self.ed.doc.sel().map(|s| s.rect()));
        let label = match size {
            Some(r) => format!("{} x {}", r.w(), r.h()),
            None => {
                let (w, h) = self.ed.doc.canvas.size();
                format!("{w} x {h}  {}%", self.zoom * 100)
            }
        };
        p.text(pos2(r3.min.x + 6.0, r3.center().y), egui::Align2::LEFT_CENTER, label, font, DARK);
    }

    pub fn fonts_window(&mut self, ctx: &egui::Context) {
        let screen = ctx.content_rect();
        let width = 318.0;
        let at = pos2((screen.right() - width - 14.0).max(screen.left() + 64.0), screen.top() + 30.0);
        let mut close = false;
        egui::Window::new("Fonts")
            .id(egui::Id::unique("daub-fonts"))
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .default_pos(at)
            .constrain(true)
            .frame(egui::Frame::NONE.fill(FACE).stroke(Stroke::new(1.0, DARK)).inner_margin(egui::Margin { left: 2, right: 2, top: 2, bottom: 4 }))
            .show(ctx, |ui| {
                ui.set_width(width);
                let (bar, _) = ui.allocate_exact_size(vec2(width, 18.0), Sense::hover());
                let p = ui.painter();
                fill(p, bar, NAVY);
                p.text(pos2(bar.min.x + 5.0, bar.center().y), egui::Align2::LEFT_CENTER, "Fonts", egui::FontId::proportional(12.0), HI);
                let xr = Rect::from_min_size(pos2(bar.max.x - 16.0, bar.min.y + 2.0), vec2(14.0, 14.0));
                let xresp = ui.interact(xr, egui::Id::unique("daub-fonts-close"), Sense::click());
                fill(p, xr, FACE);
                bevel(p, xr, !xresp.is_pointer_button_down_on());
                let c = xr.center();
                for (a, b) in [(vec2(-3.5, -3.0), vec2(3.5, 4.0)), (vec2(3.5, -3.0), vec2(-3.5, 4.0))] {
                    p.line_segment([c + a, c + b], Stroke::new(1.5, DARK));
                }
                if xresp.clicked() {
                    close = true;
                }
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    self.text_bar(ui);
                });
            });
        if close {
            self.show_text_bar = false;
        }
    }

    pub fn text_bar(&mut self, ui: &mut egui::Ui) {
        if self.fonts.is_none() {
            self.fonts = Some(self.ed.fonts.families());
        }
        let mut changed = false;
        let cur = self.ed.opts.text.family.clone();
        egui::ComboBox::from_id_salt("font-family").selected_text(&cur).width(150.0).height(320.0).show_ui(ui, |ui| {
            menu_look(ui);
            for name in ["sans-serif", "serif", "monospace"].iter().map(|s| s.to_string()).chain(self.fonts.clone().unwrap_or_default()) {
                if ui.selectable_label(cur == name, &name).clicked() {
                    self.ed.opts.text.family = name.clone();
                    changed = true;
                }
            }
        });
        let size = self.ed.opts.text.size;
        let shown = if (size - size.round()).abs() < 0.05 { format!("{}", size.round() as i32) } else { format!("{size:.1}") };
        egui::ComboBox::from_id_salt("font-size").selected_text(shown).width(46.0).height(320.0).show_ui(ui, |ui| {
            menu_look(ui);
            for s in FONT_SIZES {
                if ui.selectable_label((size - s as f32).abs() < 0.05, s.to_string()).clicked() {
                    self.ed.opts.text.size = s as f32;
                    changed = true;
                }
            }
        });
        let opts = &mut self.ed.opts.text;
        for (label, on) in [(egui::RichText::new("B").strong(), &mut opts.bold), (egui::RichText::new("I").italics(), &mut opts.italic), (egui::RichText::new("U").underline(), &mut opts.underline)] {
            if ui.add(toggle(label, *on)).clicked() {
                *on = !*on;
                changed = true;
            }
        }
        if changed && self.ed.text.is_some() {
            self.ed.render_text_preview();
        }
    }
}
