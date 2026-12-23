# Daub design notes

Daub is a classic-Paint-style editor for macOS, Linux and Windows with a
built-in MCP server. This file explains how it is built and why. The code carries no
comments by project rule, so the reasoning lives here.

## Layout

The repository is a Cargo workspace with two crates.

- `crates/daub-core` is the canvas engine. It is plain Rust with no GUI and no
  platform code: pixels, tools, selection, undo, file formats, text, and the
  `Action` type that agents and scripts use. Everything an agent can do goes
  through this crate, so it can be tested without a window.
- `crates/daub` is the app: the window, menus, tool box, colour box, status
  bar, dialogs, clipboard, the MCP server and the command line.

| File | What it holds |
|---|---|
| `daub-core/src/canvas.rs` | `Canvas` (RGBA8 pixels), `Rect`, dirty and touched regions |
| `daub-core/src/raster.rs` | lines, brush stamps, ellipses, rounded rectangles, polygons, Bézier curves, airbrush |
| `daub-core/src/fill.rs` | scanline flood fill, exact and with tolerance |
| `daub-core/src/select.rs` | rectangle and free-form selections, floating selections, transparent mode |
| `daub-core/src/transform.rs` | flip, rotate, stretch, skew, invert |
| `daub-core/src/doc.rs` | document, undo and redo |
| `daub-core/src/editor.rs` | tools, options, pointer events, the state behind the GUI |
| `daub-core/src/text.rs` | system font lookup and text drawing |
| `daub-core/src/io.rs` | PNG, JPEG, BMP and GIF load and save |
| `daub-core/src/actions.rs` | the `Action` enum shared by MCP, scripts and the socket |
| `daub-core/src/sandbox.rs` | `Root`, the one folder agents may open and save in |
| `daub-core/src/icon.rs` | the app icon, drawn with the engine at any size |
| `daub-core/examples/iconset.rs` | writes the icon sizes macOS needs for `Daub.icns` |
| `daub/src/app.rs` | window state, canvas view, input, agent animation, recording |
| `daub/src/chrome.rs` | look and feel, menus, tool box, option box, colour box, status bar, text toolbar |
| `daub/src/dialogs.rs` | Attributes, Flip and Rotate, Stretch and Skew, Edit Colors, Zoom, About, agent help, save prompt |
| `daub/src/icons.rs` | the tool icons, drawn for Daub |
| `daub/src/mcp.rs` | MCP over stdio, the local socket and the stdio bridge |
| `daub/src/main.rs` | command line |
| `packaging/macos/Info.plist` | the `Daub.app` property list, with the version filled in at release |
| `scripts/bundle-macos.sh` | builds, signs (ad hoc) and zips `Daub.app` |
| `.github/workflows/ci.yml` | build and test on every push |
| `.github/workflows/release.yml` | the downloads for a `v*` tag |

## GUI choice: egui through eframe, with the glow (OpenGL) renderer

What was needed: one code base for macOS, Linux (X11 and Wayland) and Windows, a canvas
that shows every pixel exactly at any zoom, fast start, a small binary, and a
way to draw the classic grey 3D look by hand.

eframe and egui 0.38 with the glow renderer give that:

- The canvas is one GPU texture with nearest-neighbour sampling. Edits upload
  only the dirty rectangle (`TextureHandle::set_partial`), so a brush stroke on
  a 4K picture uploads a few kilobytes, not 33 MB.
- egui is immediate mode, so the tool box, the option box and the colour box
  are drawn directly with rectangles, which is what a 1990s look needs.
- glow over wgpu: the release binary is 6.4 MB on macOS and 9.3 MB on Linux,
  the first frame comes in about 130 ms, and it runs under Xvfb with Mesa's
  software OpenGL without Vulkan. wgpu would add several megabytes and start
  slower.

Options that were dropped:

| Option | Why not |
|---|---|
| GTK 4 (gtk4-rs) | needs the GTK runtime on macOS and does not look or feel native there |
| Tauri or another web view | the canvas would be a web canvas, the binary and memory grow, and it is not native |
| iced | wgpu only, bigger binary, and the custom widgets would be similar work |
| Slint | its own markup language and licence terms for little gain here |
| AppKit plus GTK, one each | two apps to write and keep in step |
| minifb or softbuffer with a home-made UI | every widget, text input and menu would have to be written from scratch |

### Pixel-exact zoom

`zoom_points` in `app.rs` turns a zoom level into a size in points so that one
canvas pixel is always a whole number of physical pixels:

