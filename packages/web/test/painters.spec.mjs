// The painter for machines without a graphics card draws what the other one does, and only there
import { expect, test } from './lab.mjs'

// Browsers name a card and what stands in for one in these ways
const CARDS = {
  'ANGLE (Apple, ANGLE Metal Renderer: Apple M3 Pro, Unspecified Version)': 'webgl2',
  'Apple GPU': 'webgl2',
  'ANGLE (NVIDIA, NVIDIA GeForce RTX 3060 Direct3D11 vs_5_0 ps_5_0, D3D11)': 'webgl2',
  'Adreno (TM) 740': 'webgl2',
  Mozilla: 'webgl2',
  'ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (Subzero) (0x0000C0DE)), SwiftShader driver)':
    'canvas',
  'llvmpipe, or similar': 'canvas',
  'ANGLE (Microsoft, Microsoft Basic Render Driver Direct3D11 vs_5_0 ps_5_0, D3D11)': 'canvas',
}
for (const [card, painter] of Object.entries(CARDS)) {
  test.describe(card, () => {
    test.use({ card })

    test(`is drawn on with ${painter}, and an app may choose`, async ({ page }) => {
      const used = await page.evaluate(async () => {
        const { box, createChart, walk } = window.lab
        const all = []
        for (const renderer of [undefined, 'auto', 'webgl2', 'canvas', 'auto']) {
          const chart = await createChart(box, { bars: walk(50), renderer })
          all.push(chart.renderer)
          chart.destroy()
        }
        return all
      })
      expect(used).toEqual([painter, painter, 'webgl2', 'canvas', painter])
    })
  })
}

test('a page without WebGL gets the other painter', async ({ page }) => {
  const used = await page.evaluate(async () => {
    const { box, createChart, walk, pixels, near } = window.lab
    const real = HTMLCanvasElement.prototype.getContext
    HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
      return kind === 'webgl2' ? null : real.call(this, kind, ...rest)
    }
    const chart = await createChart(box, { bars: walk(300), renderer: 'webgl2' })
    return [chart.renderer, near(await pixels(chart), '#2fbf71') > 2000]
  })
  expect(used).toEqual(['canvas', true])
})

test('a browser that goes on in software changes the painter', async ({ page }) => {
  const used = await page.evaluate(async () => {
    const { box, createChart, walk, pixels, frames, contexts } = window.lab
    const chart = await createChart(box, { bars: walk(300) })
    const gl = contexts.at(-1)
    const lose = gl.getExtension('WEBGL_lose_context')
    const event = (name) => new Promise((done) => gl.canvas.addEventListener(name, done))
    const lost = event('webglcontextlost')
    lose.loseContext()
    await lost
    // A browser gives one back only once its event is over
    await frames(1)
    WebGL2RenderingContext.prototype.getParameter = () => 'llvmpipe'
    const restored = event('webglcontextrestored')
    lose.restoreContext()
    await restored
    await pixels(chart)
    return chart.renderer
  })
  expect(used).toBe('canvas')
})

for (const deviceScaleFactor of [1, 2, 3]) {
  test.describe(`at ${deviceScaleFactor} pixels a point`, () => {
    test.use({ deviceScaleFactor })

    for (const theme of ['dark', 'light']) {
      test(`both painters draw the same ${theme} chart`, async ({ page, browserName }) => {
        test.slow()
        // A few pixels on the edge of a slanted line may round the other way. Chrome's stand-in for a
        // graphics card places corners 16 times less exactly than cards do, so more of them
        const most = browserName === 'chromium' ? 1 / 300 : 1 / 20_000
        const apart = await page.evaluate(
          async ([theme, most]) => {
            const { CASES, compare, drawn } = await import('./painters.js')
            const all = {}
            for (const name of Object.keys(CASES)) {
              const gl = await drawn(name, theme, 'webgl2')
              const canvas = await drawn(name, theme, 'canvas')
              if (gl.used !== 'webgl2' || canvas.used !== 'canvas') throw new Error('wrong painter')
              const { differ, pixels } = compare(gl.picture, canvas.picture)
              if (differ > pixels * most) all[name] = differ
            }
            return all
          },
          [theme, most],
        )
        expect(apart).toEqual({})
      })
    }
  })
}

test('what is drawn over a kept base is what a new chart shows', async ({ page }) => {
  const [before, after] = await page.evaluate(async () => {
    const { CASES } = await import('./painters.js')
    const { box, createChart, walk, pixels, hash, frames } = window.lab
    const bars = walk(300)
    const last = bars.at(-1)
    const make = async () => {
      const chart = await createChart(box, { bars, renderer: 'canvas', smoothing: 0 })
      for (const name of ['drawings', 'orders']) CASES[name](chart, bars)
      return chart
    }
    const moved = await make()
    // Each frame leaves something behind that the next has to clear
    for (const [dx, price] of [
      [100, 3],
      [350, -4],
      [600, 1],
    ]) {
      const at = { pointerId: 1, clientX: dx, clientY: 200 + dx / 4, bubbles: true }
      moved.element.dispatchEvent(new PointerEvent('pointermove', { pointerType: 'mouse', ...at }))
      moved.tick(last.time, last.close + price)
      await frames(2)
    }
    moved.element.dispatchEvent(new PointerEvent('pointerleave', { pointerId: 1 }))
    moved.tick(last.time, last.close)
    await frames(3)
    const seen = hash(await pixels(moved))
    // The same state with every pixel drawn again
    box.style.width = '700px'
    await frames(3)
    box.style.width = '800px'
    await frames(3)
    const again = hash(await pixels(moved))
    return [seen, again]
  })
  expect(after).toBe(before)
})

test('a see-through background lets the page through', async ({ page }) => {
  const [gl, canvas] = await page.evaluate(async () => {
    const { box, createChart, walk, pixels } = window.lab
    const seen = []
    for (const renderer of ['webgl2', 'canvas']) {
      const theme = { background: '#33669980' }
      const chart = await createChart(box, { bars: walk(300), theme, renderer, smoothing: 0 })
      const { data } = await pixels(chart)
      seen.push([...data.slice(4 * 300, 4 * 301)])
      chart.destroy()
    }
    return seen
  })
  expect(gl[3]).toBe(128)
  canvas.forEach((value, i) => expect(Math.abs(value - gl[i])).toBeLessThanOrEqual(2))
})
