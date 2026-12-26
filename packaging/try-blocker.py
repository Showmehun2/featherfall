#!/usr/bin/env python3
"""Starts the Linux or macOS program on a page with a stand-in advert and a tracker, and
checks that the engine never asks for either and hides what the list names. The advert is named
by a list of our own, the tracker by the real EasyPrivacy, downloaded here. Use it on a
throwaway account: it writes lists into the browser's data."""

import http.server
import os
import pathlib
import subprocess
import sys
import threading
import time
import urllib.request

PRIVACY = "https://easylist.to/easylist/easyprivacy.txt"
# A line of EasyPrivacy that the browser's own short list has nothing like.
TRACKER = "/affiliate-tracker.js"

PAGE = b"""<!doctype html><meta http-equiv="refresh" content="6">
<div class="ff-ad" id="ad">an advert</div>
<script src="/ff-advert.js"></script><script src="/affiliate-tracker.js"></script>
<script src="/ordinary.js"></script>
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
(lists / "easylist.txt").write_text("/ff-advert.js\n##.ff-ad\n")

request = urllib.request.Request(PRIVACY, headers={"User-Agent": "list-check/1.0"})
with urllib.request.urlopen(request, timeout=60) as answer:
    privacy = answer.read().decode()
if f"\n{TRACKER}\n" not in privacy:
    sys.exit(f"FAIL: EasyPrivacy no longer has the line {TRACKER}: pick another")
(lists / "easyprivacy.txt").write_text(privacy)
print(f"EasyPrivacy: {len(privacy.splitlines())} lines")


def last_load():
    """What was asked for in the last load that is over."""
    loads = [i for i, path in enumerate(asked) if path == "/"]
    return asked[loads[-2] : loads[-1]] if len(loads) > 1 else []


def blocked(load):
    return "/ordinary.js" in load and "/ff-advert.js" not in load and TRACKER not in load


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Server)
threading.Thread(target=server.serve_forever, daemon=True).start()
started = time.monotonic()
app = subprocess.Popen([sys.argv[1], f"http://127.0.0.1:{server.server_port}/"])
# A bare test machine can be slow to start, and the long list takes a while to compile: the
# loads before that are not judged.
while time.monotonic() - started < 180 and app.poll() is None:
    if asked.count("/") >= 4 and blocked(last_load()):
        break
    time.sleep(1)
if first:
    print(f"first page asked for after {first[0] - started:.1f} s")
up = app.poll() is None
app.kill()

loads = asked.count("/")
print(f"{loads} loads of the page, program still up: {up}")
if not up or loads < 3:
    sys.exit(f"FAIL: the page was not loaded again and again: {asked}")
last = last_load()
print("asked for in one load:", last)
if "/ordinary.js" not in last:
    sys.exit("FAIL: the ordinary script was not asked for")
if "/ff-advert.js" in last:
    sys.exit("FAIL: the advert was asked for")
if TRACKER in last:
    sys.exit("FAIL: the tracker was asked for, so EasyPrivacy is not in force")
if "/seen?none" not in last:
    sys.exit("FAIL: the advert's box was not hidden")
print("PASS: neither the advert nor the tracker was asked for, and the advert's box is hidden")
