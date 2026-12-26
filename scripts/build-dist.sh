#!/usr/bin/env bash
set -euo pipefail

# Build Lyria and its sandbox helper, then copy only the executables into ./dist/.
# Usage:
#   ./scripts/build-dist.sh [--release] [--clean]
#
# Environment:
#   CARGO_TARGET_DIR   Override cargo target directory (defaults to ./target)

RELEASE=0
CLEAN=0

for arg in "$@"; do
    case "$arg" in
        --release) RELEASE=1 ;;
        --clean)   CLEAN=1 ;;
        -h|--help)
            sed -n '3,10p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "Unknown argument: $arg" >&2
            exit 1
            ;;
    esac
done

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/target}"
DIST_DIR="$REPO_ROOT/dist"

if [[ "$RELEASE" -eq 1 ]]; then
    PROFILE="release"
    CARGO_FLAGS=(--release)
else
    PROFILE="debug"
    CARGO_FLAGS=()
fi

cd "$REPO_ROOT"
cargo build "${CARGO_FLAGS[@]}" --bin lyria --bin lyria-sandbox-helper

mkdir -p "$DIST_DIR"
cp -f "$TARGET_DIR/$PROFILE/lyria" "$DIST_DIR/lyria"
cp -f "$TARGET_DIR/$PROFILE/lyria-sandbox-helper" "$DIST_DIR/lyria-sandbox-helper"

echo "Copied executables to $DIST_DIR:"
ls -lh "$DIST_DIR/lyria" "$DIST_DIR/lyria-sandbox-helper"

if [[ "$CLEAN" -eq 1 ]]; then
    echo "Cleaning $TARGET_DIR..."
    cargo clean
fi
