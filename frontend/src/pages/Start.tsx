import {
  type Action,
  type BackendStatus,
  Button,
  desktop,
  Group,
  Message,
  Page,
  Row,
  useDesktop,
} from '@desktop/ui';
import { useEffect, useState } from 'react';
import FileRow from '../FileRow.tsx';
import { type Texts, useTexts } from '../texts.ts';
import { useFiles } from '../useFiles.ts';
import { useTask } from '../useTask.ts';

function describe(backend: BackendStatus, text: Texts) {
  if (backend.state === 'off') return text('backend.mode.none');
  if (!('code' in backend)) return undefined;
  return `${text(`backend.error.${backend.code}`)} ${backend.detail}`;
}

function describeAction({ id, text: answer }: Action, text: Texts) {
  return answer
    ? text('notification.answer', { text: answer })
    : text('notification.pressed', { id });
}

export default function Start() {
  const text = useTexts();
  const { name, backend, backendMode } = useDesktop();
  const { error, run } = useTask();
  const [file, setFile] = useState('');
  const [action, setAction] = useState<Action>();
  const [count, setCount] = useState(0);
  const { files, forget } = useFiles();

  useEffect(() => desktop.onAction((next) => next.id !== 'open' && setAction(next)), []);

  const notify = () =>
    run(() =>
      desktop.notify(text('notification.title', { name }), text('notification.body'), {
        buttons: [{ id: 'read', label: text('notification.read') }],
        reply: {
          id: 'reply',
          label: text('notification.reply'),
          placeholder: text('notification.placeholder'),
        },
      }),
    );
  const countTo = (next: number) =>
    run(async () => {
      await desktop.setBadge(next);
      setCount(next);
    });
  const choose = () =>
    run(async () => {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const path = await open();
      if (path) setFile(path);
    });

  return (
    <Page title={name}>
      <p>{text('start.intro')}</p>
      {error && <Message kind="bad">{text('failed', { reason: error })}</Message>}
      <Group title={text('backend')}>
        <Row
          title={text(`backend.${backend.state}`)}
          detail={describe(backend, text)}
          control={
            backendMode === 'process'
              ? (names) => (
                  <Button
                    aria-describedby={names['aria-labelledby']}
                    onClick={() => run(desktop.restartBackend)}
                  >
                    {text('backend.restart')}
                  </Button>
                )
              : undefined
          }
        />
      </Group>
      <Group title={text('functions')}>
        <Row
          title={text('notification')}
          detail={text('notification.detail')}
          control={(names) => (
            <Button aria-describedby={names['aria-labelledby']} onClick={notify}>
              {text('notification.send')}
            </Button>
          )}
        />
        <Row
          title={text('file')}
          detail={file || text('file.none')}
          control={(names) => (
            <Button aria-describedby={names['aria-labelledby']} onClick={choose}>
              {text('file.choose')}
            </Button>
          )}
        />
        <Row
          title={text('badge')}
          detail={text('badge.detail')}
          control={(names) => (
            <>
              {count > 0 && (
                <Button aria-describedby={names['aria-labelledby']} onClick={() => countTo(0)}>
                  {text('badge.clear')}
                </Button>
              )}
              <Button
                aria-describedby={names['aria-labelledby']}
                onClick={() => countTo(count + 1)}
              >
                {text('badge.add')}
              </Button>
            </>
          )}
        />
        {action && <Row title={text('action')} detail={describeAction(action, text)} />}
        <Row
          title={text('window')}
          detail={text('window.detail')}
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
      <Group title={text('opened')}>
        <p className="files-hint">{text('files.hint')}</p>
        {files.map((path) => (
          <FileRow
            key={path}
            path={path}
            onForget={() => forget(path)}
            onDrag={() => run(() => desktop.dragFiles([path]))}
          />
        ))}
      </Group>
    </Page>
  );
}
