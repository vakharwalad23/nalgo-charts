// A page with the package loaded, which fails the test on any error in it
import { test as base } from '@playwright/test'

export { expect } from '@playwright/test'

/** Collects what a page reports, of the kinds of message named. */
export const errorsOf = (page, kinds = ['error']) => {
  const wrong = []
  page.on('pageerror', (error) => wrong.push(error.message))
  page.on('console', (message) => {
    const text = message.text()
    // The driver's remarks on speed are about taking pictures of the page without a screen, and
    // Firefox looks for an icon by itself, which the policy of the page refuses
    const remark = text.includes('GL Driver Message') || text.includes('/favicon.ico')
    if (kinds.includes(message.type()) && !remark) wrong.push(text)
  })
  return wrong
}

export const test = base.extend({
  page: async ({ page }, use) => {
    const wrong = errorsOf(page)
    await page.goto('page.html')
    await page.waitForFunction(() => window.lab)
    await use(page)
    if (wrong.length > 0) throw new Error(`the page reported: ${wrong.join('\n')}`)
  },
})
