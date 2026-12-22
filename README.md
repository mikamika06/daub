# Daub

**Classic Paint, native on Mac and Linux. 6.4 MB, opens in 134 ms, and your AI agent can draw in it.**

MS Paint is Windows-only, and the best-known clone ships a 101.4 MB, Intel-only Electron build for the Mac.

![An agent draws a house, a tree and the sun in Daub over MCP](demo/daub-demo.gif)

```sh
cargo install --path crates/daub    # from a checkout; then run: daub
```

- **6.4 MB** single binary on macOS arm64, 9.3 MB on Linux x86-64. JS Paint's Mac build is 101.4 MB.
- **134 ms** from launch to the first painted frame (median of 11 runs, Apple M4 Max); about 200 ms on Linux under Xvfb with software OpenGL.
- **77 MB** of memory with a 640x480 picture open on macOS.
- **8 ms** to flood-fill a 3840x2160 picture (20 ms with colour tolerance).
- All 16 classic tools, the 28-colour palette, 200 steps of undo, PNG, JPEG, BMP and GIF, and a crisp pixel grid at up to 1600%.

## Let your agent draw

Daub has a built-in MCP server. Add it to your MCP client's config:

```json
{
  "mcpServers": {
    "daub": { "command": "daub", "args": ["--mcp"] }
  }
}
```

A Daub window opens and every stroke the agent makes plays out live, with an
orange cursor that shows where it is drawing. The agent gets 22 tools:
`new_canvas`, `set_color`, `set_tool`, `draw_line`, `draw_polyline`,
`draw_curve`, `draw_rect`, `draw_ellipse`, `draw_polygon`, `fill`, `airbrush`,
`erase`, `text`, `select`, `selection`, `image`, `undo`, `redo`, `save`,
`open`, `get_canvas_png` (with crop, zoom and a pixel grid, so the model can
check its work) and `get_state`.

Other ways in:

| Command | What it does |
|---|---|
| `daub --mcp --headless` | MCP server with no window |
| `daub --listen` | a normal window that also accepts agents on a local socket |
| `daub --connect` | MCP on stdio, forwarded to a window started with `--listen` |
| `daub script scene.json` | replays a list of actions in the window; `--headless --out pic.png` to render without one |
| `daub script scene.json --record demo.mp4` | records the window to MP4 (needs `ffmpeg`) |

A script is a JSON list of the same actions the MCP tools take, for example
`[{"tool": "draw_ellipse", "cx": 100, "cy": 80, "rx": 40, "fill": "yellow"}]`.
The demo above is [`demo/scene.json`](demo/scene.json).

## Using it

It works like the Paint you remember: tool box on the left, colour box at the
bottom, left click for the primary colour, right click for the secondary,
double-click a swatch to edit it. On macOS, Ctrl+click is a right click and
the shortcuts use Cmd: Cmd+Z undo, Cmd+Y redo, Cmd+N new, Cmd+O open, Cmd+S
save, Cmd+A select all, Cmd+C/X/V, Cmd+R flip and rotate, Cmd+W stretch and
skew, Cmd+I invert, Cmd+E attributes, Cmd+= and Cmd+- zoom, Cmd+G grid. On
Linux the same keys use Ctrl.

![Daub on macOS](demo/screenshot-mac.png)

![Daub on Linux](demo/screenshot-linux.png)

## Building

Rust 1.85 or newer (edition 2024). The repository pins 1.100.0 in
`rust-toolchain.toml`.

```sh
cargo build --release          # target/release/daub
cargo test                     # golden images per tool, MCP and script tests
cargo run --release -p daub-core --example fill_bench
```

On Linux the binary loads X11 or Wayland and OpenGL at run time, which any
desktop already has. How it is built and why is in [DESIGN.md](DESIGN.md);
what works and what does not yet is in [STATUS.md](STATUS.md).

## Licence

MIT. Daub is not affiliated with Microsoft. Paint is a trademark of Microsoft;
Daub's name, icons and code are its own.
