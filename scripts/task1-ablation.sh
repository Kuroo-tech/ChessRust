#!/usr/bin/env bash
set -euo pipefail
index=$(mktemp --suffix=.html .task1-ablation.XXXXXXXX)
trap 'rm -f "$index"' EXIT
sed 's/web-worker,pgn-spike/web-worker/' index.html > "$index"
trunk build "$index" --release --locked --dist target/task1-ablation