- `base = round(pixels_per_point)`, at least 1;
- points per canvas pixel = `zoom * base / pixels_per_point`;
- the canvas origin is rounded to a physical pixel each frame.

At 100% on a Retina screen one canvas pixel is one point (two by two physical
pixels), as in Preview. With `DAUB_UI_SCALE=0.5` the whole UI runs at one
physical pixel per point; it is useful to check how Daub looks on a 1x Linux
screen from a Mac.

All flat rectangles in the chrome (bevels, swatches, option previews) are
drawn as plain meshes, not as egui rectangles. egui feathers rectangle edges
for anti-aliasing, and at one pixel per point that made one-pixel shapes, such
as the brush previews in the option box, vanish. Meshes have no feathering, so
every line is a crisp pixel.

### Look

The chrome uses the classic palette: face grey 192, light 223, shadow 128,
black and white bevels, navy for selections and menu highlights, a dithered
grey for pressed tool buttons, square corners and no shadows. The theme is
forced to light for both egui styles, so the macOS dark mode does not reach
into the window. Menu check marks are drawn as paths because the bundled font
has no check glyph.

### macOS keyboard handling

- winit's default app menu is turned off (`with_default_menu(false)`). With it
  on, Cmd+Q went to `NSApp terminate` and closed the window without asking to
  save. Now Cmd+Q reaches Daub and asks.
- egui's own keyboard zoom is turned off, so Cmd+= and Cmd+- zoom the canvas
  instead of scaling the whole UI.
- Shortcuts use egui's `COMMAND` modifier: Cmd on macOS, Ctrl on Linux and
  Windows.
- On macOS, Ctrl+click acts as a right click (secondary colour).

## Engine

### Pixels and regions

`Canvas` keeps RGBA8 pixels in one `Vec`. Every write marks two rectangles:
`dirty` (what the screen must upload) and `touched` (what undo must save). They
are taken separately, because the screen and history clear them at different
moments.

### Undo

`Doc` keeps a base copy of the canvas from the last commit. When an action is
committed, only the touched rectangle is stored, as a patch of the old pixels.
Undo and redo swap the patch with the canvas in place, so one patch serves both
directions. Changes of size (crop, stretch, rotate, attributes) store the whole
old canvas. History keeps at most 200 steps and 768 MB, dropping the oldest
first. Selection changes are history entries too, except a plain deselect of a
selection that was never moved, which Paint also does not record.

### Tools and Paint behaviours

- Primary colour on the left button, secondary on the right, for every tool.
- Shapes in "outline and fill" mode: the left button draws the outline in the
  primary and fills with the secondary, the right button swaps them. In
  "fill only" mode the shape is filled with the colour of the button used,
  which is a deliberate choice: it is what a user expects from the button.
- The fill of a shape covers the whole shape under the outline, so diagonal
  steps never leave white gaps between fill and outline.
- Ellipses use Alois Zingl's integer algorithm for an ellipse inside a box
  ("A Rasterizing Algorithm for Drawing Curves", 2012), with the tip loop
  changed so that boxes three pixels wide or less still close at both ends.
  A test checks symmetry and that the ellipse touches all four sides of the box
  for many sizes.
- Polygons fill with the even-odd rule at pixel centres, as Windows'
  `ALTERNATE` mode does, so a pentagram has a hollow centre.
- Rounded rectangles use a corner diameter of 16 pixels, shrunk when the box is
  smaller.
- Curves are cubic Bézier curves with two control points set by two extra
  clicks, as in Paint.
- Lines and shapes snap with Shift (45-degree lines, squares, circles).
- Brushes come in four shapes (round, square, both slashes) and three sizes.
  The slash brushes are stamped four-connected so diagonal strokes have no
  holes.
- The airbrush sprays from a small xorshift generator with a fixed seed, so
  the golden tests are stable.
- The eraser paints the secondary colour; with the right button it only
  replaces pixels of the primary colour (the colour eraser).
- The magnifier zooms in on the clicked point; a second click zooms out.

### Flood fill

`fill.rs` is a scanline fill with an explicit stack. With tolerance 0 it
compares pixels for equality and needs no extra memory. With tolerance it keeps
a visited bitmap and accepts a pixel when every channel differs from the seed
colour by at most the tolerance. The option box offers exact (0), near (24) and
loose (64); classic Paint only has exact.

