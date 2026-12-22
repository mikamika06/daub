use base64::Engine;
use daub_core::{Action, Reply, Root, parse_action};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub trait Exec: Send + Sync {
    fn exec(&self, a: Action) -> Result<Reply, String>;
    fn connected(&self, _client: &str) {}
}

pub struct Confined {
    pub inner: Arc<dyn Exec>,
    pub root: Root,
}

impl Exec for Confined {
    fn exec(&self, a: Action) -> Result<Reply, String> {
        let state = matches!(a, Action::GetState { .. });
        let mut r = self.inner.exec(self.root.confine(a)?)?;
        if state {
            if let Ok(mut v) = serde_json::from_str::<Value>(&r.text) {
                v["picture_folder"] = Value::String(self.root.dir().display().to_string());
                r.text = serde_json::to_string_pretty(&v).unwrap_or(r.text);
            }
        }
        Ok(r)
    }

    fn connected(&self, client: &str) {
        self.inner.connected(client)
    }
}

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const PROTOCOLS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "Daub is a classic Paint program. The canvas is a grid of pixels: (0,0) is the top-left corner, x grows to the right and y grows down. Every call draws at once and shows live in the open window, so a person can watch you draw. Colours are '#rrggbb', 'rgb(r,g,b)', names such as 'red' or 'sky blue', or a palette index '0'-'27'. Shapes take an outline colour (color) and an optional fill colour (fill). Look at your work with get_canvas_png every few strokes; pass grid (for example 50) to see coordinates, and scale for small canvases. undo takes back the last steps. save and open work only inside Daub's picture folder, which get_state reports; give them a plain file name such as 'cat.png'.";

fn color_prop(desc: &str) -> Value {
    json!({"type": "string", "description": desc})
}

fn points_prop(desc: &str) -> Value {
    json!({"type": "array", "description": desc, "items": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2}})
}

fn num(desc: &str) -> Value {
    json!({"type": "number", "description": desc})
}

fn int(desc: &str) -> Value {
    json!({"type": "integer", "description": desc})
}

fn tool(name: &str, desc: &str, props: Value, required: &[&str]) -> Value {
    json!({"name": name, "description": desc, "inputSchema": {"type": "object", "properties": props, "required": required}})
}

