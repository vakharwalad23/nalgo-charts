import { defineConfig, devices } from '@playwright/test'

import { browsers } from '../web/test/browsers.mjs'

const PORT = 4174

export default defineConfig({
  testDir: 'test',
  testMatch: '*.spec.mjs',
  fullyParallel: true,
  forbidOnly: true,
  reporter: 'line',
  use: {
    baseURL: `http://127.0.0.1:${PORT}/test/`,
    actionTimeout: 5000,
    contextOptions: { reducedMotion: 'reduce' },
  },
  webServer: {
    command: 'node test/bundle.mjs && node ../web/test/server.mjs',
    env: { PORT: String(PORT), ROOT: import.meta.dirname },
    port: PORT,
    reuseExistingServer: false,
  },
  projects: browsers(devices, { width: 1200, height: 800 }),
})
