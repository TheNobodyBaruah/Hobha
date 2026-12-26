import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vitest/config'

export default defineConfig(({ mode }) => ({
  plugins: [svelte()],
  build: {
    assetsInlineLimit: 0, // the window allows no inline content (SEC-07)
    chunkSizeWarningLimit: 800, // in kB. three.js is large, but it is read from the disk and not from the internet
  },
  assetsInclude: ['**/*.glb'],
  server: { fs: { allow: ['.', '../assets'] } }, // for the tests: the models are not in this folder
  // Without "browser", the tests would load the part of Svelte that runs on a server.
  resolve: mode === 'test' ? { conditions: ['browser'] } : {},
  test: { environment: 'jsdom', include: ['src/**/*.test.ts'] },
}))
