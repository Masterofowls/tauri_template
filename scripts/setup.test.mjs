// @vitest-environment node
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'smol-toml';
import { describe, expect, it } from 'vitest';
import { ROOT } from './config.mjs';
import { apply, guessFrontend, setValue, splitCommand } from './setup.mjs';

const text = readFileSync(join(ROOT, 'app.toml'), 'utf8');
const comments = (source) => source.split('\n').filter((line) => line.startsWith('#')).length;
const app = {
  id: 'com.acme.notes',
  name: 'Acme Notes',
  publisher: 'Acme',
  description: 'My "Notes"',
};

describe('apply', () => {
  it('changes only the answers', () => {
    const result = apply(text, { app, frontend: {}, backend: { mode: 'none' } });
    expect(parse(result)).toEqual({ ...parse(text), app: { ...parse(text).app, ...app } });
    expect(comments(result)).toBe(comments(text));
  });

  it('writes a backend, also a second time', () => {
    const backend = {
      mode: 'process',
      dev: { dir: 'api', program: 'uv', args: ['run', 'app.py', '--port', '{port}'] },
      build: { dir: 'api', run: 'uv run build.py' },
      release: { bundle: 'api/dist', program: 'api', args: [] },
    };
    const once = apply(text, { app, frontend: {}, backend });
    expect(parse(once).backend).toMatchObject(backend);
    expect(apply(once, { app, frontend: {}, backend })).toBe(once);
  });

  it('writes a frontend of any tool', () => {
    const frontend = {
      mode: 'static',
      dev: { dir: 'web', run: 'npm start' },
      dev_url: 'http://localhost:4200',
      build: { dir: 'web', run: 'npm run build' },
      dist: 'web/dist',
    };
    const result = parse(apply(text, { app, frontend, backend: { mode: 'none' } }));
    expect(result.frontend).toMatchObject(frontend);
  });

  it('takes the pages from the backend', () => {
    const backend = { mode: 'remote', url: 'https://api.example.com' };
    const result = apply(text, { app, frontend: { mode: 'backend' }, backend });
    expect(parse(result)).toMatchObject({ frontend: { mode: 'backend' }, backend });
  });

  it('refuses answers that do not work', () => {
    const wrong = { ...app, id: 'my app' };
    expect(() => apply(text, { app: wrong, frontend: {}, backend: { mode: 'none' } })).toThrow(
      'app.toml is not changed',
    );
    expect(() => setValue(text, 'nothing', 'a', 1)).toThrow('no [nothing]');
  });
});

it('guesses the values of a known tool', () => {
  expect(guessFrontend({ dependencies: { '@angular/core': '22' } })).toMatchObject({
    dev: 'npm run start',
    dev_url: 'http://localhost:4200',
  });
  expect(guessFrontend({ devDependencies: { vite: '8', '@sveltejs/kit': '2' } }).dist).toBe(
    'build',
  );
  expect(guessFrontend(false).dist).toBe('dist');
});

it('splits a command', () => {
  expect(splitCommand('uv run "my app.py" --port {port}')).toEqual({
    program: 'uv',
    args: ['run', 'my app.py', '--port', '{port}'],
  });
});
