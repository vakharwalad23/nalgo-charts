// Everything fits, reads well and is big enough to press at every size
import { button, expect, press, show, test } from './lab.mjs'

// What is cut off, too small to press or hard to read now
const inspect = (page, touch) =>
  page.evaluate((touch) => {
    const all = []
    const visit = (root) => {
      for (const element of root.querySelectorAll('*')) {
        all.push(element)
        if (element.shadowRoot) visit(element.shadowRoot)
      }
    }
    visit(document)
    const up = (element) => element.parentElement ?? element.getRootNode().host ?? null
    const within = (element, test) => {
      for (let at = element; at; at = up(at)) if (test(at)) return at
      return null
    }
    // Colors as the browser paints them, whatever way they are written
    const pen = new OffscreenCanvas(1, 1).getContext('2d', { willReadFrequently: true })
    const parts = (color) => {
      pen.clearRect(0, 0, 1, 1)
      pen.fillStyle = color
      pen.fillRect(0, 0, 1, 1)
      return [...pen.getImageData(0, 0, 1, 1).data]
    }
    const light = ([r, g, b]) => {
      const [x, y, z] = [r, g, b].map((part) => {
        const share = part / 255
        return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4
      })
      return 0.2126 * x + 0.7152 * y + 0.0722 * z
    }
    const ground = (element) => {
      const colors = []
      within(element, (at) => {
        const color = parts(getComputedStyle(at).backgroundColor)
        if (color[3] > 0) colors.push(color)
        return color[3] === 255
      })
      return colors.reduceRight((under, [r, g, b, a]) =>
        [r, g, b].map((part, i) => (part * a + under[i] * (255 - a)) / 255),
      )
    }
    const open = all.findLast((one) => one.matches('dialog[open], .menu:popover-open'))
    const found = []
    for (const element of all) {
      const box = element.getBoundingClientRect()
      const shown = box.width > 0 && box.height > 0 && element.checkVisibility()
      if (!shown || (open && !within(element, (at) => at === open))) continue
      const text = [...element.childNodes].some((one) => one.nodeType === 3 && one.data.trim())
      const press = element.matches('button, input:not([type=checkbox]), select, label.check')
      if (!text && !press) continue
      const name = `${element.localName} "${(element.ariaLabel ?? element.textContent).trim().slice(0, 40)}"`
      const scrolls = within(element, (at) =>
        at.matches('.scroll, .body, .menu, .rail, .code, .phone'),
      )
      if (
        !scrolls &&
        (box.left < -1 || box.right > innerWidth + 1 || box.bottom > innerHeight + 1)
      ) {
        found.push(`${name} is outside of the window`)
      }
      if (press && touch && (box.height < 39.5 || box.width < 39.5)) {
        found.push(`${name} is ${Math.round(box.width)} x ${Math.round(box.height)}`)
      }
      if (press && !element.ariaLabel && !element.textContent.trim() && !element.labels?.length) {
        found.push(`${name} has no name`)
      }
      if (text && !element.closest('svg, :disabled')) {
        const [a, b] = [parts(getComputedStyle(element).color), ground(element)].map(light)
        const ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05)
        if (ratio < 4.5) found.push(`${name} has a contrast of ${ratio.toFixed(2)}`)
      }
    }
    if (document.documentElement.scrollWidth > innerWidth) found.push('the page scrolls sideways')
    return found
  }, touch)

for (const [width, height, touch, colorScheme] of [
  [320, 568, true, 'dark'],
  [390, 844, true, 'light'],
  [844, 390, true, 'dark'],
  [1024, 768, true, 'light'],
  [320, 480, false, 'light'],
  [700, 500, false, 'dark'],
  [1280, 800, false, 'light'],
  [2560, 1440, false, 'dark'],
]) {
  test.describe(`${width} x ${height}${touch ? ' under a finger' : ''}`, () => {
    test.use({ viewport: { width, height }, hasTouch: touch, colorScheme })

    test('fits, reads well and can be pressed', async ({ page }) => {
      await show(page)
      await page.evaluate((touch) => {
        const { deck } = window.rig
        deck.touch = touch
        deck.compare(window.lab.birch)
        deck.addIndicator('macd')
        deck.setIndicator({ ...deck.setup.indicators[0], inputs: { fast: -5 } })
      }, touch)
      await expect(page.getByRole('button', { name: /^MACD did not draw/ })).toBeVisible()
      const fine = async (what) => expect(await inspect(page, touch), what).toEqual([])
      await fine('the chart')

      await press(page, 'Chart settings')
      for (const name of ['Look', 'Candles', 'Scale', 'Labels', 'Grid']) {
        await press(page, name)
        await fine(name)
      }
      await press(page, 'Close', 'Indicators, 1 on the chart')
      await fine('indicators')
      await press(page, 'Settings of MACD')
      await expect(button(page, 'Save')).toBeEnabled()
      await fine('inputs')
      await press(page, 'Back', 'Write an indicator')
      await fine('script')
      await press(page, 'Close', 'More chart tools')
      await fine('menu')
      await page.getByRole('menuitem', { name: 'Pattern settings' }).click()
      await fine('patterns')
      await press(page, 'Close', 'Change symbol, now ACME')
      await expect(page.getByText('Birch Mills')).toBeVisible()
      await fine('symbols')
      await press(page, 'Close')
      if (touch && width < 600) {
        await press(page, 'Show drawing tools')
        await fine('drawing')
        await press(page, 'Pick a drawing tool')
        await fine('tools')
      }
    })
  })
}

// Four charts on a phone, and one beside other things in a low window
for (const [width, height] of [
  [195, 380],
  [400, 276],
]) {
  test.describe(`${width} x ${height}`, () => {
    test.use({ viewport: { width, height }, hasTouch: true })

    test('keeps the room for the bars', async ({ page }) => {
      await show(page)
      await page.evaluate(() => (window.rig.deck.touch = true))
      await expect(page.getByLabel('Trade from the chart')).toHaveCount(0)
      const chart = await page.locator('canvas').first().boundingBox()
      expect(chart.height).toBeGreaterThan(height / 2)
      expect(await inspect(page, true)).toEqual([])
    })
  })
}
