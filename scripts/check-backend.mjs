// Starts the backend from app.toml as the program does and says what is wrong
// with it. It knows only HTTP, so the language does not matter.
//
//   node scripts/check-backend.mjs [--app <folder>]
import { spawn, spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import http from 'node:http';
import https from 'node:https';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { delimiter, extname, join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { load, ROOT } from './config.mjs';

const HOST = '127.0.0.1';
const isWindows = process.platform === 'win32';
const ORIGIN = isWindows ? 'http://tauri.localhost' : 'tauri://localhost';
const STRANGER = 'https://example.com';
const ANSWER = 5000;
const LAST_LINES = 15;

/** Finds a program like desktop/src/backend/process.rs does. */
export function find(program, base, path = process.env.PATH ?? '') {
  if (/[\\/]/.test(program)) return resolve(base, program);
  const endings = isWindows && !extname(program) ? ['.exe', '.cmd', '.bat'] : [''];
  for (const folder of path.split(delimiter)) {
    for (const ending of endings) {
      const file = join(folder, program + ending);
      if (existsSync(file)) return file;
    }
  }
  return undefined;
}

function start(launch, base, variables) {
  const { APP_HOST: host, APP_PORT: port, APP_DATA_DIR: data } = variables;
  const program = find(launch.program, base);
  if (!program) throw new Error(`${launch.program} is not found in PATH`);
  const cwd = resolve(base, launch.dir ?? '.');
  if (!existsSync(cwd)) throw new Error(`there is no folder ${cwd}`);
  const args = (launch.args ?? []).map((arg) =>
    arg.replaceAll('{host}', host).replaceAll('{port}', port).replaceAll('{data}', data),
  );
  const options = {
    cwd,
    env: {
      ...process.env,
      ...launch.env,
      ...variables,
      PYTHONUTF8: '1',
      PYTHONUNBUFFERED: '1',
    },
    stdio: ['ignore', 'pipe', 'pipe'],
    windowsHide: true,
    // A group of its own on Linux, so that all of it can be stopped.
    detached: !isWindows,
  };
  // Node starts .cmd files only through the shell.
  const quote = (text) => `"${text.replaceAll('"', '""')}"`;
  const child = /\.(cmd|bat)$/i.test(program)
    ? spawn([program, ...args].map(quote).join(' '), { ...options, shell: true })
    : spawn(program, args, options);
  const state = { child, output: '', error: undefined };
  const keep = (chunk) => {
    state.output = (state.output + chunk).slice(-20_000);
  };
  child.stdout.on('data', keep);
  child.stderr.on('data', keep);
  child.on('error', (error) => {
    state.error = error;
  });
  return state;
}

const hasEnded = ({ child, error }) =>
  Boolean(error) || child.exitCode !== null || child.signalCode !== null;

function stop({ child }) {
  if (!child.pid) return;
  if (isWindows) {
    spawnSync('taskkill', ['/PID', String(child.pid), '/T', '/F'], { stdio: 'ignore' });
  } else {
    try {
      process.kill(-child.pid, 'SIGKILL');
    } catch {
      // The group has already ended.
    }
  }
}

/** Only the beginning of an answer: a stream of events never ends. */
function request(address, { method = 'GET', headers = {} } = {}) {
  const { promise, resolve: done, reject } = Promise.withResolvers();
  const client = address.startsWith('https:') ? https : http;
  const call = client.request(address, { method, headers, timeout: ANSWER }, (answer) => {
    done({ status: answer.statusCode, headers: answer.headers });
    answer.destroy();
  });
  call.on('timeout', () => call.destroy(new Error(`no answer in ${ANSWER / 1000} s`)));
  call.on('error', reject);
  call.end();
  return promise;
}

function freePort() {
  const { promise, resolve: done, reject } = Promise.withResolvers();
  const server = createServer();
  server.on('error', reject);
  server.listen(0, HOST, () => {
    const { port } = server.address();
    server.close(() => done(String(port)));
  });
  return promise;
}

async function waitUntilReady(address, headers, process_, seconds) {
  const deadline = Date.now() + seconds * 1000;
  let last = 'nothing listens there';
  while (Date.now() < deadline) {
    if (process_ && hasEnded(process_)) {
      const reason = process_.error?.message ?? `exit code ${process_.child.exitCode}`;
      return { ready: false, last: `the process has ended: ${reason}`, ended: true };
    }
    try {
      const { status } = await request(address, { headers });
      if (status >= 200 && status < 300) return { ready: true };
      last = `status ${status}`;
      // The server runs. A wrong path or token will not become right.
      if (status === 404 || status === 401 || status === 403) return { ready: false, last };
    } catch (error) {
      if (error.code !== 'ECONNREFUSED') last = error.message;
    }
    await sleep(100);
  }
  return { ready: false, last };
}

function adviceFor(last) {
  if (last === 'status 404') return 'Add this address, or change backend.health in app.toml.';
  if (/40[13]/.test(last)) {
    return 'The right token was refused. Compare the header "Authorization: Bearer …" with APP_TOKEN.';
  }
  if (last.startsWith('the process')) return 'Its last lines are below.';
  return 'Listen on APP_HOST and APP_PORT, or pass {host} and {port} in args.';
}

/**
 * @param {object} app the content of app.toml
 * @param {string} folder the folder of app.toml
 * @returns {Promise<{ results: { ok: boolean, text: string, advice?: string }[], output: string }>}
 */
export async function checkBackend(app, folder) {
  const { backend, frontend } = app;
  const results = [];
  const report = (ok, text, advice) => {
    results.push(ok ? { ok, text } : { ok, text, advice });
    return ok;
  };
  if (backend.mode === 'none') {
    report(false, 'app.toml has no backend', 'Set backend.mode to "process" or "remote".');
    return { results, output: '' };
  }

  const isOwn = backend.mode === 'process';
  const token = isOwn ? randomBytes(32).toString('hex') : (process.env.APP_TOKEN ?? '');
  const data = mkdtempSync(join(tmpdir(), 'check-backend-'));
  const started = [];
  let base = backend.url?.replace(/\/$/, '');
  let main;
  try {
    const variables = {};
    if (isOwn) {
      const port = await freePort();
      base = `http://${HOST}:${port}`;
      Object.assign(variables, {
        APP_HOST: HOST,
        APP_PORT: port,
        APP_TOKEN: token,
        APP_ORIGINS: ORIGIN,
        APP_DATA_DIR: data,
      });
      try {
        main = start(backend.dev, folder, variables);
        started.push(main);
      } catch (error) {
        report(false, `The backend did not start: ${error.message}`, 'Check [backend.dev].');
        return { results, output: '' };
      }
    }

    const bearer = token ? { Authorization: `Bearer ${token}` } : {};
    const health = base + backend.health;
    const { ready, last } = await waitUntilReady(
      health,
      bearer,
      main,
      backend.start_timeout_seconds ?? 60,
    );
    if (
      !report(
        ready,
        `Answers on ${backend.health}${ready ? '' : `: ${last}`}`,
        adviceFor(last ?? ''),
      )
    ) {
      return { results, output: main?.output ?? '' };
    }

    await checkToken(report, health, token);
    if (frontend.mode === 'static') await checkOrigins(report, health, bearer);
    else await checkPages(report, base, token);
    if (backend.events) await checkEvents(report, base + backend.events, bearer);
    if (isOwn) await checkWorkers(report, backend.workers ?? {}, folder, variables, started);
    if (isOwn && backend.shutdown) {
      await checkShutdown(report, base + backend.shutdown, bearer, main);
    }
    return { results, output: main?.output ?? '' };
  } finally {
    // The workers may need the main process, so it goes last.
    for (const item of started.toReversed()) stop(item);
    await sleep(100);
    rmSync(data, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
  }
}

async function checkToken(report, address, token) {
  if (!token) {
    report(false, 'No token to check', 'Set APP_TOKEN to the token of the remote server.');
    return;
  }
  const advice =
    'Any program on this computer can call the backend. Compare every request with APP_TOKEN.';
  const none = await request(address);
  report(none.status === 401, `Without a token: status ${none.status}, expected 401`, advice);
  const wrong = await request(address, { headers: { Authorization: 'Bearer wrong' } });
  report(wrong.status === 401, `With a wrong token: status ${wrong.status}, expected 401`, advice);
}

async function checkOrigins(report, address, bearer) {
  const allows = (headers) => ['*', ORIGIN].includes(headers['access-control-allow-origin']);
  const ask = await request(address, {
    method: 'OPTIONS',
    headers: {
      Origin: ORIGIN,
      'Access-Control-Request-Method': 'POST',
      'Access-Control-Request-Headers': 'authorization,content-type',
    },
  });
  const names = (ask.headers['access-control-allow-headers'] ?? '').toLowerCase();
  const isAllowed = ask.status < 300 && allows(ask.headers) && names.includes('authorization');
  report(
    isAllowed,
    `The page may send requests (CORS): status ${ask.status}, headers "${names}"`,
    'Answer OPTIONS without a token. Allow the origins from APP_ORIGINS and the headers Authorization and Content-Type.',
  );
  const page = await request(address, { headers: { ...bearer, Origin: ORIGIN } });
  report(
    allows(page.headers),
    'The page may read the answers (CORS)',
    'Add Access-Control-Allow-Origin with the origin from APP_ORIGINS to every answer.',
  );
  const stranger = await request(address, { headers: { ...bearer, Origin: STRANGER } });
  report(
    stranger.headers['access-control-allow-origin'] !== STRANGER,
    'Other sites are not allowed (CORS)',
    'The backend repeats any origin. Allow only the ones from APP_ORIGINS.',
  );
}

async function checkPages(report, base, token) {
  const page = await request(`${base}/`, { headers: { Cookie: `desktop_token=${token}` } });
  const isPage = page.status < 400 && page.status !== 204;
  report(
    isPage,
    `The page / opens with the cookie: status ${page.status}`,
    'In this mode the token comes in the cookie desktop_token, not in a header.',
  );
}

async function checkEvents(report, address, bearer) {
  const advice = 'Send the headers at once, with Content-Type: text/event-stream.';
  try {
    const { status, headers } = await request(address, { headers: bearer });
    const type = headers['content-type'] ?? 'no type';
    const isStream = status === 200 && type.startsWith('text/event-stream');
    report(isStream, `Events: status ${status}, ${type}`, advice);
  } catch (error) {
    report(false, `Events: ${error.message}`, advice);
  }
}

async function checkWorkers(report, workers, folder, variables, started) {
  const running = [];
  for (const [name, { dev }] of Object.entries(workers)) {
    try {
      const worker = start(dev, folder, variables);
      started.push(worker);
      running.push([name, worker]);
    } catch (error) {
      report(false, `${name} did not start: ${error.message}`, `Check [backend.workers.${name}].`);
    }
  }
  if (running.length) await sleep(2000);
  for (const [name, worker] of running) {
    const isFine = !hasEnded(worker) || worker.child.exitCode === 0;
    report(
      isFine,
      `${name} ${isFine ? 'works' : `has ended with code ${worker.child.exitCode}`}`,
      worker.output.trim().split('\n').slice(-LAST_LINES).join('\n'),
    );
  }
}

async function checkShutdown(report, address, bearer, main) {
  let answer;
  try {
    answer = `status ${(await request(address, { method: 'POST', headers: bearer })).status}`;
  } catch (error) {
    // Some servers close the connection before they answer.
    answer = error.message;
  }
  const deadline = Date.now() + ANSWER;
  while (!hasEnded(main) && Date.now() < deadline) await sleep(50);
  report(
    hasEnded(main),
    `Stops on request: ${answer}`,
    'The process must end within 5 seconds, or it will be ended by force.',
  );
}

if (import.meta.main) {
  const position = process.argv.indexOf('--app');
  const folder = position > 0 ? resolve(process.argv[position + 1]) : ROOT;
  try {
    const { results, output } = await checkBackend(load(folder), folder);
    for (const { ok, text, advice } of results) {
      console.log(`${ok ? 'ok  ' : 'FAIL'} ${text}`);
      if (advice) console.log(`     ${advice.replaceAll('\n', '\n     ')}`);
    }
    if (results.some(({ ok }) => !ok)) {
      process.exitCode = 1;
      const lines = output.trim().split('\n').slice(-LAST_LINES).join('\n');
      if (lines) console.log(`\nLast lines of the backend:\n${lines}`);
    }
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