pub fn tools() -> Value {
    let style = json!({"type": "string", "enum": ["outline", "both", "fill"], "description": "outline only, outline plus fill, or fill only. Default: both when fill is given, else outline"});
    let width = int("line width in pixels (default: the current line width, 1)");
    let outline = color_prop("outline colour (default: primary colour)");
    let fillc = color_prop("fill colour; giving it fills the shape");
    json!([
        tool("new_canvas", "Start a new blank picture. Discards the current one.", json!({
            "width": int("width in pixels"), "height": int("height in pixels"), "color": color_prop("background colour (default white)")
        }), &["width", "height"]),
        tool("set_color", "Set the primary (left-button) or secondary (right-button) colour, as in the colour box. Drawing calls use the primary colour when they get no colour.", json!({
            "color": color_prop("the colour"), "which": {"type": "string", "enum": ["primary", "secondary"]}
        }), &["color"]),
        tool("set_tool", "Pick a tool in the tool box and set its options. Optional: drawing calls switch tools themselves; use this to set defaults such as line width or fill style.", json!({
            "name": {"type": "string", "enum": ["free_select", "select", "eraser", "fill", "picker", "magnifier", "pencil", "brush", "airbrush", "text", "line", "curve", "rect", "polygon", "ellipse", "round_rect"]},
            "width": int("line width for lines, curves and shape outlines"),
            "size": int("eraser, airbrush or brush size"),
            "brush": {"type": "string", "enum": ["round", "square", "forward", "back"]},
            "fill_style": {"type": "string", "enum": ["outline", "both", "fill"]},
            "transparent": {"type": "boolean", "description": "transparent selection and text background"},
            "font": {"type": "string"}, "font_size": num("text size in pixels"),
            "tolerance": int("fill tolerance 0-255 (0 = exact match, as in classic Paint)")
        }), &["name"]),
        tool("draw_line", "Draw a straight line.", json!({
            "x0": num("start x"), "y0": num("start y"), "x1": num("end x"), "y1": num("end y"), "color": outline, "width": width
        }), &["x0", "y0", "x1", "y1"]),
        tool("draw_polyline", "Draw a freehand stroke through points, like dragging the pencil (width 1) or the brush. Use many close points for smooth shapes.", json!({
            "points": points_prop("[[x, y], ...]"), "color": outline, "width": int("pen width (default 1)"),
            "brush": {"type": "string", "enum": ["round", "square", "forward", "back"], "description": "brush tip shape"},
            "closed": {"type": "boolean", "description": "join the last point back to the first"}
        }), &["points"]),
        tool("draw_curve", "Draw a curve from (x0,y0) to (x1,y1) bent toward control points, like the curve tool (a cubic Bezier). Give one control point for a simple arc, two for an S.", json!({
            "x0": num("start x"), "y0": num("start y"), "x1": num("end x"), "y1": num("end y"),
            "cx1": num("first control x"), "cy1": num("first control y"), "cx2": num("second control x"), "cy2": num("second control y"),
            "color": outline, "width": width
        }), &["x0", "y0", "x1", "y1", "cx1", "cy1"]),
        tool("draw_rect", "Draw a rectangle (or a rounded rectangle) with its top-left corner at (x, y).", json!({
            "x": num("left"), "y": num("top"), "w": num("width"), "h": num("height"),
            "color": outline, "fill": fillc, "style": style, "width": width, "rounded": {"type": "boolean"}
        }), &["x", "y", "w", "h"]),
        tool("draw_ellipse", "Draw an ellipse or circle. Give its bounding box (x, y, w, h) or its centre and radii (cx, cy, rx, ry; ry defaults to rx for a circle).", json!({
            "x": num("bounding box left"), "y": num("bounding box top"), "w": num("width"), "h": num("height"),
            "cx": num("centre x"), "cy": num("centre y"), "rx": num("horizontal radius"), "ry": num("vertical radius"),
            "color": outline, "fill": fillc, "style": style, "width": width
        }), &[]),
        tool("draw_polygon", "Draw a closed polygon through the points.", json!({
            "points": points_prop("corners [[x, y], ...]"), "color": outline, "fill": fillc, "style": style, "width": width
        }), &["points"]),
        tool("fill", "Flood-fill the area around (x, y) with a colour, like the paint bucket. Fills same-coloured pixels joined up, down, left and right.", json!({
            "x": num("x"), "y": num("y"), "color": color_prop("fill colour (default primary)"),
            "tolerance": int("0-255; 0 (default) fills only the exact same colour, like classic Paint")
        }), &["x", "y"]),
        tool("airbrush", "Spray random dots around (x, y), like the airbrush.", json!({
            "x": num("x"), "y": num("y"), "size": int("spray diameter (default 9)"), "count": int("number of dots (default 60)"), "color": color_prop("colour (default primary)")
        }), &["x", "y"]),
        tool("erase", "Erase along points with a square eraser, painting the secondary colour. With color_only, only pixels of the primary colour change.", json!({
            "points": points_prop("[[x, y], ...]"), "size": int("eraser size (default 8)"), "color_only": {"type": "boolean"}
        }), &["points"]),
        tool("text", "Write text with its top-left corner at (x, y), using a system font.", json!({
            "x": num("left"), "y": num("top"), "text": {"type": "string", "description": "use \\n for new lines"},
            "size": num("size in pixels (default 24)"), "font": {"type": "string", "description": "font family, e.g. Helvetica, Arial, serif, monospace"},
            "color": color_prop("text colour (default primary)"), "bold": {"type": "boolean"}, "italic": {"type": "boolean"}, "underline": {"type": "boolean"},
            "opaque": {"type": "boolean", "description": "fill the text box with the background colour"},
            "background": color_prop("background colour for opaque text (default secondary)"),
            "wrap": int("wrap lines at this width in pixels")
        }), &["x", "y", "text"]),
        tool("select", "Select part of the picture: a rectangle (x, y, w, h), a free-form shape (points), or everything (all: true). Then use selection to move, copy or crop it.", json!({
            "x": num("left"), "y": num("top"), "w": num("width"), "h": num("height"),
            "points": points_prop("free-form outline [[x, y], ...]"), "all": {"type": "boolean"}
        }), &[]),
        tool("selection", "Act on the current selection: move it (x, y or dx, dy), duplicate it (move a copy), delete (fill with the secondary colour), copy, cut, paste (at x, y), crop the canvas to it, or deselect (drops a moved selection onto the picture).", json!({
            "op": {"type": "string", "enum": ["move", "duplicate", "delete", "copy", "cut", "paste", "crop", "deselect"]},
            "x": num("new left / paste x"), "y": num("new top / paste y"), "dx": num("move right by"), "dy": num("move down by"),
            "transparent": {"type": "boolean", "description": "treat secondary-colour pixels of the selection as see-through"}
        }), &["op"]),
        tool("image", "Image menu operations. They act on the selection if there is one, otherwise on the whole picture: flip, rotate, stretch (percent or new size), skew (degrees), invert colours. canvas_size changes the canvas without scaling; clear fills it with a colour.", json!({
            "op": {"type": "string", "enum": ["flip_horizontal", "flip_vertical", "rotate_90", "rotate_180", "rotate_270", "stretch", "skew", "invert", "canvas_size", "clear"]},
            "percent_x": num("stretch horizontally, percent"), "percent_y": num("stretch vertically, percent"),
            "width": int("new width (stretch or canvas_size)"), "height": int("new height (stretch or canvas_size)"),
            "degrees_x": num("horizontal skew, degrees"), "degrees_y": num("vertical skew, degrees"),
            "color": color_prop("colour for clear (default secondary)")
        }), &["op"]),
        tool("undo", "Undo the last steps.", json!({"steps": int("how many (default 1)")}), &[]),
        tool("redo", "Redo undone steps.", json!({"steps": int("how many (default 1)")}), &[]),
        tool("save", "Save the picture. The extension picks the format: .png, .jpg, .bmp or .gif. Files live in Daub's picture folder for agents (get_state shows it); a plain name such as 'cat.png' is saved there, and paths outside it are refused.", json!({"path": {"type": "string", "description": "file name or path inside the picture folder"}}), &["path"]),
        tool("open", "Open a PNG, JPEG, BMP or GIF file from Daub's picture folder for agents as the picture.", json!({"path": {"type": "string", "description": "file name or path inside the picture folder"}}), &["path"]),
        tool("get_canvas_png", "Look at the picture: returns it as a PNG image. Optionally crop to a region, enlarge small pictures with scale, and overlay grid lines every N pixels to read coordinates.", json!({
            "x": int("region left"), "y": int("region top"), "w": int("region width"), "h": int("region height"),
            "scale": int("integer zoom 1-16 (default 1)"), "grid": int("draw grid lines every N canvas pixels (N >= 4)")
        }), &[]),
        tool("get_state", "Report canvas size, colours, tool, selection and undo state. Give x and y to read one pixel's colour.", json!({"x": int("pixel x"), "y": int("pixel y")}), &[]),
    ])
}

