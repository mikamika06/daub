#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

mod app;
mod chrome;
#[cfg_attr(target_arch = "wasm32", path = "clip_web.rs")]
mod clip;
mod dialogs;
mod icons;
#[cfg(not(target_arch = "wasm32"))]
mod mcp;
mod recent;
#[cfg(target_arch = "wasm32")]
mod mcp {
    pub const VERSION: &str = env!("CARGO_PKG_VERSION");
}
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
use app::{Command, GuiExec, Launch, PaintApp};
#[cfg(not(target_arch = "wasm32"))]
use daub_core::{Action, Editor, Reply, Root};
#[cfg(not(target_arch = "wasm32"))]
use mcp::{Confined, Exec};
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{self, Sender};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Mutex, OnceLock};

#[cfg(not(target_arch = "wasm32"))]
struct LocalExec(Mutex<Editor>);

#[cfg(not(target_arch = "wasm32"))]
impl Exec for LocalExec {
    fn exec(&self, a: Action) -> Result<Reply, String> {
        let mut ed = self.0.lock().map_err(|_| "editor lock poisoned".to_string())?;
        ed.run(&a)
    }
}

#[cfg(not(target_arch = "wasm32"))]
const USAGE: &str = "daub: classic Paint for macOS, Linux and Windows that an AI agent can draw in

USAGE:
  daub [FILE]                  open the app, optionally with a picture
  daub --listen [SOCKET] [FILE]
                               open the app and let agents connect through a local socket
  daub --mcp                   MCP server on stdin/stdout; opens a window that shows the drawing live
  daub --mcp --headless        MCP server without a window
  daub --connect [SOCKET]      MCP on stdin/stdout, forwarded to a window started with --listen
  daub script FILE.json [OPTIONS]
                               replay a list of actions (the same names and arguments as the MCP tools)

SCRIPT OPTIONS:
  --headless                   no window; draw at once
  --out PNG                    save the final picture
  --speed PX_PER_SEC           drawing speed in the window (0 = instant; default 900)
  --record MP4 [--fps N]       record the window to an MP4 (needs ffmpeg on PATH)
  --screenshot PNG             save a screenshot of the window after the script
  --hold SECONDS               keep the window open this long after the script
  --exit                       close the window when the script ends

AGENT FILES:
  --root DIR                   the only folder agents may open and save in
                               (default ~/Pictures/Daub; a script is confined only when --root is given)

