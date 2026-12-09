import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// Tauri serves the built files from dist/; in development it loads the dev server.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: { target: 'es2022', outDir: 'dist', emptyOutDir: true, chunkSizeWarningLimit: 1500 },
});
