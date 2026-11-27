#!/usr/bin/env bash
# Bootstrap JARVIS development prerequisites. Safe to re-run; never overwrites files.

set -uo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DESKTOP_DIR="$ROOT_DIR/apps/desktop"
ANDROID_DIR="$ROOT_DIR/apps/android"
AVATAR_DIR="$ROOT_DIR/assets/avatar"
ICON_DIR="$ROOT_DIR/assets/icons"
FAILED=0

log() { printf '[bootstrap] %s\n' "$*"; }
warn() { printf '[bootstrap] WARNING: %s\n' "$*" >&2; }

check_tool() {
  local tool="$1" hint="$2" version
  if command -v "$tool" >/dev/null 2>&1; then
    version="$("$tool" --version 2>&1 | head -n 1)"
    log "$tool found: ${version:-unknown version}"
  else
    warn "$tool not found. $hint"
  fi
}

# Copy only when the destination file is absent, and only when its directory exists.
copy_if_missing() {
  local src="$1" dst_dir="$2" name="$3" dst
  dst="$dst_dir/$name"
  [ -f "$src" ] || { warn "source file missing: $src"; return 0; }
  [ -d "$dst_dir" ] || return 0
  if [ -e "$dst" ]; then
    log "keeping existing ${dst#"$ROOT_DIR"/}"
  else
    cp "$src" "$dst" && log "copied ${dst#"$ROOT_DIR"/}"
  fi
}

log "Checking toolchain..."
check_tool node "Install Node.js 20+ from https://nodejs.org"
check_tool npm "Ships with Node.js 20+ from https://nodejs.org"
check_tool cargo "Install Rust from https://rustup.rs, then: source \"\$HOME/.cargo/env\""
check_tool java "Install JDK 17 (Temurin) from https://adoptium.net for Android builds"

log "Syncing avatar and icon assets (existing files are preserved)..."
if [ -d "$DESKTOP_DIR/src-tauri/icons" ]; then
  for name in 32x32.png 128x128.png '128x128@2x.png' icon.png icon.icns icon.ico; do
    copy_if_missing "$ICON_DIR/$name" "$DESKTOP_DIR/src-tauri/icons" "$name"
  done
else
  log "no apps/desktop/src-tauri/icons directory yet; skipping Tauri icons"
fi

if [ -d "$DESKTOP_DIR/public" ]; then
  copy_if_missing "$AVATAR_DIR/jarvis-avatar.svg" "$DESKTOP_DIR/public" 'jarvis-avatar.svg'
  copy_if_missing "$AVATAR_DIR/jarvis-avatar.png" "$DESKTOP_DIR/public" 'jarvis-avatar.png'
else
  log "no apps/desktop/public directory yet; skipping frontend avatar"
fi

ANDROID_RES="$ANDROID_DIR/app/src/main/res"
if [ -d "$ANDROID_RES" ]; then
  found_drawable=0
  for dir in "$ANDROID_RES"/drawable*; do
    [ -d "$dir" ] || continue
    found_drawable=1
    # Android resource names must be lowercase with underscores.
    copy_if_missing "$AVATAR_DIR/jarvis-avatar.png" "$dir" 'jarvis_avatar.png'
  done
  [ "$found_drawable" -eq 1 ] || log "no drawable* directories under app/src/main/res; skipping Android avatar"
else
  log "no apps/android/app/src/main/res directory yet; skipping Android assets"
fi

if [ -f "$DESKTOP_DIR/package.json" ]; then
  log "Installing desktop npm dependencies..."
  if (cd "$DESKTOP_DIR" && npm install); then
    log "desktop dependencies ready"
  else
    warn "npm install failed; see output above"
    FAILED=1
  fi
else
  log "no apps/desktop/package.json yet; skipping npm install"
fi

if [ "$FAILED" -ne 0 ]; then
  log "bootstrap finished with errors"
  exit 1
fi
log "done. Next: ./scripts/dev-desktop.sh (or ./scripts/check.sh)"
