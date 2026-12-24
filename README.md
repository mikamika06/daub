# Daub, a native MS Paint for Mac and Linux

**MS Paint for Mac and Linux, and your AI agent can draw in it.** A 3.3 MB download, where the Mac app of JS Paint, the best-known Paint clone, is 106 MB. One binary, no Electron, MIT licensed.

**[Try it in your browser](https://mikamika06.github.io/daub/paint/)** · [Website](https://mikamika06.github.io/daub/) · [macOS](https://github.com/mikamika06/daub/releases/latest/download/daub-macos-arm64.zip) · [Linux](https://github.com/mikamika06/daub/releases/latest/download/daub-linux-x86_64.tar.gz) · [Windows](https://github.com/mikamika06/daub/releases/latest/download/daub-windows-x86_64.zip)

![Claude paints The Starry Night in Daub through its MCP server](demo/starry-night.gif)

Claude Sonnet painted this in 97 seconds through Daub's built-in MCP server, in 89 drawing calls. The GIF replays those calls in a live Daub window, three times faster. They are all in [`demo/starry-night.json`](demo/starry-night.json), and `daub script demo/starry-night.json` plays them back.

## Install

- **macOS**, Apple silicon: [daub-macos-arm64.zip](https://github.com/mikamika06/daub/releases/latest/download/daub-macos-arm64.zip). Intel: [daub-macos-x86_64.zip](https://github.com/mikamika06/daub/releases/latest/download/daub-macos-x86_64.zip). Unzip and move Daub.app to Applications. The app is not notarized, so if macOS refuses to open it, run `xattr -dr com.apple.quarantine /Applications/Daub.app` once.
- **Linux**, x86-64: `curl -L https://github.com/mikamika06/daub/releases/latest/download/daub-linux-x86_64.tar.gz | tar -xz && ./daub`. To put it in your app menu as well:
  ```sh
  install -Dm755 daub ~/.local/bin/daub
  install -Dm644 daub.desktop ~/.local/share/applications/daub.desktop
  install -Dm644 daub.png ~/.local/share/icons/hicolor/256x256/apps/daub.png
  ```
- **Windows**, x86-64: [daub-windows-x86_64.zip](https://github.com/mikamika06/daub/releases/latest/download/daub-windows-x86_64.zip). Unzip and run `daub.exe`.
- **From source**, with Rust 1.95 or newer: `cargo install --locked --git https://github.com/mikamika06/daub daub`

## Is there MS Paint for Mac or Linux?

Not from Microsoft: MS Paint is Windows-only. On a Mac or a Linux desktop the usual answer is JS Paint, a faithful remake that runs at jspaint.app or as a desktop app built on Electron. Daub is one small binary instead:

| | Daub 0.1.0 | JS Paint 1.1.0 desktop app |
|---|---|---|
| macOS download | 3.3 MB zip, Apple silicon and Intel builds | 106.4 MB zip, Intel only |
| Linux download | 4.6 MB tar.gz | 112.7 MB AppImage |
| Linux binary | 10.1 MB, links only libc, libm and libgcc_s | |
| An AI agent can draw in it | yes, 22 MCP tools, live in the window | no |

- 6.5 MB binary on macOS arm64.
- 7.5 ms (19.1 ms with colour tolerance) to flood-fill a 3840x2160 picture on an Apple M4 Max.
- All 16 classic tools, the 28-colour palette, 200 steps of undo, PNG, JPEG, BMP and GIF, and a pixel grid at up to 1600%.
- Copy and paste pictures to and from other apps, drop a picture on the window to open it, and reopen recent pictures from the File menu.

How each number was measured is in [DESIGN.md](DESIGN.md#measurements).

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
orange cursor labelled with the client's name. If you installed Daub.app, use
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

## Using it

It works like the Paint you remember: tool box on the left, colour box at the
bottom, left click for the primary colour, right click for the secondary,
double-click a swatch to edit it. On macOS, Ctrl+click is a right click and
the shortcuts use Cmd: Cmd+Z undo, Cmd+Y redo, Cmd+N new, Cmd+O open, Cmd+S
save, Cmd+A select all, Cmd+C/X/V, Cmd+R flip and rotate, Cmd+W stretch and
skew, Cmd+I invert, Cmd+E attributes, Cmd+= and Cmd+- zoom, Cmd+G grid. On
Linux and Windows the same keys use Ctrl.

![A star from the painting above at 600% with the pixel grid](demo/zoom-grid.png)

## Building

Rust 1.95 or newer (edition 2024). The repository pins 1.100.0 in
`rust-toolchain.toml`.

```sh
cargo build --release          # target/release/daub
cargo test                     # golden images per tool, MCP and script tests
cargo run --release -p daub-core --example fill_bench
scripts/build-web.sh           # web/pkg for the browser version (wasm-bindgen, wasm-opt)
```

On Linux the binary loads X11 or Wayland and OpenGL at run time, which any
desktop already has. How it is built and why is in [DESIGN.md](DESIGN.md);
what changed in each release is in [CHANGELOG.md](CHANGELOG.md).

## Licence

MIT. The binary embeds the Ubuntu font (Ubuntu Font Licence 1.0) and Hack (MIT
and Bitstream Vera licences), which the GUI toolkit uses and Daub falls back to
when a system has no fonts. Daub is not affiliated with Microsoft. Paint is a
trademark of Microsoft; Daub's name, icons and code are its own.
