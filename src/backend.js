import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';

const real = {
  view: () => invoke('view'),
  save: (settings) => invoke('save', { settings }),
  listen: (fn) => listen('view', (e) => fn(e.payload)),
  // Alt+F4 asks first, like the button. Minimizing lets go of the window; the app stays in the tray.
  onClose: (ask) => getCurrentWindow().onCloseRequested((e) => { e.preventDefault(); ask(); }),
  minimize: () => getCurrentWindow().destroy(),
  quit: () => invoke('quit'),
};

// `npm run dev` in a browser has no app behind it, so it gets a pretend one. Not in the built app.
export default import.meta.env.DEV && !('__TAURI_INTERNALS__' in window) ? (await import('./pretend.js')).default : real;
