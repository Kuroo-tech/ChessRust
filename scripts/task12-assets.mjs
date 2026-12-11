import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { brotliCompressSync, constants, gzipSync } from 'node:zlib';

const files = [
  'crates/chess-core/src/universe.rs',
  ...readdirSync('assets/bot-avatars').filter(name => name.endsWith('.svg'))
    .sort().map(name => `assets/bot-avatars/${name}`),
  ...['manifest.json', 'manifest.sha256', 'games.jsonl'].map(name => `assets/bot-corpus/v1/${name}`),
];
// Include the entire roster source file as a conservative upper bound for roster metadata.
const bytes = Buffer.concat(files.map(file => readFileSync(file)));
const gzip = gzipSync(bytes, { level: 9 }).length;
const brotli = brotliCompressSync(bytes, { params: { [constants.BROTLI_PARAM_QUALITY]: 11 } }).length;
console.log(`Roster source + 24 avatars + corpus raw/gzip/Brotli: ${bytes.length}/${gzip}/${brotli} bytes`);
assert(gzip <= 1024 ** 2 && brotli <= 1024 ** 2);

const corpus = Buffer.concat(files.slice(-3).map(file => readFileSync(file)));
console.log(`Corpus raw/gzip/Brotli: ${corpus.length}/${gzipSync(corpus, { level: 9 }).length}/${brotliCompressSync(corpus, {
  params: { [constants.BROTLI_PARAM_QUALITY]: 11 },
}).length} bytes`);
