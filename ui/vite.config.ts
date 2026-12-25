import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vitest/config'

export default defineConfig(({ mode }) => ({
  plugins: [svelte()],
  build: {
    assetsInlineLimit: 0, // the window allows no inline content (SEC-07)
  },
  // Without "browser", the tests would load the part of Svelte that runs on a server.
  resolve: mode === 'test' ? { conditions: ['browser'] } : {},
  test: { environment: 'jsdom', include: ['src/**/*.test.ts'] },
}))
