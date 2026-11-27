#!/usr/bin/env bash
# Convenience wrapper for the Tauri dev server.

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DESKTOP_DIR="$ROOT_DIR/apps/desktop"

if [ ! -f "$DESKTOP_DIR/package.json" ]; then
  printf 'error: %s not found. Run bootstrap after the desktop app is scaffolded.\n' \
    "$DESKTOP_DIR/package.json" >&2
  exit 1
fi

cd "$DESKTOP_DIR"
if [ "$#" -gt 0 ]; then
  exec npm run tauri dev -- "$@"
fi
exec npm run tauri dev
