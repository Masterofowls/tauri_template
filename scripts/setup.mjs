// Asks about the new product and writes the answers into app.toml. Everything
// else in the file, comments included, stays as it is.
//
//   npm run setup
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { parse } from 'smol-toml';
import { find } from './check-backend.mjs';
import { ROOT, validate } from './config.mjs';

const isHeader = (line) => /^\s*\[/.test(line);

/** JSON strings are also TOML strings. */
export function toml(value) {
  if (Array.isArray(value)) return `[${value.map(toml).join(', ')}]`;
  if (value && typeof value === 'object') {
    const pairs = Object.entries(value).map(([key, item]) => `${key} = ${toml(item)}`);
    return `{ ${pairs.join(', ')} }`;
  }
  return JSON.stringify(value);
}

export function setValue(text, section, key, value) {
  const lines = text.split('\n');
  const start = lines.findIndex((line) => line.trim() === `[${section}]`);
  if (start < 0) throw new Error(`app.toml has no [${section}]`);
  let end = lines.findIndex((line, index) => index > start && isHeader(line));
  if (end < 0) end = lines.length;
  const line = `${key} = ${toml(value)}`;
  const found = lines.findIndex(
    (item, index) => index > start && index < end && new RegExp(`^${key}\\s*=`).test(item),
  );
  if (found < 0) lines.splice(start + 1, 0, line);
  else lines[found] = line;
  return lines.join('\n');
}

/** Replaces a section, also one that is there only as a comment. */
export function setSection(text, section, values) {
  const lines = text.split('\n');
  const block = [
    `[${section}]`,
    ...Object.entries(values).map(([key, item]) => `${key} = ${toml(item)}`),
  ];
  let start = lines.findIndex((line) => line.trim() === `[${section}]`);
  if (start < 0) start = lines.findIndex((line) => line.trim() === `# [${section}]`);
  if (start < 0) {
    const next = lines.findIndex((line) => line.trim() === '[updates]');
    lines.splice(next, 0, ...block, '');
    return lines.join('\n');
  }
  let end = start + 1;
  while (end < lines.length && lines[end].trim() && !isHeader(lines[end])) end += 1;
  lines.splice(start, end - start, ...block);
  return lines.join('\n');
}

/** Splits a command, "with quotes" kept together. */
export function splitCommand(command) {
  const parts = command.match(/"[^"]*"|\S+/g) ?? [];
  const [program = '', ...args] = parts.map((part) => part.replace(/^"(.*)"$/, '$1'));
  return { program, args };
}

const TOOLS = [
  ['next', { dev_url: 'http://localhost:3000', dist: 'out' }],
  ['nuxt', { dev_url: 'http://localhost:3000', dist: '.output/public', build: 'generate' }],
  ['astro', { dev_url: 'http://localhost:4321', dist: 'dist' }],
  ['@angular/core', { dev_url: 'http://localhost:4200', dist: 'dist', dev: 'start' }],
  ['@sveltejs/kit', { dev_url: 'http://localhost:5173', dist: 'build' }],
  ['vite', { dev_url: 'http://localhost:5173', dist: 'dist' }],
];

/** Usual values for the tool that a frontend is built with. */
export function guessFrontend(manifest) {
  const packages = { ...manifest?.dependencies, ...manifest?.devDependencies };
  const found = TOOLS.find(([name]) => Object.hasOwn(packages, name))?.[1] ?? TOOLS.at(-1)[1];
  const { dev = 'dev', build = 'build', ...rest } = found;
  return { ...rest, dev: `npm run ${dev}`, build: `npm run ${build}` };
}

export function apply(text, { app, frontend, backend }) {
  let result = text;
  for (const [key, value] of Object.entries(app)) result = setValue(result, 'app', key, value);
  for (const [key, value] of Object.entries(frontend)) {
    result = setValue(result, 'frontend', key, value);
  }
  const { dev, build, release, ...values } = backend;
  for (const [key, value] of Object.entries(values)) {
    result = setValue(result, 'backend', key, value);
  }
  if (dev) result = setSection(result, 'backend.dev', dev);
  if (build) result = setSection(result, 'backend.build', build);
  if (release) result = setSection(result, 'backend.release', release);
  const errors = validate(parse(result));
  if (errors.length) throw new Error(`app.toml is not changed:\n  ${errors.join('\n  ')}`);
  return result;
}

/** Takes lines from a terminal or from a pipe. */
function createQuestions() {
  const input = createInterface({ input: process.stdin });
  const lines = input[Symbol.asyncIterator]();
  const ask = async (question, usual = '') => {
    process.stdout.write(`${question}${usual ? ` [${usual}]` : ''}: `);
    const { value, done } = await lines.next();
    if (done) throw new Error('\nStopped, app.toml is not changed');
    return value.trim() || usual;
  };
  const choose = async (question, options) => {
    console.log(`\n${question}`);
    options.forEach(([, label], index) => console.log(`  ${index + 1}. ${label}`));
    for (;;) {
      const answer = Number(await ask('Number', '1'));
      if (options[answer - 1]) return options[answer - 1][0];
      console.log(`Enter a number from 1 to ${options.length}`);
    }
  };
  return { ask, choose, close: () => input.close() };
}

async function askFrontend({ ask, choose }) {
  const kind = await choose('Where do the pages come from?', [
    ['start', 'the start page from the folder "frontend", to be replaced later'],
    ['static', 'a folder of mine that builds ready files (React, Vue, Svelte, Angular, …)'],
    ['backend', 'the backend draws them itself'],
  ]);
  if (kind === 'start') return {};
  if (kind === 'backend') return { mode: 'backend' };
  const dir = (await ask('Folder of the frontend', 'frontend')).replaceAll('\\', '/');
  const manifest = join(ROOT, dir, 'package.json');
  const usual = guessFrontend(existsSync(manifest) && JSON.parse(readFileSync(manifest, 'utf8')));
  return {
    mode: 'static',
    dev: { dir, run: await ask('Command for development', usual.dev) },
    dev_url: await ask('Its address', usual.dev_url),
    build: { dir, run: await ask('Command that builds the files', usual.build) },
    dist: await ask('Folder with the built files', `${dir}/${usual.dist}`),
  };
}

async function askBackend({ ask, choose }, isRequired) {
  const options = [
    ['none', 'none'],
    ['process', 'a program that starts and stops together with this one'],
    ['remote', 'a server that already runs somewhere'],
  ];
  const mode = await choose('Which backend?', isRequired ? options.slice(1) : options);
  if (mode === 'none') return { mode };
  if (mode === 'remote') return { mode, url: await ask('Its address', 'https://api.example.com') };
  const dir = (await ask('Folder of the backend', 'backend')).replaceAll('\\', '/');
  console.log('{host} and {port} in the command are replaced when it starts.');
  let command = '';
  while (!command) command = await ask('Command for development');
  const dev = splitCommand(command);
  const build = await ask('Command that builds it for the installer (may be empty)');
  const bundle = await ask('Folder that it builds', `${dir}/dist`);
  const { program, args } = splitCommand(
    await ask('Command in that folder, without .exe', 'backend'),
  );
  return {
    mode,
    dev: { dir, ...dev },
    ...(build && { build: { dir, run: build } }),
    release: { bundle: bundle.replaceAll('\\', '/'), program, args },
  };
}

/** What is missing on this computer, with the way to get it. */
function missingTools(backend) {
  const works = (program, args) => spawnSync(program, args, { stdio: 'ignore' }).status === 0;
  const missing = [];
  if (!works('cargo', ['--version'])) missing.push('Rust: https://rustup.rs');
  if (process.platform === 'win32') {
    const installer = join(
      process.env['ProgramFiles(x86)'] ?? '',
      'Microsoft Visual Studio/Installer/vswhere.exe',
    );
    const tools = 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64';
    const found = spawnSync(installer, [
      '-products',
      '*',
      '-requires',
      tools,
      '-property',
      'productId',
    ]);
    if (!found.stdout?.toString().trim()) {
      missing.push('C++ build tools: https://visualstudio.microsoft.com/visual-cpp-build-tools/');
    }
  } else if (!works('pkg-config', ['--exists', 'webkit2gtk-4.1'])) {
    missing.push('Libraries of Tauri: https://v2.tauri.app/start/prerequisites/#linux');
  }
  const program = backend.dev?.program;
  if (program && !/[\\/]/.test(program) && !find(program, ROOT)) {
    missing.push(`${program}: the command of the backend is not found in PATH`);
  }
  return missing;
}

async function main() {
  const file = resolve(ROOT, 'app.toml');
  const text = readFileSync(file, 'utf8');
  const { app } = parse(text);
  const questions = createQuestions();
  const { ask } = questions;
  try {
    console.log('Press Enter to keep the value in brackets.\n');
    const name = await ask('Name of the program', app.name);
    const publisher = await ask('Publisher', app.publisher);
    const plain = (part) =>
      part
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-|-$/g, '');
    const usual = `com.${plain(publisher) || 'company'}.${plain(name) || 'product'}`;
    const id = await ask('Identifier, never changed after the first release', usual);
    const description = await ask('One line about it', app.description);
    const frontend = await askFrontend(questions);
    const backend = await askBackend(questions, frontend.mode === 'backend');
    const answers = { app: { id, name, publisher, description }, frontend, backend };
    writeFileSync(file, apply(text, answers));
    console.log('\napp.toml is ready.');

    const missing = missingTools(backend);
    if (missing.length) console.log(`\nStill to install:\n  ${missing.join('\n  ')}`);
    console.log('\nNext:');
    console.log('  npm run tauri icon path/to/icon.svg -- -o desktop/icons');
    if (backend.mode !== 'none') console.log('  npm run check:backend');
    console.log('  npm run dev');
  } finally {
    questions.close();
  }
}

if (import.meta.main) {
  try {
    await main();
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
