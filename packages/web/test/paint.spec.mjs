// What the painters put on the screen
import { expect, test } from './lab.mjs'

test('a chart is drawn under a strict content security policy', async ({ page }) => {
  const seen = await page.evaluate(async () => {
    const { box, createChart, walk, pixels, near } = window.lab
    const chart = await createChart(box, { bars: walk(300), label: 'ACME' })
    const picture = await pixels(chart)
    const { width, height } = picture
    return { renderer: chart.renderer, width, height, up: near(picture, '#2fbf71') }
  })
  expect(seen.renderer).toBe('webgl2')
  expect([seen.width, seen.height]).toEqual([800, 500].map((side) => side * devicePixels(page)))
  expect(seen.up).toBeGreaterThan(2000)
})

test.describe('a pixel ratio the browser only pretends to', () => {
  test.use({ deviceScaleFactor: 1.5 })

  test('fills the picture and keeps the crosshair under the pointer', async ({ page }) => {
    await page.evaluate(async () => {
      const { box, createChart, walk, frames } = window.lab
      window.chart = await createChart(box, { bars: walk(300) })
      window.chart.drawings.edit({ next: { color: '#ff00ff' } })
      window.chart.drawings.setTool('horizontalStraightLine')
      await frames(4)
    })
    await page.mouse.click(500, 250)
    const [width, height, row] = await page.evaluate(async () => {
      const { width, height, data } = await window.lab.pixels(window.chart)
      // The left edge, where nothing else is drawn in that color
      const pink = (y) => data[y * width * 4] > 200 && data[y * width * 4 + 1] < 60
      return [width, height, Array.from({ length: height }, (_, y) => y).find(pink)]
    })
    expect([width, height]).toEqual([1200, 750])
    expect(Math.abs(row - 375)).toBeLessThanOrEqual(2)
  })
})

const devicePixels = (page) =>
  page.viewportSize() && (test.info().project.use.deviceScaleFactor ?? 1)

test('a kept base looks the same as one drawn anew', async ({ page }) => {
  const [first, kept, wasKept] = await page.evaluate(async () => {
    const { box, createChart, walk, pixels, hash } = window.lab
    const chart = await createChart(box, { bars: walk(300), smoothing: 0 })
    const first = hash(await pixels(chart))
    const kept = []
    for (let i = 0; i < 4; i++) kept.push(hash(await pixels(chart)))
    return [first, kept, chart.keepsBase]
  })
  expect(wasKept).toBe(true)
  expect(kept).toEqual(Array(4).fill(first))
})

test('charts past the first ones share a context and look the same', async ({ page }) => {
  const hashes = await page.evaluate(async () => {
    const { box, createChart, walk, pixels, hash } = window.lab
    const all = []
    for (let i = 0; i < 9; i++) {
      const cell = document.createElement('div')
      Object.assign(cell.style, { width: '400px', height: '250px', float: 'left' })
      box.append(cell)
      const chart = await createChart(cell, { bars: walk(300), smoothing: 0 })
      await pixels(chart)
      all.push(hash(await pixels(chart)))
    }
    return all
  })
  expect(new Set(hashes).size).toBe(1)
})

test('making and removing many charts keeps within the contexts a browser gives', async ({
  page,
}) => {
  const warnings = []
  page.on('console', (message) => warnings.push(message.text()))
  const left = await page.evaluate(async () => {
    const { box, createChart, walk } = window.lab
    for (let i = 0; i < 40; i++) (await createChart(box, { bars: walk(50) })).destroy()
    const last = await createChart(box, { bars: walk(50) })
    const renderer = last.renderer
    last.destroy()
    return [renderer, box.childElementCount]
  })
  expect(left).toEqual(['webgl2', 0])
  expect(warnings.filter((text) => /too many active webgl/i.test(text))).toEqual([])
})

for (const place of ['its own', 'the shared']) {
  test(`${place} context is lost and comes back`, async ({ page }) => {
    const seen = await page.evaluate(async (place) => {
      const { box, createChart, walk, pixels, hash, near, contexts } = window.lab
      const others = place === 'its own' ? 0 : 4
      for (let i = 0; i < others; i++) await createChart(document.createElement('div'))
      const chart = await createChart(box, { bars: walk(300), smoothing: 0 })
      await pixels(chart)
      const before = hash(await pixels(chart))
      const gl = contexts.at(-1)
      const lose = gl.getExtension('WEBGL_lose_context')
      const event = (name) => new Promise((done) => gl.canvas.addEventListener(name, done))
      const lost = event('webglcontextlost')
      lose.loseContext()
      await lost
      const without = [chart.renderer, near(await pixels(chart), '#2fbf71') > 2000]
      const restored = event('webglcontextrestored')
      lose.restoreContext()
      await restored
      await pixels(chart)
      return { before, without, after: hash(await pixels(chart)), renderer: chart.renderer }
    }, place)
    expect(seen.without).toEqual(['canvas', true])
    expect(seen.renderer).toBe('webgl2')
    expect(seen.after).toBe(seen.before)
  })
}

