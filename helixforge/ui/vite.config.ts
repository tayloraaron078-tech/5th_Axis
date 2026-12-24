import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// In a browser (development only) the core is reached through `helixforge-cli serve`.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5173, strictPort: true, host: 'localhost', proxy: { '/api': 'http://127.0.0.1:8137' } },
  build: { target: 'es2022', chunkSizeWarningLimit: 1200 },
})