OTHER OPTIONS:
  --size WxH                   window size in points
  --canvas WxH                 starting canvas size (default 640x480)
  --version, --help";

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Args {
    mcp: bool,
    headless: bool,
    listen: Option<Option<PathBuf>>,
    connect: Option<Option<PathBuf>>,
    script: Option<PathBuf>,
    file: Option<PathBuf>,
    out: Option<PathBuf>,
    speed: Option<f32>,
    record: Option<PathBuf>,
    fps: u32,
    screenshot: Option<PathBuf>,
    hold: f32,
    exit: bool,
    probe: bool,
    size: Option<(f32, f32)>,
    canvas: Option<(i32, i32)>,
    root: Option<PathBuf>,
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_wh(s: &str) -> Option<(f32, f32)> {
    let (a, b) = s.split_once(['x', 'X'])?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

#[cfg(not(target_arch = "wasm32"))]
fn parse() -> Result<Args, String> {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let mut a = Args { fps: 30, ..Default::default() };
    let mut i = 0;
    let next = |i: &mut usize, name: &str| -> Result<String, String> {
        *i += 1;
        raw.get(*i).cloned().ok_or_else(|| format!("{name} needs a value"))
    };
    let optional_path = |i: &mut usize| -> Option<PathBuf> {
        match raw.get(*i + 1) {
            Some(v) if !v.starts_with('-') && (v.ends_with(".sock") || v.contains("sock")) => {
                *i += 1;
                Some(PathBuf::from(v))
            }
            _ => None,
        }
    };
    while i < raw.len() {
        let s = raw[i].as_str();
        match s {
            "-h" | "--help" | "help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            "-V" | "--version" => {
                println!("daub {}", mcp::VERSION);
                std::process::exit(0);
            }
            "--mcp" => a.mcp = true,
            "--headless" => a.headless = true,
            "--listen" => a.listen = Some(optional_path(&mut i)),
            "--connect" => a.connect = Some(optional_path(&mut i)),
            "script" | "--script" => a.script = Some(PathBuf::from(next(&mut i, s)?)),
            "--out" | "-o" => a.out = Some(PathBuf::from(next(&mut i, s)?)),
            "--speed" => a.speed = Some(next(&mut i, s)?.parse().map_err(|_| "--speed needs a number")?),
            "--instant" => a.speed = Some(0.0),
            "--record" => a.record = Some(PathBuf::from(next(&mut i, s)?)),
            "--fps" => a.fps = next(&mut i, s)?.parse().map_err(|_| "--fps needs a number")?,
            "--screenshot" => a.screenshot = Some(PathBuf::from(next(&mut i, s)?)),
            "--hold" => a.hold = next(&mut i, s)?.parse().map_err(|_| "--hold needs seconds")?,
            "--exit" => a.exit = true,
            "--startup-probe" => a.probe = true,
            "--root" => a.root = Some(PathBuf::from(next(&mut i, s)?)),
            "--size" => a.size = Some(parse_wh(&next(&mut i, s)?).ok_or("--size needs WxH")?),
            "--canvas" => {
                let (w, h) = parse_wh(&next(&mut i, s)?).ok_or("--canvas needs WxH")?;
                a.canvas = Some((w as i32, h as i32));
            }
            _ if s.starts_with('-') => return Err(format!("unknown option {s}\n\n{USAGE}")),
            _ => a.file = Some(PathBuf::from(s)),
        }
        i += 1;
    }
    Ok(a)
}

#[cfg(not(target_arch = "wasm32"))]
#[cfg(target_os = "macos")]
fn menu_hook() -> Option<eframe::EventLoopBuilderHook> {
    Some(Box::new(|b| {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        b.with_default_menu(false);
    }))
}

#[cfg(not(target_arch = "wasm32"))]
#[cfg(not(target_os = "macos"))]
fn menu_hook() -> Option<eframe::EventLoopBuilderHook> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn run_window(launch: Launch) -> Result<(), String> {
    let (w, h) = launch.size.unwrap_or((780.0, 640.0));
    let icon = daub_core::icon::app_icon(64);
    let viewport = eframe::egui::ViewportBuilder::default()
        .with_title("untitled - Daub")
        .with_app_id("daub")
        .with_inner_size([w, h])
        .with_min_inner_size([360.0, 300.0])
        .with_resizable(launch.record.is_none())
        .with_icon(eframe::egui::IconData { rgba: icon.bytes().to_vec(), width: 64, height: 64 });
    let options = eframe::NativeOptions { viewport, renderer: eframe::Renderer::Glow, centered: true, event_loop_builder: menu_hook(), ..Default::default() };
    let slot = launch.ctx_slot.clone();
    eframe::run_native(
        "Daub",
        options,
        Box::new(move |cc| {
            let _ = slot.set(cc.egui_ctx.clone());
            Ok(Box::new(PaintApp::new(cc, launch)))
        }),
    )
    .map_err(|e| e.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn wait_ctx(slot: &Arc<OnceLock<eframe::egui::Context>>) -> eframe::egui::Context {
    loop {
        if let Some(c) = slot.get() {
            return c.clone();
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn send_wait(tx: &Sender<Command>, ctx: &eframe::egui::Context, make: impl FnOnce(Option<app::ReplyTx>) -> Command) -> Option<Result<Reply, String>> {
    let (rtx, rrx) = mpsc::channel();
    tx.send(make(Some(rtx))).ok()?;
    ctx.request_repaint();
    rrx.recv().ok()
}

#[cfg(not(target_arch = "wasm32"))]
#[cfg(all(windows, not(debug_assertions)))]
fn attach_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(which: u32) -> *mut core::ffi::c_void;
        fn AttachConsole(pid: u32) -> i32;
    }
    unsafe {
        let out = GetStdHandle(-11i32 as u32);
        if out.is_null() || out as isize == -1 {
            AttachConsole(u32::MAX);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[cfg(not(all(windows, not(debug_assertions))))]
fn attach_console() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    attach_console();
    let args = match parse() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("daub: {e}");
            std::process::exit(2);
        }
    };
    let code = match real_main(args) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("daub: {e}");
            1
        }
    };
    std::process::exit(code);
}

#[cfg(target_arch = "wasm32")]
fn main() {
    web::start();
}

#[cfg(not(target_arch = "wasm32"))]
fn real_main(args: Args) -> Result<(), String> {
    let root = Root::new(args.root.clone().unwrap_or_else(daub_core::sandbox::default_agent_dir));
    let script_root = args.root.as_ref().map(|_| root.clone());
    if let Some(sock) = &args.connect {
        let p = sock.clone().unwrap_or_else(mcp::default_socket);
        return mcp::bridge(&p).map_err(|e| e.to_string());
    }
    let listen_path = args.listen.as_ref().map(|p| p.clone().unwrap_or_else(mcp::default_socket));
    let canvas = args.canvas.unwrap_or((640, 480));

    if let Some(script) = &args.script {
        let src = std::fs::read_to_string(script).map_err(|e| format!("{}: {e}", script.display()))?;
        let actions = daub_core::parse_script(&src)?;
        if args.headless {
            let mut ed = Editor::new(canvas.0, canvas.1);
            if let Some(f) = &args.file {
                ed.load(daub_core::io::load(f)?, Some(f.clone()));
            }
            let t0 = std::time::Instant::now();
            let count = actions.len();
            for (i, a) in actions.into_iter().enumerate() {
                let name = a.name();
                let r = match &script_root {
                    Some(r) => r.confine(a).and_then(|a| ed.run(&a)),
                    None => ed.run(&a),
                };
                if let Err(e) = r {
                    eprintln!("action {i} ({name}): {e}");
                }
            }
            eprintln!("daub: ran {count} actions in {:.1} ms", t0.elapsed().as_secs_f64() * 1000.0);
            if let Some(o) = &args.out {
                daub_core::io::save(&ed.flattened(), o)?;
                eprintln!("daub: saved {}", o.display());
            }
            return Ok(());
        }
        let (tx, rx) = mpsc::channel();
        let slot = Arc::new(OnceLock::new());
        let slot2 = slot.clone();
        let screenshot = args.screenshot.clone();
        let out = args.out.clone();
        let hold = args.hold;
        let exit = args.exit || args.record.is_some();
        std::thread::spawn(move || {
            let ctx = wait_ctx(&slot2);
            std::thread::sleep(std::time::Duration::from_millis(200));
            for (i, a) in actions.into_iter().enumerate() {
                let name = a.name();
                let a = match &script_root {
                    Some(r) => match r.confine(a) {
                        Ok(a) => a,
                        Err(e) => {
                            eprintln!("action {i} ({name}): {e}");
                            continue;
                        }
                    },
                    None => a,
                };
                match send_wait(&tx, &ctx, |r| Command::Act(a, r)) {
                    Some(Ok(_)) => {}
                    Some(Err(e)) => eprintln!("action {i} ({name}): {e}"),
                    None => return,
                }
            }
            if hold > 0.0 {
                send_wait(&tx, &ctx, |r| Command::Act(Action::Wait { ms: (hold * 1000.0) as u64 }, r));
            }
            if let Some(p) = out {
                send_wait(&tx, &ctx, |r| Command::Act(Action::Save { path: p.display().to_string() }, r));
            }
            if let Some(p) = screenshot {
                if let Some(Err(e)) = send_wait(&tx, &ctx, |r| Command::Screenshot(p, r)) {
                    eprintln!("screenshot: {e}");
                }
            }
            if exit {
                let _ = tx.send(Command::Quit);
                ctx.request_repaint();
            }
        });
        return run_window(Launch {
            file: args.file.clone(),
            rx: Some(rx),
            ctx_slot: slot,
            speed: args.speed.unwrap_or(900.0),
            record: args.record.clone().map(|p| (p, args.fps.max(1))),
            probe: false,
            agent_mode: true,
            socket: None,
            root: root.dir().to_path_buf(),
            size: args.size,
            canvas: Some(canvas),
        });
    }

    if args.mcp && args.headless {
        let mut ed = Editor::new(canvas.0, canvas.1);
        if let Some(f) = &args.file {
            ed.load(daub_core::io::load(f)?, Some(f.clone()));
        }
        let exec: Arc<dyn Exec> = Arc::new(Confined { inner: Arc::new(LocalExec(Mutex::new(ed))), root: root.clone() });
        if let Some(p) = &listen_path {
            mcp::listen(p, exec.clone()).map_err(|e| e.to_string())?;
        }
        let stdin = std::io::stdin().lock();
        let stdout = std::io::stdout().lock();
        return mcp::serve(stdin, stdout, exec.as_ref()).map_err(|e| e.to_string());
    }

    let (tx, rx) = mpsc::channel();
    let slot = Arc::new(OnceLock::new());
    let exec: Arc<dyn Exec> = Arc::new(Confined { inner: Arc::new(GuiExec { tx, ctx: slot.clone() }), root: root.clone() });
    let mut socket = None;
    if let Some(p) = &listen_path {
        match mcp::listen(p, exec.clone()) {
            Ok(()) => socket = Some(p.clone()),
            Err(e) => eprintln!("daub: {e}"),
        }
    }
    if args.mcp {
        let exec = exec.clone();
        std::thread::spawn(move || {
            let stdin = std::io::stdin().lock();
            let stdout = std::io::stdout().lock();
            let _ = mcp::serve(stdin, stdout, exec.as_ref());
        });
    }
    let res = run_window(Launch {
        file: args.file.clone(),
        rx: Some(rx),
        ctx_slot: slot,
        speed: args.speed.unwrap_or(900.0),
        record: None,
        probe: args.probe,
        agent_mode: args.mcp,
        socket: socket.clone(),
        root: root.dir().to_path_buf(),
        size: args.size,
        canvas: args.canvas,
    });
    if let Some(p) = socket {
        let _ = std::fs::remove_file(p);
    }
    res
}
