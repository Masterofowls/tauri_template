import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';
import { preact } from './frontend/vite.config.ts';

export default defineConfig({
  test: {
    // The components are tested with React, the page with what it is built with.
    projects: [
      {
        extends: true,
        plugins: [react()],
        test: { name: 'shared', exclude: ['frontend/**', '**/node_modules/**'] },
      },
      {
        extends: true,
        oxc: { jsx: { runtime: 'automatic', importSource: 'preact' } },
        // Node would take the CommonJS copy of the icons, and that one loads React.
        resolve: {
          alias: { ...preact, 'lucide-react': 'lucide-react/dist/esm/lucide-react.mjs' },
        },
        test: {
          name: 'page',
          // Each test loads the page anew, and the first one also compiles it.
          testTimeout: 20_000,
          include: ['frontend/**/*.test.tsx'],
          server: { deps: { inline: true } },
        },
      },
    ],
    environment: 'jsdom',
    setupFiles: './vitest.setup.ts',
    restoreMocks: true,
    coverage: {
      include: [
        'ui/src/**',
        'frontend/src/**',
        'scripts/config.mjs',
        'scripts/manifest.mjs',
        'scripts/check-backend.mjs',
        'scripts/size.mjs',
        'desktop/inject/**',
      ],
      exclude: ['**/*.css', '**/*.json', '**/*.test.*', 'frontend/src/main.tsx'],
      thresholds: { lines: 85, branches: 75, functions: 80, statements: 85 },
    },
  },
});
