#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

ensure_brew_pkg() {
    local bin="$1"
    local pkg="$2"
    if ! command -v "$bin" >/dev/null 2>&1; then
        echo "[lab_setup] '$bin' not found; installing '$pkg' via Homebrew..."
        if ! command -v brew >/dev/null 2>&1; then
            echo "[lab_setup] ERROR: Homebrew is required to install '$pkg' automatically." >&2
            exit 1
        fi
        brew install "$pkg"
    fi
}

ensure_brew_pkg uv uv
ensure_brew_pkg ffmpeg ffmpeg

echo "[lab_setup] Warming uv environment for scripts/lab_report.py..."
uv run "$ROOT_DIR/scripts/lab_report.py" --check
echo "[lab_setup] OK: uv=$(uv --version), ffmpeg=$(ffmpeg -version | head -n1)"
