#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

TARGET_ARCH_RAW="${1:-${FNOS_ARCH:-x86_64}}"
case "$TARGET_ARCH_RAW" in
    x86_64|amd64|x86)
        PKG_ARCH_TAG="x86_64"
        MANIFEST_ARCH="x86_64"
        MANIFEST_PLATFORM="x86"
        RUST_TARGET=""
        ;;
    arm64|aarch64|arm)
        PKG_ARCH_TAG="arm64"
        MANIFEST_ARCH="aarch64"
        MANIFEST_PLATFORM="arm"
        RUST_TARGET="aarch64-unknown-linux-gnu"
        ;;
    *)
        echo "Unsupported target arch: $TARGET_ARCH_RAW (expected: x86_64 or arm64)" >&2
        exit 1
        ;;
esac

APP_NAME="$(grep -E '^appname[[:space:]]*=' "$ROOT_DIR/fnos/manifest" | head -n1 | cut -d'=' -f2- | tr -d '[:space:]')"
APP_NAME="${APP_NAME:-bilibili-video-downloader}"
APP_VERSION="$(grep -E '^version[[:space:]]*=' "$ROOT_DIR/fnos/manifest" | head -n1 | cut -d'=' -f2- | tr -d '[:space:]')"

if [ -n "$APP_VERSION" ]; then
    sed -i -E "0,/^version[[:space:]]*=[[:space:]]*\".*\"/s//version = \"$APP_VERSION\"/" "$ROOT_DIR/src-server/Cargo.toml"
    sed -i -E "0,/\"version\"[[:space:]]*:[[:space:]]*\".*\"/s//\"version\": \"$APP_VERSION\"/" "$ROOT_DIR/package.json"
fi

echo "[1/4] Building frontend ($PKG_ARCH_TAG, v${APP_VERSION:-unknown})..."
pnpm install --frozen-lockfile
pnpm build

echo "[2/4] Building Rust server ($PKG_ARCH_TAG, release)..."
if [ "$PKG_ARCH_TAG" = "x86_64" ]; then
    cargo build --release --manifest-path src-server/Cargo.toml
    SERVER_BIN="$ROOT_DIR/src-server/target/release/bilibili-video-downloader-server"
    FFMPEG_BIN_SRC="$ROOT_DIR/src-server/ffmpeg/com.lanyeeee.bilibili-video-downloader-ffmpeg-x86_64-unknown-linux-gnu"
else
    export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="${CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER:-aarch64-linux-gnu-gcc}"
    export CC_aarch64_unknown_linux_gnu="${CC_aarch64_unknown_linux_gnu:-aarch64-linux-gnu-gcc}"
    export AR_aarch64_unknown_linux_gnu="${AR_aarch64_unknown_linux_gnu:-aarch64-linux-gnu-ar}"

    cargo build --release --manifest-path src-server/Cargo.toml --target "$RUST_TARGET" --features vendored-openssl
    SERVER_BIN="$ROOT_DIR/src-server/target/$RUST_TARGET/release/bilibili-video-downloader-server"

    FFMPEG_LOCAL="$ROOT_DIR/src-server/ffmpeg/com.lanyeeee.bilibili-video-downloader-ffmpeg-aarch64-unknown-linux-gnu"
    if [ -f "$FFMPEG_LOCAL" ]; then
        FFMPEG_BIN_SRC="$FFMPEG_LOCAL"
    else
        FFMPEG_BIN_SRC="/tmp/ffmpeg-linux-arm64"
        if [ ! -s "$FFMPEG_BIN_SRC" ]; then
            echo "Downloading static Linux arm64 ffmpeg..."
            curl -fsSL "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffmpeg-linux-arm64.gz" -o "${FFMPEG_BIN_SRC}.gz"
            gzip -dc "${FFMPEG_BIN_SRC}.gz" > "$FFMPEG_BIN_SRC"
            rm -f "${FFMPEG_BIN_SRC}.gz"
        fi
    fi
fi

echo "[3/4] Staging fnOS package ($PKG_ARCH_TAG)..."
STAGE_DIR="$ROOT_DIR/dist-fnos/$APP_NAME"
rm -rf "$STAGE_DIR"
mkdir -p "$STAGE_DIR"
cp -a "$ROOT_DIR/fnos/." "$STAGE_DIR/"

