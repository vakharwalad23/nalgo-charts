// What an app does with a chart
import { expect, test } from './lab.mjs'

test('one new bar and one changed bar keep the view', async ({ page }) => {
  const seen = await page.evaluate(async () => {
    const { box, createChart, walk } = window.lab
    const bars = walk(301)
    const chart = await createChart(box, { bars: bars.slice(0, 300), smoothing: 0 })
    chart.element.focus()
    chart.pressKey('ArrowLeft')
    const before = chart.view()
    const added = chart.update(bars[300])
    const changed = chart.update({ ...bars[300], close: bars[300].close + 1 })
    const { from } = chart.view()
    return { added, changed, kept: from === before.from, gap: chart.update(walk(400).slice(-2)) }
  })
  expect(seen).toEqual({ added: true, changed: true, kept: true, gap: false })
})

test('older bars go in front without a jump', async ({ page }) => {
  const seen = await page.evaluate(async () => {
    const { box, createChart, walk } = window.lab
    const bars = walk(900)
    const chart = await createChart(box, { bars: bars.slice(600), smoothing: 0 })
    const before = chart.view()
    const added = chart.prepend(bars.slice(0, 600))
    return { added, same: JSON.stringify(chart.view()) === JSON.stringify(before) }
  })
  expect(seen).toEqual({ added: 600, same: true })
})

test('bars as numbers draw the same as bars as objects', async ({ page }) => {
  const [objects, numbers] = await page.evaluate(async () => {
    const { box, createChart, walk, pixels, hash } = window.lab
    const bars = walk(300)
    const flat = bars.flatMap((b) => [b.time, b.open, b.high, b.low, b.close, b.volume])
    const chart = await createChart(box, { bars, smoothing: 0 })
    const objects = hash(await pixels(chart))
    chart.load(Float64Array.from(flat))
    return [objects, hash(await pixels(chart))]
  })
  expect(numbers).toBe(objects)
})

test('a new timeframe keeps what the reader and the app put on', async ({ page }) => {
  const seen = await page.evaluate(async () => {
    const { box, createChart, walk, MINUTE, START } = window.lab
    const bars = walk(300)
    const chart = await createChart(box, { bars })
    const point = (i) => ({ timestamp: bars[i].time, value: bars[i].close })
    chart.drawings.set([{ id: 'd', tool: 'segment', points: [point(100), point(200)] }])
    await chart.indicators.set('ma', 'indicator "MA"\noverlay\nplot sma(chart.close, 9) "MA"')
    chart.alerts.set({ id: 'a', price: 120, label: 'high' })
    chart.shapes.set([{ id: 's', kind: 'label', points: [{ time: START, price: 100 }], text: 'x' }])
    const before = chart.saveState()
    // Before the bars of the new timeframe are there
    chart.apply({ timeframe: '5m' })
    const empty = chart.saveState()
    chart.load(walk(300, 7, 100, 5 * MINUTE))
    const after = chart.saveState()
    const text = JSON.stringify
    return [text(empty) === text(before), text(after) === text(before), chart.drawings.all().length]
  })
  expect(seen).toEqual([true, true, 1])
})

test('a state without indicators does not wait for their language', async ({ page }) => {
  const asked = []
  page.on('request', (request) => asked.push(request.url()))
  const seen = await page.evaluate(async () => {
    const { box, createChart, walk } = window.lab
    const chart = await createChart(box, { bars: walk(300) })
    const alerts = [{ id: 'a', price: '120', label: 'high', triggered: false }]
    const read = chart.restoreState({ version: 1, panes: {}, plugins: { alerts } })
    return [chart.saveState().plugins.alerts, await read]
  })
  expect(seen).toEqual([[expect.objectContaining({ id: 'a', price: '120' })], true])
  expect(asked.filter((url) => url.includes('indicators'))).toEqual([])
})

test('state goes to another chart', async ({ page }) => {
  const seen = await page.evaluate(async () => {
    const { box, createChart, walk } = window.lab
    const bars = walk(300)
    const first = await createChart(box, { bars })
    await first.indicators.set('ma', 'indicator "MA"\noverlay\nplot sma(chart.close, 9) "MA"')
    first.alerts.set({ id: 'a', price: 120, label: 'high' })
    const state = JSON.parse(JSON.stringify(first.saveState()))
    first.destroy()
    const second = await createChart(box, { bars })
    const read = await second.restoreState(state)
    return [read, JSON.stringify(second.saveState()) === JSON.stringify(state)]
  })
  expect(seen).toEqual([true, true])
})

