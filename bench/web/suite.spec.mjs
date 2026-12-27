// Whether the suite does what it says with every library: no figures, only that each chart shows the
// same bars and moves when it is moved
import { expect, test } from '@playwright/test'

import { ENGINES } from './engines.js'
import { SCENARIOS } from './scenarios.js'

const MINUTE = 60_000

const open = async (page, address) => {
  const wrong = []
  page.on('pageerror', (error) => wrong.push(error.message))
  page.on('console', (message) => message.type() === 'error' && wrong.push(message.text()))
  await page.goto(address)
  return wrong
}

for (const [engine, { plugins: has = true }] of Object.entries(ENGINES)) {
  test(`${engine}: a first chart shows`, async ({ page }) => {
    const wrong = await open(page, `first-${engine}.html`)
    expect(await page.evaluate(() => window.first)).toBeGreaterThan(0)
    expect(wrong).toEqual([])
  })

  for (const [name, { plugins = false, moves }] of Object.entries(SCENARIOS)) {
    if (plugins && !has) continue
    test(`${engine}: ${name}`, async ({ page }) => {
      const wrong = await open(page, 'run.html')
      await page.waitForFunction(() => window.bench)
      await page.evaluate(([engine, name]) => window.bench.prepare(engine, name, 0), [engine, name])
      const before = await page.evaluate(() => window.bench.range())
      if (name === 'ticks') {
        // The axes take a little more or less room, so the count is not quite the same
        expect(Math.abs((before.to - before.from) / MINUTE - 190)).toBeLessThan(8)
      }
      const picture = await page.screenshot()
      const figures = await page.evaluate(() => window.bench.go(400))
      const after = await page.evaluate(() => window.bench.range())
      expect(figures.frames).toBeGreaterThan(5)
      const [from, width] = [
        after.from - before.from,
        after.to - after.from - (before.to - before.from),
      ]
      if (moves === 'from') expect(Math.abs(from)).toBeGreaterThan(5 * MINUTE)
      if (moves === 'width') expect(Math.abs(width)).toBeGreaterThan(5 * MINUTE)
      const last = await page.screenshot({
        path: process.env.SHOTS && `${process.env.SHOTS}/${name}-${engine}.png`,
      })
      expect(last.equals(picture)).toBe(false)
      expect(wrong).toEqual([])
    })
  }
}

test('drawing that comes before the suite in a frame is counted', async ({ page }) => {
  await open(page, 'run.html')
  await page.waitForFunction(() => window.bench)
  const work = await page.evaluate(async () => {
    await window.bench.prepare('nalgo_core', 'crosshair', 0)
    const busy = () => {
      const until = performance.now() + 4
      while (performance.now() < until);
      requestAnimationFrame(busy)
    }
    requestAnimationFrame(busy)
    return (await window.bench.go(400)).work_p50
  })
  expect(work).toBeGreaterThan(4)
})

// A library that waits for the next frame would else draw half as often as one that glides
test('every library draws a move in the frame it came in', async ({ page }) => {
  test.setTimeout(60_000)
  await page.addInitScript(() => {
    window.drawn = 0
    const note = (kind, names) => {
      for (const name of names) {
        const own = kind[name]
        kind[name] = function (...given) {
          window.drawn++
          return own.apply(this, given)
        }
      }
    }
    note(CanvasRenderingContext2D.prototype, ['fillRect', 'clearRect', 'drawImage', 'stroke'])
    note(WebGL2RenderingContext.prototype, ['clear'])
  })
  for (const engine of Object.keys(ENGINES)) {
    for (const name of ['drag', 'crosshair']) {
      await open(page, 'run.html')
      await page.waitForFunction(() => window.bench)
      const share = await page.evaluate(
        async ([engine, name]) => {
          await window.bench.prepare(engine, name, 200)
          let [frames, with_drawing, before] = [0, 0, window.drawn]
          const look = () => {
            frames++
            if (window.drawn > before) with_drawing++
            before = window.drawn
            if (frames < 30) requestAnimationFrame(look)
          }
          requestAnimationFrame(look)
          await window.bench.go(800)
          return with_drawing / frames
        },
        [engine, name],
      )
      expect(share, `${engine} ${name}`).toBeGreaterThan(0.9)
    }
  }
})

// A screen of 120 frames a second gets through the start of a run in half the time
test('every chart that is dragged moves on a fast screen too', async ({ page }) => {
  test.setTimeout(60_000)
  await page.addInitScript(() => {
    let waiting = []
    let id = 0
    setInterval(() => {
      const [now, calls] = [performance.now(), waiting]
      waiting = []
      for (const [, call] of calls) call(now)
    }, 1000 / 120)
    window.requestAnimationFrame = (call) => (waiting.push([++id, call]), id)
    window.cancelAnimationFrame = (gone) => (waiting = waiting.filter(([one]) => one !== gone))
  })
  for (const engine of Object.keys(ENGINES)) {
    for (const name of ['drag', 'flick', 'zoom']) {
      const wrong = await open(page, 'run.html')
      await page.waitForFunction(() => window.bench)
      await page.evaluate(([engine, name]) => window.bench.prepare(engine, name, 0), [engine, name])
      await page.evaluate(() => window.bench.go(500))
      expect(wrong).toEqual([])
    }
  }
})

test('a visitor runs it and sees every figure', async ({ page }) => {
  test.setTimeout(120_000)
  const wrong = await open(page, 'index.html?ms=100')
  for (const name of ['KLineChart', 'Lightweight Charts']) await page.getByLabel(name).uncheck()
  await page.getByRole('button', { name: 'Run' }).click()
  await expect(page.getByRole('status')).toHaveText('Done.', { timeout: 110_000 })
  const rows = page.getByRole('row')
  await expect(rows).toHaveCount(Object.keys(SCENARIOS).length + 3)
  await expect(rows.filter({ hasText: 'Load 50,000 bars' })).toContainText(/\d+\.\d/)
  // The core has no indicators to time
  await expect(rows.filter({ hasText: '10 drawings on 50,000' })).toContainText('none')
  await page.screenshot({
    path: process.env.SHOTS && `${process.env.SHOTS}/index.png`,
    fullPage: true,
  })
  expect(wrong).toEqual([])
})
