// A page with the package loaded, which fails the test on any error in it
import { test as base } from '@playwright/test'

export { expect } from '@playwright/test'

export const test = base.extend({
  page: async ({ page }, use) => {
    const wrong = []
    page.on('pageerror', (error) => wrong.push(error.message))
    page.on('console', (message) => {
      if (message.type() === 'error') wrong.push(message.text())
    })
    await page.goto('page.html')
    await page.waitForFunction(() => window.lab)
    await use(page)
    if (wrong.length > 0) throw new Error(`the page reported: ${wrong.join('\n')}`)
  },
})