On a 3840x2160 canvas on an Apple M4 Max under a load average of about 10:
8 ms for an exact fill of the whole picture and 20 ms with tolerance
(`cargo run --release -p daub-core --example fill_bench`).

### Selections

Rectangle and free-form selections lift pixels into a `Selection` with an
optional mask. In transparent mode, pixels of the secondary colour are left out
when the selection is stamped back. Ctrl (Cmd on macOS) while dragging a
selection leaves a copy behind. A selection that was never moved is refreshed
from the canvas before it is lifted, so drawing under it is not lost.

### Text

`fontdb` finds the system fonts (Core Text folders on macOS, fontconfig folders
on Linux, the Fonts folder on Windows) the first time text is used, so start-up
does not pay for the scan. `fontdue` rasterises the glyphs. Text is
anti-aliased against whatever is under it in transparent mode, or against a box
of the secondary colour in opaque mode. Lines wrap at the width of the text box.

A font is used only if it has glyphs for `A`, `a` and `0`. The requested family
comes first (for `sans-serif`, `serif` and `monospace`, the family that
fontconfig names, or Helvetica, Times and Menlo on macOS); then a fixed list of
common families (Helvetica, Arial, DejaVu Sans, Liberation Sans, Noto Sans and
so on); then the fonts built into the binary. The check matters on Linux, where
fontdb takes the `sans-serif` family from fontconfig's aliases, which can name
a font that is not installed or has no Latin letters. On the first CI run an
Ubuntu runner drew no text at all: the old code fell back to whichever face it
found first and never checked that the face had Latin letters. The built-in fonts are Ubuntu Light for sans and serif
and Hack for monospace, taken from `epaint_default_fonts`, the crate through
which egui already embeds them for its own interface, so text works on a Linux
system with no fonts installed. A test draws text with system fonts turned off.

### Files

PNG, JPEG (quality 92), BMP and GIF through the `image` crate with only those
four codecs compiled in. Pictures with alpha are composited over white on
load, as Paint does.

## Agent interface

### One action type

`Action` in `actions.rs` is a serde enum tagged by `tool`. The MCP tools, the
JSON scripts and the socket all parse into it and run through
`Editor::run`, so an agent and a person use the same code. Each action returns
a short text and, for `get_canvas_png`, a PNG.

Arguments are forgiving because models write them in many ways. Colours take
names ("sky blue"), `#rrggbb`, `#rgb`, `rgb(r, g, b)`, `r, g, b`, `[r, g, b]`
and palette indexes (`3` or `"3"`). Points take `[x, y]` or `{"x": .., "y": ..}`.
Ellipses take a box or a centre and radii.

### MCP

`mcp.rs` speaks JSON-RPC 2.0 with one message per line on stdin and stdout:
`initialize`, `ping`, `tools/list`, `tools/call`, and it ignores
notifications. It answers with the client's protocol version when it knows it
(2025-11-25, 2025-06-18, 2025-03-26, 2024-11-05) and with the newest one
otherwise. Stdout carries only protocol messages; logs go to stderr.

`get_canvas_png` can crop, scale up and overlay a grid every N pixels, so a
model can check its own work at the pixel level.

### Modes

- `daub --mcp`: a window opens and every action is animated in it at
  900 pixels per second (0.15 to 1.6 s per action), with an orange agent
  cursor and the client's name. The MCP thread sends each action to the UI
  thread over a channel and waits for the reply, so the reply comes after the
  drawing is on screen.
- `daub --mcp --headless`: no window, actions run at once.
- `daub --listen [SOCKET]`: a normal window that also accepts agents on a Unix
  socket, created with mode 0600 in `$XDG_RUNTIME_DIR` or the temp folder.
  `daub --connect [SOCKET]` bridges an MCP client's stdio to that socket, so an
  agent can draw in a window the user already has open. Both need Unix
  sockets, which Rust's standard library offers only on Unix, so on Windows
  they stop with a message that points to `daub --mcp`.
- `daub script FILE.json`: replays an action list, in a window or headless.

### The agent folder (`--root`)

An agent that can call `save` and `open` with any path could overwrite or read
any file the user can. So every agent connection, over stdio (`--mcp`, with or
without a window) or over the socket (`--listen`), goes through `Confined` in
`mcp.rs`, which passes `save` and `open` paths through `Root` in
`daub-core/src/sandbox.rs` before the editor sees them:

- A relative path is taken inside the root; an absolute path must already be
  inside it. `~` expands to the home folder.
