#!/usr/bin/env python3
"""Compare the pinned CEF version with the newest official builds.

Exit code: 0 up to date, 1 update available or nothing pinned, 2 check failed.
"""

import argparse
import json
import pathlib
import re
import sys
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
CEF_INDEX = "https://cef-builds.spotifycdn.com/index.json"
CHROME = "https://versionhistory.googleapis.com/v1/chrome/platforms/{}/channels/{}/versions/all/releases?"
CRATE = "https://crates.io/api/v1/crates/cef"
CHROME_PLATFORM = {"windows64": "win64", "windows32": "win", "windowsarm64": "win_arm64",
                   "linux64": "linux", "macosx64": "mac", "macosarm64": "mac_arm64"}


def fetch(url):
    request = urllib.request.Request(url, headers={"User-Agent": "cef-version-check"})
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)


def numbers(version):
    return tuple(int(n) for n in re.findall(r"\d+", version.split("+")[0]))


def pinned():
    lock = ROOT / "Cargo.lock"
    if not lock.is_file():
        return None
    found = re.search(r'name = "cef"\nversion = "[^"+]+\+([\d.]+)', lock.read_text(encoding="utf-8"))
    return found.group(1) if found else None


def chrome_latest(platform, channel):
    query = urllib.parse.urlencode({"filter": "endtime=none,fraction>=0.5"})
    releases = fetch(CHROME.format(platform, channel) + query)["releases"]
    return max((r["version"] for r in releases), key=numbers)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--current", help="CEF version to compare, e.g. 158.0.7")
    parser.add_argument("--platform", default="windows64", choices=sorted(CHROME_PLATFORM))
    args = parser.parse_args()
    current = args.current or pinned()

    builds = [v for v in fetch(CEF_INDEX)[args.platform]["versions"] if v["channel"] == "stable"]
    newest = {}  # major version -> newest stable build of it
    for build in sorted(builds, key=lambda b: (numbers(b["chromium_version"]), numbers(b["cef_version"]))):
        newest[numbers(build["cef_version"])[0]] = build

    print(f"Newest official CEF stable builds ({args.platform}):")
    for major in sorted(newest, reverse=True)[:3]:
        build = newest[major]
        date = max(f["last_modified"] for f in build["files"])[:10]
        print(f"  CEF {build['cef_version'].split('+')[0]:<10} Chromium {build['chromium_version']:<16} {date}")

    for label, getter in (
        ("Chrome stable  ", lambda: chrome_latest(CHROME_PLATFORM[args.platform], "stable")),
        ("Chrome extended", lambda: chrome_latest(CHROME_PLATFORM[args.platform], "extended")),
        ("cef crate      ", lambda: fetch(CRATE)["crate"]["max_stable_version"]),
    ):
        try:  # extra information only
            print(f"{label} {getter()}")
        except (OSError, ValueError, KeyError) as error:
            print(f"{label} unavailable ({error})")

    if not current:
        print("\nNo CEF version found in Cargo.lock (use --current).")
        return 1

    major = numbers(current)[0]
    top = max(newest)
    best = newest.get(major)
    print(f"\nPinned: CEF {current}")
    update = False
    if best is None:
        print(f"No stable build of major {major} is listed.")
        update = True
    elif numbers(best["cef_version"]) > numbers(current):
        print(f"UPDATE: {best['cef_version']} is newer on the same major.")
        update = True
    if top > major:
        print(f"UPDATE: a newer major exists: {newest[top]['cef_version']}")
        update = True
    if not update:
        print("Up to date with official CEF builds.")
    return int(update)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError) as error:
        print(f"Check failed: {error}", file=sys.stderr)
        sys.exit(2)
