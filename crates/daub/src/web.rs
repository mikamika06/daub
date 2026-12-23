use crate::app::{Command, Launch, PaintApp};
use crate::dialogs::{After, Dialog};
use daub_core::io::Format;
use eframe::egui;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, mpsc};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

const DEMO: &str = include_str!("../../../demo/starry-night.json");

#[derive(Clone, Copy)]
enum Purpose {
    Open,
    Paste,
    Drop,
}

type Incoming = (Purpose, String, Result<Vec<u8>, String>);

thread_local! {
    static INBOX: RefCell<Vec<Incoming>> = const { RefCell::new(Vec::new()) };
    static DROPPED: RefCell<Option<(String, Vec<u8>)>> = const { RefCell::new(None) };
    static CTX: RefCell<Option<egui::Context>> = const { RefCell::new(None) };
    static DEMO_ON: Cell<bool> = const { Cell::new(true) };
}

fn set_hint(text: &str) {
    if let Some(e) = document().and_then(|d| d.get_element_by_id("hint")) {
        e.set_text_content(Some(text));
    }
}

fn deliver(item: Incoming) {
    INBOX.with_borrow_mut(|v| v.push(item));
    CTX.with_borrow(|c| {
        if let Some(c) = c {
            c.request_repaint();
        }
    });
}

fn document() -> Option<web_sys::Document> {
    web_sys::window()?.document()
}

fn pick(purpose: Purpose) {
    let Some(input) = document().and_then(|d| d.create_element("input").ok()).and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok()) else { return };
    input.set_type("file");
    input.set_accept(".png,.jpg,.jpeg,.bmp,.gif,image/*");
    let chosen = input.clone();
    let on_change = Closure::once_into_js(move || {
        let Some(file) = chosen.files().and_then(|f| f.get(0)) else { return };
        wasm_bindgen_futures::spawn_local(async move {
            let bytes = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await.map(|b| js_sys::Uint8Array::new(&b).to_vec()).map_err(|_| "the browser could not read the file".to_string());
            deliver((purpose, file.name(), bytes));
        });
    });
    input.set_onchange(Some(on_change.unchecked_ref()));
    input.click();
}

fn download(name: &str, png: &[u8]) -> Result<(), JsValue> {
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(png));
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("image/png");
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)?;
    let a: web_sys::HtmlAnchorElement = document().ok_or(JsValue::NULL)?.create_element("a")?.dyn_into()?;
    a.set_href(&url);
    a.set_download(name);
    a.click();
    let revoke = Closure::once_into_js(move || {
        let _ = web_sys::Url::revoke_object_url(&url);
    });
    web_sys::window().ok_or(JsValue::NULL)?.set_timeout_with_callback_and_timeout_and_arguments_0(revoke.unchecked_ref(), 10_000)?;
    Ok(())
}

fn png_name(p: Option<&PathBuf>) -> PathBuf {
    let mut name = p.and_then(|p| p.file_name()).map(PathBuf::from).unwrap_or_else(|| "untitled.png".into());
    if Format::from_path(&name) != Some(Format::Png) {
        name.set_extension("png");
    }
    name
}

impl PaintApp {
    pub fn open(&mut self) {
        pick(Purpose::Open);
    }

    pub fn paste_from(&mut self) {
        pick(Purpose::Paste);
    }

    pub fn save_as(&mut self) -> bool {
        self.save_to(png_name(self.ed.path.as_ref()))
    }

    pub fn save_to(&mut self, p: PathBuf) -> bool {
        self.ed.finish_interaction();
        let p = png_name(Some(&p));
        let saved = daub_core::io::encode(&self.ed.flattened(), Format::Png).and_then(|b| download(&p.to_string_lossy(), &b).map_err(|_| "the browser refused the download".to_string()));
        match saved {
            Ok(()) => {
                self.ed.mark_saved(p);
                true
            }
            Err(e) => {
                self.dialog = Some(Dialog::Message("Save".into(), e));
                false
            }
        }
    }

