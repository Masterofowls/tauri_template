// Turns app.toml into the configuration of Tauri. Nothing is written into the
// project: the result goes to the CLI with `--config`.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
export const DESKTOP = join(ROOT, 'desktop');

// Permissions of the main window for each optional plugin. Functions that the
// Rust part performs itself (updates, autostart, shortcuts) need none.
const FEATURES = {
  tray: [],
  autostart: [],
  'global-shortcut': [],
  updater: [],
  notification: [
    'notification:allow-is-permission-granted',
    'notification:allow-request-permission',
    'notification:allow-notify',
  ],
  dialog: ['dialog:allow-open', 'dialog:allow-save', 'dialog:allow-message'],
  // Only the data folder of the app. A file chosen in a dialog is added by Tauri.
  fs: ['fs:default'],
  process: ['process:allow-restart', 'process:allow-exit'],
  os: ['os:default'],
  clipboard: ['clipboard-manager:allow-read-text', 'clipboard-manager:allow-write-text'],
  'deep-link': ['deep-link:default'],
  cli: ['cli:default'],
  // `http` reaches nothing until `security.permissions` names the addresses.
  http: ['http:default'],
  websocket: ['websocket:default'],
  upload: ['upload:default'],
  sql: ['sql:default', 'sql:allow-execute'],
  stronghold: ['stronghold:default'],
  // Programs must be listed one by one in `security.permissions`.
  shell: [],
  localhost: [],
  files: [],
  'drag-out': [],
  network: ['network:default'],
};

const SCHEMA = {
  features: 'array',
  app: {
    id: 'string',
    name: 'string',
    version: 'string',
    publisher: 'string',
    description: 'string',
    category: 'string',
    icons: 'string',
  },
  window: {
    size: 'array',
    min_size: 'array',
    style: ['auto', 'fluent', 'breeze', 'adwaita'],
    material: ['mica', 'acrylic', 'tabbed', 'none'],
    shortcut: 'string',
    close_to_tray: 'boolean',
    in_tray: ['keep', 'suspend', 'unload'],
    'drop?': ['files', 'page'],
    'extra?': 'object',
  },
  'actions?': 'array',
  frontend: {
    mode: ['static', 'backend'],
    'dist?': 'string',
    'dev_url?': 'string',
    'dev?': 'object',
    'build?': 'object',
  },
  backend: {
    mode: ['process', 'remote', 'none'],
    'url?': 'string',
    'health?': 'string',
    'events?': 'string',
    'shutdown?': 'string',
    'actions?': 'string',
    'start_timeout_seconds?': 'number',
    'dev?': 'object',
    'release?': 'object',
    'build?': 'object',
    'workers?': 'object',
  },
  updates: { endpoint: 'string', 'beta_endpoint?': 'string', pubkey: 'string' },
  integration: { url_schemes: 'array', file_associations: 'array' },
  security: { connect: 'array', images: 'array', permissions: 'array', 'files?': 'array' },
  'limits?': { 'installer_mb?': 'number', 'page_script_kb?': 'number' },
  'cli?': 'object',
};

function kind(value) {
  return Array.isArray(value) ? 'array' : typeof value;
}

function check(value, schema, path, errors) {
  if (typeof schema === 'string') {
    if (kind(value) !== schema) errors.push(`${path} must be of type ${schema}`);
    return;
  }
  if (Array.isArray(schema)) {
    if (!schema.includes(value)) errors.push(`${path} must be one of: ${schema.join(', ')}`);
    return;
  }
  if (kind(value) !== 'object') {
    errors.push(`[${path}] is missing`);
    return;
  }
  const known = new Map(Object.entries(schema).map(([key, type]) => [key.replace('?', ''), type]));
  for (const key of Object.keys(value)) {
    if (!known.has(key)) errors.push(`${path ? `${path}.` : ''}${key} is not a known setting`);
  }
  for (const key of Object.keys(schema)) {
    const name = key.replace('?', '');
    const full = path ? `${path}.${name}` : name;
    if (value[name] !== undefined) check(value[name], schema[key], full, errors);
    else if (!key.endsWith('?')) errors.push(`${full} is missing`);
  }
}

