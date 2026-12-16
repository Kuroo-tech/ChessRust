// Development-only analysis of the actual Trunk outputs.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { brotliCompressSync, constants, gzipSync } from 'node:zlib';

function measure(directory) {
  const files = readdirSync(directory).sort();
  assert(files.includes('index.html'));
  const packaged = files.includes('sw.js');
  const workerName = packaged || files.includes('compat-worker_loader.js') ? 'compat-worker' : 'task1-worker';
  if (packaged) {
    const release = JSON.parse(readFileSync(join(directory, 'sw.js'), 'utf8').split('\n')[0].slice(16,-1));
    assert.deepEqual(files, [...release.files.map(item => item.path.slice(1)), 'sw.js'].sort());
    for (const item of release.files) {
      const bytes = readFileSync(join(directory, item.path.slice(1)));
      assert.equal(createHash('sha256').update(bytes).digest('hex'), item.sha256);
      assert.equal(bytes.length, item.bytes);
    }
  } else {
    assert(files.includes(`${workerName}_loader.js`));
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
  const wasm = measurements.filter(file => file.name.endsWith('.wasm'));
  const connected = packaged && files.includes('account.html');
  assert.equal(wasm.length, connected ? 3 : 2);
  if (connected) {
    const account = wasm.find(file => file.name.startsWith('account-'));
    assert(account && account.brotli <= 448 * 1024);
  }
  const ui = wasm.find(file => file.name.startsWith('chess-ui'));
  const worker = wasm.find(file => file.name.startsWith(workerName));
  assert(ui && worker);
  assert(ui.brotli <= 850 * 1024 && worker.brotli <= 750 * 1024);
  const sum = files => Object.fromEntries(['raw', 'gzip', 'brotli'].map(
    type => [type, files.reduce((bytes, file) => bytes + file[type], 0)]));
  const totalWasm = sum(wasm);
  assert(totalWasm.brotli <= 2 * 1024 * 1024);
  return { files: measurements, wasm: totalWasm, install: sum(measurements) };
}

const full = measure(process.argv[2] ?? 'dist');
const ablation = process.argv[3] ? measure(process.argv[3]) : null;
if (ablation) {
  const uiHashes = bundle => bundle.files.filter(file => file.name.startsWith('chess-ui')).map(file => file.sha256);
  assert.deepEqual(uiHashes(full), uiHashes(ablation));
}
const pgnDelta = ablation ? Object.fromEntries(Object.entries(full.wasm).map(
  ([key, bytes]) => [key, bytes - ablation.wasm[key]])) : null;
console.log(JSON.stringify({ node: process.version, full, ablation, pgnDelta }, null, 2));
