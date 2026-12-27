// What a reader does with the controls, which are found by what a screen reader calls them
import { button, clickChart, expect, pick, press, settle, show, test } from './lab.mjs'

const deck = (page, get) => page.evaluate(get)
const drawings = (page) => deck(page, () => window.rig.deck.drawings)
const setup = (page) => deck(page, () => window.rig.deck.setup)

test('the toolbar changes timeframe, type and parts', async ({ page }) => {
  await show(page)
  await press(page, '1h')
  await settle(page)
  expect(await deck(page, () => window.rig.deck.chart.options.timeframe)).toBe('1h')
  await press(page, 'Chart type: Candles')
  await pick(page, 'Heikin Ashi')
  expect(await deck(page, () => window.rig.deck.chart.options.type)).toBe('heikin-ashi')
  await press(page, 'More chart tools')
  await pick(page, 'Volume bars')
  expect((await setup(page)).parts.volume).toBe(false)
})

test('a drawing is placed, styled, locked, freed, deleted and brought back', async ({ page }) => {
  await show(page)
  await press(page, 'Trend line')
  await expect(page.getByText('Trend line: tap the start, then the end')).toBeVisible()
  await clickChart(page, 0.3, 0.4)
  await clickChart(page, 0.6, 0.5)
  await expect(page.getByRole('toolbar', { name: 'Settings of Trend line' })).toBeVisible()
  expect(await drawings(page)).toMatchObject([{ tool: 'segment' }])

  await press(page, 'Line width, 2 px')
  await pick(page, '4 px')
  await press(page, 'Solid line')
  await pick(page, 'Dashed line')
  expect((await drawings(page))[0].style).toMatchObject({ width: 4, dash: 'dashed' })
  expect((await setup(page)).styles.segment).toEqual({ width: 4, dash: 'dashed' })
  await press(page, 'Color', 'Color #2962ff', 'Use this color')
  expect((await setup(page)).styles.segment.color).toBe('#2962ff')

  await press(page, 'Add a label')
  await page.getByRole('dialog').getByRole('textbox').fill('Neck line')
  await press(page, 'Save')
  expect((await drawings(page))[0].text).toBe('Neck line')
  await press(page, 'Lock this drawing')
  expect((await drawings(page))[0].locked).toBe(true)
  await expect(button(page, 'Unlock it to delete it')).toBeDisabled()
  await press(page, 'Unlock this drawing', 'Delete this drawing')
  expect(await drawings(page)).toEqual([])
  await press(page, 'Undo')
  expect(await drawings(page)).toHaveLength(1)
  await press(page, 'Remove all drawings', 'Remove all')
  await expect.poll(() => drawings(page)).toEqual([])
})

test('a note asks for its words first', async ({ page }) => {
  await show(page)
  await press(page, 'More of Notes')
  await pick(page, 'Text note')
  await press(page, 'Place the note')
  await expect(page.getByText('Write the note first.')).toBeVisible()
  await page.getByRole('dialog').getByRole('textbox').fill('Look here')
  await press(page, 'Place the note')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await clickChart(page, 0.5, 0.5)
  await expect.poll(() => drawings(page)).toMatchObject([{ text: 'Look here' }])
})

test('indicators are found, set, hidden and removed', async ({ page }) => {
  await show(page)
  await press(page, 'Indicators, 0 on the chart')
  await page.getByRole('searchbox').fill('bollinger')
  await press(page, 'Add Bollinger bands', 'Settings of Bollinger bands')
  const length = page.getByRole('textbox', { name: 'length' })
  await length.fill('1')
  await press(page, 'Save')
  await expect(page.getByText('A number from 2 to 500')).toBeVisible()
  await length.fill('34')
  await press(page, 'Save')
  const [one] = (await setup(page)).indicators
  expect(one).toMatchObject({ id: 'bollinger-bands', inputs: { length: 34 } })
  await press(page, 'Hide Bollinger bands')
  expect((await setup(page)).indicators[0].visible).toBe(false)
  await press(page, 'Remove Bollinger bands')
  expect((await setup(page)).indicators).toEqual([])
  expect(await deck(page, () => window.rig.deck.problems.size)).toBe(0)
})

test('an own indicator is checked, saved and shown', async ({ page }) => {
  await show(page)
  await press(page, 'Indicators, 0 on the chart', 'Write an indicator')
  const text = page.getByRole('textbox', { name: 'Indicator text' })
  await text.fill('indicator "X"\nplot nope(chart.close) "A"')
  await expect(page.getByText('Line 2: ')).toBeVisible()
  await press(page, 'Save and show')
  await expect(page.getByText('Give it a name.')).toBeVisible()
  expect((await setup(page)).own).toEqual([])
  await page.getByRole('textbox', { name: 'Name' }).fill('My average')
  await text.fill('indicator "X"\noverlay\nplot sma(chart.close, 9) "A"')
  await press(page, 'Save and show')
  await expect(button(page, 'Hide My average')).toBeVisible()
  expect((await setup(page)).own).toMatchObject([{ name: 'My average' }])
  await press(page, 'Delete My average', 'Delete My average')
  await expect.poll(async () => (await setup(page)).own).toEqual([])
  expect((await setup(page)).indicators).toEqual([])
})

