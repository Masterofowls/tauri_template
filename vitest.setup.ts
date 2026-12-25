import '@testing-library/jest-dom/vitest';
import { cleanup } from '@testing-library/react';
import { afterEach } from 'vitest';

afterEach(cleanup);

// jsdom draws nothing, so it has neither media queries nor modal dialogs.
if (typeof window !== 'undefined') {
  window.matchMedia ??= ((query: string) =>
    Object.assign(new EventTarget(), { matches: false, media: query })) as typeof matchMedia;
  HTMLDialogElement.prototype.showModal ??= function showModal(this: HTMLDialogElement) {
    this.open = true;
  };
  HTMLDialogElement.prototype.close ??= function close(this: HTMLDialogElement) {
    this.open = false;
  };
}
