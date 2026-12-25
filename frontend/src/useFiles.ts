import { desktop } from '@desktop/ui';
import { useEffect, useState } from 'react';

/** Files and links the program was opened with, and files dropped on the window. */
export function useFiles() {
  const [files, setFiles] = useState<string[]>([]);
  useEffect(() => {
    const add = (found: string[]) =>
      setFiles((known) => (found.length ? [...new Set([...known, ...found])] : known));
    const take = async () => add(await desktop.takeOpened());
    take();
    const stopOpened = desktop.on('opened', take);
    const stopDropped = desktop.onFiles((event) => event.type === 'drop' && add(event.paths));
    return () => {
      stopOpened();
      stopDropped();
    };
  }, []);
  const forget = (path: string) => setFiles((known) => known.filter((item) => item !== path));
  return { files, forget };
}