test('a keyboard on a small phone leaves what is wrong in sight', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 640 })
  await show(page)
  await press(page, 'Indicators, 0 on the chart', 'Write an indicator')
  await page.setViewportSize({ width: 360, height: 360 })
  const text = page.getByRole('textbox', { name: 'Indicator text' })
  await text.fill('indicator "X"\nplot nope(chart.close) "A"')
  await expect(page.getByText('Line 2: ')).toBeInViewport()
})

test('settings show on the chart at once and reset', async ({ page }) => {
  await show(page)
  await press(page, 'Chart settings', 'Ember palette', 'Grid')
  await page.getByRole('checkbox', { name: 'Time lines' }).check()
  expect((await setup(page)).look).toMatchObject({ palette: 'ember', grid: { vertical: true } })
  await press(page, 'Look', 'Candles', 'Scale', 'Labels', 'Reset the look')
  const [now, start] = await deck(page, () => [
    window.rig.deck.setup.look,
    window.lab.readLook(null),
  ])
  expect(now).toEqual(start)
})

test('another symbol opens and one is compared', async ({ page }) => {
  await show(page)
  await press(page, 'Compare a symbol')
  await page.getByRole('button', { name: /BIRCH/ }).click()
  await press(page, 'Stop comparing BIRCH')
  expect((await setup(page)).compared).toEqual([])
  await press(page, 'Change symbol, now ACME')
  await page.getByRole('searchbox').fill('birch')
  await expect(page.getByRole('button', { name: /Acme Works/ })).toHaveCount(0)
  await page.keyboard.press('Enter')
  await expect(button(page, 'Change symbol, now BIRCH')).toBeVisible()
})

test('a replay is picked on the chart and stepped', async ({ page }) => {
  const shown = () => deck(page, () => window.rig.deck.chart.replay.shown)
  await page.clock.install()
  await show(page)
  await press(page, 'Replay bars')
  await expect(page.getByText('Tap the bar to replay from')).toBeVisible()
  await clickChart(page, 0.4, 0.5)
  await expect(button(page, 'Next bar')).toBeVisible()
  const first = await shown()
  expect(first).toBeGreaterThan(0)
  await press(page, 'Next bar')
  expect(await shown()).toBe(first + 1)
  await press(page, 'Play')
  await page.clock.runFor(1700)
  expect(await shown()).toBe(first + 3)
  await press(page, 'Pause', 'Leave the replay')
  expect(await shown()).toBe(0)
})

test('an order asks first, unless one click is on', async ({ page }) => {
  const orders = () => deck(page, () => window.rig.orders)
  await show(page)
  await press(page, 'Buy at market')
  await expect(page.getByRole('dialog', { name: 'Buy 1 ACME at market' })).toBeVisible()
  await press(page, 'Cancel')
  expect(await orders()).toEqual([])
  await press(page, 'Sell at market', 'Send the order')
  await expect.poll(orders).toMatchObject([{ side: 'sell' }])

  const quantity = page.getByRole('textbox', { name: 'Quantity' })
  await quantity.fill('0')
  await expect(button(page, 'Buy at market')).toBeDisabled()
  await quantity.fill('3')
  await press(page, 'One-click orders', 'Buy at market')
  await expect.poll(orders).toMatchObject([{}, { side: 'buy', quantity: '3', kind: 'market' }])
})

test('a priced order waits on the chart as a draft', async ({ page }) => {
  await show(page)
  await press(page, 'Buy at a price')
  await expect(page.getByText('Tap the chart at the price')).toBeVisible()
  await clickChart(page, 0.4, 0.8)
  const [draft, price, armed, orders] = await deck(page, () => {
    const { draft, price, armed } = window.rig.deck
    return [draft, price, armed, window.rig.orders]
  })
  expect(draft.kind).toBe(Number(draft.price) < price ? 'limit' : 'stop-limit')
  expect([armed, orders]).toEqual([null, []])
})

test('keys work where the chart has the focus', async ({ page }) => {
  const held = () => deck(page, () => [window.rig.deck.armed, window.rig.deck.tool])
  await show(page)
  await clickChart(page, 0.5, 0.5)
  await page.keyboard.press('Alt+KeyL')
  expect((await setup(page)).scale).toBe('log')
  await page.keyboard.press('Alt+KeyI')
  expect((await setup(page)).look.axis.inverted).toBe(true)
  await page.keyboard.press('Shift+KeyB')
  expect(await held()).toEqual(['buy', null])
  await page.keyboard.press('Escape')
  expect(await held()).toEqual([null, null])
  await press(page, 'Trend line')
  await clickChart(page, 0.4, 0.4)
  await page.keyboard.press('Escape')
  expect(await held()).toEqual([null, null])
  await clickChart(page, 0.6, 0.6)
  expect(await drawings(page)).toEqual([])
})

