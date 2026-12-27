// The browsers both web packages are tested in
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

// macOS 27 keeps a terminal out of the folder Firefox has its own data in, and it does not start
// without one. This is Mozilla's setting for another
const data = path.join(os.tmpdir(), 'nalgo-charts-firefox')
fs.mkdirSync(data, { recursive: true })

/** `devices` comes from the Playwright of the package that asks, which must be the only one loaded. */
export const browsers = (devices, viewport) =>
  [
    { name: 'chromium', use: devices['Desktop Chrome'] },
    { name: 'webkit', use: devices['Desktop Safari'] },
    {
      name: 'firefox',
      use: {
        ...devices['Desktop Firefox'],
        launchOptions: { env: { ...process.env, MOZ_APP_DATA: data } },
      },
    },
  ].map(({ name, use }) => ({ name, use: { ...use, viewport } }))
