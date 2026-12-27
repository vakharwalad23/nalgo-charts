// A page with a chart and its controls, which fails the test on any error in it
import { test as base } from '@playwright/test'

export { expect } from '@playwright/test'

export const test = base.extend({
  page: async ({ page }, use) => {
    const wrong = []
    page.on('pageerror', (error) => wrong.push(error.message))
    page.on('console', (message) => {
      // Firefox looks for an icon by itself, which the policy of the page refuses
      if (message.type() === 'error' && !message.text().includes('/favicon.ico')) {
        wrong.push(message.text())
      }
    })
    await page.goto('page.html')
    await page.waitForFunction(() => window.lab)
    await use(page)
    if (wrong.length > 0) throw new Error(`the page reported: ${wrong.join('\n')}`)
  },
})

/** Shows a chart with its controls and waits for its bars. */
export const show = (page, options = {}) =>
  page.evaluate(async (options) => {
    window.rig = window.lab.makeRig(options)
    await window.lab.settled(window.rig.deck)
    await window.rig.element?.updateComplete
  }, options)

/** Waits until a chart that loads again is done. */
export const settle = (page) => page.evaluate(() => window.lab.settled(window.rig.deck))

/** A button by its name; the last one is that of the page on top. */
export const button = (page, name) => page.getByRole('button', { name, exact: true }).last()

/** Presses buttons by their names. */
export const press = async (page, ...names) => {
  for (const name of names) await button(page, name).click()
}

/** Picks an entry of the open menu. */
export const pick = (page, name) =>
  page
    .getByRole('menuitem', { name, exact: true })
    .or(page.getByRole('menuitemcheckbox', { name, exact: true }))
    .click()

/** Clicks the chart at a share of its width and height. */
export const clickChart = async (page, x, y) => {
  const box = await page.locator('.drawn').boundingBox()
  await page.mouse.click(box.x + box.width * x, box.y + box.height * y)
}