- Any `..` component is refused outright, before the file system is asked.
- For `open`, the whole path is resolved with `canonicalize`, which follows
  every symbolic link, and the result must start with the canonical root.
- For `save`, the file may not exist yet, so its folder is canonicalized
  instead and must lie inside the root. If the file name itself is a symbolic
  link, its target must also be inside the root; a dangling link is refused,
  because writing through it would create a file elsewhere.
- The root folder is created on the first `save` or `open`, not at start-up.

The default root is `~/Pictures/Daub` in every mode, not the current folder.
MCP clients start servers from whatever folder they happen to be in (often `/`
or the home folder), and Daub.app starts in `/`, so the current folder would be
a different and usually far too wide place each time. A fixed folder is
predictable and easy to explain. `--root DIR` picks another one. `get_state`
reports the folder as `picture_folder`, and the agent dialog shows it.

The person at the keyboard is not confined: File > Open and Save As use the
system file dialogs and go straight to the editor. `daub script` is confined
only when `--root` is given, because a script is a file the user chose to run;
`--out` is never confined.

What this does not cover: hard links that the user made inside the folder, and
a race in which another program swaps a folder for a link between the check
and the write. Both need someone who can already write to the folder.

### Recording

`--record out.mp4` takes a screenshot of the window every frame and pipes the
raw pixels to `ffmpeg`. While recording, the clock is the frame number divided
by the frame rate, not the wall clock, so a video is smooth and identical on a
busy machine. The encoder is stopped with an explicit message rather than by
closing the channel, because egui may still hold an unfinished screenshot
callback at exit.

## Windows

The same code builds for Windows (x86-64, MSVC). The differences:

- Release builds use the Windows GUI subsystem, so double-clicking `daub.exe`
  opens no console window. When stdout is not connected to anything, which is
  the case when it is started from a terminal, Daub attaches to the parent's
  console so `--help` and errors still print. MCP clients start Daub with
  pipes, which work in either subsystem.
- The C runtime is linked statically (`+crt-static`), so no Visual C++
  redistributable is needed.
- `--listen` and `--connect` are not available, as described above.
- The window and taskbar icon is set at run time; the `.exe` file itself has no
  embedded icon yet.
- The window has not been tried on a Windows desktop. CI builds and runs every
  test on Windows; the window test runs only on Linux, because the Windows
  runner has no OpenGL 2 driver.

## Web build

The same app runs in a browser, so it can be tried without a download. It is
the `daub` crate built for `wasm32-unknown-unknown` with eframe's web runner
and the same glow renderer (WebGL). `scripts/build-web.sh` builds it with the
`web` cargo profile (release with `opt-level = "z"`; the native release profile
is unchanged), runs `wasm-bindgen --target web` and then `wasm-opt -Oz`, and
writes `web/pkg/`. `web/index.html` is one header line and a canvas. Serve
`web/` with any static file server. `.github/workflows/pages.yml` deploys it to
GitHub Pages on a push to `main`.

### What is gated

| Native | In the browser |
|---|---|
| command line, window options, script mode (`main.rs`) | `web.rs` starts `WebRunner` on the page's canvas |
| `mcp.rs`, Unix sockets, the agent folder | not built; agents cannot connect to the page |
| `clip.rs` on arboard | `clip_web.rs`; copy and paste of pictures work inside the page |
| `rfd` file dialogs, `std::fs` | File > Open and Paste From use an `<input type="file">`; Save and Copy To download a PNG |
| ffmpeg recorder and its thread | an empty stand-in |
| `std::time::Instant` | `web_time::Instant` |
| system fonts (`fontdb` with `fs`, `memmap`, `fontconfig`) | the fonts built into the binary |

The browser menu has no Save As and no Exit. The system clipboard of a page
cannot hand a picture back synchronously, so a copy keeps the picture inside
the app and writes the text `Daub picture` to the system clipboard. That makes
the browser raise a paste event on the next paste. Pictures copied in other
programs cannot be pasted in; drop the file on the page or use Paste From.
The browser keeps some shortcuts for itself, such as Ctrl+N and Ctrl+W.

### Replay

On load, the actions of `demo/starry-night.json` (built in with `include_str!`)
are queued on the same channel that script mode uses, under the agent name
`claude-code`, on a 640x400 canvas at 1500 pixels per second. It takes about
20 seconds. The canvas ignores the pointer while a stroke is being animated and
is free when the queue is empty.

### Size

| `daub_bg.wasm` | bytes |
|---|---|
| after `wasm-opt -Oz` | 3,983,284 |
| gzip -9 | 1,678,257 |

