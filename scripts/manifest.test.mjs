// @vitest-environment node
import { mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { keyId } from './check-key.mjs';
import { manifest, removeSpaces } from './manifest.mjs';

const name = (end) => `My App_1.2.3${end}`;
const NAMES = [
  '_x64-setup.exe',
  '_x64_en-US.msi',
  '_amd64.AppImage',
  '_amd64.deb',
  '-1.x86_64.rpm',
].map(name);
const ARM = ['_arm64-setup.exe', '_aarch64.AppImage', '_arm64.deb', '-1.aarch64.rpm'].map(name);
let folder;

function add(names) {
  for (const item of names) {
    writeFileSync(join(folder, item), '');
    writeFileSync(join(folder, `${item}.sig`), `signature of ${item}\n`);
  }
}

beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), 'manifest-'));
  add(NAMES);
});
afterEach(() => rmSync(folder, { recursive: true }));

describe('manifest', () => {
  it('lists each package under the way it was installed', () => {
    removeSpaces(folder);
    const { version, platforms } = manifest(folder, 'https://example.com/v1.2.3/', '1.2.3');
    expect(version).toBe('1.2.3');
    expect(platforms['windows-x86_64-msi']).toEqual({
      signature: 'signature of My App_1.2.3_x64_en-US.msi',
      url: 'https://example.com/v1.2.3/My-App_1.2.3_x64_en-US.msi',
    });
    expect(Object.keys(platforms)).toHaveLength(7);
  });

  it('adds ARM when it was built, and then all of it', () => {
    add(ARM);
    const { platforms } = manifest(folder, 'https://example.com', '1.2.3');
    expect(Object.keys(platforms)).toHaveLength(13);
    expect(platforms['linux-aarch64'].signature).toContain('aarch64.AppImage');
    rmSync(join(folder, ARM[0]));
    expect(() => manifest(folder, 'https://example.com', '1.2.3')).toThrow('_arm64-setup.exe');
  });

  it('refuses an incomplete or a foreign set of files', () => {
    expect(() => manifest(folder, 'https://example.com', '1.2.4')).toThrow('not of version 1.2.4');
    rmSync(join(folder, `${NAMES[0]}.sig`));
    expect(() => manifest(folder, 'https://example.com', '1.2.3')).toThrow('is not signed');
    rmSync(join(folder, NAMES[0]));
    expect(() => manifest(folder, 'https://example.com', '1.2.3')).toThrow(
      'one file *_x64-setup.exe',
    );
    expect(readdirSync(folder)).not.toContain('latest.json');
  });
});

describe('keyId', () => {
  it('is the same for a key and its signature', () => {
    const encode = (kind) => {
      const line = Buffer.concat([Buffer.from(kind), Buffer.from('12345678rest')]);
      return Buffer.from(`untrusted comment: x\n${line.toString('base64')}\n`).toString('base64');
    };
    expect(keyId(encode('Ed'))).toBe(keyId(encode('ED')));
    expect(keyId('')).toBe('');
  });
});
