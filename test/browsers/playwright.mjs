// Chrome as it is installed and the Firefox of Playwright, without a window
import { createRequire } from 'node:module'
import path from 'node:path'

import { browsers } from '../../packages/web/test/browsers.mjs'

const web = path.resolve(import.meta.dirname, '../../packages/web/package.json')
const { chromium, devices, firefox } = createRequire(web)('@playwright/test')
const { use } = browsers(devices).find(({ name }) => name === 'firefox')

export const openPlaywright = async (kind, url, viewport) => {
  const browser =
    kind === 'chrome'
      ? await chromium.launch({ channel: 'chrome' })
      : await firefox.launch(use.launchOptions)
  const context = await browser.newContext({ viewport, colorScheme: 'dark', hasTouch: true })
  const page = await context.newPage()
  const wrong = []
  page.on('pageerror', (error) => wrong.push(error.message))
  await page.goto(url)
  const { mouse, keyboard } = page
  return {
    run: (what, given) => page.evaluate(what, given),
    picture: () => page.screenshot(),
    move: ({ x, y }) => mouse.move(x, y),
    click: ({ x, y }) => mouse.click(x, y),
    // Only a finger brings the chart back to the newest bar this way; a mouse has a button for it
    double: async ({ x, y }) => {
      await page.touchscreen.tap(x, y)
      await page.touchscreen.tap(x, y)
    },
    drag: async (from, to, ms, rest) => {
      await mouse.move(from.x, from.y)
      await mouse.down()
      const began = performance.now()
      for (let part = 0; part < 1;) {
        part = Math.min(1, (performance.now() - began) / ms)
        await mouse.move(from.x + (to.x - from.x) * part, from.y + (to.y - from.y) * part)
      }
      await page.waitForTimeout(rest)
      await mouse.up()
    },
    zoom: async ({ x, y }, scale) => {
      await mouse.move(x, y)
      await keyboard.down('Control')
      for (let i = 0; i < 8; i++) await mouse.wheel(0, (-100 * Math.log(scale)) / 8)
      await keyboard.up('Control')
    },
    write: async (text) => {
      await keyboard.press('ControlOrMeta+A')
      await keyboard.type(text)
    },
    look: (to) => page.emulateMedia({ colorScheme: to }),
    size: (to) => page.setViewportSize(to),
    away: async (ms) => {
      const other = await context.newPage()
      await other.bringToFront()
      await page.waitForTimeout(ms)
      await other.close()
      await page.bringToFront()
    },
    reopen: () => page.reload(),
    errors: async () => wrong,
    name: async () => `${kind} ${browser.version()}`,
    close: () => browser.close(),
  }
}