### How it was checked

Headless Chromium driven by Playwright against a local server, with WebGL in
software. The replay ran to the end with no console errors. A pencil line drawn
with mouse events changed the canvas and Ctrl+Z restored it pixel for pixel.
Copy, Invert Colors and Paste brought the original pixels back. Save downloaded
a 640x400 PNG and Open loaded it again through the file picker. The first
painted frame came 59 to 409 ms after navigation, without network delay. On a
390x844 screen at scale factor 3 the interface draws at its normal size and the
canvas scrolls, so only the left part of the picture is visible at once.
Chromium's device emulation reports the wrong backing size for a scaled canvas,
so use `--force-device-scale-factor` for phone screenshots. Real phones,
Firefox, Safari, drag and drop and Paste From have not been tried.

## Releases

`release.yml` runs on a `v*` tag. It checks that the tag matches the version
in `Cargo.toml`, builds `daub` in release mode for four targets, starts each
binary once with an MCP `initialize` request as a smoke test, and packs:

| Asset | Contents |
|---|---|
| `daub-macos-arm64.zip` | `Daub.app`, built on an Apple silicon runner |
| `daub-macos-x86_64.zip` | `Daub.app`, cross-built for Intel on the same runner |
| `daub-linux-x86_64.tar.gz` | `daub`, `LICENSE`, `README.md`, built on Ubuntu 24.04 (glibc 2.39) |
| `daub-windows-x86_64.zip` | `daub.exe`, `LICENSE`, `README.md` |

The names carry no version, so `releases/latest/download/<asset>` links in the
README keep working. The release notes are the tag's section of
`CHANGELOG.md` followed by the SHA-256 of every asset, which is also uploaded
as `SHA256SUMS.txt`.

`Daub.app` is made by `scripts/bundle-macos.sh`: the binary goes to
`Contents/MacOS/daub`, `examples/iconset.rs` draws the icon at the ten sizes
of a macOS iconset, `iconutil` turns them into `Daub.icns`, the version goes
into `Info.plist`, and the bundle is signed ad hoc and zipped with `ditto`.
The app is not notarized, which needs a paid Apple developer account, so a
copy downloaded in a browser has to be cleared once with
`xattr -dr com.apple.quarantine Daub.app`. `MACOSX_DEPLOYMENT_TARGET` is 11.0.

The icon is drawn with the same raster functions as the canvas: a rounded
page, four paint dots, a blue stroke and a brush. Nothing in it comes from
another program.

## Tests

- `daub-core/tests/golden.rs` has one or more golden images per tool in
  `tests/golden/`. A mismatch writes the actual image to
  `target/golden-fail/`. `DAUB_BLESS=1 cargo test` rewrites the goldens; each
  new golden was looked at enlarged before it was accepted.
- `daub-core/tests/sandbox.rs` checks the agent folder: relative and absolute
  paths, `..`, empty names and folders, creating the folder on first use, and,
  on Unix only, symbolic links to folders and files outside the root, dangling
  links, links that stay inside, and a root that is itself a link. Creating
  symbolic links on Windows needs administrator rights or developer mode, so
  those four tests are compiled only on Unix.
- `daub/tests/cli.rs` runs the real binary: the MCP handshake and tool list,
  drawing through `tools/call` with pixel checks on the returned PNG, undo,
  error results, a headless script that saves a PNG, and the agent folder over
  MCP (`--root`, the `~/Pictures/Daub` default with a temporary home folder,
  and scripts with and without `--root`).
- The same 47 tests pass on macOS (arm64), on Ubuntu 24.04 (x86-64) and on
  the Ubuntu CI runner; the Windows CI runner runs 43, without the four
  symbolic-link tests.
- CI (`ci.yml`) builds and tests on Ubuntu and Windows on every push, and on
  macOS when the repository is public. On Ubuntu it also runs
  `demo/scene.json` in a real window under Xvfb, checks that the picture saved
  from the window is byte for byte the one the headless run saves, and that
  the window screenshot is not blank.

## Originality

- The name Daub and every icon are our own. Tool icons are 16x16 grids typed
  in `icons.rs` or drawn with the engine's own raster functions. No Microsoft
  bitmaps, icons or fonts are used or were consulted as files.
- The layout and the tool set follow the classic Paint program, which is a
  common, functional arrangement.
- No code from JS Paint or any other Paint clone was read or used. The
  algorithms come from the papers and the well-known techniques named above.
