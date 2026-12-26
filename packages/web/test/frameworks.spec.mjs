// The wrappers, each in a small app of its framework
import { expect, test } from '@playwright/test'

for (const name of ['react', 'vue', 'svelte', 'angular', 'element']) {
  test(`${name}: a chart comes, follows its options and goes`, async ({ page }) => {
    const wrong = []
    page.on('pageerror', (error) => wrong.push(error.message))
    page.on('console', (message) => {
      // The driver's remarks on speed are about taking pictures of the page without a screen
      const remark = message.text().includes('GL Driver Message')
      if (['error', 'warning'].includes(message.type()) && !remark) wrong.push(message.text())
    })
    await page.goto(`app.html?in=${name}`)
    await page.waitForFunction(() => window.app)
    const show = (options) =>
      page.evaluate((options) => {
        const { count, from, ...rest } = options
        window.bars ??= window.walk(400)
        window.made ??= []
        window.app.show({
          ...rest,
          smoothing: 0,
          bars: window.bars.slice(from, count),
          wasm: '/wasm/nalgo_chart.wasm',
          onReady: (chart) => window.made.push(chart),
          events: { alertFired: ({ id }) => (window.fired = [id, rest.label]) },
        })
      }, options)

    await show({ from: 100, count: 300, label: 'one' })
    await page.waitForFunction(() => window.made?.length === 1)
    expect(await page.evaluate(() => window.made[0].renderer)).toBe('webgl2')

    // More bars at both ends keep what the reader has moved to
    const before = await page.evaluate(() => {
      const [chart] = window.made
      chart.alerts.set({ id: 'a', price: 1000 })
      chart.element.focus()
      for (let i = 0; i < 9; i++) chart.pressKey('ArrowLeft')
      return chart.view().from
    })
    await show({ from: 0, count: 302, label: 'two', theme: 'light' })
    await page.waitForFunction(() => window.made[0].options.theme === 'light')
    const after = await page.evaluate(() => {
      const [chart] = window.made
      const { from } = chart.view()
      const older = chart.prepend(window.bars.slice(0, 100))
      chart.tick(window.bars[302].time, 2000)
      return [from, older, window.fired]
    })
    expect(after).toEqual([before, 0, ['a', 'two']])

    // An option that is gone goes back to its default
    await show({ from: 0, count: 302, label: 'two' })
    await page.waitForFunction(() => window.made[0].options.theme === 'dark')
    expect(await page.evaluate(() => window.made.length)).toBe(1)

    await page.evaluate(() => window.app.hide())
    await page.waitForFunction(() => !document.querySelector('canvas'))
    expect(wrong).toEqual([])
  })
}
