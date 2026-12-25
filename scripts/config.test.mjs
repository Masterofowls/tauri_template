// @vitest-environment node
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  ROOT,
  binaryName,
  desktopEntry,
  load,
  signsUpdates,
  tauriConfig,
  validate,
} from './config.mjs';

const action = { id: 'new-note', title: { en: 'New note', ru: 'Новая заметка' }, in: ['icon'] };
const withWorker = (name, worker) => (a) => {
  a.backend = { ...processBackend, workers: { [name]: worker } };
};

let app;
beforeEach(() => {
  app = load();
});

const processBackend = {
  mode: 'process',
  health: '/health',
  dev: { program: 'uv' },
  release: { bundle: 'backend/dist', program: 'backend' },
};

describe('validate', () => {
  it.each([
    [
      'an unknown setting',
      (a) => (a.window.colour = 'red'),
      'window.colour is not a known setting',
    ],
    ['a missing section', (a) => delete a.window, 'window is missing'],
    ['a wrong type', (a) => (a.window.close_to_tray = 'no'), 'must be of type boolean'],
    ['a wrong choice', (a) => (a.window.material = 'glass'), 'window.material must be one of'],
    ['an unknown feature', (a) => a.features.push('nfc'), 'nfc is unknown'],
    ['a mobile feature', (a) => a.features.push('in-app-review'), 'only on iOS and Android'],
    ['a bad id', (a) => (a.app.id = 'demo'), 'com.company.product'],
    ['a bad version', (a) => (a.app.version = '1.0.0-beta'), 'three numbers'],
    ['a bad name', (a) => (a.app.name = 'A/B'), 'app.name'],
    ['pages without a backend', (a) => (a.frontend = { mode: 'backend' }), 'needs a backend'],
    ['a process without commands', (a) => (a.backend.mode = 'process'), 'backend.dev.program'],
    ['a key without an address', (a) => (a.updates.pubkey = 'x'), 'must be set together'],
    ['links without the plugin', (a) => a.integration.url_schemes.push('demo'), 'deep-link'],
    ['cli options without the plugin', (a) => (a.cli = {}), 'needs the feature "cli"'],
    [
      'a relative address',
      (a) => (a.backend = { ...processBackend, health: 'health' }),
      'start with /',
    ],
    [
      'a token sent in the open',
      (a) => (a.backend = { mode: 'remote', url: 'http://example.com', health: '/health' }),
      'must start with https://',
    ],
    ['an action without a title', (a) => (a.actions = [{ ...action, title: {} }]), 'title'],
    ['an action in no menu', (a) => (a.actions = [{ ...action, in: ['dock'] }]), 'in'],
    ['the same action twice', (a) => (a.actions = [action, action]), 'new-note'],
    ['a worker without a program', withWorker('jobs', { dev: { program: 'uv' } }), 'jobs'],
    [
      'a worker with the name of a log',
      withWorker('backend', { dev: { program: 'uv' }, release: { program: 'jobs' } }),
      'but not "app" or "backend"',
    ],
    [
      'test versions without stable ones',
      (a) => (a.updates.beta_endpoint = 'https://example.com/beta.json'),
      'needs updates.endpoint',
    ],
  ])('reports %s', (_, change, message) => {
    change(app);
    expect(validate(app).join('\n')).toContain(message);
  });

  it('accepts each kind of backend', () => {
    for (const backend of [
      processBackend,
      { mode: 'remote', url: 'https://api.example.com', health: '/health' },
      { mode: 'remote', url: 'http://localhost:8000', health: '/health' },
    ]) {
      expect(validate({ ...app, backend })).toEqual([]);
      expect(validate({ ...app, backend, frontend: { mode: 'backend' } })).toEqual([]);
    }
  });
});

describe('load', () => {
  it('names the file and the mistake', () => {
    const folder = mkdtempSync(join(tmpdir(), 'app-'));
    try {
      writeFileSync(join(folder, 'app.toml'), 'features = []');
      expect(() => load(folder)).toThrow(/app\.toml:\n.*app is missing/);
    } finally {
      rmSync(folder, { recursive: true });
    }
  });
});

