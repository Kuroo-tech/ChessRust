#!/usr/bin/env bash
set -euo pipefail
binary=$(realpath "$1")
export TASK15_LIMITED_FILESYSTEM
TASK15_LIMITED_FILESYSTEM=$(mktemp -d)
trap 'rmdir "$TASK15_LIMITED_FILESYSTEM"' EXIT
unshare --user --map-root-user --mount --propagation private bash -c '
    set -euo pipefail
    mount -t tmpfs -o size=6M tmpfs "$TASK15_LIMITED_FILESYSTEM"
    "$1" --exact native::tests::disk_full_preserves_generation_and_retry --ignored --nocapture
' shell "$binary"
