#!/usr/bin/env python3
"""Starts the Linux or macOS program on a page with a stand-in advert, and checks that the
engine never asks for it and hides what the list names. Use it on a throwaway account: it
writes a list of its own into the browser's data."""

import http.server
import os
import pathlib
import subprocess
import sys
import threading
import time

PAGE = b"""<!doctype html><meta http-equiv="refresh" content="6">
<div class="ff-ad" id="ad">an advert</div>
<script src="/ff-tracker.js"></script><script src="/ordinary.js"></script>
<script>setTimeout(() => fetch('/seen?' + getComputedStyle(document.getElementById('ad')).display), 2000)</script>
"""
asked = []
first = []


class Server(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        first.append(time.monotonic())
        asked.append(self.path)
        self.send_response(200)
        self.send_header("Content-Type", "text/html" if self.path == "/" else "text/javascript")
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(PAGE if self.path == "/" else b"")

    def log_message(self, *_):
        pass


home = pathlib.Path(os.environ["HOME"])
if sys.platform == "darwin":
    data = home / "Library/Application Support"
else:
    data = pathlib.Path(os.environ.get("XDG_DATA_HOME") or home / ".local/share")
lists = data / "Featherfall/lists"
lists.mkdir(parents=True, exist_ok=True)
(lists / "easylist.txt").write_text("/ff-tracker.js\n##.ff-ad\n")

server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Server)
threading.Thread(target=server.serve_forever, daemon=True).start()
started = time.monotonic()
app = subprocess.Popen([sys.argv[1], f"http://127.0.0.1:{server.server_port}/"])
# A bare test machine can be slow to start, so wait for the loads and not for a set time.
while time.monotonic() - started < 150 and asked.count("/") < 4 and app.poll() is None:
    time.sleep(1)
if first:
    print(f"first page asked for after {first[0] - started:.1f} s")
up = app.poll() is None
app.kill()

# The first load may come before the list is compiled, so the last whole one is judged.
loads = [i for i, path in enumerate(asked) if path == "/"]
print(f"{len(loads)} loads of the page, program still up: {up}")
if not up or len(loads) < 3:
    sys.exit(f"FAIL: the page was not loaded again and again: {asked}")
last = asked[loads[-2] : loads[-1]]
print("asked for in one load:", last)
if "/ordinary.js" not in last:
    sys.exit("FAIL: the ordinary script was not asked for")
if "/ff-tracker.js" in last:
    sys.exit("FAIL: the advert was asked for")
if "/seen?none" not in last:
    sys.exit("FAIL: the advert's box was not hidden")
print("PASS: the advert was never asked for, and its box is hidden")
