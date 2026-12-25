// @vitest-environment node
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { checkBackend, find } from './check-backend.mjs';

// Does everything right unless an argument names a mistake.
const SERVER = `
import http from 'node:http';
const { APP_HOST, APP_PORT, APP_TOKEN, APP_ORIGINS } = process.env;
const wrong = new Set(process.argv.slice(2));
if (wrong.has('crash')) { console.error('no database'); process.exit(3); }
http.createServer((request, answer) => {
  const { origin } = request.headers;
  if (wrong.has('any-origin')) answer.setHeader('Access-Control-Allow-Origin', origin ?? '*');
  else if (origin && APP_ORIGINS.split(',').includes(origin) && !wrong.has('no-cors')) {
    answer.setHeader('Access-Control-Allow-Origin', origin);
    answer.setHeader('Access-Control-Allow-Headers', 'Authorization, Content-Type');
  }
  if (request.method === 'OPTIONS' && !wrong.has('no-cors')) return answer.writeHead(204).end();
  const isKnown = request.headers.authorization === 'Bearer ' + APP_TOKEN
    || request.headers.cookie === 'desktop_token=' + APP_TOKEN;
  if (!isKnown && !wrong.has('open')) return answer.writeHead(401).end();
  if (request.url === '/events') {
    answer.writeHead(200, { 'Content-Type': wrong.has('json-events') ? 'application/json' : 'text/event-stream' });
    return answer.flushHeaders();
  }
  if (request.url === '/shutdown') { answer.end(); if (!wrong.has('stays')) process.exit(0); return; }
  answer.writeHead(request.url === '/health' || request.url === '/' ? 200 : 404).end('ok');
}).listen(Number(APP_PORT), APP_HOST);
`;

let folder;
beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), 'backend-'));
  writeFileSync(join(folder, 'server.mjs'), SERVER);
  writeFileSync(join(folder, 'worker.mjs'), 'process.exit(Number(process.argv[2]));');
});
afterEach(() => rmSync(folder, { recursive: true, maxRetries: 10, retryDelay: 100 }));

const node = (...args) => ({ program: process.execPath, args });

async function failures(mistakes, { mode = 'static', ...backend } = {}) {
  const app = {
    frontend: { mode },
    backend: {
      mode: 'process',
      health: '/health',
      events: '/events',
      start_timeout_seconds: 20,
      dev: node('server.mjs', ...mistakes),
      ...backend,
    },
  };
  const { results, output } = await checkBackend(app, folder);
  return { failed: results.filter(({ ok }) => !ok).map(({ text }) => text), results, output };
}

describe('checkBackend', () => {
  it('accepts a backend that follows the rules', async () => {
    const workers = { jobs: { dev: node('worker.mjs', '0') } };
    const { failed, results } = await failures([], { shutdown: '/shutdown', workers });
    expect(failed).toEqual([]);
    expect(results).toHaveLength(9);
  });

  it('accepts pages of the backend with the cookie', async () => {
    expect((await failures([], { mode: 'backend' })).failed).toEqual([]);
  });

  it.each([
    ['open', ['Without a token: status 200', 'With a wrong token: status 200']],
    ['no-cors', ['The page may send requests', 'The page may read the answers']],
    ['any-origin', ['The page may send requests', 'Other sites are not allowed']],
    ['json-events', ['Events: status 200, application/json']],
  ])('finds the mistake "%s"', async (mistake, expected) => {
    const { failed } = await failures([mistake]);
    expect(failed).toHaveLength(expected.length);
    expected.forEach((text, index) => expect(failed[index]).toContain(text));
  });

  it('shows why a backend has ended', async () => {
    const { failed, output } = await failures(['crash']);
    expect(failed).toEqual(['Answers on /health: the process has ended: exit code 3']);
    expect(output).toContain('no database');
  });

  it('does not wait when the address of the check is wrong', async () => {
    const { results } = await failures([], { health: '/nothing' });
    expect(results).toEqual([
      expect.objectContaining({ ok: false, text: 'Answers on /nothing: status 404' }),
    ]);
  });

  it('notices a broken worker and a program that is not installed', async () => {
    const workers = { jobs: { dev: node('worker.mjs', '2') } };
    expect((await failures([], { workers })).failed).toEqual(['jobs has ended with code 2']);
    const { failed } = await failures([], { dev: { program: 'no-such-program' } });
    expect(failed[0]).toContain('no-such-program is not found in PATH');
  });

  it('says that there is nothing to check', async () => {
    const app = { frontend: { mode: 'static' }, backend: { mode: 'none' } };
    expect((await checkBackend(app, folder)).results).toHaveLength(1);
  });
});

describe('find', () => {
  it('starts a path from the folder of the project', () => {
    expect(find('./run', folder)).toBe(join(folder, 'run'));
    expect(find('no-such-program', folder)).toBeUndefined();
  });
});
