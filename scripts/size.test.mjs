// @vitest-environment node
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, expect, it } from 'vitest';
import { measure } from './size.mjs';

let folder;
beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), 'size-'));
  for (const name of ['dist/assets', 'bundle/nsis'])
    mkdirSync(join(folder, name), { recursive: true });
  writeFileSync(join(folder, 'dist/assets/a.js'), 'x'.repeat(3072));
  writeFileSync(join(folder, 'dist/assets/b.css'), 'x'.repeat(9000));
  writeFileSync(join(folder, 'bundle/nsis/App_1.0.0_x64-setup.exe'), 'x'.repeat(1024 ** 2));
  writeFileSync(join(folder, 'bundle/nsis/App_0.9.0_x64-setup.exe'), 'x');
});
afterEach(() => rmSync(folder, { recursive: true }));

const app = {
  app: { version: '1.0.0' },
  frontend: { mode: 'static' },
  limits: { page_script_kb: 2, installer_mb: 5 },
};
const run = (changes) =>
  measure({ ...app, ...changes }, join(folder, 'dist'), join(folder, 'bundle'));

it('measures scripts and installers of this version', () => {
  expect(run()).toEqual([
    { name: 'Scripts of the page', size: 3, limit: 2, unit: 'KB' },
    { name: 'App_1.0.0_x64-setup.exe', size: 1, limit: 5, unit: 'MB' },
  ]);
});

it('has nothing to say without limits', () => {
  expect(run({ limits: undefined })).toEqual([]);
});

it('does not take a missing page for a small one', () => {
  expect(() => measure(app, join(folder, 'nothing'), folder)).toThrow('npm run build');
});