describe('tauriConfig', () => {
  const policy = (config) => config.app.security.csp;
  const main = (config) =>
    config.app.security.capabilities.find(({ identifier }) => identifier === 'main');

  it('describes the program without a backend', () => {
    const config = tauriConfig(app, ROOT);
    expect(config.identifier).toBe(app.app.id);
    expect(config.mainBinaryName).toBe(binaryName(app));
    expect(config.build.frontendDist).toBe('../frontend/dist');
    expect(policy(config)['connect-src']).not.toContain('127.0.0.1');
    expect(policy(config)['script-src']).toBe("'self'");
    expect(main(config).remote).toBeUndefined();
    expect(config.plugins).toEqual({});
  });

  it('gives the page only the permissions of enabled features', () => {
    app.features = ['dialog'];
    app.security.permissions = ['fs:allow-app-read'];
    const { permissions } = main(tauriConfig(app, ROOT));
    expect(permissions).toContain('dialog:allow-open');
    expect(permissions).toContain('fs:allow-app-read');
    expect(permissions).not.toContain('os:default');
    expect(permissions.some((name) => name.startsWith('shell:'))).toBe(false);
  });

  it('lets a static page reach its backend', () => {
    app.backend = processBackend;
    expect(policy(tauriConfig(app, ROOT))['connect-src']).toContain('http://127.0.0.1:*');
    app.backend = { mode: 'remote', url: 'https://api.example.com/v1', health: '/health' };
    const connect = policy(tauriConfig(app, ROOT))['connect-src'];
    expect(connect).toContain('https://api.example.com wss://api.example.com');
  });

  it('gives the desktop functions to pages of the backend, and to no other site', () => {
    app.frontend = { mode: 'backend' };
    app.backend = processBackend;
    const config = tauriConfig(app, ROOT);
    expect(config.build.frontendDist).toBe('loading');
    expect(config.build.devUrl).toBeUndefined();
    expect(main(config).remote.urls).toEqual(['http://127.0.0.1:*']);
    app.backend = { mode: 'remote', url: 'https://app.example.com/x', health: '/health' };
    expect(main(tauriConfig(app, ROOT)).remote.urls).toEqual(['https://app.example.com/*']);
  });

  it('puts the built backend into the installer', () => {
    app.backend = { ...processBackend, release: { bundle: 'ui', program: 'backend' } };
    expect(tauriConfig(app, ROOT, { bundle: true }).bundle.resources).toEqual({
      '../ui/': 'backend/',
    });
    app.backend.release.bundle = 'missing';
    expect(() => tauriConfig(app, ROOT, { bundle: true })).toThrow('Build the backend first');
  });

  it('puts a worker with its own files beside the backend', () => {
    withWorker('jobs', { release: { bundle: 'frontend', program: 'jobs' } })(app);
    app.backend.release.bundle = 'ui';
    expect(tauriConfig(app, ROOT, { bundle: true }).bundle.resources).toEqual({
      '../ui/': 'backend/',
      '../frontend/': 'workers/jobs/',
    });
  });

  it('opens local files only with the feature "files"', () => {
    app.security.files = ['$APPDATA/media/**'];
    const config = tauriConfig(app, ROOT);
    expect(policy(config)['media-src']).toContain('http://asset.localhost');
    expect(config.app.security.assetProtocol.scope).toEqual(['$APPDATA/media/**']);
    app.features = [];
    expect(policy(tauriConfig(app, ROOT))['media-src']).not.toContain('asset');
  });

  it('connects updates, links, and the command line', () => {
    app.features.push('deep-link', 'cli', 'localhost');
    app.integration.url_schemes = ['demo'];
    app.cli = { args: [{ name: 'verbose' }] };
    app.updates = { endpoint: 'https://example.com/latest.json', pubkey: 'key' };
    const config = tauriConfig(app, ROOT, { signed: true });
    expect(config.plugins.updater).toMatchObject({
      endpoints: ['https://example.com/latest.json'],
      dangerousInsecureTransportProtocol: false,
    });
    expect(config.plugins['deep-link'].desktop.schemes).toEqual(['demo']);
    expect(config.plugins.cli).toEqual(app.cli);
    expect(config.bundle.createUpdaterArtifacts).toBe(true);
    expect(main(config).remote.urls).toEqual(['http://localhost:*']);
  });
});

describe('signsUpdates', () => {
  const env = { TAURI_SIGNING_PRIVATE_KEY: 'key' };
  afterEach(() => {
    app.updates.endpoint = '';
  });

  it('needs an address, the plugin, and the key', () => {
    expect(signsUpdates(app, env)).toBe(false);
    app.updates.endpoint = 'https://example.com/latest.json';
    expect(signsUpdates(app, env)).toBe(true);
    expect(signsUpdates(app, {})).toBe(false);
    app.features = [];
    expect(signsUpdates(app, env)).toBe(false);
  });
});

describe('desktopEntry', () => {
  it('is needed only for commands of the icon', () => {
    expect(desktopEntry(app)).toBeUndefined();
    expect(desktopEntry({ ...app, actions: [{ ...action, in: ['tray'] }] })).toBeUndefined();
  });

  it('adds each command in all languages', () => {
    const entry = desktopEntry({ ...app, actions: [action, { ...action, id: 'sync' }] });
    expect(entry).toContain('\nActions=new-note;sync;\n');
    expect(entry).toContain(
      '[Desktop Action new-note]\nName=New note\nName[ru]=Новая заметка\nExec={{exec}} --action=new-note\n',
    );
  });
});