test('the canvas painter draws the same chart', async ({ page }) => {
  const [gl, canvas] = await page.evaluate(async () => {
    const { box, createChart, walk, pixels, near } = window.lab
    const counts = []
    for (const renderer of ['auto', 'canvas']) {
      const chart = await createChart(box, { bars: walk(300), renderer, smoothing: 0 })
      const picture = await pixels(chart)
      counts.push(['#2fbf71', '#f0565a', '#262c35'].map((color) => near(picture, color)))
      chart.destroy()
    }
    return counts
  })
  canvas.forEach((count, i) => {
    expect(count).toBeGreaterThan(gl[i] * 0.75)
    expect(count).toBeLessThan(gl[i] * 1.25)
  })
})

test('words the chart has no letters for are drawn by the browser', async ({ page }) => {
  // "Order" in Hindi and "sell" in Japanese
  const words = ['\u0911\u0930\u094d\u0921\u0930', '\u58f2\u308a']
  const [without, latin, ...others] = await page.evaluate(async (words) => {
    const { box, createChart, walk, pixels, hash } = window.lab
    const bars = walk(300)
    const chart = await createChart(box, { bars })
    const all = [hash(await pixels(chart))]
    for (const label of ['Order', ...words]) {
      chart.alerts.set({ id: 'a', label, price: bars.at(-1).close + 1 })
      all.push(hash(await pixels(chart)))
    }
    return all
  }, words)
  expect(new Set([without, latin, ...others]).size).toBe(4)
})

test('a chart asks for no frames once nothing moves', async ({ page }) => {
  const asked = await page.evaluate(async () => {
    const { box, createChart, walk, frames } = window.lab
    const chart = await createChart(box, { bars: walk(300), smoothing: 0 })
    await frames(10)
    const real = window.requestAnimationFrame
    let count = 0
    window.requestAnimationFrame = (run) => (count++, real(run))
    // Counts its own frames through the browser's function
    await new Promise((done) => {
      let left = 30
      const next = () => (left-- > 0 ? real(next) : done())
      next()
    })
    const idle = count
    const last = chart.options.bars.at(-1)
    chart.tick(last.time, last.close + 0.5)
    chart.tick(last.time, last.close + 1)
    return [idle, count - idle]
  })
  expect(asked).toEqual([0, 1])
})

test('a chart out of sight draws nothing until it is back', async ({ page }) => {
  const [hidden, back] = await page.evaluate(async () => {
    const { box, createChart, walk, frames } = window.lab
    const chart = await createChart(box, { bars: walk(300), smoothing: 0 })
    let drawn = 0
    chart.on('view', () => drawn++)
    await frames(5)
    box.style.marginTop = '5000px'
    await frames(5)
    drawn = 0
    const bars = chart.options.bars
    chart.load(bars.slice(0, 200))
    await frames(5)
    const hidden = drawn
    box.style.marginTop = '0'
    await frames(5)
    return [hidden, drawn]
  })
  expect(hidden).toBe(0)
  expect(back).toBeGreaterThan(0)
})

test('the picture follows the size of its element', async ({ page }) => {
  const sizes = await page.evaluate(async () => {
    const { box, createChart, walk, frames, pixels } = window.lab
    const chart = await createChart(box, { bars: walk(300), smoothing: 0 })
    const sizes = []
    for (const [width, height] of [
      [800, 500],
      [320, 240.5],
      [0, 0],
      [640, 300],
    ]) {
      Object.assign(box.style, { width: `${width}px`, height: `${height}px` })
      await frames(3)
      const { width: w, height: h } = chart.view()
      const picture = width > 0 ? await pixels(chart) : { width: 0 }
      sizes.push([picture.width / devicePixelRatio, w > 0, h > 0])
    }
    return sizes
  })
  expect(sizes.map(([width]) => width)).toEqual([800, 320, 0, 640])
  expect(sizes[3]).toEqual([640, true, true])
})
