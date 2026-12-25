import { beforeEach, describe, expect, it, vi } from 'vitest';

const listenForever = window.addEventListener.bind(window);
const invoke = vi.fn();
let callbacks;
let waiting = [];
let controller;

const state = {
  platform: 'windows',
  dev: false,
  style: 'fluent',
  backdrop: true,
  accent: {
    light: { fill: '#005fb8', text: '#ffffff' },
    dark: { fill: '#60cdff', text: '#000000' },
  },
  settings: { theme: 'dark', closeToTray: false },
  backend: { state: 'starting' },
};

/** Runs the script as WebView2 does, once for each page. */
async function open(changes = {}) {
  controller?.abort();
  controller = new AbortController();
  const { signal } = controller;
  callbacks = [];
  invoke.mockImplementation(async (command) => {
    if (command === 'desktop_state') return {};
    if (command === 'take_actions') return waiting.splice(0);
    if (command === 'backend_connection') return { url: 'http://127.0.0.1:5000', token: 't' };
    return callbacks.length;
  });
  window.__TAURI_INTERNALS__ = {
    invoke,
    transformCallback: (callback) => callbacks.push(callback),
    convertFileSrc: (path, scheme) => `http://${scheme}.localhost/${encodeURIComponent(path)}`,
  };
  window.__DESKTOP_STATE__ = { ...state, ...changes };
  delete window.desktop;
  // Listeners of the page before would otherwise answer too.
  const listen = (type, handler, options) => listenForever(type, handler, { ...options, signal });
  vi.stubGlobal('addEventListener', listen);
  vi.resetModules();
  await import('./native.js');
}

/** Sends an event as Rust does. */
function emit(event, payload) {
  for (const [command, options] of invoke.mock.calls) {
    if (command === 'plugin:event|listen' && options.event === event) {
      callbacks[options.handler - 1]({ payload });
    }
  }
}

const root = document.documentElement;
const press = (init, target = document.body) => {
  const event = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init });
  target.dispatchEvent(event);
  return event.defaultPrevented;
};
const mouse = (type, target, init = {}) => {
  const event = new MouseEvent(type, { bubbles: true, cancelable: true, ...init });
  target.dispatchEvent(event);
  return event.defaultPrevented;
};

beforeEach(() => {
  invoke.mockReset();
  document.body.innerHTML =
    '<p>text</p><input /><a href="/in">in</a><a href="https://example.com/">out</a>';
});

describe('look', () => {
  it('is set before the page and follows the settings', async () => {
    await open();
    expect(root.dataset).toMatchObject({ style: 'fluent', theme: 'dark', backdrop: '' });
    expect(root.style.getPropertyValue('--system-accent-dark')).toBe('#60cdff');
    expect(window.__DESKTOP_STATE__).toBeUndefined();
    const listener = vi.fn();
    window.desktop.subscribe(listener);
    callbacks[0]({ payload: { ...state, style: 'breeze', settings: { theme: 'system' } } });
    expect(root.dataset).toMatchObject({ style: 'breeze', theme: 'light' });
    expect(root).not.toHaveAttribute('data-backdrop');
    expect(listener).toHaveBeenCalledOnce();
    callbacks[1]({ payload: { state: 'ready' } });
    expect(window.desktop.getState().backend.state).toBe('ready');
  });
});

describe('browser functions', () => {
  it('are off for the page but not for text fields', async () => {
    await open();
    expect(press({ key: 'F5', code: 'F5' })).toBe(true);
    expect(press({ key: 'r', code: 'KeyR', ctrlKey: true })).toBe(true);
    // The same key with the Russian layout.
    expect(press({ key: 'к', code: 'KeyR', ctrlKey: true })).toBe(true);
    expect(press({ key: '+', code: 'Equal', ctrlKey: true })).toBe(true);
    expect(press({ key: 'ArrowLeft', code: 'ArrowLeft', altKey: true })).toBe(true);
    expect(press({ key: 'c', code: 'KeyC', ctrlKey: true })).toBe(false);
    expect(press({ key: 'Tab', code: 'Tab' })).toBe(false);
    const wheel = new WheelEvent('wheel', { bubbles: true, cancelable: true, ctrlKey: true });
    document.body.dispatchEvent(wheel);
    expect(wheel.defaultPrevented).toBe(true);
  });

  it('stay on during development', async () => {
    await open({ dev: true });
    expect(press({ key: 'F5', code: 'F5' })).toBe(false);
  });

  it('give way to the menu of the system', async () => {
    await open();
    expect(mouse('contextmenu', document.querySelector('p'))).toBe(true);
    expect(invoke).not.toHaveBeenCalledWith('show_edit_menu', expect.anything());
    expect(mouse('contextmenu', document.querySelector('input'))).toBe(true);
    expect(invoke).toHaveBeenCalledWith('show_edit_menu', { editable: true });
    await open({ platform: 'linux' });
    expect(mouse('contextmenu', document.querySelector('input'))).toBe(false);
  });
});

describe('links', () => {
  it('to other sites open in the browser of the user', async () => {
    await open();
    const [inside, outside] = document.querySelectorAll('a');
    expect(mouse('click', outside)).toBe(true);
    expect(invoke).toHaveBeenCalledWith('open_external', { url: 'https://example.com/' });
    expect(mouse('click', inside, { ctrlKey: true })).toBe(true);
    // jsdom cannot open pages, so the click is stopped only after the check.
    let prevented;
    const stop = (event) => {
      prevented = event.defaultPrevented;
      event.preventDefault();
    };
    window.addEventListener('click', stop, { once: true });
    mouse('click', inside);
    expect(prevented).toBe(false);
  });
});

