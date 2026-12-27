import { defineConfig, devices } from '@playwright/test'

import { browsers } from './test/browsers.mjs'

const PORT = 4173

export default defineConfig({
  testDir: 'test',
  testMatch: '*.spec.mjs',
  fullyParallel: true,
  forbidOnly: true,
  reporter: 'line',
  use: { baseURL: `http://127.0.0.1:${PORT}/test/` },
  webServer: {
    command: 'node test/bundle.mjs && node test/server.mjs',
    env: { PORT: String(PORT) },
    port: PORT,
    reuseExistingServer: false,
  },
  projects: browsers(devices, { width: 1000, height: 700 }),
})
