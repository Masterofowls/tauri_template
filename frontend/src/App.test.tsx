import type { Action, DesktopState, FilesEvent, MenuItem } from '@desktop/ui';
import { fireEvent, screen, within } from '@testing-library/dom';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import en from './locales/en.json';
import ru from './locales/ru.json';

const base: DesktopState = {
  name: 'Demo',
  version: '1.2.3',
  window: 'main',
  platform: 'windows',
  dev: false,
  style: 'fluent',
  backdrop: false,
  language: 'en',
  settings: {
    theme: 'system',
    style: 'auto',
    language: 'system',
    closeToTray: false,
    shortcut: true,
    checkUpdates: true,
    channel: 'stable',
  },
  autostart: false,
  shortcut: 'Ctrl+Alt+D',
  shortcutWorks: true,
  hasTray: true,
  canUpdate: true,
  hasBeta: false,
  backendMode: 'process',
  backend: { state: 'ready' },
};

/** Stands for the Rust part: keeps the state and remembers the calls. */
function fakeDesktop(changes: Partial<DesktopState> = {}) {
  let state = { ...base, ...changes };
  const listeners = new Set<() => void>();
  const handlers = new Map<string, (payload: unknown) => void>();
  const update = (next: Partial<DesktopState>) => {
    state = { ...state, ...next };
    for (const listener of listeners) listener();
  };
  return {
    update,
    emit: (event: string, payload?: unknown) => handlers.get(event)?.(payload),
    getState: () => state,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    on(event: string, handler: (payload: never) => void) {
      handlers.set(event, handler as (payload: unknown) => void);
      return () => handlers.delete(event);
    },
    connection: vi.fn(async () => null),
    fetch: vi.fn(),
    restartBackend: vi.fn(async () => {}),
    openLogFolder: vi.fn(async () => {}),
    saveSettings: vi.fn(async (next: Partial<DesktopState['settings']>) =>
      update({ settings: { ...state.settings, ...next } }),
    ),
    setAutostart: vi.fn(async (autostart: boolean) => update({ autostart })),
    openWindow: vi.fn(async () => {}),
    openExternal: vi.fn(async () => {}),
    notify: vi.fn(async () => {}),
    onAction: vi.fn((_handler: (action: Action) => void) => () => {}),
    onFiles: vi.fn((_handler: (event: FilesEvent) => void) => () => {}),
    fileUrl: (path: string) => `asset:${path}`,
    dragFiles: vi.fn(async () => {}),
    setBadge: vi.fn(async () => {}),
    setProgress: vi.fn(async () => {}),
    showMenu: vi.fn(async (_items: MenuItem[]) => {}),
    takeOpened: vi.fn(async (): Promise<string[]> => []),
    checkUpdate: vi.fn(async () => null),
    installUpdate: vi.fn(async (_progress?: (percent: number) => void) => {}),
  };
}

/** The page and the library that draws it must come from the same load. */
let library: typeof import('@testing-library/preact');
const act: typeof library.act = (action) => library.act(action);

async function load() {
  vi.resetModules();
  library = await import('@testing-library/preact');
  const { default: App } = await import('./App.tsx');
  return library.render(<App />);
}

async function start(changes?: Partial<DesktopState>) {
  const desktop = fakeDesktop(changes);
  window.desktop = desktop as unknown as Window['desktop'];
  const view = await load();
  await act(async () => {});
  return { desktop, view, user: userEvent.setup() };
}

async function problems(container: Element) {
  // jsdom computes no colors, so contrast is checked in tokens.test.ts.
  const { violations } = await axe.run(container, {
    rules: { 'color-contrast': { enabled: false } },
  });
  return violations.map(({ id, nodes }) => `${id}: ${nodes[0]?.html}`);
}

const go = (user: ReturnType<typeof userEvent.setup>, name: string) =>
  user.click(screen.getByRole('button', { name }));

beforeEach(() => {
  delete window.desktop;
});
afterEach(() => library?.cleanup());

