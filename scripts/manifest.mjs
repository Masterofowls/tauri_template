// Writes latest.json, the file where installed copies look for a newer version.
//
//   node scripts/manifest.mjs <folder with packages and .sig files> <address of the folder>
import { readFileSync, readdirSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { load } from './config.mjs';

// The names of architectures differ from one kind of package to another.
const X64 = [
  { ending: '_x64-setup.exe', platforms: ['windows-x86_64', 'windows-x86_64-nsis'] },
  { ending: '.msi', platforms: ['windows-x86_64-msi'] },
  { ending: '_amd64.AppImage', platforms: ['linux-x86_64', 'linux-x86_64-appimage'] },
  { ending: '_amd64.deb', platforms: ['linux-x86_64-deb'] },
  { ending: '.x86_64.rpm', platforms: ['linux-x86_64-rpm'] },
];
const ARM64 = [
  { ending: '_arm64-setup.exe', platforms: ['windows-aarch64', 'windows-aarch64-nsis'] },
  { ending: '_aarch64.AppImage', platforms: ['linux-aarch64', 'linux-aarch64-appimage'] },
  { ending: '_arm64.deb', platforms: ['linux-aarch64-deb'] },
  { ending: '.aarch64.rpm', platforms: ['linux-aarch64-rpm'] },
];

/** GitHub replaces spaces in file names, and the address would no longer fit. */
export function removeSpaces(folder) {
  for (const name of readdirSync(folder)) {
    if (name.includes(' ')) renameSync(join(folder, name), join(folder, name.replaceAll(' ', '-')));
  }
}

export function manifest(folder, address, version, date = new Date()) {
  const names = readdirSync(folder);
  const platforms = {};
  // ARM may be taken out of the build, but not a part of it by mistake.
  const hasArm = ARM64.some(({ ending }) => names.some((name) => name.endsWith(ending)));
  for (const { ending, platforms: keys } of hasArm ? [...X64, ...ARM64] : X64) {
    const found = names.filter((name) => name.endsWith(ending));
    if (found.length !== 1) {
      throw new Error(`${folder} must have one file *${ending}, found ${found.length}`);
    }
    const [name] = found;
    if (!name.includes(version)) throw new Error(`${name} is not of version ${version}`);
    if (!names.includes(`${name}.sig`)) throw new Error(`${name} is not signed`);
    const signature = readFileSync(join(folder, `${name}.sig`), 'utf8').trim();
    const url = `${address.replace(/\/$/, '')}/${encodeURIComponent(name)}`;
    for (const key of keys) platforms[key] = { signature, url };
  }
  return { version, pub_date: date.toISOString(), platforms };
}

if (import.meta.main) {
  const [folder, address] = process.argv.slice(2);
  if (!address) {
    console.error('Usage: node scripts/manifest.mjs <folder> <address>');
    process.exit(1);
  }
  removeSpaces(folder);
  const text = JSON.stringify(manifest(folder, address, load().app.version), null, 2);
  writeFileSync(join(folder, 'latest.json'), `${text}\n`);
}
