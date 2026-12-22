# Changelog

## 0.1.0

First release.

- The classic Paint window: all 16 tools, the 28-colour palette, 200 steps of undo, PNG, JPEG, BMP and GIF, and a pixel grid at up to 1600%.
- A built-in MCP server with 22 tools. `daub --mcp` draws live in a window; `--headless` runs without one; `--listen` and `--connect` let an agent draw in a window that is already open (macOS and Linux).
- Agents open and save files only inside one folder: `~/Pictures/Daub`, or the folder given with `--root DIR`.
- `daub script` replays a JSON list of actions, and `--record` turns it into an MP4.
- Downloads for macOS (Apple silicon and Intel, as Daub.app), Linux x86-64 and Windows x86-64.