describe('start page', () => {
  it('sends a notification and opens the second window', async () => {
    const { desktop, user, view } = await start();
    expect(await problems(view.container)).toEqual([]);
    await go(user, 'Send');
    expect(desktop.notify).toHaveBeenCalledWith(
      'Notification from Demo',
      expect.any(String),
      expect.objectContaining({ buttons: [{ id: 'read', label: 'Mark as read' }] }),
    );
    await go(user, 'Open');
    expect(desktop.openWindow).toHaveBeenCalledWith('about');
  });

  it('says why the backend stopped and starts it again', async () => {
    const { desktop, user } = await start({
      backend: { state: 'failed', code: 'exited', detail: 'exit code: 3' },
    });
    expect(screen.getByText(/stopped by itself\. exit code: 3/)).toBeVisible();
    await go(user, 'Restart');
    expect(desktop.restartBackend).toHaveBeenCalled();
    act(() => desktop.update({ backend: { state: 'ready' } }));
    expect(screen.getByText('Ready')).toBeVisible();
  });

  it('shows the reason when an action fails', async () => {
    const { desktop, user } = await start();
    desktop.notify.mockRejectedValueOnce('no service');
    await go(user, 'Send');
    expect(screen.getByRole('alert')).toHaveTextContent('That did not work: no service');
  });

  it('lists files opened with the program', async () => {
    const { desktop } = await start();
    desktop.takeOpened.mockResolvedValueOnce(['C:\\a.txt']);
    await act(async () => desktop.emit('opened'));
    expect(await screen.findByText('C:\\a.txt')).toBeVisible();
  });

  it('takes dropped files, drags them out, and has a menu for each', async () => {
    const { desktop, user, view } = await start();
    const [[drop]] = desktop.onFiles.mock.calls as [[(event: FilesEvent) => void]];
    const event = { paths: ['C:\\b.txt'], position: { x: 1, y: 1 } };
    act(() => drop({ type: 'enter', ...event }));
    expect(screen.queryByText('b.txt')).toBeNull();
    act(() => drop({ type: 'drop', ...event }));
    act(() => drop({ type: 'drop', ...event }));
    const file = screen.getByText('b.txt');
    expect(await problems(view.container)).toEqual([]);
    fireEvent.dragStart(file);
    expect(desktop.dragFiles).toHaveBeenCalledWith(['C:\\b.txt']);
    fireEvent.contextMenu(file);
    expect(desktop.showMenu).toHaveBeenLastCalledWith([expect.anything()], undefined);
    await go(user, 'Actions for b.txt');
    const [items] = desktop.showMenu.mock.lastCall!;
    act(() => (items[0] as { run: () => void }).run());
    expect(screen.queryByText('b.txt')).toBeNull();
  });

  it('shows the answer to a notification and counts on the icon', async () => {
    const { desktop, user } = await start();
    const [[handle]] = desktop.onAction.mock.calls as [[(action: Action) => void]];
    act(() => handle({ id: 'open', text: null, notification: null }));
    expect(screen.getByText(/Shown by the system/)).toBeVisible();
    act(() => handle({ id: 'reply', text: 'On my way', notification: null }));
    expect(screen.getByText('You answered: On my way')).toBeVisible();
    act(() => handle({ id: 'read', text: null, notification: null }));
    expect(screen.getByText('Chosen: read')).toBeVisible();
    await go(user, 'Add one');
    expect(desktop.setBadge).toHaveBeenLastCalledWith(1);
    await go(user, 'Clear');
    expect(desktop.setBadge).toHaveBeenLastCalledWith(0);
  });
});

describe('states page', () => {
  it('goes through all states and keeps a note unless it is confirmed', async () => {
    const { user, view } = await start();
    await go(user, 'States');
    expect(screen.getByRole('progressbar', { name: 'Loading notes' })).toBeVisible();
    const choice = screen.getByRole('combobox', { name: 'State' });
    await user.selectOptions(choice, 'error');
    expect(screen.getByRole('alert')).toHaveTextContent('backend is not answering');
    await user.selectOptions(choice, 'empty');
    await go(user, 'Add a note');
    await go(user, 'Delete');
    const dialog = screen.getByRole('dialog', { name: 'Delete the note?' });
    expect(within(dialog).getByRole('button', { name: 'Keep' })).toHaveFocus();
    expect(await problems(view.container)).toEqual([]);
    await user.click(within(dialog).getByRole('button', { name: 'Keep' }));
    expect(screen.getByText('Send the invoice for November')).toBeVisible();
    await go(user, 'Delete');
    await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Delete' }));
    expect(screen.getByText(/There are no notes yet/)).toBeVisible();
  });
});

