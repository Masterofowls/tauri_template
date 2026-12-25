// Fails when the page or an installer has grown above `[limits]` in app.toml.
//
//   node scripts/size.mjs [--app <folder>]
import { existsSync, readdirSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { DESKTOP, load, ROOT } from './config.mjs';

// An AppImage carries the whole web engine, about 80 MB, whatever the program is.
const INSTALLERS = ['-setup.exe', '.msi', '.deb', '.rpm'];

function files(folder) {
  if (!existsSync(folder)) return [];
  return readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((item) => item.isFile())
    .map((item) => join(item.parentPath, item.name));
}

/**
 * @param {object} app the content of app.toml
 * @param {string} dist the ready page
 * @param {string} bundle the folder with installers
 * @returns {{ name: string, size: number, limit: number, unit: string }[]}
 */
export function measure(app, dist, bundle) {
  const { page_script_kb: script, installer_mb: installer } = app.limits ?? {};
  const rows = [];
  if (script && app.frontend.mode === 'static') {
    const scripts = files(dist).filter((name) => /\.m?js$/.test(name));
    if (!scripts.length) throw new Error(`${dist} has no scripts. Run npm run build first`);
    const bytes = scripts.reduce((sum, name) => sum + statSync(name).size, 0);
    rows.push({ name: 'Scripts of the page', size: bytes / 1024, limit: script, unit: 'KB' });
  }
  if (installer) {
    // Packages of older versions stay in the same folder.
    const found = files(bundle).filter(
      (name) => INSTALLERS.some((end) => name.endsWith(end)) && name.includes(app.app.version),
    );
    for (const name of found) {
      const size = statSync(name).size / 1024 ** 2;
      rows.push({ name: name.split(/[\\/]/).at(-1), size, limit: installer, unit: 'MB' });
    }
  }
  return rows;
}

if (import.meta.main) {
  const position = process.argv.indexOf('--app');
  const folder = position > 0 ? resolve(process.argv[position + 1]) : ROOT;
  try {
    const app = load(folder);
    const dist = resolve(folder, app.frontend.dist ?? '.');
    for (const { name, size, limit, unit } of measure(
      app,
      dist,
      join(DESKTOP, 'target/release/bundle'),
    )) {
      const isLarge = size > limit;
      console.log(`${isLarge ? 'FAIL' : 'ok  '} ${name}: ${size.toFixed(1)} of ${limit} ${unit}`);
      if (isLarge) process.exitCode = 1;
    }
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
