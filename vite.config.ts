import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1426,
    strictPort: true,
    watch: {
      ignored: ['**/src-tauri/**', '**/dsp/**', '**/target/**'],
    },
  },
  test: {
    environment: 'jsdom',
    globals: true,
  },
})
