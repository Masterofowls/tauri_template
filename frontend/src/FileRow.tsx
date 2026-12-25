import { Button, desktop, Row } from '@desktop/ui';
import { Ellipsis } from 'lucide-react';
import { useTexts } from './texts.ts';

export interface FileRowProps {
  path: string;
  onForget: () => void;
  onDrag: () => void;
}

export default function FileRow({ path, onForget, onDrag }: FileRowProps) {
  const text = useTexts();
  const name = path.split(/[\\/]/).at(-1) || path;
  const showMenu = (position?: { x: number; y: number }) =>
    desktop.showMenu([{ label: text('files.forget'), run: onForget }], position);
  return (
    <div
      className="file"
      draggable
      onDragStart={(event) => {
        event.preventDefault();
        onDrag();
      }}
      onContextMenu={(event) => {
        event.preventDefault();
        showMenu();
      }}
    >
      <Row
        title={name}
        detail={path}
        control={() => (
          <Button
            kind="plain"
            icon={<Ellipsis className="nd-icon" size={16} aria-hidden="true" />}
            aria-label={text('files.actions', { name })}
            aria-haspopup="menu"
            onClick={(event) => {
              const { left, bottom } = event.currentTarget.getBoundingClientRect();
              showMenu({ x: left, y: bottom });
            }}
          />
        )}
      />
    </div>
  );
}
