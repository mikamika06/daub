# Daub

**Classic Paint, native on Mac and Linux. 6.4 MB, opens in 131 ms, and your AI agent can draw in it.**

![An agent draws a house, a tree and the sun in Daub over MCP](demo/daub-demo.gif)

## Install

- **macOS**, Apple silicon: [daub-macos-arm64.zip](https://github.com/mikamika06/daub/releases/latest/download/daub-macos-arm64.zip). Intel: [daub-macos-x86_64.zip](https://github.com/mikamika06/daub/releases/latest/download/daub-macos-x86_64.zip). Unzip and move Daub.app to Applications.
- **Linux**, x86-64: `curl -L https://github.com/mikamika06/daub/releases/latest/download/daub-linux-x86_64.tar.gz | tar -xz daub && ./daub`
- **Windows**, x86-64: [daub-windows-x86_64.zip](https://github.com/mikamika06/daub/releases/latest/download/daub-windows-x86_64.zip). Unzip and run `daub.exe`.
- **From source**, with Rust 1.95 or newer: `cargo install --locked --git https://github.com/mikamika06/daub daub`

The Mac app is not notarized. If macOS refuses to open a downloaded copy, run `xattr -dr com.apple.quarantine Daub.app` once.

## Why

MS Paint is Windows-only, and the best-known clone ships a 101.4 MB, Intel-only Electron build for the Mac. Daub is one small native binary:

- **6.4 MB** on macOS arm64, 9.3 MB on Linux x86-64.
- **131 ms** from launch to the first painted frame (median of 11 runs, Apple M4 Max); about 200 ms on a shared AMD EPYC 7B13 Linux machine under Xvfb with software OpenGL.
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
orange cursor that shows where it is drawing. If you installed Daub.app, use
`/Applications/Daub.app/Contents/MacOS/daub` as the command; Help > Let an
Agent Draw shows the exact config for your copy. The agent gets 22 tools:
`new_canvas`, `set_color`, `set_tool`, `draw_line`, `draw_polyline`,
`draw_curve`, `draw_rect`, `draw_ellipse`, `draw_polygon`, `fill`, `airbrush`,
`erase`, `text`, `select`, `selection`, `image`, `undo`, `redo`, `save`,
`open`, `get_canvas_png` (with crop, zoom and a pixel grid, so the model can
check its work) and `get_state`.

Agents open and save files only inside one folder, `~/Pictures/Daub` unless
you start Daub with `--root DIR`. A plain name such as `cat.png` lands there,
and a path that leaves the folder, with `..` or through a symbolic link, is
refused.

Other ways in:

| Command | What it does |
|---|---|
| `daub --mcp --headless` | MCP server with no window |
| `daub --listen` | a normal window that also accepts agents on a local socket (macOS and Linux) |
| `daub --connect` | MCP on stdio, forwarded to a window started with `--listen` |
| `daub --mcp --root ~/art` | lets the agent open and save only in `~/art` |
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
Linux and Windows the same keys use Ctrl.

![Daub on macOS](demo/screenshot-mac.png)

![Daub on Linux](demo/screenshot-linux.png)

## Building

Rust 1.95 or newer (edition 2024). The repository pins 1.100.0 in
`rust-toolchain.toml`.

```sh
cargo build --release          # target/release/daub
cargo test                     # golden images per tool, MCP and script tests
cargo run --release -p daub-core --example fill_bench
```

On Linux the binary loads X11 or Wayland and OpenGL at run time, which any
desktop already has. How it is built and why is in [DESIGN.md](DESIGN.md);
what changed in each release is in [CHANGELOG.md](CHANGELOG.md).

## Licence

MIT. The binary embeds the Ubuntu font (Ubuntu Font Licence 1.0) and Hack (MIT
and Bitstream Vera licences), which the GUI toolkit uses and Daub falls back to
when a system has no fonts. Daub is not affiliated with Microsoft. Paint is a
trademark of Microsoft; Daub's name, icons and code are its own.