test('a wrong option leaves the chart as it was', async ({ page }) => {
  const seen = await page.evaluate(async () => {
    const { box, createChart, walk, pixels, hash } = window.lab
    const chart = await createChart(box, { bars: walk(300), smoothing: 0 })
    const before = [hash(await pixels(chart)), chart.options.theme]
    const errors = []
    for (const wrong of [
      { timeframe: 'soon' },
      { theme: { up: 'no color' } },
      { theme: 'light', tickSize: 0 },
    ]) {
      try {
        chart.apply(wrong)
      } catch (error) {
        errors.push(error.name)
      }
    }
    return { errors, before, after: [hash(await pixels(chart)), chart.options.theme] }
  })
  expect(seen.errors).toHaveLength(3)
  expect(seen.after).toEqual(seen.before)
})

test('a chart that cannot be made leaves nothing on the page', async ({ page }) => {
  const seen = await page.evaluate(async () => {
    const { box, createChart } = window.lab
    const names = []
    for (const wrong of [{ timeframe: 'soon' }, { tickSize: -1 }]) {
      await createChart(box, wrong).catch((error) => names.push(error.name))
    }
    return [names, box.childElementCount]
  })
  expect(seen).toEqual([['RangeError', 'RangeError'], 0])
})

test('an indicator with an error says where it is', async ({ page }) => {
  const seen = await page.evaluate(async () => {
    const { box, createChart, walk } = window.lab
    const chart = await createChart(box, { bars: walk(300) })
    const wrong = 'indicator "MA"\noverlay\nplot sma(chart.close, nine) "MA"'
    const refused = await chart.indicators.set('ma', wrong).catch((error) => error)
    const checked = await chart.indicators.check(wrong)
    return [refused.name, refused.diagnostics.length > 0, checked.diagnostics.length > 0]
  })
  expect(seen).toEqual(['IndicatorError', true, true])
})

test('a removed chart lets go of everything and takes any call', async ({ page }) => {
  const seen = await page.evaluate(async () => {
    const { box, createChart, walk, frames } = window.lab
    const chart = await createChart(box, { bars: walk(300) })
    let events = 0
    chart.on('view', () => events++)
    const loading = chart.indicators.set(
      'ma',
      'indicator "MA"\noverlay\nplot sma(chart.close, 9) "MA"',
    )
    chart.destroy()
    chart.destroy()
    await loading
    chart.load(walk(10))
    chart.apply({ type: 'line' })
    chart.tick(Date.now(), 100)
    chart.update(walk(1))
    chart.drawings.set([])
    chart.trading.setLines([])
    chart.resetView()
    chart.saveState()
    chart.view()
    await frames(3)
    // Another chart after it finds the module unharmed
    const next = await createChart(box, { bars: walk(300) })
    const [has, count] = [next.view().to > 0, chart.drawings.all().length]
    next.destroy()
    return [events, box.childElementCount, has, count]
  })
  expect(seen).toEqual([0, 0, true, 0])
})

test('the core module draws without the plugins and their calls do nothing', async ({ page }) => {
  const seen = await page.evaluate(async () => {
    const { box, createChart, walk, pixels, near } = window.lab
    const { coreWasm } = await import('../dist/core.js')
    const chart = await createChart(box, { bars: walk(300), wasm: coreWasm() })
    chart.drawings.setTool('segment')
    chart.trading.setLines([])
    await chart.indicators.set('ma', 'indicator "MA"')
    const plugins = ['drawings', 'indicators', 'trading', 'renko'].map((name) => chart.has(name))
    const drawn = near(await pixels(chart), '#2fbf71') > 2000
    return [plugins, drawn, chart.drawings.all(), chart.brickSize, await chart.restoreState({})]
  })
  expect(seen.slice(0, 4)).toEqual([[false, false, false, false], true, [], null])
})

test('events reach the app', async ({ page }) => {
  const seen = await page.evaluate(async () => {
    const { box, createChart, walk, MINUTE } = window.lab
    const bars = walk(300)
    const last = bars.at(-1)
    const chart = await createChart(box, { bars })
    const seen = []
    for (const name of ['barOpened', 'alertFired']) chart.on(name, (e) => seen.push([name, e?.id]))
    chart.alerts.set({ id: 'a', price: last.close + 1 })
    chart.tick(last.time + 1000, last.close + 2)
    chart.tick(last.time + MINUTE, last.close + 2)
    return seen
  })
  expect(seen).toEqual([
    ['alertFired', 'a'],
    ['barOpened', undefined],
  ])
})

test('a screen reader hears what the chart shows', async ({ page }) => {
  await page.evaluate(async () => {
    const { box, createChart, walk } = window.lab
    await createChart(box, { bars: walk(300), label: 'ACME, minutes', timeframe: '1m' })
  })
  const chart = page.getByRole('application', { name: /^ACME, minutes, 1m\. Last price [\d.]+\./ })
  await expect(chart).toBeVisible()
})
