// Runs Tauri and Cargo with the settings from app.toml.
//
//   node scripts/app.mjs <dev|build|tauri|cargo> [--app <folder>] [options of the tool]
import { spawnSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
import { DESKTOP, ROOT, desktopEntry, load, signsUpdates, tauriConfig } from './config.mjs';

const args = process.argv.slice(2);
const command = args.shift();

let folder = ROOT;
const position = args.indexOf('--app');
if (position >= 0) {
  const [, path] = args.splice(position, 2);
  if (!path) fail('--app needs a folder with app.toml');
  folder = resolve(path);
}

function fail(message) {
  console.error(message);
  process.exit(1);
}

function run(program, options, { cwd = DESKTOP, env = {}, shell = false } = {}) {
  const { status, error } = spawnSync(program, options, {
    cwd,
    stdio: 'inherit',
    shell,
    env: { ...process.env, APP_ROOT: folder, ...env },
  });
  if (error) fail(`${program}: ${error.message}`);
  if (status !== 0) process.exit(status ?? 1);
}

function tauri(options, env) {
  const cli = createRequire(import.meta.url).resolve('@tauri-apps/cli/tauri.js');
  run(process.execPath, [cli, ...options], { env });
}

function writeConfig(app, options) {
  const target = join(DESKTOP, 'target');
  mkdirSync(target, { recursive: true });
  const file = join(target, 'app.conf.json');
  const entry = desktopEntry(app);
  const desktopTemplate = entry && join(target, 'app.desktop');
  if (entry) writeFileSync(desktopTemplate, entry);
  const config = tauriConfig(app, folder, { ...options, desktopTemplate });
  writeFileSync(file, JSON.stringify(config, null, 2));
  return file;
}

try {
  switch (command) {
    case 'dev': {
      const app = load(folder);
      const options = ['dev', '--config', writeConfig(app)];
      // Without an address of its own the page is embedded, not served.
      if (app.frontend.mode === 'backend') options.push('--no-dev-server');
      tauri([...options, ...args]);
      break;
    }
    case 'build': {
      const app = load(folder);
      const { build } = app.backend;
      if (app.backend.mode === 'process' && build) {
        run(build.run, [], { cwd: resolve(folder, build.dir ?? '.'), shell: true });
      }
      const signed = signsUpdates(app);
      if (app.updates.endpoint && !signed) {
        console.warn('TAURI_SIGNING_PRIVATE_KEY is not set: the packages will not work as updates');
      }
      const config = writeConfig(app, { bundle: true, signed });
      // `strip` would cut off the archive that PyInstaller appends to a program.
      tauri(['build', '--config', config, ...args], { NO_STRIP: 'true' });
      break;
    }
    case 'tauri':
      tauri(args);
      break;
    case 'cargo':
      run('cargo', args);
      break;
    default:
      fail('Usage: node scripts/app.mjs <dev|build|tauri|cargo> [--app <folder>] [options]');
  }
} catch (error) {
  fail(error.message);
}
