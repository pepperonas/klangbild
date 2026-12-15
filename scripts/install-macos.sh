#!/usr/bin/env bash
#
# install-macos.sh — build klangbild and install it into /Applications/klangbild.app.
#
#   bash scripts/install-macos.sh
#   bash scripts/install-macos.sh --no-build
#   bash scripts/install-macos.sh --no-launch

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_NAME="klangbild.app"
BUILT="$ROOT/target/release/bundle/macos/$APP_NAME"
INSTALLED="/Applications/$APP_NAME"

DO_BUILD=1
DO_LAUNCH=1

while [ $# -gt 0 ]; do
  case "$1" in
    --no-build) DO_BUILD=0 ;;
    --no-launch) DO_LAUNCH=0 ;;
    -h|--help) sed -n '2,9p' "$0"; exit 0 ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done

if [ "$(uname -s)" != "Darwin" ]; then
  echo "install-macos.sh only runs on macOS." >&2
  exit 1
fi

step() { printf '\n\033[1m==> %s\033[0m\n' "$*"; }

if [ "$DO_BUILD" -eq 1 ]; then
  step "Ensuring Python Zero-Noise DSP & Demucs environment (dsp/.venv)"
  (cd "$ROOT/dsp" && uv sync)

  step "Building klangbild.app (release)"
  (cd "$ROOT" && CI=true pnpm tauri build --bundles app)
fi

if [ ! -d "$BUILT" ]; then
  echo "Built bundle not found at $BUILT" >&2
  exit 1
fi

step "Verifying bundle code signature seal"
if ! codesign --verify --deep --strict "$BUILT"; then
  echo "Bundle signature verification failed — check signingIdentity in src-tauri/tauri.conf.json." >&2
  exit 1
fi

step "Installing to $INSTALLED"
pkill -x klangbild 2>/dev/null || true
rm -rf "$INSTALLED"
ditto "$BUILT" "$INSTALLED"
xattr -dr com.apple.quarantine "$INSTALLED" 2>/dev/null || true

echo "Installed: $INSTALLED"

if [ "$DO_LAUNCH" -eq 1 ]; then
  step "Launching klangbild"
  open "$INSTALLED"
fi
