import { useState } from 'react';

/** Runs an action of the user and keeps the reason if it fails. */
export function useTask() {
  const [error, setError] = useState('');
  const run = async (action: () => Promise<unknown>) => {
    setError('');
    try {
      await action();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  };
  return { error, run };
}