test('a menu and a dialog take the focus and give it back', async ({ page }) => {
  await show(page)
  const more = button(page, 'More chart tools')
  await more.focus()
  await page.keyboard.press('Enter')
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('End')
  await expect(page.getByRole('menuitem', { name: 'New alert at the last price' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('menu')).toHaveCount(0)
  await expect(more).toBeFocused()

  const settings = button(page, 'Chart settings')
  await settings.focus()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('dialog', { name: 'Chart settings' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(settings).toBeFocused()
  // The button of an open menu closes it, a press beside a dialog too
  await more.click()
  await more.click({ force: true })
  await expect(page.getByRole('menu')).toHaveCount(0)
  await settings.click()
  await page.mouse.click(5, 400)
  await expect(page.getByRole('dialog')).toHaveCount(0)
})

test('the chart fills the window and Escape brings it back', async ({ page }) => {
  await page.setViewportSize({ width: 1200, height: 800 })
  await show(page)
  await page.addStyleTag({ url: 'small.css' })
  await press(page, 'Full screen')
  const chart = page.locator('nalgo-chart-deck')
  expect(await chart.boundingBox()).toEqual({ x: 0, y: 0, width: 1200, height: 800 })
  await clickChart(page, 0.5, 0.5)
  // The first Escape lets go of what is in hand
  await press(page, 'Trend line')
  await clickChart(page, 0.5, 0.5)
  await page.keyboard.press('Escape')
  await expect(button(page, 'Leave full screen')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(button(page, 'Full screen')).toBeVisible()
  expect(await chart.boundingBox()).toMatchObject({ width: 900, height: 500 })
})

test('a picture of the chart is saved, or goes to the app', async ({ page }) => {
  await show(page)
  const download = page.waitForEvent('download')
  await press(page, 'Save the chart as an image')
  expect((await download).suggestedFilename()).toBe('ACME-1m.png')
  const type = deck(
    page,
    () =>
      new Promise((done) => {
        window.rig.element.addEventListener('image', (event) => {
          event.preventDefault()
          done(event.detail.type)
        })
      }),
  )
  await press(page, 'Save the chart as an image')
  expect(await type).toBe('image/png')
})

test('an app without search and orders shows neither', async ({ page }) => {
  await show(page, { search: false, orders: false })
  await expect(page.getByText('ACME', { exact: true })).toBeVisible()
  for (const name of ['Compare a symbol', 'Buy at market', 'Change symbol, now ACME']) {
    await expect(button(page, name)).toHaveCount(0)
  }
})

test('an engine without plugins shows no control for them', async ({ page }) => {
  await page.evaluate(async () => {
    const wasm = new URL('../build/nalgo_chart_core.wasm', location.href)
    window.rig = window.lab.makeRig({ chart: { wasm } })
    await window.lab.settled(window.rig.deck)
  })
  await expect(button(page, 'Chart type: Candles')).toBeVisible()
  const missing = [
    'Trend line',
    'Indicators, 0 on the chart',
    'Replay bars',
    'Compare a symbol',
    'Hide drawing tools',
    'Buy at market',
    'Undo',
  ]
  for (const name of missing) await expect(button(page, name)).toHaveCount(0)
  await press(page, 'More chart tools')
  const entries = await page.getByRole('menuitemcheckbox').allTextContents()
  expect(entries.map((entry) => entry.trim())).toEqual(['Volume bars', 'Time to the bar close'])
})

test('an error offers another try', async ({ page }) => {
  await page.evaluate(async () => {
    window.rig = window.lab.makeRig()
    window.rig.answer = () => {
      throw new Error('offline')
    }
    await window.lab.settled(window.rig.deck)
  })
  await expect(page.getByText('The chart did not load')).toBeVisible()
  await deck(page, () => (window.rig.answer = null))
  await press(page, 'Try again')
  await expect(page.getByText('The chart did not load')).toHaveCount(0)
  await settle(page)
  expect(await deck(page, () => window.rig.deck.phase)).toBe('ready')
})

test('a chart moves to another place and lets go of everything', async ({ page }) => {
  await show(page)
  const seen = await page.evaluate(async () => {
    const { rig } = window
    const place = document.createElement('section')
    document.body.append(place)
    place.append(rig.element)
    await rig.element.updateComplete
    const { width } = rig.deck.element.getBoundingClientRect()
    rig.deck.destroy()
    return [width > 500, rig.trade, rig.deck.element.isConnected]
  })
  expect(seen).toEqual([true, null, false])
})

test.describe('a phone', () => {
  test.use({ hasTouch: true, viewport: { width: 390, height: 800 } })

  test('draws from the sheet and leaves drawing with Done', async ({ page }) => {
    await show(page)
    await deck(page, () => {
      window.rig.deck.touch = true
    })
    await expect(button(page, 'Trend line')).toHaveCount(0)
    await press(page, 'Show drawing tools', 'Pick a drawing tool', 'Horizontal line')
    await expect(page.getByRole('dialog')).toHaveCount(0)
    await clickChart(page, 0.5, 0.4)
    expect(await drawings(page)).toMatchObject([{ tool: 'horizontalStraightLine' }])
    await press(page, 'Turn on the weak magnet')
    expect((await setup(page)).magnet).toBe('weak')
    await press(page, 'Done drawing')
    await expect(button(page, 'Show drawing tools')).toBeVisible()
  })
})
