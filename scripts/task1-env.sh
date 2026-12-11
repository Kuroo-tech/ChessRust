#!/usr/bin/env bash
set -euo pipefail
uname -smr
rustc --version --verbose
cargo --version
rustup target list --installed
trunk --version
python3 --version
node --version
chromium --version
python3 -c 'import importlib.metadata as m; print({p: m.version(p) for p in ["jsonschema", "playwright", "websockets"]})'
lscpu | awk '/Model name:|^CPU\(s\):/'
for package in gtk+-3.0 webkit2gtk-4.1 libsoup-3.0; do
  if pkg-config --modversion "$package"; then
    printf '%s found\n' "$package"
  else
    printf '%s unavailable\n' "$package"
  fi
done
for component in adb sdkmanager avdmanager emulator; do
  command -v "$component" || printf '%s unavailable\n' "$component"
done
for binding in ANDROID_HOME ANDROID_SDK_ROOT ANDROID_NDK_HOME; do
  if [[ -v "$binding" ]]; then printf '%s set\n' "$binding"; else printf '%s unset\n' "$binding"; fi
done
[[ -e /dev/kvm ]] && printf 'KVM present\n' || printf 'KVM unavailable\n'
git status --short --branch
test -z "$(git ls-files -- '*.zip')"
test -z "$(find . -path './.git' -prune -o -path './target' -prune -o -iname '*.zip' -print -quit)"