function isLocal(url) {
  return ['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname);
}

function checkUrl(text, name, errors) {
  try {
    const url = new URL(text);
    // Tokens and updates go over plain HTTP only inside this computer.
    if (url.protocol === 'https:' || (url.protocol === 'http:' && isLocal(url))) return url;
  } catch {
    // Reported below together with the wrong protocol.
  }
  errors.push(`${name} must start with https:// (http:// is allowed only for this computer)`);
  return undefined;
}

function checkActions(actions, errors) {
  const seen = new Set();
  for (const { id, title, in: places, ...rest } of actions) {
    const name = `actions: ${id}`;
    if (!/^[a-z0-9-]+$/i.test(id ?? '')) {
      errors.push('actions: id must have only letters, digits, and dashes');
    }
    if (seen.has(id)) errors.push(`${name} is there twice`);
    seen.add(id);
    // A line break would add a line of its own to the menu file of Linux.
    if (!title?.en || Object.values(title).some((text) => /[\r\n]/.test(text))) {
      errors.push(`${name} needs title.en in one line`);
    }
    if (!places?.length || places.some((place) => !['tray', 'icon'].includes(place))) {
      errors.push(`${name}.in must have "tray", "icon", or both`);
    }
    for (const key of Object.keys(rest)) errors.push(`${name}.${key} is not a known setting`);
  }
}

function checkWorkers(backend, errors) {
  const workers = Object.entries(backend.workers ?? {});
  if (workers.length && backend.mode !== 'process') {
    errors.push('backend.workers needs backend.mode = "process"');
  }
  for (const [name, worker] of workers) {
    // The name is also the name of a folder and of a log file.
    if (!/^[a-z0-9-]+$/i.test(name) || ['app', 'backend'].includes(name.toLowerCase())) {
      errors.push(
        `backend.workers.${name}: use letters, digits, and dashes, but not "app" or "backend"`,
      );
    }
    for (const step of ['dev', 'release']) {
      if (!worker[step]?.program) errors.push(`backend.workers.${name}.${step}.program is missing`);
    }
  }
}

export function validate(app) {
  const errors = [];
  check(app, SCHEMA, '', errors);
  if (errors.length) return errors;

  for (const feature of app.features) {
    if (feature === 'in-app-review') {
      errors.push('in-app-review works only on iOS and Android, remove it from features');
    } else if (!Object.hasOwn(FEATURES, feature)) {
      errors.push(`features: ${feature} is unknown`);
    }
  }
  if (!/^[a-z0-9-]+(\.[a-z0-9-]+)+$/i.test(app.app.id)) {
    errors.push('app.id must look like com.company.product');
  }
  if (app.app.id.endsWith('.app')) errors.push('app.id must not end with .app');
  if (!/^\d+\.\d+\.\d+$/.test(app.app.version)) {
    errors.push('app.version must be three numbers, such as 1.2.3 (.msi accepts nothing else)');
  }
  if (!app.app.name.trim() || /[<>:"/\\|?*]/.test(app.app.name)) {
    errors.push('app.name is empty or has characters that file names do not allow');
  }

  const { frontend, backend, updates } = app;
  if (frontend.mode === 'static' && !frontend.dist) errors.push('frontend.dist is missing');
  if (frontend.mode === 'backend' && backend.mode === 'none') {
    errors.push('frontend.mode = "backend" needs a backend');
  }
  if (backend.mode === 'remote') checkUrl(backend.url, 'backend.url', errors);
  if (backend.mode === 'process') {
    if (!backend.dev?.program) errors.push('backend.dev.program is missing');
    if (!backend.release?.program) errors.push('backend.release.program is missing');
  }
  if (backend.mode !== 'none' && !backend.health) errors.push('backend.health is missing');
  checkWorkers(backend, errors);
  checkActions(app.actions ?? [], errors);
  for (const key of ['health', 'events', 'shutdown', 'actions']) {
    if (backend[key] && !backend[key].startsWith('/'))
      errors.push(`backend.${key} must start with /`);
  }
  if (Boolean(updates.endpoint) !== Boolean(updates.pubkey)) {
    errors.push('updates.endpoint and updates.pubkey must be set together');
  }
  if (updates.endpoint) checkUrl(updates.endpoint, 'updates.endpoint', errors);
  if (updates.beta_endpoint) {
    checkUrl(updates.beta_endpoint, 'updates.beta_endpoint', errors);
    if (!updates.endpoint) errors.push('updates.beta_endpoint needs updates.endpoint');
  }
  if (app.integration.url_schemes.length && !app.features.includes('deep-link')) {
    errors.push('integration.url_schemes needs the feature "deep-link"');
  }
  if (app.cli && !app.features.includes('cli')) errors.push('[cli] needs the feature "cli"');
  return errors;
}

export function load(folder = ROOT) {
  const file = join(folder, 'app.toml');
  const app = parse(readFileSync(file, 'utf8'));
  const errors = validate(app);
  if (errors.length) throw new Error(`${file}:\n  ${errors.join('\n  ')}`);
  return app;
}

export function binaryName(app) {
  return app.app.id.split('.').at(-1).toLowerCase();
}

/** The updater accepts only packages signed with the private key. */
export function signsUpdates(app, env = process.env) {
  return Boolean(
    app.features.includes('updater') && app.updates.endpoint && env.TAURI_SIGNING_PRIVATE_KEY,
  );
}

function contentPolicy(app) {
  const { backend, frontend, security } = app;
  const connect = ["'self'", 'ipc:', 'http://ipc.localhost', ...security.connect];
  const images = ["'self'", 'data:', 'blob:', ...security.images];
  if (frontend.mode === 'static' && backend.mode === 'process') {
    connect.push('http://127.0.0.1:*', 'ws://127.0.0.1:*');
    images.push('http://127.0.0.1:*');
  }
  if (frontend.mode === 'static' && backend.mode === 'remote') {
    const { origin } = new URL(backend.url);
    connect.push(origin, origin.replace(/^http/, 'ws'));
    images.push(origin);
  }
  if (app.features.includes('files')) {
    // The address of local files is the first one on Linux, the second on Windows.
    for (const list of [connect, images]) list.push('asset:', 'http://asset.localhost');
  }
  return {
    'default-src': "'self'",
    'connect-src': connect.join(' '),
    'img-src': images.join(' '),
    'media-src': images.join(' '),
    'font-src': "'self' data:",
    'style-src': "'self'",
    'script-src': "'self'",
    'object-src': "'none'",
    'base-uri': "'none'",
    'form-action': "'self'",
    'frame-ancestors': "'none'",
  };
}

function capabilities(app) {
  const folder = join(DESKTOP, 'capabilities');
  const list = readdirSync(folder)
    .filter((name) => name.endsWith('.json'))
    .map((name) => JSON.parse(readFileSync(join(folder, name), 'utf8')));
  const main = list.find((item) => item.identifier === 'main');
  main.permissions.push(
    ...app.features.flatMap((feature) => FEATURES[feature]),
    ...app.security.permissions,
  );
  const remote = [];
  // Pages of the backend are not a part of the program, so Tauri asks to name
  // them. The window itself never leaves the one address of the backend.
  if (app.frontend.mode === 'backend') {
    remote.push(
      app.backend.mode === 'remote' ? `${new URL(app.backend.url).origin}/*` : 'http://127.0.0.1:*',
    );
  }
  if (app.features.includes('localhost')) remote.push('http://localhost:*');
  return list.map(({ $schema: _schema, ...item }) =>
    remote.length ? { ...item, remote: { urls: remote } } : item,
  );
}

function command(folder, step) {
  return step ? { script: step.run, cwd: resolve(folder, step.dir ?? '.') } : undefined;
}

const DESKTOP_ENTRY = `[Desktop Entry]
Categories={{categories}}
{{#if comment}}
Comment={{comment}}
{{/if}}
Exec={{exec}}{{exec_arg}}
StartupWMClass={{exec}}
Icon={{icon}}
Name={{name}}
Terminal=false
Type=Application
{{#if mime_type}}
MimeType={{mime_type}}
{{/if}}
`;

/** The menu file of Linux with the actions, or nothing if there are none. */
export function desktopEntry(app) {
  const actions = (app.actions ?? []).filter((action) => action.in.includes('icon'));
  if (!actions.length) return undefined;
  const groups = actions.map(({ id, title: { en, ...others } }) => {
    const names = Object.entries(others).map(([language, text]) => `Name[${language}]=${text}\n`);
    return `\n[Desktop Action ${id}]\nName=${en}\n${names.join('')}Exec={{exec}} --action=${id}\n`;
  });
  return `${DESKTOP_ENTRY}Actions=${actions.map(({ id }) => `${id};`).join('')}\n${groups.join('')}`;
}

/**
 * @param {object} app the content of app.toml
 * @param {string} folder the folder of app.toml
 * @param {{ bundle?: boolean, signed?: boolean, desktopTemplate?: string }} options
 *   `bundle` adds the packaged backend, `desktopTemplate` is the file with `desktopEntry`
 */
export function tauriConfig(app, folder, { bundle = false, signed = false, desktopTemplate } = {}) {
  const inDesktop = (path) => relative(DESKTOP, resolve(folder, path)).replaceAll('\\', '/') || '.';
  const { frontend, backend, integration, updates } = app;
  const isStatic = frontend.mode === 'static';

  const resources = {};
  if (bundle && backend.mode === 'process') {
    const parts = [['backend/', backend.release.bundle]];
    for (const [name, { release }] of Object.entries(backend.workers ?? {})) {
      parts.push([`workers/${name}/`, release.bundle]);
    }
    for (const [target, path] of parts.filter(([, source]) => source)) {
      const source = resolve(folder, path);
      if (!existsSync(source)) {
        throw new Error(`${source} does not exist. Build the backend first, see README.md`);
      }
      resources[`${inDesktop(path)}/`] = target;
    }
  }

  const icons = inDesktop(app.app.icons);
  const plugins = {};
  if (app.features.includes('updater') && updates.endpoint) {
    plugins.updater = {
      endpoints: [updates.endpoint],
      pubkey: updates.pubkey,
      dangerousInsecureTransportProtocol: updates.endpoint.startsWith('http://'),
      windows: { installMode: 'passive' },
    };
  }
  if (app.features.includes('cli') && app.cli) plugins.cli = app.cli;
  if (integration.url_schemes.length) {
    plugins['deep-link'] = { desktop: { schemes: integration.url_schemes } };
  }

  return {
    productName: app.app.name,
    mainBinaryName: binaryName(app),
    version: app.app.version,
    identifier: app.app.id,
    build: {
      frontendDist: isStatic ? inDesktop(frontend.dist) : 'loading',
      devUrl: isStatic ? frontend.dev_url : undefined,
      beforeDevCommand: command(folder, frontend.dev),
      beforeBuildCommand: command(folder, frontend.build),
      features: app.features,
    },
    app: {
      security: {
        csp: contentPolicy(app),
        capabilities: capabilities(app),
        // `enable` would make the CLI rewrite Cargo.toml. The feature "files"
        // turns the same protocol on.
        assetProtocol: { enable: false, scope: app.security.files ?? [] },
      },
    },
    bundle: {
      publisher: app.app.publisher,
      shortDescription: app.app.description,
      category: app.app.category,
      createUpdaterArtifacts: signed,
      icon: ['32x32.png', '128x128.png', '128x128@2x.png', 'icon.ico', 'icon.png'].map(
        (name) => `${icons}/${name}`,
      ),
      resources,
      fileAssociations: integration.file_associations.map(({ ext, name, mime }) => ({
        ext,
        name,
        mimeType: mime,
        role: 'Editor',
      })),
      linux: { deb: { desktopTemplate }, rpm: { desktopTemplate } },
    },
    plugins,
  };
}
