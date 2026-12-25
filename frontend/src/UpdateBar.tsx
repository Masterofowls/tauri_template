import { Button, desktop, Message, type NewVersion, Progress } from '@desktop/ui';
import { useEffect, useState } from 'react';
import { useTexts } from './texts.ts';
import { useTask } from './useTask.ts';

/** Appears when a new version is found. Nothing is installed without a click. */
export default function UpdateBar() {
  const text = useTexts();
  const { error, run } = useTask();
  const [found, setFound] = useState<NewVersion>();
  const [percent, setPercent] = useState<number>();
  useEffect(() => desktop.on<NewVersion>('update-available', setFound), []);
  if (!found) return null;

  const { version } = found;
  const install = () =>
    run(async () => {
      setPercent(0);
      try {
        await desktop.installUpdate(setPercent);
      } finally {
        setPercent(undefined);
      }
    });
  if (percent !== undefined) {
    const label = text('updates.progress', { version });
    return (
      <div className="update">
        <Message>
          {label}
          <Progress value={percent} label={label} />
        </Message>
      </div>
    );
  }
  return (
    <div className="update">
      <Message
        kind={error ? 'bad' : 'info'}
        action={
          <Button kind="primary" onClick={install}>
            {text('updates.install')}
          </Button>
        }
      >
        {error ? text('failed', { reason: error }) : text('updates.found', { version })}
      </Message>
    </div>
  );
}
