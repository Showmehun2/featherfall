#!/bin/sh
# Puts the built program into Featherfall.app, inside the folder given.
set -eu
out="$1/Featherfall.app/Contents"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
mkdir -p "$out/MacOS"
cp "${2:-target/release/featherfall}" "$out/MacOS/featherfall"
cat > "$out/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Featherfall</string>
<key>CFBundleIdentifier</key><string>io.github.showmehun2.featherfall</string>
<key>CFBundleExecutable</key><string>featherfall</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSAppTransportSecurity</key><dict><key>NSAllowsArbitraryLoadsInWebContent</key><true/></dict>
</dict></plist>
PLIST
codesign --force --deep --sign - "$1/Featherfall.app"