sed -i -E "s/^arch[[:space:]]*=.*/arch                  = $MANIFEST_ARCH/" "$STAGE_DIR/manifest"
if grep -qE '^platform[[:space:]]*=' "$STAGE_DIR/manifest"; then
    sed -i -E "s/^platform[[:space:]]*=.*/platform              = $MANIFEST_PLATFORM/" "$STAGE_DIR/manifest"
else
    printf 'platform              = %s\n' "$MANIFEST_PLATFORM" >> "$STAGE_DIR/manifest"
fi

rm -rf "$STAGE_DIR/app/www"
mkdir -p "$STAGE_DIR/app/www"
cp -a "$ROOT_DIR/dist/." "$STAGE_DIR/app/www/"

mkdir -p "$STAGE_DIR/app/server"
cp "$SERVER_BIN" "$STAGE_DIR/app/server/bilibili-video-downloader-server"
cp "$FFMPEG_BIN_SRC" "$STAGE_DIR/app/server/ffmpeg"
chmod +x "$STAGE_DIR/app/server/bilibili-video-downloader-server" "$STAGE_DIR/app/server/ffmpeg" "$STAGE_DIR/cmd/"*

echo "[4/4] Packing .fpk ($PKG_ARCH_TAG)..."
FNPACK_VERSION="${FNPACK_VERSION:-1.3.4}"
FNPACK_BIN="${FNPACK_BIN:-$(command -v fnpack || true)}"
if [ -z "$FNPACK_BIN" ]; then
    FNPACK_BIN="/tmp/fnpack-${FNPACK_VERSION}"
    if [ ! -x "$FNPACK_BIN" ]; then
        curl -fsSL "https://static2.fnnas.com/fnpack/fnpack-${FNPACK_VERSION}-linux-amd64" -o "$FNPACK_BIN"
        chmod +x "$FNPACK_BIN"
    fi
fi

BUILD_EXTRA_ARGS=()
if [ -n "${FNOS_DEV_KEY:-}" ] && [ -n "${FNOS_DEV_CRT:-}" ]; then
    echo "Importing fnOS developer certificate..."
    TMP_KEY="$(mktemp)"
    TMP_CRT="$(mktemp)"
    cleanup_cert_files() {
        rm -f "$TMP_KEY" "$TMP_CRT"
    }
    trap cleanup_cert_files EXIT
    chmod 600 "$TMP_KEY" "$TMP_CRT"
    printf '%s\n' "$FNOS_DEV_KEY" > "$TMP_KEY"
    printf '%s\n' "$FNOS_DEV_CRT" > "$TMP_CRT"
    "$FNPACK_BIN" cert import -key "$TMP_KEY" -crt "$TMP_CRT"
    "$FNPACK_BIN" cert status || true
    cleanup_cert_files
    trap - EXIT
elif "$FNPACK_BIN" cert status >/dev/null 2>&1; then
    echo "Using existing local fnpack developer certificate."
else
    echo "FNOS_DEV_KEY / FNOS_DEV_CRT not set, building unsigned .fpk for testing."
    if "$FNPACK_BIN" build --help 2>&1 | grep -q -- '--nosign'; then
        BUILD_EXTRA_ARGS+=(--nosign)
    fi
fi

OUT_DIR="$ROOT_DIR/dist-fnos/out"
rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR"
cd "$OUT_DIR"
"$FNPACK_BIN" build -d "$STAGE_DIR" "${BUILD_EXTRA_ARGS[@]}"

BUILT_FPK="$(find "$OUT_DIR" -maxdepth 1 -type f -name '*.fpk' | head -n1)"
if [ -n "$BUILT_FPK" ] && [ -n "$APP_VERSION" ]; then
    TARGET_FPK="$OUT_DIR/${APP_NAME}-v${APP_VERSION}-${PKG_ARCH_TAG}.fpk"
    if [ "$BUILT_FPK" != "$TARGET_FPK" ]; then
        mv "$BUILT_FPK" "$TARGET_FPK"
    fi
fi
ls -lh "$OUT_DIR/"*.fpk
