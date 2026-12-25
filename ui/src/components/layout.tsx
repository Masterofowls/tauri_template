import type { ReactNode } from 'react';
import { useId, useRef } from 'react';

export interface NavItem<T extends string> {
  id: T;
  label: string;
  icon: ReactNode;
  /** Stands apart at the bottom, as the settings usually do. */
  last?: boolean;
}

export interface AppWindowProps<T extends string> {
  items: readonly NavItem<T>[];
  current: T;
  onNavigate: (id: T) => void;
  navLabel: string;
  skipLabel: string;
  children: ReactNode;
}

export function AppWindow<T extends string>({
  items,
  current,
  onNavigate,
  navLabel,
  skipLabel,
  children,
}: AppWindowProps<T>) {
  const page = useRef<HTMLElement>(null);
  return (
    <div className="nd-app">
      <button type="button" className="nd-button nd-skip" onClick={() => page.current?.focus()}>
        {skipLabel}
      </button>
      <nav className="nd-nav" aria-label={navLabel}>
        {items.map((item) => (
          <button
            key={item.id}
            type="button"
            className="nd-nav-item"
            aria-current={item.id === current ? 'page' : undefined}
            data-last={item.last ? '' : undefined}
            title={item.label}
            onClick={() => {
              page.current?.scrollTo?.(0, 0);
              onNavigate(item.id);
            }}
          >
            {item.icon}
            <span>{item.label}</span>
          </button>
        ))}
      </nav>
      <main className="nd-page" ref={page} tabIndex={-1}>
        {children}
      </main>
    </div>
  );
}

export function Page({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="nd-page-content">
      <h1 className="nd-title">{title}</h1>
      {children}
    </div>
  );
}

export function Group({ title, children }: { title?: string; children: ReactNode }) {
  const id = useId();
  return (
    <section className="nd-group" aria-labelledby={title && id}>
      {title && (
        <h2 className="nd-group-title" id={id}>
          {title}
        </h2>
      )}
      <div className="nd-rows">{children}</div>
    </section>
  );
}

export interface RowProps {
  title: string;
  detail?: ReactNode;
  /** Gets ids for `aria-labelledby` and `aria-describedby`. */
  control?: (names: { 'aria-labelledby': string; 'aria-describedby'?: string }) => ReactNode;
  children?: ReactNode;
}

export function Row({ title, detail, control, children }: RowProps) {
  const id = useId();
  return (
    <div className="nd-row">
      <div className="nd-row-text">
        <div id={id}>{title}</div>
        {detail && (
          <div className="nd-row-detail" id={`${id}-detail`}>
            {detail}
          </div>
        )}
      </div>
      {control && (
        <div className="nd-row-control">
          {control({
            'aria-labelledby': id,
            'aria-describedby': detail ? `${id}-detail` : undefined,
          })}
        </div>
      )}
      {children}
    </div>
  );
}
