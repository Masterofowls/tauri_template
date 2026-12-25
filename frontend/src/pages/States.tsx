import {
  Button,
  Dialog,
  Group,
  Message,
  Page,
  Placeholder,
  Progress,
  Row,
  Select,
} from '@desktop/ui';
import { useState } from 'react';
import { useTexts } from '../texts.ts';

const STATES = ['loading', 'empty', 'error', 'ready'] as const;
type State = (typeof STATES)[number];

export default function States() {
  const text = useTexts();
  const [state, setState] = useState<State>('loading');
  const [asking, setAsking] = useState(false);

  function remove() {
    setAsking(false);
    setState('empty');
  }

  return (
    <Page title={text('states')}>
      <p>{text('states.intro')}</p>
      <Group>
        <Row
          title={text('states.choose')}
          control={(names) => (
            <Select
              {...names}
              value={state}
              onChange={setState}
              options={STATES.map((value) => ({ value, label: text(`states.${value}`) }))}
            />
          )}
        />
      </Group>
      <Group title={text('states.notes')}>
        {state === 'loading' && (
          <Placeholder>
            <Progress label={text('states.loading.text')} />
            <p>{text('states.loading.text')}</p>
          </Placeholder>
        )}
        {state === 'empty' && (
          <Placeholder
            action={
              <Button kind="primary" onClick={() => setState('ready')}>
                {text('states.empty.add')}
              </Button>
            }
          >
            <p>{text('states.empty.text')}</p>
          </Placeholder>
        )}
        {state === 'error' && (
          <Message
            kind="bad"
            action={
              <Button onClick={() => setState('loading')}>{text('states.error.retry')}</Button>
            }
          >
            {text('states.error.text')}
          </Message>
        )}
        {state === 'ready' && (
          <Row
            title={text('states.note')}
            detail={text('states.note.detail')}
            control={(names) => (
              <Button aria-describedby={names['aria-labelledby']} onClick={() => setAsking(true)}>
                {text('states.delete')}
              </Button>
            )}
          />
        )}
      </Group>
      <Dialog
        title={text('states.delete.title')}
        open={asking}
        onClose={() => setAsking(false)}
        actions={
          <>
            <Button kind="primary" onClick={remove}>
              {text('states.delete')}
            </Button>
            <Button onClick={() => setAsking(false)}>{text('states.keep')}</Button>
          </>
        }
      >
        <p>{text('states.delete.text', { name: text('states.note') })}</p>
      </Dialog>
    </Page>
  );
}
