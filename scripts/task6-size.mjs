// Measure the actual development probes used for the scalar baseline.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { brotliCompressSync, constants, gzipSync } from 'node:zlib';

for (const path of process.argv.slice(2)) {
  const bytes = readFileSync(path);
  const record = {
    path,
    sha256: createHash('sha256').update(bytes).digest('hex'),
    raw: bytes.length,
    gzip: gzipSync(bytes, { level: 9 }).length,
    brotli: brotliCompressSync(bytes, {
      params: { [constants.BROTLI_PARAM_QUALITY]: 11 },
    }).length,
  };
  if (path.endsWith('.wasm')) {
    const imports = WebAssembly.Module.imports(new WebAssembly.Module(bytes));
    record.importModules = [...new Set(imports.map(item => item.module))];
    assert(record.importModules.every(module => module.startsWith('./')));
  }
  console.log(JSON.stringify(record));
}