fn ok(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn err(id: Value, code: i64, msg: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg}})
}

fn call(params: &Value, exec: &dyn Exec) -> Value {
    let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let mut args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
    if !args.is_object() {
        args = json!({});
    }
    let known = tools().as_array().unwrap().iter().any(|t| t["name"] == name);
    if !known {
        return json!({"content": [{"type": "text", "text": format!("unknown tool {name:?}")}], "isError": true});
    }
    args["tool"] = Value::String(name.to_string());
    let action = match parse_action(args) {
        Ok(a) => a,
        Err(e) => return json!({"content": [{"type": "text", "text": format!("bad arguments for {name}: {e}")}], "isError": true}),
    };
    match exec.exec(action) {
        Ok(r) => {
            let mut content = vec![json!({"type": "text", "text": r.text})];
            if let Some(png) = r.png {
                content.push(json!({"type": "image", "data": base64::engine::general_purpose::STANDARD.encode(png), "mimeType": "image/png"}));
            }
            json!({"content": content, "isError": false})
        }
        Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
    }
}

pub fn handle(v: &Value, exec: &dyn Exec) -> Option<Value> {
    let id = v.get("id").cloned();
    let method = v.get("method").and_then(|m| m.as_str());
    let params = v.get("params").cloned().unwrap_or(Value::Null);
    let (Some(method), Some(id)) = (method, id) else { return None };
    Some(match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(|p| p.as_str()).unwrap_or(PROTOCOLS[0]);
            let ver = if PROTOCOLS.contains(&asked) { asked } else { PROTOCOLS[0] };
            let client = params.pointer("/clientInfo/name").and_then(|n| n.as_str()).unwrap_or("agent");
            exec.connected(client);
            ok(id, json!({
                "protocolVersion": ver,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "daub", "title": "Daub", "version": VERSION},
                "instructions": INSTRUCTIONS
            }))
        }
        "ping" => ok(id, json!({})),
        "tools/list" => ok(id, json!({"tools": tools()})),
        "tools/call" => ok(id, call(&params, exec)),
        "resources/list" => ok(id, json!({"resources": []})),
        "prompts/list" => ok(id, json!({"prompts": []})),
        _ => err(id, -32601, "method not found"),
    })
}