describe('settings page', () => {
  it('saves each choice', async () => {
    const { desktop, user, view } = await start();
    await go(user, 'Settings');
    expect(await problems(view.container)).toEqual([]);
    await user.selectOptions(screen.getByRole('combobox', { name: 'Theme' }), 'dark');
    expect(desktop.saveSettings).toHaveBeenLastCalledWith({ theme: 'dark' });
    await user.selectOptions(screen.getByRole('combobox', { name: 'Style of controls' }), 'breeze');
    expect(desktop.saveSettings).toHaveBeenLastCalledWith({ style: 'breeze' });
    await user.click(screen.getByRole('switch', { name: /Keep running/ }));
    expect(desktop.saveSettings).toHaveBeenLastCalledWith({ closeToTray: true });
    await user.click(screen.getByRole('switch', { name: 'Start with the system' }));
    expect(desktop.setAutostart).toHaveBeenCalledWith(true);
    await user.click(screen.getByRole('switch', { name: 'Check for updates' }));
    expect(desktop.saveSettings).toHaveBeenLastCalledWith({ checkUpdates: false });
    await user.click(screen.getByRole('switch', { name: /Show and hide/ }));
    expect(desktop.saveSettings).toHaveBeenLastCalledWith({ shortcut: false });
    await go(user, 'Open folder');
    expect(desktop.openLogFolder).toHaveBeenCalled();
  });

  it('offers test versions only when there are any', async () => {
    const { desktop, user } = await start({ hasBeta: true });
    await go(user, 'Settings');
    await user.selectOptions(screen.getByRole('combobox', { name: 'Versions' }), 'beta');
    expect(desktop.saveSettings).toHaveBeenLastCalledWith({ channel: 'beta' });
    act(() => desktop.update({ hasBeta: false }));
    expect(screen.queryByRole('combobox', { name: 'Versions' })).toBeNull();
  });

  it('switches the language at once', async () => {
    const { desktop, user } = await start();
    await go(user, 'Settings');
    await user.selectOptions(screen.getByRole('combobox', { name: 'Language' }), 'ru');
    expect(desktop.saveSettings).toHaveBeenLastCalledWith({ language: 'ru' });
    act(() => desktop.update({ language: 'ru' }));
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Настройки');
    expect(document.documentElement).toHaveAttribute('lang', 'ru');
  });

  it('explains a shortcut that the system refused', async () => {
    const { user } = await start({ shortcutWorks: false });
    await go(user, 'Settings');
    expect(screen.getByRole('switch', { name: /Show and hide/ })).toHaveAccessibleDescription(
      /did not give this shortcut/,
    );
  });

  it('hides what this program was built without', async () => {
    const { user } = await start({
      autostart: null,
      hasTray: false,
      shortcut: '',
      canUpdate: false,
    });
    await go(user, 'Settings');
    expect(screen.queryByRole('switch')).toBeNull();
  });

  it('answers a manual check for updates', async () => {
    const { desktop, user } = await start();
    await go(user, 'Settings');
    await go(user, 'Check now');
    expect(screen.getByText('This is the latest version.')).toBeVisible();
    desktop.checkUpdate.mockRejectedValueOnce(new Error('offline'));
    await go(user, 'Check now');
    expect(screen.getByRole('alert')).toHaveTextContent('offline');
  });
});

describe('update', () => {
  it('is offered, shows its progress, and can be tried again', async () => {
    const { desktop, user } = await start();
    act(() => desktop.emit('update-available', { version: '2.0.0', notes: null }));
    expect(screen.getByText('Version 2.0.0 is available')).toBeVisible();
    let fail = (_reason: Error) => {};
    desktop.installUpdate.mockImplementationOnce((progress) => {
      progress?.(40);
      return new Promise((_, reject) => {
        fail = reject;
      });
    });
    await go(user, 'Update and restart');
    expect(screen.getByRole('progressbar')).toHaveValue(40);
    await act(async () => fail(new Error('no connection')));
    expect(await screen.findByRole('alert')).toHaveTextContent('no connection');
    expect(screen.getByRole('button', { name: 'Update and restart' })).toBeEnabled();
  });
});

describe('about window', () => {
  it('shows the version and closes', async () => {
    const close = vi.spyOn(window, 'close').mockImplementation(() => {});
    const { user } = await start({ window: 'about' });
    expect(screen.getByText('Version 1.2.3')).toBeVisible();
    await go(user, 'Close');
    expect(close).toHaveBeenCalled();
  });
});

describe('in a browser', () => {
  it('still draws the page and changes its look', async () => {
    await load();
    const user = userEvent.setup();
    await go(user, 'Settings');
    await user.selectOptions(screen.getByRole('combobox', { name: 'Theme' }), 'dark');
    expect(document.documentElement).toHaveAttribute('data-theme', 'dark');
    await go(user, 'Open folder');
    expect(screen.getByRole('alert')).toHaveTextContent('Available only in the desktop program');
  });
});

describe('locales', () => {
  it('have the same texts with the same values', () => {
    const values = (text: string) => (text.match(/\{\w+\}/g) ?? []).toSorted();
    expect(Object.keys(ru)).toEqual(Object.keys(en));
    for (const [key, text] of Object.entries(en)) {
      expect(values(ru[key as keyof typeof ru]), key).toEqual(values(text));
    }
  });
});
