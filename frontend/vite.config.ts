import { defineConfig } from 'vite';

// The page is written for React but runs on Preact, which is ten times smaller.
// To use React itself: npm install react react-dom @vitejs/plugin-react -w frontend,
// then replace `oxc` and `resolve` with `plugins: [react()]`.
export const preact = {
  react: 'preact/compat',
  'react-dom': 'preact/compat',
  'react-dom/client': 'preact/compat/client',
  'react/jsx-runtime': 'preact/jsx-runtime',
};

export default defineConfig({
  // Relative, so that the same files also work when a backend serves them.
  base: './',
  oxc: { jsx: { runtime: 'automatic', importSource: 'preact' } },
  resolve: { alias: preact },
  clearScreen: false,
  server: { host: '127.0.0.1', port: 5173, strictPort: true },
  // WebView2 updates itself, WebKitGTK comes from the distribution.
  build: { target: ['chrome120', 'safari17'], modulePreload: { polyfill: false } },
});
