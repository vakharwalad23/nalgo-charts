import { BAR_FIELDS } from './calls.js'
import type { Engine } from './engine.js'
import type { Bars } from './options.js'

/** Writes bars into the number input. */
export const fillBars = (engine: Engine, bars: Bars, from: number, count: number): void =>
  engine.numbers(count * BAR_FIELDS, (to) => {
    if (bars instanceof Float64Array) {
      to.set(bars.subarray(from * BAR_FIELDS, (from + count) * BAR_FIELDS))
      return
    }
    for (let i = 0; i < count; i++) {
      const bar = bars[from + i]
      if (!bar) return
      const at = i * BAR_FIELDS
      to[at] = bar.time
      to[at + 1] = bar.open
      to[at + 2] = bar.high
      to[at + 3] = bar.low
      to[at + 4] = bar.close
      to[at + 5] = bar.volume ?? 0
    }
  })

/** How many bars there are. */
export const countBars = (bars: Bars): number =>
  bars instanceof Float64Array ? Math.floor(bars.length / BAR_FIELDS) : bars.length
