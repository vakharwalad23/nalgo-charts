import { defineConfig, devices } from '@playwright/test'

const PORT = 4173

export default defineConfig({
  testDir: 'test',
  testMatch: '*.spec.mjs',
  fullyParallel: true,
  forbidOnly: true,
  reporter: 'line',
  use: { baseURL: `http://127.0.0.1:${PORT}/test/`, viewport: { width: 1000, height: 700 } },
  webServer: {
    command: 'node test/bundle.mjs && node test/server.mjs',
    env: { PORT: String(PORT) },
    port: PORT,
    reuseExistingServer: false,
  },
  projects: [
    { name: 'chromium', use: devices['Desktop Chrome'] },
    { name: 'webkit', use: devices['Desktop Safari'] },
    // Its test build does not start on every Mac
    ...(process.env.CI ? [{ name: 'firefox', use: devices['Desktop Firefox'] }] : []),
  ],
})
