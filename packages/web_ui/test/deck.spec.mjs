// The chart without its controls: what it loads, saves and tells the app
import { expect, test } from './lab.mjs'

test('a chart comes back as its reader left it', async ({ page }) => {
  const seen = await page.evaluate(async () => {
    const { birch, lookAt, makeRig, settled } = window.lab
    const first = makeRig({ view: false })
    await settled(first.deck)
    first.deck.change({ type: 'heikin-ashi', scale: 'log', timeframe: '1h' })
    first.deck.restyle('grid.vertical', true)
    first.deck.restyle('palette', 'ember')
    first.deck.addIndicator('macd')
    first.deck.compare(birch)
    await settled(first.deck)
    first.deck.addAlert('101.50')
    first.deck.destroy()

    const second = makeRig({ view: false, storage: first.storage })
    await settled(second.deck)
    const { deck, errors } = second
    await deck.chart.indicators.load()
    const { setup, chart, alerts, problems } = deck
    return {
      timeframes: [setup.timeframe, chart.options.timeframe],
      types: [setup.type, chart.options.type],
      scale: setup.scale,
      grid: lookAt(setup.look, 'grid.vertical'),
      palette: setup.look.palette,
      indicators: setup.indicators.map(({ id }) => id),
      compared: setup.compared.map(({ id }) => id),
      alerts: alerts.map(({ price }) => price),
      wrong: [...problems, ...errors],
    }
  })
  expect(seen).toEqual({
    timeframes: ['1h', '1h'],
    types: ['heikin-ashi', 'heikin-ashi'],
    scale: 'log',
    grid: true,
    palette: 'ember',
    indicators: ['macd'],
    compared: ['birch'],
    alerts: ['101.50'],
    wrong: [],
  })
})

test('drawings and alerts belong to their symbol', async ({ page }) => {
  const seen = await page.evaluate(async () => {
    const { acme, birch, makeRig, settled } = window.lab
    const { deck } = makeRig({ view: false })
    const prices = () => deck.alerts.map(({ price }) => price)
    await settled(deck)
    deck.addAlert('99.00')
    deck.open(birch)
    const { waiting } = deck
    await settled(deck)
    const other = prices()
    deck.addAlert('102.00')
    deck.open(acme)
    await settled(deck)
    return [waiting, other, prices()]
  })
  expect(seen).toEqual([true, [], ['99.00']])
})

test('a new timeframe keeps the old bars until the new ones are there', async ({ page }) => {
  const seen = await page.evaluate(async () => {
    const { makeRig, settled, swings } = window.lab
    const rig = makeRig({ view: false })
    const { deck } = rig
    await settled(deck)
    const { promise, resolve } = Promise.withResolvers()
    rig.answer = () => promise
    deck.change({ timeframe: '1d' })
    const during = [deck.phase, deck.waiting, deck.chart.options.timeframe]
    resolve(swings({ step: 86_400_000 }))
    await settled(deck)
    return [during, deck.chart.options.timeframe]
  })
  expect(seen).toEqual([['loading', false, '1m'], '1d'])
})

test('a late answer to an older question is dropped', async ({ page }) => {
  const seen = await page.evaluate(async () => {
    const { acme, birch, makeRig, settled, swings } = window.lab
    const rig = makeRig({ view: false })
    const { deck } = rig
    await settled(deck)
    const { promise, resolve } = Promise.withResolvers()
    rig.answer = ({ id }) => (id === 'birch' ? promise : swings())
    deck.open(birch)
    deck.open(acme)
    await settled(deck)
    const { price } = deck
    resolve(swings({ count: 77 }))
    await promise
    await new Promise((done) => setTimeout(done))
    return [deck.price === price, deck.symbol.id, deck.phase]
  })
  expect(seen).toEqual([true, 'acme', 'ready'])
})

test('trades reach the chart and an empty or broken source is told apart', async ({ page }) => {
  const seen = await page.evaluate(async () => {
    const { makeRig, settled } = window.lab
    const rig = makeRig({ view: false })
    const { deck } = rig
    await settled(deck)
    rig.trade({ time: 1_760_000_101_000, price: 123.45, volume: 1 })
    const prices = [deck.price]
    const phases = []
    for (const answer of [
      () => ({ bars: [] }),
      () => {
        throw new Error('offline')
      },
      null,
    ]) {
      rig.answer = answer
      deck.retry()
      await settled(deck)
      phases.push(deck.phase)
    }
    return [prices, phases, rig.errors]
  })
  expect(seen).toEqual([[123.45], ['empty', 'failed', 'ready'], ['Error: offline']])
})

