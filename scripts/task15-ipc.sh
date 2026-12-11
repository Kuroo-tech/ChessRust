#!/usr/bin/env bash
set -euo pipefail
root=$(pwd)
work=$(mktemp -d "$root/target/task15/ipc.XXXXXX")
assets="$work/assets"
mkdir -p "$assets"
cat > "$assets/index.html" <<'HTML'
<!doctype html><meta charset="utf-8"><title>Local repository acceptance</title>
<body><pre id="status">Fixture is loading</pre><script src="./ipc.js" defer></script></body>
HTML
cat > "$assets/ipc.js" <<'JS'
(async () => {
    const status = document.getElementById('status');
    status.textContent = 'Fixture started';
    const request = async body => JSON.parse(await window.__TAURI_INTERNALS__.invoke('local_repository', {payload: JSON.stringify(body)}));
    const profile = (revision, display_name) => ({
        type: 'profile', revision, id: 'me', record_version: 1, data: {id: 'me', display_name, practice: null}
    });
    const rejected = async (body, expected) => {
        try {
            await request(body);
            throw new Error('Accepted invalid request: ' + body.action);
        } catch (error) {
            if (error !== expected) throw error;
        }
    };
    const capability = await request({action: 'capability'});
    if (capability.result !== 'capability' || capability.data !== 'durable') throw Error('redb unavailable');
    status.textContent = 'Capability confirmed';
    await rejected({action: 'capability', path: '../escape'}, 'invalid');
    await rejected({action: 'read', key: {kind: 'profile', id: '../escape'}}, 'invalid');
    await rejected({action: 'library', after: null, limit: 1000}, 'capacity');
    await rejected({action: 'persist', expected_revision: null, record: profile(0, 'a'.repeat(2200000))}, 'capacity');
    const result = await request({action: 'persist', expected_revision: null, record: profile(0, 'start')});
    if (result.result !== 'committed') throw Error('No commit acknowledgement');
    await rejected({action: 'persist', expected_revision: null, record: profile(1, 'stale')}, 'conflict');
    await request({action: 'persist', expected_revision: 0, record: profile(1, 'ipc passed')});
    status.textContent = 'IPC fixture passed';
})().catch(error => { document.getElementById('status').textContent = String(error); });
JS
export TAURI_CONFIG
TAURI_CONFIG="{\"build\":{\"frontendDist\":\"$assets\"}}"
cargo build --manifest-path src-tauri/Cargo.toml --locked
unset TAURI_CONFIG
export XDG_DATA_HOME="$work/data"
export XDG_CONFIG_HOME="$work/config"
export XDG_CACHE_HOME="$work/cache"
mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
cat > "$work/run.sh" <<'SH'
set -euo pipefail
src-tauri/target/debug/chessrust-native &
app=$!
trap 'kill "$app" 2>/dev/null || true; wait "$app" 2>/dev/null || true' EXIT
for tick in $(seq 1 38); do
    if [[ -f "$XDG_DATA_HOME/dev.chessrust.feasibility/repository/chess_rust.redb" ]]; then
        break
    fi
    kill -0 "$app"
    sleep 1
done
sleep 8
/usr/bin/python3 -c 'import os, sys; from PIL import ImageGrab; ImageGrab.grab(xdisplay=os.environ["DISPLAY"]).save(sys.argv[1])' "$1"
SH
timeout -k 3s 52s dbus-run-session -- xvfb-run -a env -u WAYLAND_DISPLAY GDK_BACKEND=x11 \
    WEBKIT_DISABLE_DMABUF_RENDERER=1 GTK_USE_PORTAL=0 GIO_USE_VFS=local NO_AT_BRIDGE=1 \
    bash "$work/run.sh" "$work/screen.png"
unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME
cargo run -p chess-store --features native --example task15_repository --locked -- --ipc-check \
    "$work/data/dev.chessrust.feasibility/repository/chess_rust.redb"
