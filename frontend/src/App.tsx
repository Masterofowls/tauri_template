import { AppWindow, useDesktop } from '@desktop/ui';
import { House, ListChecks, Settings as SettingsIcon } from 'lucide-react';
import { useState } from 'react';
import About from './pages/About.tsx';
import Settings from './pages/Settings.tsx';
import Start from './pages/Start.tsx';
import States from './pages/States.tsx';
import { useTexts } from './texts.ts';
import UpdateBar from './UpdateBar.tsx';

const PAGES = { start: Start, states: States, settings: Settings };
const ICONS = { start: House, states: ListChecks, settings: SettingsIcon };
type PageId = keyof typeof PAGES;

export default function App() {
  const text = useTexts();
  const { window: name } = useDesktop();
  const [page, setPage] = useState<PageId>('start');
  if (name === 'about') return <About />;

  const Current = PAGES[page];
  const items = (Object.keys(PAGES) as PageId[]).map((id) => {
    const Icon = ICONS[id];
    return {
      id,
      label: text(id),
      icon: <Icon className="nd-icon" size={16} aria-hidden="true" />,
      last: id === 'settings',
    };
  });
  return (
    <AppWindow
      items={items}
      current={page}
      onNavigate={setPage}
      navLabel={text('nav')}
      skipLabel={text('skip')}
    >
      <UpdateBar />
      <Current />
    </AppWindow>
  );
}
