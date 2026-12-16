import assert from 'node:assert/strict';
import test from 'node:test';
import { spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { classify, evaluate, policy, summary } from './wasm-budget.mjs';

function file(name, brotli) {
  return { name, raw: brotli * 2, gzip: brotli + 1, brotli };
}
const base = [file('chess-ui-abc_bg.wasm', 100), file('compat-worker_bg.wasm', 80)];
const account = file('account-abc_bg.wasm', 60);
const future = file('multiplayer-abc_bg.wasm', 40);

test('every threshold is inclusive at its lower bound and the maximum is inclusive', () => {
  for (const limit of Object.values(policy.limits)) {
    const warning = Math.ceil(limit * 80 / 100);
    const critical = Math.ceil(limit * 95 / 100);
    for (const [size, status] of [
      [warning - 1, 'Healthy'], [warning, 'Warning'], [critical - 1, 'Warning'],
      [critical, 'Critical'], [limit, 'Critical'], [limit + 1, 'Exceeded'],
    ]) {
      assert.equal(classify(size, limit), status);
    }
  }
});

test('connected measurement counts each shipped module once and checks its offline subset', () => {
  const result = evaluate([...base, account, future, file('icons.png', 10000000)], 'connected');
  assert.equal(result.passed, true);
  assert.equal(result.rows.offline.brotli, 180);
  assert.equal(result.rows.connected.brotli, 280);
  assert.equal(result.rows.connected.raw, 560);
  assert.equal(result.rows.multiplayer.delta.brotli, 40);
  assert.equal(result.rows.connected.gzip, 284);
  assert.equal(result.rows.connected.headroom, policy.limits.connected - 280);
  assert.equal(evaluate([...base, account], 'connected').rows.multiplayer, undefined);
  assert.equal(evaluate(base, 'offline').rows.connected, undefined);
});

test('reject unexpected, missing, duplicated, invalid or misclassified modules', () => {
  for (const files of [[base[0]], [...base, future], [...base, account], [...base, base[0]],
    [...base, file('extra.wasm', 1)], [file('chess-ui-abc_bg.wasm', -1), base[1]]]) {
    assert.throws(() => evaluate(files, 'offline'));
  }
  assert.throws(() => evaluate(base, 'connected'));
  assert.throws(() => evaluate(base, 'unknown'));
});

test('show warning and critical while passing, then report a failed gate with signed headroom', () => {
  const ui = file(base[0].name, policy.limits.ui);
  const worker = file(base[1].name, Math.ceil(policy.limits.worker * 0.8));
  const report = evaluate([ui, worker], 'offline');
  assert.equal(report.passed, true);
  assert.match(summary(report), /Warning/);
  assert.match(summary(report), /Critical/);
  for (const [key, module] of Object.entries({ ui, worker, account, multiplayer: future })) {
    const files = [ui, worker, account, future].map(item =>
      item === module ? file(item.name, policy.limits[key] + 1) : item);
    const result = evaluate(files, 'connected');
    assert.equal(result.rows[key].headroom, -1);
    assert.equal(result.passed, false);
    assert.match(summary(result), /Exceeded/);
  }
  const large = evaluate([file(ui.name, policy.limits.connected), worker, account], 'connected');
  assert.equal(large.rows.offline.status, 'Exceeded');
  assert.equal(large.rows.connected.status, 'Exceeded');
});

test('the CLI fails over budget, retains the report and rejects a mismatched profile', t => {
  const dir = mkdtempSync(join(tmpdir(), 'chessrust-budget-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const script = fileURLToPath(new URL('./task1-bundles.mjs', import.meta.url));
  const output = join(dir, 'report.md');
  // A valid test module importing ./a.js, with an incompressible custom section.
  // This fixture exists only in the temporary test directory.
  const wasm = Buffer.from('0061736d01000000010401600000020c01062e2f612e6a7301660000', 'hex');
  const n = policy.limits.ui + 1;
  const size = [];
  for (let bytes = n; bytes > 0; bytes >>>= 7) {
    size.push((bytes & 127) | (bytes > 127 ? 128 : 0));
  }
  const large = Buffer.concat([wasm, Buffer.from([0, ...size, 0]), randomBytes(n - 1)]);
  for (const name of ['index.html', 'compat-worker_loader.js', 'compat-worker.js', 'chess-ui-abc.js']) {
    writeFileSync(join(dir, name), '');
  }
  writeFileSync(join(dir, 'compat-worker_bg.wasm'), wasm);
  writeFileSync(join(dir, 'chess-ui-abc_bg.wasm'), large);
  const run = profile => spawnSync(process.execPath, [script, '--profile=' + profile, dir], {
    encoding: 'utf8', env: { ...process.env, GITHUB_STEP_SUMMARY: output },
  });
  const wrong = run('connected');
  assert.notEqual(wrong.status, 0);
  assert.match(wrong.stderr, /Unexpected package profile/);
  const result = run('offline');
  assert.equal(result.status, 1, result.stderr);
  assert.equal(JSON.parse(result.stdout).full.budget.rows.ui.status, 'Exceeded');
  assert.match(readFileSync(output, 'utf8'), /Exceeded/);
});
