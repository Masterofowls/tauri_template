import { useSyncExternalStore } from 'react';
import { desktop, type DesktopState } from './desktop.ts';

export function useDesktop(): DesktopState {
  return useSyncExternalStore(desktop.subscribe, desktop.getState);
}