    pub fn copy_to(&mut self) {
        let Some(c) = self.ed.copy_selection() else { return };
        if let Err(e) = daub_core::io::encode(&c, Format::Png).and_then(|b| download("selection.png", &b).map_err(|_| "the browser refused the download".to_string())) {
            self.dialog = Some(Dialog::Message("Copy To".into(), e));
        }
    }

    pub fn file_drop(&mut self, ctx: &egui::Context) {
        let (hovering, dropped) = ctx.input(|i| (!i.raw.hovered_files.is_empty(), i.raw.dropped_files.first().cloned()));
        if hovering {
            self.hover_status = Some("Drop the picture to open it.".into());
        }
        if let Some(f) = dropped {
            let name = f.path().to_string_lossy().into_owned();
            wasm_bindgen_futures::spawn_local(async move {
                let bytes = f.bytes_async().await;
                deliver((Purpose::Drop, name, bytes));
            });
        }
    }

    pub fn open_dropped(&mut self) {
        if let Some((name, bytes)) = DROPPED.take() {
            self.load_bytes(name, &bytes);
        }
    }

    fn load_bytes(&mut self, name: String, bytes: &[u8]) {
        match daub_core::io::decode(bytes) {
            Ok(c) => {
                self.ed.load(c, Some(PathBuf::from(name)));
                self.zoom = 1;
            }
            Err(e) => self.dialog = Some(Dialog::Message("Open".into(), format!("{name}: {e}"))),
        }
    }

    pub fn web_demo(&mut self, ctx: &egui::Context) {
        if !DEMO_ON.get() {
            return;
        }
        if self.agent_busy() {
            if ctx.input(|i| i.pointer.any_pressed() || i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))) {
                self.hurry();
            }
            return;
        }
        DEMO_ON.set(false);
        self.status = "Your turn: pick a tool and draw.".into();
        set_hint("Your turn: pick a tool and draw.");
    }

    pub fn web_inbox(&mut self) {
        for (purpose, name, bytes) in INBOX.take() {
            let bytes = match bytes {
                Ok(b) => b,
                Err(e) => {
                    self.dialog = Some(Dialog::Message("Open".into(), e));
                    continue;
                }
            };
            match purpose {
                Purpose::Open => self.load_bytes(name, &bytes),
                Purpose::Paste => match daub_core::io::decode(&bytes) {
                    Ok(c) => self.paste_canvas(c),
                    Err(e) => self.dialog = Some(Dialog::Message("Paste From".into(), e)),
                },
                Purpose::Drop => {
                    if self.dialog.is_none() {
                        DROPPED.set(Some((name, bytes)));
                        self.guard(After::OpenPending);
                    }
                }
            }
        }
    }
}

pub fn start() {
    let Some(canvas) = document().and_then(|d| d.get_element_by_id("daub")).and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok()) else { return };
    let (tx, rx) = mpsc::channel();
    let _ = tx.send(Command::Connected("claude-code".into()));
    match daub_core::parse_script(DEMO) {
        Ok(actions) => {
            for a in actions {
                let _ = tx.send(Command::Act(a, None));
            }
        }
        Err(e) => web_sys::console::error_1(&e.into()),
    }
    let launch = Launch {
        file: None,
        rx: Some(rx),
        ctx_slot: Arc::new(OnceLock::new()),
        speed: 1500.0,
        record: None,
        probe: false,
        agent_mode: false,
        socket: None,
        root: PathBuf::new(),
        size: None,
        canvas: Some((640, 400)),
    };
    wasm_bindgen_futures::spawn_local(async move {
        let started = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(move |cc| {
                    CTX.set(Some(cc.egui_ctx.clone()));
                    Ok(Box::new(PaintApp::new(cc, launch)))
                }),
            )
            .await;
        if let Err(e) = started {
            web_sys::console::error_1(&e);
        }
    });
}
