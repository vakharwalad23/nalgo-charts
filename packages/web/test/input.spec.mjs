// What a reader does with a mouse, a finger, a trackpad and the keyboard
import { expect, test } from './lab.mjs'

const start = (page, options = {}) =>
  page.evaluate(async (options) => {
    const { box, createChart, walk, frames } = window.lab
    window.chart = await createChart(box, { bars: walk(600), smoothing: 0, ...options })
    await frames()
    return window.chart.view()
  }, options)

const view = (page) =>
  page.evaluate(async () => {
    await window.lab.frames()
    return window.chart.view()
  })

// Touches as the browser would send them, each a list of [type, id, x, y]
const touch = (page, ...events) =>
  page.evaluate((events) => {
    const target = window.chart.element
    const { left, top } = target.getBoundingClientRect()
    for (const [type, pointerId, x, y] of events) {
      target.dispatchEvent(
        new PointerEvent(type, {
          pointerId,
          pointerType: 'touch',
          clientX: left + x,
          clientY: top + y,
          bubbles: true,
          cancelable: true,
        }),
      )
    }
  }, events)

test('dragging pans, and the wheel pans and zooms', async ({ page }) => {
  const first = await start(page)
  await page.mouse.move(400, 200)
  await page.mouse.down()
  await page.mouse.move(500, 200, { steps: 5 })
  await page.mouse.up()
  const dragged = await view(page)
  expect(dragged.from).toBeLessThan(first.from)
  expect(dragged.to - dragged.from).toBeCloseTo(first.to - first.from, -4)

  await page.mouse.wheel(0, 200)
  const wheeled = await view(page)
  expect(wheeled.to - wheeled.from).not.toBeCloseTo(dragged.to - dragged.from, -4)
})

test('the page does not scroll under a wheel on the chart', async ({ page }) => {
  await start(page)
  const kept = await page.evaluate(() => {
    const event = new WheelEvent('wheel', { deltaY: 10, bubbles: true, cancelable: true })
    window.chart.element.dispatchEvent(event)
    return event.defaultPrevented
  })
  expect(kept).toBe(true)
})

test('a trackpad pinch zooms in, with and without the events of Safari', async ({ page }) => {
  const first = await start(page)
  await page.evaluate(() => {
    const options = { deltaY: -30, ctrlKey: true, clientX: 300, clientY: 200, cancelable: true }
    window.chart.element.dispatchEvent(new WheelEvent('wheel', options))
  })
  const wheeled = await view(page)
  expect(wheeled.to - wheeled.from).toBeLessThan(first.to - first.from)
  await page.evaluate(() => {
    for (const [type, scale] of [
      ['gesturestart', 1],
      ['gesturechange', 1.2],
      ['gesturechange', 1.5],
      ['gestureend', 1.5],
    ]) {
      const event = new Event(type, { cancelable: true })
      window.chart.element.dispatchEvent(
        Object.assign(event, { scale, clientX: 300, clientY: 200 }),
      )
    }
  })
  const pinched = await view(page)
  expect((wheeled.to - wheeled.from) / (pinched.to - pinched.from)).toBeCloseTo(1.5, 1)
})

test('two fingers zoom', async ({ page }) => {
  const first = await start(page)
  await touch(
    page,
    ['pointerdown', 1, 300, 200],
    ['pointerdown', 2, 400, 200],
    ['pointermove', 1, 250, 200],
    ['pointermove', 2, 450, 200],
    ['pointerup', 1, 250, 200],
    ['pointerup', 2, 450, 200],
  )
  const zoomed = await view(page)
  expect(zoomed.to - zoomed.from).toBeLessThan(0.7 * (first.to - first.from))
})

test('two taps show the newest bars again', async ({ page }) => {
  const first = await start(page)
  await page.mouse.move(300, 200)
  await page.mouse.down()
  await page.mouse.move(600, 200, { steps: 4 })
  await page.mouse.up()
  expect((await view(page)).to).toBeLessThan(first.to)
  const tap = [
    ['pointerdown', 1, 300, 200],
    ['pointerup', 1, 300, 200],
  ]
  await touch(page, ...tap, ...tap)
  expect((await view(page)).to).toBeCloseTo(first.to, -4)
})

test('a resting finger moves the crosshair and not the chart', async ({ page }) => {
  const first = await start(page)
  const picture = () => page.evaluate(() => window.lab.pixels(window.chart).then(window.lab.hash))
  const before = await picture()
  await touch(page, ['pointerdown', 1, 300, 200])
  // The crosshair comes with the long press
  await expect.poll(picture).not.toBe(before)
  await touch(page, ['pointermove', 1, 420, 220])
  expect(await view(page)).toEqual(first)
  await touch(page, ['pointerup', 1, 420, 220])
  expect(await picture()).toBe(before)
})

test('the keyboard moves the chart once it has the focus', async ({ page }) => {
  const first = await start(page)
  await page.keyboard.press('Tab')
  expect(await page.evaluate(() => document.activeElement === window.chart.element)).toBe(true)
  await page.keyboard.press('ArrowLeft')
  const moved = await view(page)
  expect(moved.from).toBeLessThan(first.from)
  // Keys the chart has no use for stay the page's
  const kept = await page.evaluate(() => {
    const event = new KeyboardEvent('keydown', { code: 'F5', cancelable: true })
    window.chart.element.dispatchEvent(event)
    return event.defaultPrevented
  })
  expect(kept).toBe(false)
})

test('a click asks for a trade once click trading is armed', async ({ page }) => {
  await start(page)
  const at = await page.evaluate(() => {
    window.trades = []
    window.chart.on('tradeAt', (trade) => window.trades.push(trade))
    window.chart.trading.clickTrade('buy')
    const { top, bottom, y, height } = window.chart.view()
    const last = window.chart.options.bars.at(-1).close
    return y + ((top - last) / (top - bottom)) * height
  })
  for (const y of [at + 30, at - 30]) {
    await page.mouse.move(300, y)
    await page.mouse.down()
    await page.mouse.up()
  }
  const trades = await page.evaluate(() => window.trades)
  expect(trades.map(({ side, order_type }) => [side, order_type])).toEqual([
    ['buy', 'limit'],
    ['buy', 'stop-limit'],
  ])
})

test('a drawing is made with the mouse and taken back with the keys', async ({ page }) => {
  await start(page)
  await page.evaluate(() => {
    window.changes = 0
    window.chart.on('stateChanged', () => window.changes++)
    window.chart.drawings.setTool('segment')
  })
  for (const [x, y] of [
    [200, 150],
    [400, 250],
  ]) {
    await page.mouse.move(x, y)
    await page.mouse.down()
    await page.mouse.up()
  }
  const count = () => page.evaluate(() => window.chart.drawings.all().length)
  expect(await count()).toBe(1)
  expect(await page.evaluate(() => window.changes)).toBeGreaterThan(0)
  expect(await page.evaluate(() => [window.chart.undo(), window.chart.undo()])).toEqual([
    true,
    false,
  ])
  expect(await count()).toBe(0)
  await page.evaluate(() => window.chart.redo())
  expect(await count()).toBe(1)
})
