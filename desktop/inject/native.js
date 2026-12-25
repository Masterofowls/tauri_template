// Runs in every window before its page, whatever framework the page uses.
// It gives the page the look of the system, takes away what belongs to a
// browser, and offers `window.desktop`.
(() => {
  const { invoke, transformCallback, convertFileSrc } = window.__TAURI_INTERNALS__;
  let state = window.__DESKTOP_STATE__;
  delete window.__DESKTOP_STATE__;
  const listeners = new Set();
  const dark = matchMedia('(prefers-color-scheme: dark)');

  function on(event, handler) {
    const registered = invoke('plugin:event|listen', {
      event,
      target: { kind: 'Any' },
      handler: transformCallback((message) => handler(message.payload)),
    });
    return () => {
      registered.then((eventId) => {
        window.__TAURI_EVENT_PLUGIN_INTERNALS__?.unregisterListener(event, eventId);
        return invoke('plugin:event|unlisten', { event, eventId });
      });
    };
  }

  // --- Look -----------------------------------------------------------------

  function applyLook() {
    const root = document.documentElement;
    const { theme } = state.settings;
    root.dataset.style = state.style;
    root.dataset.theme = theme === 'system' ? (dark.matches ? 'dark' : 'light') : theme;
    root.toggleAttribute('data-backdrop', state.backdrop && state.style === 'fluent');
    for (const name of ['light', 'dark']) {
      const color = state.accent?.[name];
      if (color) {
        root.style.setProperty(`--system-accent-${name}`, color.fill);
        root.style.setProperty(`--system-on-accent-${name}`, color.text);
      }
    }
  }

  function update(changes) {
    state = { ...state, ...changes };
    applyLook();
    for (const listener of listeners) listener(state);
  }

  if (document.documentElement) {
    applyLook();
  } else {
    // The page has not even begun yet.
    new MutationObserver((_, observer) => {
      if (document.documentElement) {
        observer.disconnect();
        applyLook();
      }
    }).observe(document, { childList: true });
  }
  dark.addEventListener('change', applyLook);
  on('desktop-state', update);
  on('backend-status', (backend) => update({ backend }));
  // A reloaded page starts with the state of the first load.
  invoke('desktop_state').then(update);

  // --- Nothing of a browser -------------------------------------------------

  const editable = 'input, textarea, [contenteditable=""], [contenteditable="true"]';

  addEventListener('contextmenu', (event) => {
    // The page has shown its own menu.
    if (event.defaultPrevented) return;
    const field = event.target.closest?.(editable);
    // The menu of WebKitGTK is already the one of the system.
    if (field && state.platform !== 'windows') return;
    event.preventDefault();
    if (field || String(getSelection())) invoke('show_edit_menu', { editable: Boolean(field) });
  });

  const withCtrl = new Set(['r', 'p', 's', 'u', 'g', 'j', 'f', 'h', 'd', 'n', 't', 'w', 'o']);
  const zoom = new Set(['+', '-', '=', '0']);
  const alone = new Set(['F3', 'F5', 'F7']);
  addEventListener('keydown', (event) => {
    if (state.dev) return;
    const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
    const letter = /^Key([A-Z])$/.exec(event.code)?.[1].toLowerCase() ?? key;
    const isBrowsers =
      alone.has(key) ||
      (event.ctrlKey && !event.altKey && (withCtrl.has(letter) || zoom.has(key))) ||
      (event.altKey && (key === 'ArrowLeft' || key === 'ArrowRight'));
    // Only the action of the browser is cancelled. The page still gets the key.
    if (isBrowsers) event.preventDefault();
  });
  addEventListener(
    'wheel',
    (event) => {
      if (event.ctrlKey) event.preventDefault();
    },
    { passive: false },
  );
  // Side buttons of the mouse go back and forward, the wheel button scrolls.
  addEventListener('mouseup', (event) => {
    if (event.button > 2) event.preventDefault();
  });
  addEventListener('mousedown', (event) => {
    if (event.button === 1) event.preventDefault();
  });
  addEventListener('dragstart', (event) => {
    if (!event.target.closest?.('[draggable="true"]')) event.preventDefault();
  });

  for (const type of ['click', 'auxclick']) {
    addEventListener(type, (event) => {
      const link = event.target.closest?.('a[href]');
      if (!link || event.defaultPrevented) return;
      if (link.origin !== location.origin) {
        event.preventDefault();
        invoke('open_external', { url: link.href });
      } else if (type === 'auxclick' || event.ctrlKey || event.shiftKey) {
        // There are no tabs here.
        event.preventDefault();
      }
    });
  }

  // --- Menu, actions, files -------------------------------------------------

  /** What the items of the open menu do, by their number. */
  let commands = [];
  on('menu', (id) => commands[id]?.());

  function describe(item) {
    if (item === 'separator') return { kind: 'separator' };
    const { label, items, disabled = false, checked, run = () => {} } = item;
    if (items) return { kind: 'submenu', label, items: items.map(describe) };
    const id = String(commands.push(run) - 1);
    return { kind: 'command', id, label, disabled, checked };
  }

  /** An action may come before the page: a menu can start the whole program. */
  function onAction(handler) {
    const take = async () => {
      for (const action of await invoke('take_actions')) handler(action);
    };
    const stop = on('action', take);
    take();
    return stop;
  }

  function onFiles(handler) {
    const at = ({ x, y }) => ({ x: x / devicePixelRatio, y: y / devicePixelRatio });
    const stops = [
      on('tauri://drag-enter', ({ paths, position }) =>
        handler({ type: 'enter', paths, position: at(position) }),
      ),
      on('tauri://drag-over', ({ position }) => handler({ type: 'over', position: at(position) })),
      on('tauri://drag-leave', () => handler({ type: 'leave' })),
      on('tauri://drag-drop', ({ paths, position }) =>
        handler({ type: 'drop', paths, position: at(position) }),
      ),
    ];
    return () => stops.forEach((stop) => stop());
  }

  // --- API ------------------------------------------------------------------

  window.desktop = Object.freeze({
    getState: () => state,
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    on,
    connection: () => invoke('backend_connection'),
    async fetch(path, init = {}) {
      const connection = await invoke('backend_connection');
      if (!connection) throw new Error('The backend is not running');
      const headers = new Headers(init.headers);
      if (connection.token) headers.set('Authorization', `Bearer ${connection.token}`);
      return fetch(connection.url + path, { ...init, headers });
    },
    restartBackend: () => invoke('restart_backend'),
    openLogFolder: () => invoke('open_log_folder'),
    saveSettings: (changes) =>
      invoke('save_settings', { settings: { ...state.settings, ...changes } }),
    setAutostart: (enabled) => invoke('set_autostart', { enabled }),
    openWindow: (name) => invoke('open_window', { name }),
    openExternal: (url) => invoke('open_external', { url }),
    notify: (title, body = '', options = {}) =>
      invoke('notify', { notification: { ...options, title, body } }),
    onAction,
    onFiles,
    fileUrl: (path) => convertFileSrc(path, 'asset'),
    dragFiles: (paths) => invoke('drag_files', { paths }),
    setBadge: (count) => invoke('set_badge', { count }),
    setProgress: (percent, kind = 'normal') => invoke('set_progress', { percent, kind }),
    showMenu(items, position = null) {
      commands = [];
      return invoke('show_menu', { items: items.map(describe), position });
    },
    takeOpened: () => invoke('take_opened'),
    checkUpdate: () => invoke('check_update'),
    installUpdate(onProgress = () => {}) {
      const id = transformCallback(({ message, end }) => {
        if (!end) onProgress(message);
      });
      return invoke('install_update', { onProgress: `__CHANNEL__:${id}` });
    },
  });
})();