test('what could not be saved is said', async ({ page }) => {
  await page.clock.install()
  await page.evaluate(async () => {
    const write = async () => {
      throw new Error('full')
    }
    const storage = { read: async () => null, write }
    window.rig = window.lab.makeRig({ view: false, storage })
    await window.lab.settled(window.rig.deck)
    window.rig.deck.restyle('watermark', true)
  })
  const notice = () => page.evaluate(() => window.rig.deck.notice)
  await page.clock.runFor(1000)
  await expect.poll(notice).toBe('Your changes could not be saved.')
  await page.clock.runFor(5000)
  expect(await notice()).toBeNull()
})

test('a page that is hidden or closed saves at once', async ({ page }) => {
  const kept = await page.evaluate(async () => {
    const { deck, storage } = window.lab.makeRig({ view: false })
    await window.lab.settled(deck)
    deck.change({ scale: 'log' })
    Object.defineProperty(document, 'visibilityState', { value: 'hidden' })
    document.dispatchEvent(new Event('visibilitychange'))
    return JSON.parse(await storage.read('nalgo-charts/setup')).scale
  })
  expect(kept).toBe('log')
})

test('older bars are asked for once until none are left', async ({ page }) => {
  const older = await page.evaluate(async () => {
    const { makeRig, settled, swings } = window.lab
    const rig = makeRig()
    rig.answer = (_symbol, _timeframe, before) =>
      before === undefined
        ? swings()
        : before > 1_759_000_000_000
          ? swings({ end: before - 300_000, count: 4000 })
          : { bars: [] }
    await settled(rig.deck)
    for (let i = 0; i < 60; i++) {
      rig.deck.chart.pressKey('ArrowLeft')
      rig.deck.chart.pressKey('Minus')
      await new Promise(requestAnimationFrame)
      await new Promise(requestAnimationFrame)
    }
    return rig.asked.map(([, , before]) => before).filter((before) => before !== undefined)
  })
  expect(older.length).toBeGreaterThan(0)
  expect(new Set(older).size).toBe(older.length)
})

test('an order goes to the app and never past it', async ({ page }) => {
  const orders = await page.evaluate(async () => {
    const rig = window.lab.makeRig({ view: false })
    await window.lab.settled(rig.deck)
    rig.deck.change({ quantity: '2.5' })
    rig.deck.orderNow('buy')
    return rig.orders
  })
  expect(orders).toEqual([
    {
      symbol: { id: 'acme', label: 'ACME', name: 'Acme Works' },
      side: 'buy',
      kind: 'market',
      quantity: '2.5',
      price: null,
    },
  ])
})

test('a stored setup that is broken reads as far as it can', async ({ page }) => {
  const [setup, again, empty] = await page.evaluate(() => {
    const { readSetup } = window.lab
    const stored = {
      timeframe: 'soon',
      type: 'pie',
      scale: 4,
      look: {
        text: 'big',
        grid: { style: 1, vertical: true },
        colors: { up: 'red', down: '#112233', sky: '#000000' },
      },
      indicators: [{ id: 'macd', inputs: [], colors: ['#ff0000', 3] }, { id: 'gone' }, 7],
      compared: [{ id: 'x' }],
      panes: { a: 4, b: 0.25 },
      quantity: '-1',
    }
    const setup = readSetup(stored, '15m')
    return [setup, readSetup(JSON.parse(JSON.stringify(setup)), '15m'), readSetup(null, '15m')]
  })
  expect(setup).toMatchObject({ timeframe: '15m', type: 'candles', scale: 'linear', quantity: '1' })
  expect(setup.look.text).toBe(11)
  expect(setup.look.grid).toMatchObject({ style: 'solid', vertical: true })
  expect(setup.look.colors).toEqual({ down: '#112233' })
  expect(setup.indicators.map(({ colors }) => colors)).toEqual([['#ff0000', null]])
  expect(setup.compared).toEqual([])
  expect(setup.panes).toEqual({ b: 0.25 })
  expect(again).toEqual(setup)
  expect(empty.quantity).toBe('1')
})

test('quantities, words and an import without a page', async ({ page }) => {
  const seen = await page.evaluate(() => {
    const { ChartWords, isQuantity } = window.lab
    const words = new ChartWords({ close: 'Zu' })
    return [
      ['1', '0.5', '100', '0.00000001'].map(isQuantity),
      ['', '0', '0.0', '-1', '1e3', '.5', '1.', ' 1', 'x'].map(isQuantity),
      words.get('close'),
      words.get('chart', { symbol: 'A', timeframe: '1m' }),
    ]
  })
  expect(seen).toEqual([Array(4).fill(true), Array(9).fill(false), 'Zu', 'A, 1m'])
})
