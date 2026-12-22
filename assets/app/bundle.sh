#!/bin/sh
# Wraps a built program as "Simple Shell.app": bundle.sh <program> <folder>
set -e
here=$(cd "$(dirname "$0")" && pwd)
v=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/../../Cargo.toml" | head -1)
app="$2/Simple Shell.app/Contents"
rm -rf "$2/Simple Shell.app"
mkdir -p "$app/MacOS" "$app/Resources"
cp "$1" "$app/MacOS/simple-shell"
chmod +x "$app/MacOS/simple-shell"
cp "$here/AppIcon.icns" "$app/Resources/"
sed "s/VERSION/$v/" "$here/Info.plist" > "$app/Info.plist"
# signed without an Apple account, which is enough to run but not to skip the first-open warning
if command -v codesign >/dev/null; then codesign --force --deep -s - "$2/Simple Shell.app"; fi
