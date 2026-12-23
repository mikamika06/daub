import json
import os
import socket
import struct
import subprocess
import sys
import tempfile
import time
import zlib

daub = sys.argv[1]
work = tempfile.mkdtemp(prefix="daub-clip-")
sock_path = os.path.join(work, "t.sock")


def png(w, h, rgb):
    raw = b"".join(b"\x00" + bytes(rgb) * w for _ in range(h))
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")


def xdo(*args):
    subprocess.run(["xdotool", *args], check=True, timeout=20)


def clipboard_targets():
    r = subprocess.run(["xclip", "-selection", "clipboard", "-t", "TARGETS", "-o"], capture_output=True, text=True, timeout=10)
    return r.stdout.split()


app = subprocess.Popen([daub, "--listen", sock_path, "--size", "640x480", "--canvas", "200x150", "--root", work], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
helpers = []
try:
    t0 = time.time()
    while not os.path.exists(sock_path):
        if time.time() - t0 > 30:
            sys.exit("daub did not open its socket")
        time.sleep(0.1)
    s = socket.socket(socket.AF_UNIX)
    s.connect(sock_path)
    f = s.makefile("rwb")
    ids = iter(range(1, 1000))

    def rpc(method, params):
        f.write((json.dumps({"jsonrpc": "2.0", "id": next(ids), "method": method, "params": params}) + "\n").encode())
        f.flush()
        return json.loads(f.readline())

    def call(name, **args):
        r = rpc("tools/call", {"name": name, "arguments": args})
        assert not r["result"].get("isError"), r
        return r["result"]["content"][0]["text"]

    def pixel(x, y):
        return json.loads(call("get_state", x=x, y=y))["pixel"]["color"]

    rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "clip-test", "version": "0"}})
    call("new_canvas", width=200, height=150)
    call("draw_rect", x=100, y=80, w=40, h=30, style="fill", fill="red")
    call("select", x=100, y=80, w=40, h=30)
    win = subprocess.run(["xdotool", "search", "--sync", "--name", "Daub"], capture_output=True, text=True, timeout=30).stdout.split()[0]
    xdo("windowfocus", "--sync", win)
    xdo("mousemove", "--window", win, "320", "300")
    time.sleep(0.5)
    xdo("key", "--clearmodifiers", "ctrl+c")
    time.sleep(0.8)
    targets = clipboard_targets()
    assert "image/png" in targets, f"Ctrl+C left no picture on the X clipboard: {targets}"
    call("selection", op="deselect")
    assert pixel(5, 5) != "#ff0000"
    xdo("key", "--clearmodifiers", "ctrl+v")
    time.sleep(0.8)
    assert pixel(5, 5) == "#ff0000", f"Ctrl+V did not paste Daub's own copy: {pixel(5, 5)}"
    call("selection", op="deselect")
    orange = os.path.join(work, "orange.png")
    with open(orange, "wb") as o:
        o.write(png(30, 20, (255, 128, 0)))
    helpers.append(subprocess.Popen(["xclip", "-quiet", "-selection", "clipboard", "-t", "image/png", "-i", orange], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
    time.sleep(0.8)
    xdo("key", "--clearmodifiers", "ctrl+v")
    time.sleep(0.8)
    assert pixel(3, 3) == "#ff8000", f"Ctrl+V did not paste a picture copied in another program: {pixel(3, 3)}"
    print("window clipboard test passed: Ctrl+C exports image/png, Ctrl+V pastes Daub's copy and an outside picture")
finally:
    for h in helpers:
        h.kill()
    app.kill()
    app.wait()
