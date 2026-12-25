import { Button, useDesktop } from '@desktop/ui';
import { useTexts } from '../texts.ts';

/** The window `[window.extra.about]` from app.toml. */
export default function About() {
  const text = useTexts();
  const { name, version } = useDesktop();
  return (
    <main className="about">
      <h1 className="nd-title">{name}</h1>
      <p className="about-version nd-selectable">{text('updates.version', { version })}</p>
      <Button className="about-close" onClick={() => window.close()}>
        {text('close')}
      </Button>
    </main>
  );
}
