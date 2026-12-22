use base64::Engine;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_daub")
}

struct Client {
    child: std::process::Child,
    out: BufReader<std::process::ChildStdout>,
    next: u64,
}

impl Client {
    fn start(args: &[&str]) -> Client {
        Client::start_with(args, &[])
    }

    fn start_with(args: &[&str], env: &[(&str, &std::path::Path)]) -> Client {
        let mut cmd = Command::new(bin());
        cmd.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        for (k, v) in env {
            cmd.env(k, v);
        }
        let mut child = cmd.spawn().unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        Client { child, out, next: 1 }
    }

    fn send(&mut self, v: &Value) {
        let stdin = self.child.stdin.as_mut().unwrap();
        writeln!(stdin, "{v}").unwrap();
        stdin.flush().unwrap();
    }

    fn rpc(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let mut line = String::new();
        self.out.read_line(&mut line).unwrap();
        let v: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["id"], id);
        v
    }

    fn call(&mut self, name: &str, args: Value) -> Value {
        self.rpc("tools/call", json!({"name": name, "arguments": args}))["result"].clone()
    }

    fn finish(mut self) {
        drop(self.child.stdin.take());
        let status = self.child.wait().unwrap();
        assert!(status.success());
    }
}

fn png_of(result: &Value) -> image::RgbaImage {
    let item = result["content"].as_array().unwrap().iter().find(|c| c["type"] == "image").unwrap();
    assert_eq!(item["mimeType"], "image/png");
    let bytes = base64::engine::general_purpose::STANDARD.decode(item["data"].as_str().unwrap()).unwrap();
    image::load_from_memory(&bytes).unwrap().to_rgba8()
}

#[test]
fn mcp_handshake_lists_tools() {
    let mut c = Client::start(&["--mcp", "--headless"]);
    let init = c.rpc("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}}));
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "daub");
    assert!(init["result"]["capabilities"]["tools"].is_object());
    c.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
    let unknown = c.rpc("initialize", json!({"protocolVersion": "1999-01-01"}));
    assert!(unknown["result"]["protocolVersion"].is_string());
    let tools = c.rpc("tools/list", json!({}));
    let names: Vec<&str> = tools["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    for want in ["new_canvas", "set_color", "set_tool", "draw_line", "draw_polyline", "draw_rect", "draw_ellipse", "fill", "text", "select", "get_canvas_png", "undo", "save"] {
        assert!(names.contains(&want), "missing tool {want}");
    }
    for t in tools["result"]["tools"].as_array().unwrap() {
        assert_eq!(t["inputSchema"]["type"], "object");
        assert!(t["description"].as_str().unwrap().len() > 10);
    }
    let bad = c.rpc("no/such/method", json!({}));
    assert_eq!(bad["error"]["code"], -32601);
    c.finish();
}

