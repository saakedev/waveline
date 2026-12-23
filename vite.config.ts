import { fileURLToPath } from 'node:url';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

// Relative addresses, so the same build runs at any address, in any folder, and inside the Windows app.
export default defineConfig({
  base: './',
  plugins: [react()],
  resolve: { alias: { '@core': fileURLToPath(new URL('./core', import.meta.url)) } },
  build: { target: 'es2022', assetsInlineLimit: 0 },
});
