export type Style = 'fluent' | 'breeze' | 'adwaita';
export type Theme = 'light' | 'dark';
export type Language = 'en' | 'ru';

export interface Settings {
  theme: 'system' | Theme;
  style: 'auto' | Style;
  language: 'system' | Language;
  closeToTray: boolean;
  shortcut: boolean;
  checkUpdates: boolean;
  channel: 'stable' | 'beta';
}

export type BackendStatus =
  | { state: 'off' | 'starting' | 'ready' }
  | { state: 'restarting' | 'failed'; code: 'notStarted' | 'exited' | 'timeout'; detail: string };

export interface DesktopState {
  name: string;
  version: string;
  /** `main` or a name from `[window.extra]` in app.toml. */
  window: string;
  platform: 'windows' | 'linux' | 'browser';
  dev: boolean;
  style: Style;
  backdrop: boolean;
  language: Language;
  settings: Settings;
  /** `null` when the program was built without autostart. */
  autostart: boolean | null;
  shortcut: string;
  /** `false` when another program or Wayland does not give the shortcut. */
  shortcutWorks: boolean;
  hasTray: boolean;
  canUpdate: boolean;
  /** Test versions are offered: `updates.beta_endpoint` in app.toml. */
  hasBeta: boolean;
  backendMode: 'process' | 'remote' | 'none';
  backend: BackendStatus;
}

export interface Connection {
  url: string;
  /** Goes into the header `Authorization: Bearer`. */
  token: string;
}

export interface NewVersion {
  version: string;
  notes: string | null;
}

export interface NotificationOptions {
  /** Comes back with the action, for example the number of a chat. */
  id?: string;
  buttons?: { id: string; label: string }[];
  /** A field for an answer. On Linux it is a button that opens the window. */
  reply?: { id: string; label: string; placeholder?: string };
}

export interface Action {
  /** From `[[actions]]`, from a button, or `open` for a click on a notification. */
  id: string;
  text: string | null;
  notification: string | null;
}

export type MenuItem =
  | 'separator'
  | { label: string; run?: () => void; disabled?: boolean; checked?: boolean }
  | { label: string; items: MenuItem[] };

export interface Position {
  x: number;
  y: number;
}

export type FilesEvent =
  | { type: 'enter' | 'drop'; paths: string[]; position: Position }
  | { type: 'over'; position: Position }
  | { type: 'leave' };

/** `window.desktop`, made by `desktop/inject/native.js` in every page. */
export interface Desktop {
  getState(): DesktopState;
  subscribe(listener: () => void): () => void;
  /** Events: `opened`, `update-available`, and your own from Rust. */
  on<T>(event: string, handler: (payload: T) => void): () => void;
  /** `null` while the backend is not ready. */
  connection(): Promise<Connection | null>;
  /** `fetch` with the address and the token of the backend. */
  fetch(path: string, init?: RequestInit): Promise<Response>;
  restartBackend(): Promise<void>;
  openLogFolder(): Promise<void>;
  saveSettings(changes: Partial<Settings>): Promise<void>;
  setAutostart(enabled: boolean): Promise<void>;
  openWindow(name: string): Promise<void>;
  openExternal(url: string): Promise<void>;
  notify(title: string, body?: string, options?: NotificationOptions): Promise<void>;
  /** Own commands from the menus of the icons, and buttons of notifications. */
  onAction(handler: (action: Action) => void): () => void;
  /** Files dragged over the window. Needs `window.drop = "files"`. */
  onFiles(handler: (event: FilesEvent) => void): () => void;
  /** An address for `img`, `video`, or `fetch` that reads the file in parts. */
  fileUrl(path: string): string;
  /** Call it in `dragstart` after `preventDefault()`. */
  dragFiles(paths: string[]): Promise<void>;
  /** The number on the icon in the taskbar. Zero takes it away. */
  setBadge(count: number): Promise<void>;
  /** The bar on the icon in the taskbar. `null` takes it away. */
  setProgress(percent: number | null, kind?: 'normal' | 'paused' | 'error' | 'busy'): Promise<void>;
  /** A menu of the system, under the pointer unless `position` is given. */
  showMenu(items: MenuItem[], position?: Position): Promise<void>;
  /** Files and links the program was asked to open since the last call. */
  takeOpened(): Promise<string[]>;
  checkUpdate(): Promise<NewVersion | null>;
  installUpdate(onProgress?: (percent: number) => void): Promise<void>;
}

declare global {
  interface Window {
    desktop?: Desktop;
  }
}

/** Enough for the page to open in a browser, where nothing of this exists. */
export function browserDesktop(): Desktop {
  let state: DesktopState = {
    name: document.title,
    version: '',
    window: 'main',
    platform: 'browser',
    dev: true,
    style: 'fluent',
    backdrop: false,
    language: navigator.language.startsWith('ru') ? 'ru' : 'en',
    settings: {
      theme: 'system',
      style: 'auto',
      language: 'system',
      closeToTray: false,
      shortcut: false,
      checkUpdates: false,
      channel: 'stable',
    },
    autostart: null,
    shortcut: '',
    shortcutWorks: false,
    hasTray: false,
    canUpdate: false,
    hasBeta: false,
    backendMode: 'none',
    backend: { state: 'off' },
  };
  const listeners = new Set<() => void>();
  const system: Theme = globalThis.matchMedia?.('(prefers-color-scheme: dark)').matches
    ? 'dark'
    : 'light';
  const applyLook = () => {
    const { style, theme, language } = state.settings;
    document.documentElement.dataset.style = style === 'auto' ? 'fluent' : style;
    document.documentElement.dataset.theme = theme === 'system' ? system : theme;
    if (language !== 'system') state = { ...state, language };
  };
  applyLook();
  const unavailable = async () => {
    throw new Error('Available only in the desktop program');
  };
  return {
    getState: () => state,
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    on: () => () => {},
    connection: async () => null,
    fetch: unavailable,
    restartBackend: unavailable,
    openLogFolder: unavailable,
    async saveSettings(changes) {
      state = { ...state, settings: { ...state.settings, ...changes } };
      applyLook();
      for (const listener of listeners) listener();
    },
    setAutostart: unavailable,
    openWindow: unavailable,
    async openExternal(url) {
      window.open(url, '_blank', 'noopener');
    },
    notify: unavailable,
    onAction: () => () => {},
    onFiles: () => () => {},
    fileUrl: (path) => path,
    dragFiles: unavailable,
    setBadge: unavailable,
    setProgress: unavailable,
    showMenu: unavailable,
    takeOpened: async () => [],
    checkUpdate: async () => null,
    installUpdate: unavailable,
  };
}

export const desktop: Desktop = window.desktop ?? browserDesktop();
