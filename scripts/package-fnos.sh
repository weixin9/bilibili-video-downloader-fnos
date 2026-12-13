#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

echo "[1/4] Building frontend..."
pnpm install --frozen-lockfile
pnpm build

echo "[2/4] Building Rust server (release)..."
cargo build --release --manifest-path src-server/Cargo.toml

echo "[3/4] Staging fnOS package..."
STAGE_DIR="$ROOT_DIR/dist-fnos/bilibili-video-downloader"
rm -rf "$STAGE_DIR"
mkdir -p "$STAGE_DIR"
cp -a "$ROOT_DIR/fnos/." "$STAGE_DIR/"

rm -rf "$STAGE_DIR/app/www"
mkdir -p "$STAGE_DIR/app/www"
cp -a "$ROOT_DIR/dist/." "$STAGE_DIR/app/www/"

mkdir -p "$STAGE_DIR/app/server"
cp "$ROOT_DIR/src-server/target/release/bilibili-video-downloader-server" "$STAGE_DIR/app/server/bilibili-video-downloader-server"
cp "$ROOT_DIR/src-server/ffmpeg/com.lanyeeee.bilibili-video-downloader-ffmpeg-x86_64-unknown-linux-gnu" "$STAGE_DIR/app/server/ffmpeg"
chmod +x "$STAGE_DIR/app/server/bilibili-video-downloader-server" "$STAGE_DIR/app/server/ffmpeg" "$STAGE_DIR/cmd/"*

echo "[4/4] Packing .fpk..."
FNPACK_BIN="${FNPACK_BIN:-$(command -v fnpack || true)}"
if [ -z "$FNPACK_BIN" ]; then
    FNPACK_BIN="/tmp/fnpack"
    if [ ! -x "$FNPACK_BIN" ]; then
        curl -fsSL "https://static2.fnnas.com/fnpack/fnpack-1.2.1-linux-amd64" -o "$FNPACK_BIN"
        chmod +x "$FNPACK_BIN"
    fi
fi

mkdir -p "$ROOT_DIR/dist-fnos/out"
cd "$ROOT_DIR/dist-fnos/out"
"$FNPACK_BIN" build -d "$STAGE_DIR"
ls -lh "$ROOT_DIR/dist-fnos/out/"*.fpk