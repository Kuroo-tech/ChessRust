import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync } from 'node:fs';
import { brotliCompressSync, constants, gzipSync } from 'node:zlib';

const dir = 'assets/bot-avatars';
const files = readdirSync(dir).filter(name => name.endsWith('.svg')).sort();
assert.equal(files.length, 24);
const buffers = files.map(name => {
  const bytes = readFileSync(`${dir}/${name}`);
  console.log(`${createHash('sha256').update(bytes).digest('hex')}  ${name}`);
  return bytes;
});
const total = Buffer.concat(buffers);
const brotli = brotliCompressSync(total, { params: { [constants.BROTLI_PARAM_QUALITY]: 11 } });
console.log(`Raw/gzip/Brotli combined SVG bytes: ${total.length}/${gzipSync(total, { level: 9 }).length}/${brotli.length}`);
