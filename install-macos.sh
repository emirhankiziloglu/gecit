#!/bin/bash
# TRustDPI for macOS: downloads the latest release, copies it to Applications and opens it.
#
#   curl -fsSL https://raw.githubusercontent.com/emirhankiziloglu/trustdpi/main/install-macos.sh | bash
#
# Files downloaded with curl carry no quarantine flag, so macOS opens TRustDPI without the
# "Apple could not verify" warning that a browser download triggers.
set -euo pipefail

repo="emirhankiziloglu/trustdpi"

say() { printf '\033[1mTRustDPI:\033[0m %s\n' "$1"; }

if [ "$(uname -s)" != "Darwin" ]; then
  say "Bu betik yalnızca macOS içindir. / This script is for macOS only."
  exit 1
fi

auth=()
if [ -n "${GITHUB_TOKEN:-}" ]; then auth=(-H "Authorization: Bearer $GITHUB_TOKEN"); fi
url=$(curl -fsSL "${auth[@]+"${auth[@]}"}" "https://api.github.com/repos/$repo/releases/latest" \
  | grep -o '"browser_download_url": *"[^"]*-macOS\.dmg"' \
  | head -n 1 \
  | sed 's/.*"\(https[^"]*\)"$/\1/')
if [ -z "$url" ]; then
  say "macOS sürümü bulunamadı. / No macOS build found in the latest release."
  exit 1
fi

tmp=$(mktemp -d)
mnt="$tmp/mnt"
cleanup() {
  hdiutil detach -quiet "$mnt" 2>/dev/null || true
  rm -rf "$tmp"
}
trap cleanup EXIT

say "İndiriliyor / Downloading: ${url##*/}"
curl -fL --progress-bar -o "$tmp/Gecit.dmg" "$url"
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mnt" "$tmp/Gecit.dmg"

app="$mnt/Gecit.app"
if [ ! -d "$app" ]; then
  say "Kalıpta Gecit.app yok. / Gecit.app is missing from the disk image."
  exit 1
fi

# Close a running copy first so it puts the proxy setting back before being replaced.
if pgrep -f "Gecit.app/Contents/MacOS/" >/dev/null 2>&1; then
  say "Açık olan TRustDPI kapatılıyor / Closing the running TRustDPI"
  osascript -e 'quit app "Gecit"' >/dev/null 2>&1 || true
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    pgrep -f "Gecit.app/Contents/MacOS/" >/dev/null 2>&1 || break
    sleep 0.5
  done
  pkill -f "Gecit.app/Contents/MacOS/" 2>/dev/null || true
fi

dest="/Applications"
if [ ! -w "$dest" ]; then
  dest="$HOME/Applications"
  mkdir -p "$dest"
fi

# The new app is copied whole first, then swapped in: an interrupted copy
# never leaves no app (or half of one) behind.
rm -rf "$dest/Gecit.app.new" "$dest/Gecit.app.old"
ditto "$app" "$dest/Gecit.app.new"
xattr -dr com.apple.quarantine "$dest/Gecit.app.new" 2>/dev/null || true
if [ -d "$dest/Gecit.app" ]; then
  mv "$dest/Gecit.app" "$dest/Gecit.app.old"
fi
mv "$dest/Gecit.app.new" "$dest/Gecit.app"
rm -rf "$dest/Gecit.app.old"

say "Kuruldu / Installed: $dest/Gecit.app"
if [ -z "${GECIT_NO_OPEN:-}" ]; then
  open "$dest/Gecit.app"
fi
