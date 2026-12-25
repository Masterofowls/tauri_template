import { CircleAlert, CircleCheck, Info, TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';
import { useEffect, useId, useRef } from 'react';

const ICONS = { info: Info, good: CircleCheck, warning: TriangleAlert, bad: CircleAlert };

export interface MessageProps {
  kind?: keyof typeof ICONS;
  children: ReactNode;
  action?: ReactNode;
}

/** A line that a screen reader reads out: errors at once, others in turn. */
export function Message({ kind = 'info', children, action }: MessageProps) {
  const Icon = ICONS[kind];
  return (
    <div className="nd-message" data-kind={kind} role={kind === 'bad' ? 'alert' : 'status'}>
      <Icon className="nd-icon" size={16} aria-hidden="true" />
      <div className="nd-message-text">{children}</div>
      {action}
    </div>
  );
}

/** For a page or a list that has nothing to show yet. */
export function Placeholder({ children, action }: { children: ReactNode; action?: ReactNode }) {
  return (
    <div className="nd-placeholder">
      {children}
      {action}
    </div>
  );
}

export interface DialogProps {
  title: string;
  open: boolean;
  /** Also called for the Escape key. */
  onClose: () => void;
  children: ReactNode;
  /** The buttons. Put the safe one last: it gets the focus. */
  actions: ReactNode;
}

/** The browser engine keeps the focus inside and returns it afterwards. */
export function Dialog({ title, open, onClose, children, actions }: DialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => {
    if (open) {
      dialog.current?.showModal();
      dialog.current?.querySelector<HTMLElement>('.nd-dialog-actions > :last-child')?.focus();
    } else {
      dialog.current?.close();
    }
  }, [open]);
  return (
    <dialog
      ref={dialog}
      className="nd-dialog"
      aria-labelledby={id}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      {open && (
        <>
          <h2 className="nd-dialog-title" id={id}>
            {title}
          </h2>
          {children}
          <div className="nd-dialog-actions">{actions}</div>
        </>
      )}
    </dialog>
  );
}
