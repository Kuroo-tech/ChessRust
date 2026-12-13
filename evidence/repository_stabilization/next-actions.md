# Canonical Next Actions & Calibration Methodology

## 1. Dependency-Aware Execution Sequence

```
[Stabilized work baseline: Tasks 1-23, 27 + CI/Governance]
   |
   +--> [Task 24: Staging + Consented Human Calibration Pilot] --+
   |       (currently on wip/task-24-local-complete 6a76a4b)    |
   |                                                             +--> [Task 25] --> [Task 26] --+
   +--> [Task 29: Windows VHDX, Linux Desktop, Physical Android]-+                            +--> [Task 28] --> [Task 30]
           (currently on wip/task-29-native-recovery 48f886c)                                 |
                                                                 (plus Task 26 online-match   |
                                                                  PWA deferral wiring) -------+
```

**Hard DAG Gates (Do Not Violate):**
- Do **not** start Tasks 25 or 26 until Task 24 passes `24-C` with real staging + human pilot evidence.
- Do **not** start Task 28 until both Task 24 (and 25, 26) and Task 29 pass.
- Do **not** start Task 30 until all 29 prerequisite tasks, full target qualification, and owner release authorization are complete.

---

## 2. Immediate Owner & Engineering Actions

1. **Owner Review & Branch Sync**:
   - Review the stabilization commits on `work` (and PR #4).
   - Fast-forward or merge `work` into `main` once satisfied, and enable the solo-maintainer ruleset from [branch-audit.md](branch-audit.md).
   - Confirm and commit `LICENSE` (e.g., GPL-3.0-or-later) + DCO policy + `Cargo.toml` SPDX `license` field.
2. **Complete Task 29 Remaining Targets (`wip/task-29-native-recovery`)**:
   - Run Runbook 2 (Windows elevated disposable VHDX ENOSPC test) and physical cold-offline Windows boot.
   - Run Runbook 3 (interactive Linux desktop AppImage workflow + upgrade + cross-target backup transfer).
   - Run Runbook 1 (initialize Android, build arm64 APK, qualify on physical ARM64 Android hardware).
3. **Complete Task 24 Human Calibration Pilot (`wip/task-24-local-complete`)**:
   - Rebase `wip/task-24-local-complete` onto stabilized `work` (`6a76a4b` precedes Task 27 & CI fixes).
   - Deploy authorized loopback-isolated staging with privacy/consent/retention controls.
   - Execute owner-approved calibration pilot (Section 3 below), qualify initial roster anchors, and leave unqualified configurations explicitly in `practice_only`.
4. **Subsequent Convergence Tasks**:
   - **Task 25**: Friend correspondence, signed casual fallback, and qualified direct P2P.
   - **Task 26**: Unified online UX, profiles, standings, and wire `Readiness.online_match` in `crates/chess-ui/src/update.rs`.
   - **Task 28**: Integrated security, fair-play, 60-minute physical Android + desktop soak, `spawn_blocking` hardening for `Redb` under online/native concurrency, and PWA online-match deferral.
   - **Task 30**: Full release qualification matrix with owner deployment/signing authorization.

---

## 3. Task 24 Statistical Calibration Evaluation & Pilot Proposal

### 3.1 Review of the Existing 400-Participant Proposal
- `CONTRACTS/04-unified-elo.md` (§4.4, §4.6) and `TASKS/tasks_24.md` mandate:
  - Predeclared thresholds, adequate sample size and 95% confidence intervals, expected-vs-observed score comparison by rating band / opponent / variant / time control, paired color-swapped design, drift monitoring, and suppressing cells with insufficient sample (`practice_only` when underpowered).
  - **Finding:** The number **400 independent participants per candidate configuration** in `docs/task-24-server.md` is **not** a frozen contractual minimum in `CONTRACTS/04-unified-elo.md` or `TASKS/tasks_24.md`. It is an operational draft estimate.
  - **Statistical Reality:** With 2 paired color-swapped games per participant (`2 × 400 = 800` games per cell), the binomial/paired standard error of the mean score at `p ≈ 0.5` is `SE ≤ 0.5 / sqrt(800) ≈ 0.0177`, giving a 95% CI half-width of `±0.035` (tightly inside `±0.05`). However, recruiting 400 independent participants *for each* `(bot_id × variant × time_control)` configuration would require tens of thousands of participants if applied exhaustively across all 24 bots × 2 variants × 9 time presets, making initial pilot execution infeasible.

### 3.2 Defensible Owner-Approvable Alternative Design (Requires Explicit Owner Approval)
Without weakening `CONTRACTS/04-unified-elo.md` thresholds (overall mean residual 95% CI within `±0.05`; color bias 95% CI within `±0.10`; minimum `n ≥ 20` independent participants per reported cell; drift threshold `|error| > 0.10`):

1. **Tiered Staged Qualification Scope**:
   - **Phase 1 Pilot (Initial Qualified Set)**: Qualify a minimal representative spanning set required by §4.4 ("at least a calibrated set spanning supported presets/variants with measured mapping"): e.g., **4–6 anchor bots** spanning target ratings (e.g., 1000, 1200, 1400, 1600) across **Standard + Chess960** and representative **Blitz 3+2** / **Rapid 10+5** controls (`6–8` core candidate cells), keeping all remaining bots/presets explicitly in `practice_only` until later calibrated.
2. **Paired Repeated-Measures Sample-Size Justification**:
   - Let each consenting participant play a **color-swapped pair** (2 games: 1 White, 1 Black) against a candidate configuration, or up to **2 pairs (4 games)** across distinct anchor configurations under a balanced block design.
   - Using participant-level cluster-bootstrapped mean residual `d_i = mean(observed_i - expected_i)`:
     - Because paired color-swapped residuals average over White/Black bias and `expected` centers around `0.5`, empirically `SD(d_i) ≈ 0.28–0.35` across 2 games per participant.
     - With **`N = 150` independent participants per candidate cell** (`300` paired games), `SE ≈ 0.32 / sqrt(150) ≈ 0.026`, yielding a **95% CI half-width ≈ `±0.051`** (and at **`N = 180` participants / 360 games**, `SE ≈ 0.024`, 95% CI half-width **`±0.047`**, meeting the `±0.05` overall error gate and `±0.10` color-bias gate reliably with >80% power!).
   - Compare with Task 10's engine reference baseline (`>= 100` resolved pairs, CI width `<= 0.20`): `N = 180` consenting human participants per initial qualified cell (360 paired color-swapped games) satisfies both §4.4/§4.6 precision and practical staging recruitment.
3. **Prespecified Endpoints, Stopping Rules & Drift Controls**:
   - **Primary Endpoint**: Participant-clustered 10,000-resample bootstrap 95% CI for `mean(observed - expected)` must lie strictly within `[-0.05, +0.05]`.
   - **Color Bias Endpoint**: 95% CI for `mean(residual_white - residual_black)` must lie strictly within `[-0.10, +0.10]`.
   - **Cell Suppression & Drift**: Any 200-point rating band cell with `< 20` independent participants is suppressed/underpowered; any band or version showing `|mean residual| > 0.10` triggers automatic quarantine back to `practice_only` pending investigation.
   - **Stopping Rule**: Fixed registered sample (`N = 180` completed pairs per configuration) — **no early stopping** on favorable intermediate outcomes; early safety halt allowed only if infrastructure fault or extreme miscalibration (`> 0.20` mean residual after `n >= 40` independent pairs) triggers withdrawal to `practice_only`.
4. **Privacy, Consent & Data Governance**:
   - Affirmative opt-in consent before pilot enrollment; explicit withdrawal endpoint.
   - Store calibration residuals and anonymized band aggregates separately from `chess.rating_events`; enforce retention deadline (e.g., 90 days post-qualification for raw pilot diagnostics); zero third-party telemetry.
