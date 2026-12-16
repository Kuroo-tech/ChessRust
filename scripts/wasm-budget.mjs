// Development tooling. Keep the accepted measurements immutable and outside the shipped app.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';

const read = path => readFileSync(new URL(path, import.meta.url), 'utf8').replaceAll('\r\n', '\n');
export const policy = JSON.parse(read('../CONTRACTS/wasm-budgets.json'));
const { limits, warningPercent, criticalPercent } = policy;
assert.deepEqual(Object.keys(limits).sort(), ['account', 'connected', 'multiplayer', 'offline', 'ui', 'worker']);
assert(Object.values(limits).every(n => Number.isSafeInteger(n) && n > 0));
assert(0 < warningPercent && warningPercent < criticalPercent && criticalPercent < 100);
const baselineText = read('../evidence/product-transformation/pt07/bundles.json');
assert.equal(createHash('sha256').update(baselineText).digest('hex'), policy.baselineSha256);
const baseline = JSON.parse(baselineText);

const encodings = ['raw', 'gzip', 'brotli'];
const sizes = fn => Object.fromEntries(encodings.map(key => [key, fn(key)]));
export const sum = files => sizes(key => files.reduce((n, file) => n + file[key], 0));

export function classify(bytes, limit) {
  if (bytes > limit) return 'Exceeded';
  if (bytes * 100 >= criticalPercent * limit) return 'Critical';
  if (bytes * 100 >= warningPercent * limit) return 'Warning';
  return 'Healthy';
}

function components(files, profile) {
  assert(['offline', 'connected'].includes(profile), 'Unknown package profile');
  const result = {};
  for (const file of files.filter(f => /\.wasm$/i.test(f.name))) {
    const key = [
      ['ui', /^chess-ui[-_][\w-]+\.wasm$/],
      ['worker', /^(?:compat|task1)-worker[-_][\w-]+\.wasm$/],
      ['account', /^account-[\w-]+\.wasm$/],
      ['multiplayer', /^multiplayer-[\w-]+\.wasm$/],
    ].find(([, pattern]) => pattern.test(file.name))?.[0];
    assert(key && !result[key], 'Unrecognized or duplicate WASM component: ' + file.name);
    assert(encodings.every(k => Number.isSafeInteger(file[k]) && file[k] > 0), 'Invalid size');
    result[key] = sizes(k => file[k]);
  }
  assert(result.ui && result.worker, 'Missing UI or worker');
  if (profile === 'offline') {
    assert(!result.account && !result.multiplayer, 'Online module in offline package');
  } else {
    assert(result.account, 'Missing account module');
    result.connected = sum(Object.values(result));
  }
  result.offline = sum([result.ui, result.worker]);
  return result;
}

const reference = components(baseline.account_enabled.files, 'connected');
assert.deepEqual(reference.offline, baseline.offline.wasm);
assert.deepEqual(reference.connected, baseline.account_enabled.wasm);

export function evaluate(files, profile) {
  const actual = components(files, profile);
  const rows = {};
  for (const [key, limit] of Object.entries(limits)) {
    if (!actual[key]) continue;
    const { brotli } = actual[key];
    rows[key] = {
      ...actual[key], limit, headroom: limit - brotli,
      utilizationPercent: Number((100 * brotli / limit).toFixed(5)),
      status: classify(brotli, limit),
      delta: sizes(k => actual[key][k] - (reference[key]?.[k] ?? 0)),
    };
  }
  const passed = Object.values(rows).every(row => row.status !== 'Exceeded');
  const utilization = Object.entries(rows).map(([name, row]) =>
    name + ' ' + row.status + ' (' + row.utilizationPercent + '%)').join(', ');
  return { profile, baseline: policy.baselineCommit, passed, rows, utilization };
}

export function summary(report) {
  return [
    '### WASM budgets · ' + report.profile + ' · bytes vs ' + report.baseline.slice(0, 7),
    '',
    '| Component or total | Raw | gzip | Brotli | Maximum | Used | Headroom | Δ Brotli | Status |',
    '|---|---:|---:|---:|---:|---:|---:|---:|---|',
    ...Object.entries(report.rows).map(([name, row]) =>
      '| ' + [name, row.raw, row.gzip, row.brotli, row.limit, row.utilizationPercent + '%',
        row.headroom, row.delta.brotli, row.status].join(' | ') + ' |'),
    '', '',
  ].join('\n');
}
