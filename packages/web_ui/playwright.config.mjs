import { defineConfig, devices } from '@playwright/test'

const PORT = 4174

export default defineConfig({
  testDir: 'test',
  testMatch: '*.spec.mjs',
  fullyParallel: true,
  forbidOnly: true,
  reporter: 'line',
  use: {
    baseURL: `http://127.0.0.1:${PORT}/test/`,
    viewport: { width: 1200, height: 800 },
    actionTimeout: 5000,
    contextOptions: { reducedMotion: 'reduce' },
  },
  webServer: {
    command: 'node test/bundle.mjs && node ../web/test/server.mjs',
    env: { PORT: String(PORT), ROOT: import.meta.dirname },
    port: PORT,
    reuseExistingServer: false,
  },
  projects: [
    {
      name: 'chromium',
      use: { ...devices['Desktop Chrome'], viewport: { width: 1200, height: 800 } },
    },
    {
      name: 'webkit',
      use: { ...devices['Desktop Safari'], viewport: { width: 1200, height: 800 } },
    },
    // Its test build does not start on every Mac
    ...(process.env.CI
      ? [
          {
            name: 'firefox',
            use: { ...devices['Desktop Firefox'], viewport: { width: 1200, height: 800 } },
          },
        ]
      : []),
  ],
})