pub fn serve<R: BufRead, W: Write>(input: R, mut out: W, exec: &dyn Exec) -> std::io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<Value>(&line) {
            Ok(Value::Array(_)) => Some(err(Value::Null, -32600, "batches are not supported")),
            Ok(v) => handle(&v, exec),
            Err(_) => Some(err(Value::Null, -32700, "parse error")),
        };
        if let Some(r) = resp {
            writeln!(out, "{r}")?;
            out.flush()?;
        }
    }
    Ok(())
}

pub fn default_socket() -> PathBuf {
    if let Some(d) = std::env::var_os("XDG_RUNTIME_DIR") {
        return PathBuf::from(d).join("daub.sock");
    }
    std::env::temp_dir().join("daub.sock")
}

#[cfg(not(unix))]
pub fn listen(_path: &Path, _exec: Arc<dyn Exec>) -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "--listen needs Unix sockets, which this build lacks; use daub --mcp, which opens a window too"))
}

#[cfg(not(unix))]
pub fn bridge(_path: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "--connect needs Unix sockets, which this build lacks; use daub --mcp, which opens a window too"))
}

#[cfg(unix)]
pub fn listen(path: &Path, exec: Arc<dyn Exec>) -> std::io::Result<()> {
    use std::io::BufReader;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    if path.exists() {
        if UnixStream::connect(path).is_ok() {
            return Err(std::io::Error::new(std::io::ErrorKind::AddrInUse, format!("another Daub window already listens on {}", path.display())));
        }
        std::fs::remove_file(path)?;
    }
    let l = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let exec = exec.clone();
            std::thread::spawn(move || {
                if let Ok(r) = s.try_clone() {
                    let _ = serve(BufReader::new(r), s, exec.as_ref());
                }
            });
        }
    });
    Ok(())
}

#[cfg(unix)]
pub fn bridge(path: &Path) -> std::io::Result<()> {
    use std::os::unix::net::UnixStream;
    let s = UnixStream::connect(path).map_err(|e| std::io::Error::new(e.kind(), format!("no Daub window listens on {}: {e}. Start one with `daub --listen`.", path.display())))?;
    let mut w = s.try_clone()?;
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin().lock();
        let _ = pump(&mut stdin, &mut w);
        let _ = w.shutdown(std::net::Shutdown::Write);
    });
    let mut r = s;
    let mut stdout = std::io::stdout().lock();
    pump(&mut r, &mut stdout)
}

#[cfg(unix)]
fn pump(from: &mut impl std::io::Read, to: &mut impl Write) -> std::io::Result<()> {
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = match from.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        to.write_all(&buf[..n])?;
        to.flush()?;
    }
}
