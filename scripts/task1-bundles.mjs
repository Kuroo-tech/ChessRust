// Development-only analysis of the actual Trunk outputs.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { appendFileSync, readFileSync, readdirSync } from 'node:fs';
import { evaluate, sum, summary } from './wasm-budget.mjs';
import { join } from 'node:path';
import { brotliCompressSync, constants, gzipSync } from 'node:zlib';

function measure(directory, expected) {
  const files = readdirSync(directory).sort();
  assert(files.includes('index.html'));
  const packaged = files.includes('sw.js');
  const workerName = packaged || files.includes('compat-worker_loader.js') ? 'compat-worker' : 'task1-worker';
  const profile = packaged && files.includes('account.html') ? 'connected' : 'offline';
  if (expected) assert.equal(profile, expected, 'Unexpected package profile');
  if (packaged) {
    const release = JSON.parse(readFileSync(join(directory, 'sw.js'), 'utf8').split('\n')[0].slice(16,-1));
    assert.deepEqual(files, [...release.files.map(item => item.path.slice(1)), 'sw.js'].sort());
    for (const item of release.files) {
      const bytes = readFileSync(join(directory, item.path.slice(1)));
      assert.equal(createHash('sha256').update(bytes).digest('hex'), item.sha256);
      assert.equal(bytes.length, item.bytes);
    }
  } else {
    // A Trunk coordination file is never part of the distributable.
    if (files.includes('.trunk-lock')) {
      assert.equal(readFileSync(join(directory, '.trunk-lock')).length, 0);
      files.splice(files.indexOf('.trunk-lock'), 1);
    }
    assert(files.includes(workerName + '_loader.js'));
    const workerFiles = new Set([`${workerName}.js`, `${workerName}_loader.js`, `${workerName}_bg.wasm`]);
    assert(files.every(name => /^(index\.html|chess-ui[-_][\w-]+\.(js|wasm)|opponents-[a-f0-9]+\.css)$/.test(name)
      || workerFiles.has(name)), files.join(', '));
  }
  const measurements = files.map(name => {
    const bytes = readFileSync(join(directory, name));
    const result = {
      name,
      sha256: createHash('sha256').update(bytes).digest('hex'),
      raw: bytes.length,
      gzip: gzipSync(bytes, { level: 9 }).length,
      brotli: brotliCompressSync(bytes, { params: { [constants.BROTLI_PARAM_QUALITY]: 11 } }).length,
    };
    if (name.endsWith('.wasm')) {
      const module = new WebAssembly.Module(bytes);
      result.imports = [...new Set(WebAssembly.Module.imports(module).map(item => item.module))].sort();
      assert.equal(result.imports.length, 1);
      assert.match(result.imports[0], /^\.\/.*\.js$/);
    }
    return result;
  });
  const budget = evaluate(measurements, profile);
  const wasm = sum(measurements.filter(file => file.name.endsWith('.wasm')));
  if (process.env.GITHUB_STEP_SUMMARY) {
    appendFileSync(process.env.GITHUB_STEP_SUMMARY, summary(budget));
  }
  if (!budget.passed) process.exitCode = 1;
  return { files: measurements, wasm, install: sum(measurements), budget };
}

const args = process.argv.slice(2);
const expected = args[0]?.startsWith('--profile=') ? args.shift().slice('--profile='.length) : undefined;
assert(expected === undefined || ['offline', 'connected'].includes(expected));
assert(args.length <= 2);
const full = measure(args[0] ?? 'dist', expected);
const ablation = args[1] ? measure(args[1], full.budget.profile) : null;
if (ablation) {
  const uiHashes = bundle => bundle.files.filter(file => file.name.startsWith('chess-ui')).map(file => file.sha256);
  assert.deepEqual(uiHashes(full), uiHashes(ablation));
}
const pgnDelta = ablation ? Object.fromEntries(Object.entries(full.wasm).map(
  ([key, bytes]) => [key, bytes - ablation.wasm[key]])) : null;
console.log(JSON.stringify({ node: process.version, full, ablation, pgnDelta }, null, 2));
