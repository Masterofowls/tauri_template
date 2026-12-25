import {
  Button,
  desktop,
  Group,
  Message,
  Page,
  Row,
  Select,
  Switch,
  useDesktop,
} from '@desktop/ui';
import { useState } from 'react';
import { useTexts } from '../texts.ts';
import { useTask } from '../useTask.ts';

export default function Settings() {
  const text = useTexts();
  const state = useDesktop();
  const { settings } = state;
  const { error, run } = useTask();
  const [check, setCheck] = useState<'checking' | 'none'>();
  const save = (changes: Partial<typeof settings>) => run(() => desktop.saveSettings(changes));

  const checkNow = () =>
    run(async () => {
      setCheck('checking');
      try {
        // A new version shows itself in the bar above the page.
        setCheck((await desktop.checkUpdate()) ? undefined : 'none');
      } catch (reason) {
        setCheck(undefined);
        throw reason;
      }
    });

  return (
    <Page title={text('settings')}>
      {error && <Message kind="bad">{text('failed', { reason: error })}</Message>}
      <Group title={text('look')}>
        <Row
          title={text('look.theme')}
          control={(names) => (
            <Select
              {...names}
              value={settings.theme}
              onChange={(theme) => save({ theme })}
              options={(['system', 'light', 'dark'] as const).map((value) => ({
                value,
                label: text(`look.theme.${value}`),
              }))}
            />
          )}
        />
        <Row
          title={text('look.style')}
          control={(names) => (
            <Select
              {...names}
              value={settings.style}
              onChange={(style) => save({ style })}
              options={[
                { value: 'auto', label: text('look.style.auto') },
                { value: 'fluent', label: 'Windows Fluent' },
                { value: 'breeze', label: 'KDE Breeze' },
                { value: 'adwaita', label: 'GNOME Adwaita' },
              ]}
            />
          )}
        />
        <Row
          title={text('look.language')}
          control={(names) => (
            <Select
              {...names}
              value={settings.language}
              onChange={(language) => save({ language })}
              options={[
                { value: 'system', label: text('look.language.system') },
                { value: 'en', label: 'English' },
                { value: 'ru', label: 'Русский' },
              ]}
            />
          )}
        />
      </Group>
      {(state.autostart !== null || state.hasTray || state.shortcut) && (
        <Group title={text('behavior')}>
          {state.autostart !== null && (
            <Row
              title={text('behavior.autostart')}
              detail={state.hasTray ? text('behavior.autostart.detail') : undefined}
              control={(names) => (
                <Switch
                  {...names}
                  checked={state.autostart === true}
                  onChange={(enabled) => run(() => desktop.setAutostart(enabled))}
                />
              )}
            />
          )}
          {state.hasTray && (
            <Row
              title={text('behavior.tray')}
              detail={text('behavior.tray.detail')}
              control={(names) => (
                <Switch
                  {...names}
                  checked={settings.closeToTray}
                  onChange={(closeToTray) => save({ closeToTray })}
                />
              )}
            />
          )}
          {state.shortcut && (
            <Row
              title={text('behavior.shortcut', { keys: state.shortcut })}
              detail={
                settings.shortcut && !state.shortcutWorks
                  ? text('behavior.shortcut.busy')
                  : undefined
              }
              control={(names) => (
                <Switch
                  {...names}
                  checked={settings.shortcut}
                  onChange={(shortcut) => save({ shortcut })}
                />
              )}
            />
          )}
        </Group>
      )}
      {state.canUpdate && (
        <Group title={text('updates')}>
          <Row
            title={text('updates.auto')}
            detail={text('updates.auto.detail')}
            control={(names) => (
              <Switch
                {...names}
                checked={settings.checkUpdates}
                onChange={(checkUpdates) => save({ checkUpdates })}
              />
            )}
          />
          {state.hasBeta && (
            <Row
              title={text('updates.channel')}
              detail={text('updates.channel.detail')}
              control={(names) => (
                <Select
                  {...names}
                  value={settings.channel}
                  onChange={(channel) => save({ channel })}
                  options={(['stable', 'beta'] as const).map((value) => ({
                    value,
                    label: text(`updates.channel.${value}`),
                  }))}
                />
              )}
            />
          )}
          <Row
            title={text('updates.version', { version: state.version })}
            detail={
              <span role="status">
                {check === 'none' && text('updates.none')}
                {check === 'checking' && text('updates.checking')}
              </span>
            }
            control={() => (
              <Button onClick={checkNow} disabled={check === 'checking'}>
                {text('updates.check')}
              </Button>
            )}
          />
        </Group>
      )}
      <Group title={text('support')}>
        <Row
          title={text('support.log')}
          control={(names) => (
            <Button
              aria-describedby={names['aria-labelledby']}
              onClick={() => run(desktop.openLogFolder)}
            >
              {text('support.log.open')}
            </Button>
          )}
        />
        <Row
          title={text('support.about')}
          control={(names) => (
            <Button
              aria-describedby={names['aria-labelledby']}
              onClick={() => run(() => desktop.openWindow('about'))}
            >
              {text('window.open')}
            </Button>
          )}
        />
      </Group>
    </Page>
  );
}
