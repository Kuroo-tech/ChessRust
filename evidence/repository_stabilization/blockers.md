# Remaining Blockers & Owner Runbooks

## Summary of Active Blockers

| ID | Scope | Blocker | Responsible Party | Required to Unblock |
| --- | --- | --- | --- | --- |
| B-01 | Task 29 (`29-D`, `29-A`, `29-B`, `29-C`) | No physical Android arm64 device, Android SDK/NDK/JDK/Gradle/ADB, or `src-tauri/gen/android` project | Owner + Mobile/Build Environment | Initialize Tauri Android, build arm64 APK, and execute physical-device qualification matrix |
| B-02 | Task 29 (`29-A`, `29-B`, `29-C`) | No interactive Linux WebKitGTK desktop host (CI `xvfb-run` is headless only) | Owner / Linux Desktop Host | Run AppImage install, upgrade, file picker, offline cold boot, and both variants interactively on Ubuntu/Fedora desktop |
| B-03 | Task 29 (`29-A`) | Windows host lacks elevated administrator privileges for safe disposable VHDX disk-full testing | Owner (elevated Windows shell) | Create disposable 8 MiB VHDX, run `disk_full_preserves_generation_and_retry`, detach/delete VHDX |
| B-04 | Task 29 (`29-A`) | Windows cold-boot offline test without network interface & installer signing | Owner | Test installed app with host network physically/virtually disconnected; provide authorized Windows/Android signing credentials for release builds only |
| B-05 | Task 24 (`24-C`) | Zero qualified ranked bot anchors and zero consented human pilot observations (no authorized staging) | Owner + Calibration Pilot | Deploy authorized staging, obtain privacy/consent approval, run pre-registered human pilot, qualify roster anchors |
| B-06 | Governance / Release | No committed `LICENSE` file or confirmed GPL-3.0-or-later + DCO policy | Repository Owner | Confirm SPDX license choice (e.g. GPL-3.0-or-later), commit `LICENSE` and `Cargo.toml` license field, confirm DCO policy |
| B-07 | Git Governance | `main` branch ruleset and `work -> main` sync require owner review/authorization | Repository Owner | Review stabilization PR, sync `main` with `work`, apply solo-maintainer ruleset from `branch-audit.md` |

---

## Runbook 1: Physical Android arm64 Qualification (Task 29)

### Prerequisites on Workstation
1. Install JDK 17+, Android Studio / Command-line Tools (`platform-tools`, `platforms;android-35`, `build-tools;35.0.0`, `ndk;27.*`), and set `JAVA_HOME`, `ANDROID_HOME`, `NDK_HOME`.
2. Add Rust Android targets:
   ```powershell
   rustup target add aarch64-linux-android armv7-linux-androideabi
   ```
3. Check out `wip/task-29-native-recovery` (or restore `task29-worktree-tracked.patch`) and initialize Tauri Android:
   ```powershell
   npx @tauri-apps/cli@2.13.1 android init --ci
   npx @tauri-apps/cli@2.13.1 android build --apk --target aarch64 -- --locked
   ```
   (Use debug/development signing explicitly labeled development-only unless an authorized keystore is configured.)

### Exact Verification Sequence on Physical ARM64 Device
1. Verify ABI and device connection:
   ```sh
   adb devices -l
   adb shell getprop ro.product.cpu.abi        # expect arm64-v8a
   adb shell getprop ro.build.version.release
   ```
2. Record APK SHA-256 and install cleanly:
   ```sh
   sha256sum src-tauri/gen/android/app/build/outputs/apk/universal/release/*.apk
   adb install -r path/to/chessrust-dev-arm64.apk
   ```
3. **Offline Cold Startup & Egress Isolation**:
   - Enable Airplane Mode (Wi-Fi + cellular OFF).
   - Cold-launch app; measure cold startup to interactive worker (`<= 2.5 s` target on mid-range reference device).
   - Monitor logcat (`adb logcat -d | grep -i chessrust`) for panics, IPC errors, or unexpected network attempts.
