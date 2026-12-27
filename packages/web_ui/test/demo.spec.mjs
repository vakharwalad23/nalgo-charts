// The demo site: every plugin has a switch, and each switch changes the chart
import { expect, test as base } from '@playwright/test'

const test = base.extend({
  // Playwright takes a picture with a style of its own, which the policy of the page refuses in WebKit
  pictures: [false, { option: true }],
  page: async ({ page, pictures }, use) => {
    const wrong = []
    page.on('pageerror', (error) => wrong.push(error.message))
    page.on('console', (message) => {
      const text = message.text()
      const known =
        text.includes('/favicon.ico') || (pictures && text.startsWith('Refused to apply a style'))
      if (message.type() === 'error' && !known) wrong.push(text)
    })
    await use(page)
    expect(wrong).toEqual([])
  },
})

const open = async (page) => {
  await page.goto('http://127.0.0.1:4176/demo/index.html')
  await page.waitForSelector('body[data-ready=full]')
}
const picture = (page) => page.locator('#chart').screenshot()
/** The chart once nothing on it moves. */
const still = async (page) => {
  let last = await picture(page)
  await expect
    .poll(async () => {
      const earlier = last
      last = await picture(page)
      return last.equals(earlier)
    })
    .toBe(true)
  return last
}

test.describe(() => {
  test.use({ pictures: true })

  test('every plugin has a switch that changes the picture', async ({ page }) => {
    // Neither trades nor the clock move, so only a switch can change the picture
    await page.clock.setFixedTime(new Date('2026-06-01T12:00:00Z'))
    await page.addInitScript(() => (window.setInterval = () => 0))
    await open(page)
    const switches = page.locator('#plugins input')
    await expect(switches).toHaveCount(11)

    for (const input of await switches.all()) {
      const name = await input.getAttribute('name')
      const before = await still(page)
      const on = await input.isChecked()
      await input.setChecked(!on)
      await expect
        .poll(async () => (await picture(page)).equals(before), { message: `${name}, first` })
        .toBe(false)
      await input.setChecked(on)
      await expect
        .poll(async () => (await picture(page)).equals(before), { message: `${name}, back` })
        .toBe(true)
    }
  })
})

test('the core alone shows the bars and has nothing to switch', async ({ page }) => {
  await open(page)
  await page.getByLabel('The core alone').check()
  await page.waitForSelector('body[data-ready=core]')
  for (const input of await page.locator('#plugins input').all()) await expect(input).toBeDisabled()
  await page.getByLabel('Every plugin').check()
  await page.waitForSelector('body[data-ready=full]')
  await expect(page.locator('#plugins input').first()).toBeEnabled()
})

test('nothing is wider than a phone', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 740 })
  await open(page)
  const wide = await page.evaluate(() => document.documentElement.scrollWidth)
  expect(wide).toBeLessThanOrEqual(360)
  await page.getByLabel('Light').check()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
})

test('the page with the controls starts', async ({ page }) => {
  await page.goto('http://127.0.0.1:4176/demo/controls.html')
  await expect(page.getByRole('button', { name: 'Trend line', exact: true })).toBeVisible()
})
