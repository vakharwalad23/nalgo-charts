// One page for one scenario of one library, driven by the runner or by the page of the suite
import { ENGINES } from '../engines.js'
import { quantile, refresh, run, shown, sum } from '../measure.js'
import { barsOf, LOADS, pointer, SCENARIOS, SPACING, stage } from '../scenarios.js'
import { guard } from './guard.js'
import { walk } from '../../../packages/web/test/walk.js'

const LOAD_RUNS = 5
// Nobody presses in the first moments of a page, and KLineChart ignores the mouse in its first 500 ms
const REST = 700
const box = document.querySelector('#box')
let staged = null
let step = null
let period = 0
let ran = 0
let clock = 0

window.bench = {
  /** Makes the charts and runs the scenario for `warm` milliseconds that do not count. */
  async prepare(engine, name, warm) {
    guard(box)
    staged = await stage(await ENGINES[engine].load(), name, box)
    await shown()
    period = await refresh()
    await run(REST, () => {})
    const begun = staged.begin()
    // The scenario goes on from where the warm-up left it
    step = (now) => begun((clock = now), ran++)
    await run(warm, step)
    return period
  },

  async go(ms) {
    const [before, sent, from] = [staged.taken(), staged.sent(), performance.now()]
    // Looked at between frames, to know that the chart moved. KLineChart tells whole bars, so the slow end
    // of a glide shows the same place more than once
    const places = []
    const look = setInterval(() => places.push(JSON.stringify(window.bench.range())), ms / 10)
    const figures = sum(await run(ms, step), period)
    clearInterval(look)
    if (SCENARIOS[staged.name].moves && new Set(places).size < places.length / 4) {
      throw new Error(`${staged.name}: the chart did not move`)
    }
    figures.inputs = staged.sent() - sent
    const trades = staged.taken() - before
    figures.trades = trades
    if (staged.name === 'burst') figures.trades_per_s = (trades / (performance.now() - from)) * 1000
    return figures
  },

  range: () => staged.charts[0].range(),
  pointer: () => pointer(box),

  /**
   * Milliseconds the page is busy with bars it is handed until they show, by count of bars. The time
   * on the clock would end with a frame of the screen, whatever the library does.
   */
  async loads(engine) {
    guard(box)
    const adapter = await ENGINES[engine].load()
    const cell = document.createElement('div')
    box.replaceChildren(cell)
    const small = adapter.prepare(barsOf(500))
    const chart = await adapter.create(cell, small, { spacing: SPACING })
    await shown()
    const out = {}
    for (const count of LOADS) {
      const data = adapter.prepare(barsOf(count))
      const newest = barsOf(count).at(-1).time
      const there = () => Math.abs(chart.range().to - newest) < 60 * 60_000
      const times = []
      for (let i = 0; i < LOAD_RUNS; i++) {
        chart.load(small)
        await shown()
        if (there()) throw new Error('the bars were there before they were loaded')
        const { work } = await run(50, (_, frame) => frame === 0 && chart.load(data))
        if (!there()) throw new Error(`${count} bars did not load`)
        const drawn = work.slice(0, 3)
        times.push(drawn.reduce((all, ms) => all + ms, 0))
      }
      out[count] = { busy: quantile(times, 0.5) }
    }
    chart.destroy()
    return out
  },

  /** Shows bars and lets go of every copy the suite itself has of them. */
  async hold(engine, count) {
    guard(box)
    const adapter = await ENGINES[engine].load()
    const cell = document.createElement('div')
    box.replaceChildren(cell)
    window.held = await adapter.create(cell, adapter.prepare(walk(count)), { spacing: SPACING })
    await shown()
  },
  names: Object.keys(SCENARIOS),
}
