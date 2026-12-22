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
        let mut child = Command::new(bin()).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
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
