# UX-10 · Local regression matrix

**Partial qualification.** [Commands, status and SHA-256](result.json) · [full comparison](ux10bytes.log) · [raw timing data](ux10pwa.log) · [source identity](source.json). The production inputs match UX-09. The new qualification script verifies bundle bytes, hashes, sample sizes and the existing Task 27 desktop budgets. The local supporting Python environment used websockets 16.0 for server probes. No changes to Rust dependencies or CI requirements.

## A · Web pass, Android NOT RUN

| Set | Raw B | Gzip B | Brotli B |
| --- | ---: | ---: | ---: |
| UI WASM | 4371133 | 1228233 | 851739 |
| Total WASM | 10846809 | 1853758 | 1122543 |
| Install | 10989206 | 1899198 | 1164073 |

On this host the UI grew by 16170 B Brotli from 835569 B. It retains 18661 B under the 850 KiB gate. Total WASM remains below 2 MiB. Desktop offline / paint / cancel p95 over 30 samples per metric went from 180.875 / 34.59 / 106.785 to 211.005 / 34.115 / 91.61 ms. No frame over 25 ms in 60 PWA intervals. A separate registered standalone launch without the HTTPS listener took 293.56 ms. See motion10 for production keyboard double-frame p95 29.8 ms, renderer task CPU p95 6.07 ms and JS heap sample p95 29151948 B. The Task 16 transition example reuses the UX-04 binding with unchanged example and board inputs. The production build and stylesheet are current. No device-wide memory or Android timing inference.

## B · Chromium pass within tested scope, full matrix incomplete

layout10, ux10view, journey10, pref10, promotion10, board10 and availability10 cover 320 / 360 / 390 / 768 / 1024 / 1440 CSS px plus short landscape, system/light/dark, reduced motion, touch, mouse, pen events, keyboard and browser zoom. Accessible name snapshots and focus checks include both language variants of the new availability message. Action text on the light primary button measured 6.39:1. The field border was 4.97:1. See pref10 for semantic pairs. This is not WCAG certification. No human screen reader study, physical pen, native accessibility or exhaustive language coverage. [Zoom](layout/zoom-200.png) · [landscape](layout/landscape-dark.png) · [game](layout/390-dark.png) · [Library](recovery/library-320.png) · [Trainer](recovery/grade.png) · [Study](qualify/path-320.png) · [Review](review/review-1440.png).

## C · Installed PWA and local infrastructure

arena10 and profile10 check both variants, actual timed play, history and clocks. review10, cycles10, faults10, study10 and qualify10 cover offline worker, interrupted jobs, navigation, branch import/export, grade correction and database rollback. The service worker suites exercise a populated database, two tabs, digest failure, isolation variants, update activation and rollback. budget10 checks all 14 distributed files plus the security workflow’s secret-pattern and unsafe-code checks. Asset proof and purity use icons10, export10, graph10 and ux10purity. No addition to private exports, network allowlists or licensing surface.

PostgreSQL 16.16 ran in disposable clusters. Task 22 first timed out twice at different loopback WSS handshakes while browser suites ran (pg22check and pg22again, exit 1). The same command passed after those suites finished (pg22idle, exit 0), including auth, access controls, rate limits, Chromium cookies, CSRF rejection, dump/restore and migration rollback. Concurrent reliability remains uncertain. No timeouts or assertions were relaxed. Task 23 passed (pg23again) with lock contention, Standard and Chess960, signed events, an isolated AI fixture, clock expiry, rollback and restart. The fixture provides no bot qualification or staging evidence.

## D · Release decision

Local tests only. The five remote workflows, full advisory scan, authorized staging and cross-network proof remain outstanding. Windows Tauri compilation is not native qualification. No Android device, interactive Linux package run, authorized Windows disconnected boot, disposable VHDX test or signing here. See [external gates](../repository_stabilization/blockers.md). Task 24-C and Task 29 remain blocking. Keep all disabled features off. Roll back the source stack as a unit and refresh the compatible cache. Retain games, studies, preferences and event logs. No release, upload, signing, tag or automatic progression to canonical tasks.