describe('desktop', () => {
  it('adds the address and the token to a request', async () => {
    const send = vi.spyOn(globalThis, 'fetch').mockResolvedValue(new Response('ok'));
    await open();
    await window.desktop.fetch('/api', { method: 'POST' });
    const [url, init] = send.mock.calls[0];
    expect(url).toBe('http://127.0.0.1:5000/api');
    expect(init.method).toBe('POST');
    expect(init.headers.get('Authorization')).toBe('Bearer t');
    invoke.mockResolvedValue(null);
    await expect(window.desktop.fetch('/api')).rejects.toThrow('not running');
  });

  it('saves only what has changed', async () => {
    await open();
    await window.desktop.saveSettings({ closeToTray: true });
    expect(invoke).toHaveBeenCalledWith('save_settings', {
      settings: { theme: 'dark', closeToTray: true },
    });
  });

  it('reports the progress of an update', async () => {
    await open();
    const progress = vi.fn();
    await window.desktop.installUpdate(progress);
    const id = callbacks.length;
    expect(invoke).toHaveBeenCalledWith('install_update', { onProgress: `__CHANNEL__:${id}` });
    callbacks[id - 1]({ message: 30, index: 0 });
    callbacks[id - 1]({ end: true, index: 1 });
    expect(progress).toHaveBeenCalledExactlyOnceWith(30);
  });

  it('sends a notification with buttons', async () => {
    await open();
    await window.desktop.notify('Anna', 'Hi', {
      id: '7',
      buttons: [{ id: 'read', label: 'Read' }],
    });
    expect(invoke).toHaveBeenCalledWith('notify', {
      notification: {
        title: 'Anna',
        body: 'Hi',
        id: '7',
        buttons: [{ id: 'read', label: 'Read' }],
      },
    });
  });

  it('gives actions from before the page and later ones, each once', async () => {
    waiting = [{ id: 'new' }];
    await open();
    const handler = vi.fn();
    window.desktop.onAction(handler);
    await vi.waitFor(() => expect(handler).toHaveBeenCalledExactlyOnceWith({ id: 'new' }));
    waiting = [{ id: 'reply', text: 'ok' }];
    emit('action');
    await vi.waitFor(() => expect(handler).toHaveBeenCalledTimes(2));
    expect(handler).toHaveBeenLastCalledWith({ id: 'reply', text: 'ok' });
  });

  it('runs the chosen item of the last menu', async () => {
    await open();
    const [first, second] = [vi.fn(), vi.fn()];
    await window.desktop.showMenu([{ label: 'Old', run: vi.fn() }]);
    await window.desktop.showMenu([
      { label: 'Open', run: first },
      'separator',
      { label: 'Sort', items: [{ label: 'By name', checked: true, run: second }] },
    ]);
    expect(invoke).toHaveBeenLastCalledWith('show_menu', {
      position: null,
      items: [
        { kind: 'command', id: '0', label: 'Open', disabled: false, checked: undefined },
        { kind: 'separator' },
        {
          kind: 'submenu',
          label: 'Sort',
          items: [{ kind: 'command', id: '1', label: 'By name', disabled: false, checked: true }],
        },
      ],
    });
    emit('menu', '1');
    expect(second).toHaveBeenCalledOnce();
    expect(first).not.toHaveBeenCalled();
  });

  it('reports dropped files in the pixels of the page', async () => {
    vi.stubGlobal('devicePixelRatio', 2);
    await open();
    const handler = vi.fn();
    window.desktop.onFiles(handler);
    emit('tauri://drag-enter', { paths: ['C:\\a.txt'], position: { x: 20, y: 40 } });
    emit('tauri://drag-over', { position: { x: 22, y: 40 } });
    emit('tauri://drag-leave', null);
    emit('tauri://drag-drop', { paths: ['C:\\a.txt'], position: { x: 20, y: 40 } });
    expect(handler.mock.calls.map(([event]) => event)).toEqual([
      { type: 'enter', paths: ['C:\\a.txt'], position: { x: 10, y: 20 } },
      { type: 'over', position: { x: 11, y: 20 } },
      { type: 'leave' },
      { type: 'drop', paths: ['C:\\a.txt'], position: { x: 10, y: 20 } },
    ]);
    vi.unstubAllGlobals();
  });

  it('passes the rest on to the program', async () => {
    await open();
    expect(window.desktop.fileUrl('C:\\a b.txt')).toBe('http://asset.localhost/C%3A%5Ca%20b.txt');
    await window.desktop.dragFiles(['C:\\a.txt']);
    expect(invoke).toHaveBeenLastCalledWith('drag_files', { paths: ['C:\\a.txt'] });
    await window.desktop.setBadge(3);
    expect(invoke).toHaveBeenLastCalledWith('set_badge', { count: 3 });
    await window.desktop.setProgress(null);
    expect(invoke).toHaveBeenLastCalledWith('set_progress', { percent: null, kind: 'normal' });
  });

  it('stops listening', async () => {
    await open();
    const stop = window.desktop.on('opened', vi.fn());
    stop();
    await vi.waitFor(() =>
      expect(invoke).toHaveBeenCalledWith(
        'plugin:event|unlisten',
        expect.objectContaining({ event: 'opened' }),
      ),
    );
  });
});