#[test]
fn mcp_draws_and_returns_png() {
    let mut c = Client::start(&["--mcp", "--headless"]);
    c.rpc("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}}));
    assert_eq!(c.call("new_canvas", json!({"width": 64, "height": 48}))["isError"], false);
    assert_eq!(c.call("draw_rect", json!({"x": 4, "y": 4, "w": 20, "h": 10, "style": "fill", "color": "red"}))["isError"], false);
    assert_eq!(c.call("fill", json!({"x": 60, "y": 40, "color": "0, 0, 255"}))["isError"], false);
    assert_eq!(c.call("draw_line", json!({"x0": 0, "y0": 47, "x1": 63, "y1": 47, "color": "2"}))["isError"], false);
    let img = png_of(&c.call("get_canvas_png", json!({})));
    assert_eq!(img.dimensions(), (64, 48));
    assert_eq!(img.get_pixel(10, 8).0, [255, 0, 0, 255]);
    assert_eq!(img.get_pixel(40, 30).0, [0, 0, 255, 255]);
    assert_eq!(img.get_pixel(30, 47).0, [128, 0, 0, 255]);
    let crop = png_of(&c.call("get_canvas_png", json!({"x": 4, "y": 4, "w": 8, "h": 8, "scale": 4})));
    assert_eq!(crop.dimensions(), (32, 32));
    let undo = c.call("undo", json!({}));
    assert_eq!(undo["isError"], false);
    let img = png_of(&c.call("get_canvas_png", json!({})));
    assert_eq!(img.get_pixel(30, 47).0, [0, 0, 255, 255]);
    let err = c.call("draw_rect", json!({"x": 1}));
    assert_eq!(err["isError"], true);
    let err = c.call("no_such_tool", json!({}));
    assert_eq!(err["isError"], true);
    let state = c.call("get_state", json!({}));
    let text = state["content"][0]["text"].as_str().unwrap();
    let v: Value = serde_json::from_str(text).unwrap();
    assert_eq!(v["width"], 64);
    c.finish();
}

#[test]
fn script_runs_headless_and_saves() {
    let dir = std::env::temp_dir().join(format!("daub-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("s.json");
    let out = dir.join("out.png");
    std::fs::write(
        &script,
        r#"{"actions": [
            {"tool": "new_canvas", "width": 40, "height": 30, "color": "white"},
            {"tool": "draw_ellipse", "x": 5, "y": 5, "w": 30, "h": 20, "style": "both", "color": "black", "fill": "yellow"},
            {"name": "fill", "args": {"x": 0, "y": 0, "color": "lime"}}
        ]}"#,
    )
    .unwrap();
    let status = Command::new(bin()).args(["script", script.to_str().unwrap(), "--headless", "--out", out.to_str().unwrap()]).stderr(Stdio::null()).status().unwrap();
    assert!(status.success());
    let img = image::open(&out).unwrap().to_rgba8();
    assert_eq!(img.dimensions(), (40, 30));
    assert_eq!(img.get_pixel(0, 0).0, [0, 255, 0, 255]);
    assert_eq!(img.get_pixel(20, 15).0, [255, 255, 0, 255]);
    let _ = std::fs::remove_dir_all(&dir);
}

fn text_of(result: &Value) -> String {
    result["content"][0]["text"].as_str().unwrap().to_string()
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("daub-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn mcp_agents_save_and_open_only_inside_the_root() {
    let dir = scratch("root");
    let root = dir.join("pictures");
    std::fs::create_dir_all(&root).unwrap();
    let mut c = Client::start(&["--mcp", "--headless", "--root", root.to_str().unwrap()]);
    c.rpc("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}}));
    c.call("new_canvas", json!({"width": 20, "height": 10, "color": "red"}));
    let saved = c.call("save", json!({"path": "cat.png"}));
    assert_eq!(saved["isError"], false, "{saved}");
    assert!(root.join("cat.png").is_file());
    let nested = c.call("save", json!({"path": "../escape.png"}));
    assert_eq!(nested["isError"], true);
    assert!(!dir.join("escape.png").exists());
    let outside = dir.join("outside.png");
    let abs = c.call("save", json!({"path": outside.to_str().unwrap()}));
    assert_eq!(abs["isError"], true);
    assert!(text_of(&abs).contains("outside"));
    assert!(!outside.exists());
    std::fs::write(dir.join("secret.png"), std::fs::read(root.join("cat.png")).unwrap()).unwrap();
    let peek = c.call("open", json!({"path": dir.join("secret.png").to_str().unwrap()}));
    assert_eq!(peek["isError"], true);
    let peek = c.call("open", json!({"path": "../secret.png"}));
    assert_eq!(peek["isError"], true);
    c.call("new_canvas", json!({"width": 5, "height": 5}));
    let opened = c.call("open", json!({"path": "cat.png"}));
    assert_eq!(opened["isError"], false, "{opened}");
    let state: Value = serde_json::from_str(&text_of(&c.call("get_state", json!({})))).unwrap();
    assert_eq!(state["width"], 20);
    let folder = std::path::PathBuf::from(state["picture_folder"].as_str().unwrap());
    assert_eq!(folder.canonicalize().unwrap(), root.canonicalize().unwrap());
    c.finish();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_default_root_is_pictures_daub_in_home() {
    let home = scratch("home");
    let mut c = Client::start_with(&["--mcp", "--headless"], &[("HOME", &home), ("USERPROFILE", &home)]);
    c.rpc("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}}));
    c.call("new_canvas", json!({"width": 8, "height": 8}));
    let saved = c.call("save", json!({"path": "first.png"}));
    assert_eq!(saved["isError"], false, "{saved}");
    assert!(home.join("Pictures").join("Daub").join("first.png").is_file());
    let home_file = c.call("save", json!({"path": home.join("loose.png").to_str().unwrap()}));
    assert_eq!(home_file["isError"], true);
    assert!(!home.join("loose.png").exists());
    c.finish();
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn script_is_confined_only_with_root() {
    let dir = scratch("script-root");
    let root = dir.join("box");
    std::fs::create_dir_all(&root).unwrap();
    let script = dir.join("s.json");
    let outside = dir.join("outside.png");
    std::fs::write(
        &script,
        json!({"actions": [
            {"tool": "new_canvas", "width": 6, "height": 6},
            {"tool": "save", "path": outside.to_str().unwrap()},
            {"tool": "save", "path": "inside.png"}
        ]})
        .to_string(),
    )
    .unwrap();
    let status = Command::new(bin()).args(["script", script.to_str().unwrap(), "--headless", "--root", root.to_str().unwrap()]).stderr(Stdio::null()).status().unwrap();
    assert!(status.success());
    assert!(!outside.exists());
    assert!(root.join("inside.png").is_file());
    let status = Command::new(bin()).args(["script", script.to_str().unwrap(), "--headless"]).current_dir(&dir).stderr(Stdio::null()).status().unwrap();
    assert!(status.success());
    assert!(outside.is_file());
    assert!(dir.join("inside.png").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn connect_answers_each_request_before_the_next_is_sent() {
    use std::sync::mpsc;
    use std::time::Duration;
    let dir = scratch("connect");
    let sock = dir.join("t.sock");
    let mut server = Command::new(bin()).args(["--mcp", "--headless", "--listen", sock.to_str().unwrap()]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let t0 = std::time::Instant::now();
    while !sock.exists() && t0.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut bridge = Command::new(bin()).args(["--connect", sock.to_str().unwrap()]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let out = BufReader::new(bridge.stdout.take().unwrap());
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in out.lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut stdin = bridge.stdin.take().unwrap();
    let mut ask = |id: u64, method: &str, params: Value| -> Value {
        writeln!(stdin, "{}", json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})).unwrap();
        stdin.flush().unwrap();
        let line = rx.recv_timeout(Duration::from_secs(15)).unwrap_or_else(|_| panic!("no reply to {method} through --connect within 15 s"));
        let v: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["id"], id);
        v
    };
    let init = ask(1, "initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "connect-test", "version": "0"}}));
    assert_eq!(init["result"]["serverInfo"]["name"], "daub");
    let tools = ask(2, "tools/list", json!({}));
    assert!(tools["result"]["tools"].as_array().unwrap().len() >= 20);
    assert_eq!(ask(3, "tools/call", json!({"name": "new_canvas", "arguments": {"width": 32, "height": 24}}))["result"]["isError"], false);
    assert_eq!(ask(4, "tools/call", json!({"name": "draw_rect", "arguments": {"x": 2, "y": 2, "w": 10, "h": 8, "style": "fill", "color": "red"}}))["result"]["isError"], false);
    let png = ask(5, "tools/call", json!({"name": "get_canvas_png", "arguments": {}}));
    let img = png_of(&png["result"]);
    assert_eq!(img.dimensions(), (32, 24));
    assert_eq!(img.get_pixel(5, 5).0, [255, 0, 0, 255]);
    drop(stdin);
    let t0 = std::time::Instant::now();
    let mut exited = false;
    while t0.elapsed() < Duration::from_secs(10) {
        if bridge.try_wait().unwrap().is_some() {
            exited = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = bridge.kill();
    let _ = server.kill();
    let _ = server.wait();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(exited, "--connect did not exit after its stdin closed");
}
