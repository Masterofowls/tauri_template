// Signs a test file to learn before a long build whether TAURI_SIGNING_PRIVATE_KEY
// opens with its password and belongs to `updates.pubkey` in app.toml.
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { load } from './config.mjs';

/** Keys and signatures are texts of minisign in base64, line 2 has the id of the key. */
export function keyId(encoded) {
  const [, line = ''] = Buffer.from(encoded, 'base64').toString().split('\n');
  return Buffer.from(line, 'base64').subarray(2, 10).toString('hex');
}

function check() {
  const { endpoint, pubkey } = load().updates;
  if (!endpoint) return 'updates.endpoint in app.toml is empty';
  if (!process.env.TAURI_SIGNING_PRIVATE_KEY) return 'TAURI_SIGNING_PRIVATE_KEY is not set';
  const folder = mkdtempSync(join(tmpdir(), 'key-'));
  try {
    const file = join(folder, 'test');
    writeFileSync(file, 'test');
    const cli = createRequire(import.meta.url).resolve('@tauri-apps/cli/tauri.js');
    const { status } = spawnSync(process.execPath, [cli, 'signer', 'sign', file], {
      stdio: ['ignore', 'ignore', 'inherit'],
    });
    if (status !== 0) return 'The key does not open, check its password';
    const isSame = keyId(readFileSync(`${file}.sig`, 'utf8')) === keyId(pubkey);
    return isSame ? '' : 'The key does not belong to updates.pubkey in app.toml';
  } finally {
    rmSync(folder, { recursive: true });
  }
}

if (import.meta.main) {
  const problem = check();
  if (problem) {
    console.error(problem);
    process.exit(1);
  }
  console.log('The key and its password are valid');
}
