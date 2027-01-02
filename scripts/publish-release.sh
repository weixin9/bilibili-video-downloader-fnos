#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

ARTIFACTS_DIR="${1:-artifacts}"
TARGET_SHA="${GITHUB_SHA:-$(git rev-parse HEAD)}"
REPO="${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is required}"

if [ ! -d "$ARTIFACTS_DIR" ]; then
    echo "Artifacts directory not found: $ARTIFACTS_DIR" >&2
    exit 1
fi

shopt -s nullglob
FPK_FILES=("$ARTIFACTS_DIR"/*.fpk)
shopt -u nullglob

if [ "${#FPK_FILES[@]}" -eq 0 ]; then
    echo "No .fpk files found in $ARTIFACTS_DIR" >&2
    exit 1
fi

trim() {
    local var="$*"
    var="${var#"${var%%[![:space:]]*}"}"
    var="${var%"${var##*[![:space:]]}"}"
    printf '%s' "$var"
}

read_manifest_field() {
    local key="$1"
    local raw
    raw="$(grep -E "^${key}[[:space:]]*=" "$ROOT_DIR/fnos/manifest" | head -n1 | cut -d'=' -f2- || true)"
    trim "$raw"
}

APP_NAME="$(read_manifest_field appname)"
APP_NAME="${APP_NAME:-bilibili-video-downloader}"
APP_VERSION="$(read_manifest_field version)"
DISPLAY_NAME="$(read_manifest_field display_name)"
DISPLAY_NAME="${DISPLAY_NAME:-Bi视频下载器}"
OS_MIN_VERSION="$(read_manifest_field os_min_version)"
CHANGELOG_RAW="$(read_manifest_field changelog)"

if [ -z "$APP_VERSION" ]; then
    echo "Failed to parse 'version' from fnos/manifest" >&2
    exit 1
fi

if [[ "${GITHUB_REF:-}" == refs/tags/v* ]]; then
    TAG_NAME="${GITHUB_REF#refs/tags/}"
else
    TAG_NAME="v${APP_VERSION}"
fi

RELEASE_TITLE="${DISPLAY_NAME} ${TAG_NAME}"

(
    cd "$ARTIFACTS_DIR"
    sha256sum -- *.fpk > SHA256SUMS.txt
)

NOTES_FILE="$(mktemp)"
cleanup() {
    rm -f "$NOTES_FILE"
}
trap cleanup EXIT

{
    echo "## 📝 更新说明"
    echo ""
    if [ -n "$CHANGELOG_RAW" ]; then
        printf '%s\n' "$CHANGELOG_RAW" | sed -E 's/<br[[:space:]]*\/?>/\n/gi'
    else
        git log -n 5 --pretty=format:'- %s (%h)'
        echo ""
    fi
    echo ""
    echo "## 📦 飞牛 fnOS 安装包"
    echo ""
    if [ -n "$OS_MIN_VERSION" ]; then
        echo "- **最低系统版本要求**：\`fnOS >= ${OS_MIN_VERSION}\`"
    fi
    echo "- **x86_64 架构**（Intel / AMD NAS）：下载 \`${APP_NAME}-v${APP_VERSION}-x86_64.fpk\`"
    echo "- **ARM64 架构**（ARMv8 / RK3588 等 NAS）：下载 \`${APP_NAME}-v${APP_VERSION}-arm64.fpk\`"
    echo "- **安装方式**：在飞牛桌面打开「应用中心 → 左下角手动安装 → 上传对应架构的 \`.fpk\` 文件」"
    echo ""
    echo "## 🔒 SHA256 校验"
    echo ""
    echo '```text'
    cat "$ARTIFACTS_DIR/SHA256SUMS.txt"
    echo '```'
} > "$NOTES_FILE"

echo "Syncing tag ${TAG_NAME} -> ${TARGET_SHA} on ${REPO}..."
if gh api "repos/${REPO}/git/ref/tags/${TAG_NAME}" >/dev/null 2>&1; then
    gh api -X PATCH "repos/${REPO}/git/refs/tags/${TAG_NAME}" \
        -f sha="$TARGET_SHA" \
        -F force=true >/dev/null
else
    gh api -X POST "repos/${REPO}/git/refs" \
        -f ref="refs/tags/${TAG_NAME}" \
        -f sha="$TARGET_SHA" >/dev/null
fi

if gh release view "$TAG_NAME" --repo "$REPO" >/dev/null 2>&1; then
    echo "Release ${TAG_NAME} already exists, updating release metadata and assets..."
    gh release edit "$TAG_NAME" \
        --repo "$REPO" \
        --target "$TARGET_SHA" \
        --title "$RELEASE_TITLE" \
        --notes-file "$NOTES_FILE" \
        --draft=false \
        --latest
    gh release upload "$TAG_NAME" \
        "${FPK_FILES[@]}" \
        "$ARTIFACTS_DIR/SHA256SUMS.txt" \
        --repo "$REPO" \
        --clobber
else
    echo "Creating new GitHub Release ${TAG_NAME}..."
    gh release create "$TAG_NAME" \
        "${FPK_FILES[@]}" \
        "$ARTIFACTS_DIR/SHA256SUMS.txt" \
        --repo "$REPO" \
        --target "$TARGET_SHA" \
        --title "$RELEASE_TITLE" \
        --notes-file "$NOTES_FILE" \
        --latest
fi

echo "Published GitHub Release ${TAG_NAME} successfully."