4. **Core Gameplay & Mobile UX**:
   - Play Standard AI practice and Chess960 hotseat (touch tap + drag, promotion picker, premove).
   - Check safe-area insets (notch/navigation bar), portrait/landscape rotation, hardware Back button handling.
   - Exercise Review, FSRS Trainer grade correction, Study creation/branching, and Library PGN import.
5. **App-Private `redb` Persistence, Lifecycle & Kill Recovery**:
   - Verify `run-as dev.chessrust.offline ls -la files/repository/chess_rust.redb` (requires debuggable dev build or check app retention via portable export).
   - Background app, return to foreground, verify active game/clock state preserved.
   - Force-stop (`adb shell am force-stop dev.chessrust.offline`) immediately after saving a game/study; relaunch offline and verify record intact.
6. **Upgrade & Portable Backup Round-Trip**:
   - Export `ExportBundle` JSON via Android file picker/SAF; transfer to desktop/browser and import cleanly.
   - Install higher dev `versionCode` via `adb install -r`; verify existing `redb` records survive upgrade.
7. **Memory & Thermal Observation (60-minute workload for Task 28/30, representative soak for Task 29)**:
   - Sample `adb shell dumpsys meminfo dev.chessrust.offline` and `adb shell dumpsys thermalservice` / `/sys/class/thermal/` during sustained play + Review cancellation cycles.

---

## Runbook 2: Safe Windows Disposable-VHDX Disk-Full Test (Task 29)

Never fill the host system drive (`C:\`). Run from an **elevated** PowerShell window inside the Task 29 workspace:

```powershell
# 1. Build the native test binary
$json = cargo test -p chess-store --features native --locked --no-run --message-format=json
$bin = ($json | Where-Object { $_ -match '^\{' } | ForEach-Object { $_ | ConvertFrom-Json } |
    Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'chess_store' -and $_.executable }).executable | Select-Object -Last 1

# 2. Create and mount an isolated 8 MiB VHDX in $env:TEMP
$vhdx = Join-Path $env:TEMP "chessrust-enospc.vhdx"
$diskpart = @"
create vdisk file="$vhdx" maximum=8 type=fixed
attach vdisk
create partition primary
format fs=ntfs quick label=CR_ENOSPC
assign letter=R
"@
$diskpart | diskpart

# 3. Execute the isolated ENOSPC test against R:\
try {
    New-Item -ItemType Directory -Force -Path "R:\enospc" | Out-Null
    $env:TASK15_LIMITED_FILESYSTEM = "R:\enospc"
    & $bin --exact native::tests::disk_full_preserves_generation_and_retry --ignored --nocapture
} finally {
    Remove-Item Env:TASK15_LIMITED_FILESYSTEM -ErrorAction SilentlyContinue
    @"
select vdisk file="$vhdx"
detach vdisk
"@ | diskpart
    Remove-Item $vhdx -Force -ErrorAction SilentlyContinue
}
```

---

## Runbook 3: Interactive Linux Desktop Qualification (Task 29)

On a real Ubuntu/Fedora desktop (Wayland/X11 with WebKitGTK 4.1):
1. Check out `wip/task-29-native-recovery`, build the AppImage (`APPIMAGE_EXTRACT_AND_RUN=1 npx @tauri-apps/cli@2.13.1 build --ci --bundles appimage -- --locked`), and verify SHA-256.
2. Disconnect network (disable Wi-Fi/Ethernet), launch the `.AppImage`, and verify cold offline startup (`~/.local/share/dev.chessrust.offline/repository/chess_rust.redb` permissions `0700`).
3. Exercise Standard + Chess960, premove, Review, Trainer, Study, native file picker import/export, cross-target backup transfer from/to Chromium, kill-recovery, and upgrade to a higher dev version AppImage.
