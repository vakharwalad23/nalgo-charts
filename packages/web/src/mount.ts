// A chart that follows a set of properties, which is all a framework wrapper needs.

import { createChart, type Chart } from './chart.js'
import { countBars } from './bars.js'
import { BAR_FIELDS } from './engine.js'
import { EVENT_NAMES, type ChartEventName, type ChartEvents } from './events.js'
import { DEFAULTS, type Bar, type Bars, type ChartOptions, type CreateOptions } from './options.js'

/** What a wrapper takes: every option, and what to call once the chart is there. */
export interface ChartProps extends CreateOptions {
  /** Called with the chart once it is on the page. */
  onReady?: ((chart: Chart) => void) | undefined
  /** Called when the chart cannot be made, or refuses an option it is given later. */
  onError?: ((error: unknown) => void) | undefined
  /** Listeners by the name of their event. */
  events?: { [K in ChartEventName]?: (event: ChartEvents[K]) => void } | undefined
}

/** A chart on the page that follows its properties. */
export interface MountedChart {
  /** Takes the properties in force from now on; an option that is gone goes back to its default. */
  update(props: ChartProps): void
  destroy(): void
}

const NAMES = Object.keys(DEFAULTS) as (keyof ChartOptions)[]

// An object written out in a render is new every time though it says the same
const same = (a: unknown, b: unknown): boolean =>
  a === b ||
  (typeof a === 'object' && typeof b === 'object' && JSON.stringify(a) === JSON.stringify(b))

const barAt = (bars: Bars, at: number): Bar | undefined => {
  if (!(bars instanceof Float64Array)) return bars.at(at)
  const from = (at < 0 ? countBars(bars) + at : at) * BAR_FIELDS
  const [time, open, high, low, close, volume] = bars.subarray(from, from + BAR_FIELDS)
  if (time === undefined || open === undefined || high === undefined) return undefined
  return { time, open, high, low: low ?? NaN, close: close ?? NaN, volume: volume ?? 0 }
}

const slice = (bars: Bars, from: number, to?: number): Bars =>
  bars instanceof Float64Array
    ? bars.subarray(from * BAR_FIELDS, to === undefined ? undefined : to * BAR_FIELDS)
    : bars.slice(from, to)

/**
 * Shows a new list of bars. One that goes on from the old list, with bars added at either end or the
 * newest one changed, keeps what is on screen; any other starts over.
 */
const showBars = (chart: Chart, old: Bars, bars: Bars, lastForming: boolean): void => {
  const first = barAt(old, 0)
  const newest = barAt(old, -1)
  const last = barAt(bars, -1)
  if (first && newest && last && last.time >= newest.time) {
    let at = 0
    let bar = barAt(bars, 0)
    while (bar && bar.time < first.time) bar = barAt(bars, ++at)
    if (bar?.time === first.time && bar.open === first.open && bar.high === first.high) {
      if (at > 0) chart.prepend(slice(bars, 0, at))
      if (chart.update(slice(bars, at), lastForming)) return
    }
  }
  chart.load(bars, lastForming)
}

/** Puts a chart in an element and keeps it at its properties, also while its module loads. */
export const mountChart = (container: Element, first: ChartProps): MountedChart => {
  let props = first
  let applied = first
  let chart: Chart | null = null
  let gone = false
  const listening = new Set<ChartEventName>()

  // The latest listener is called, so a new function on every render costs nothing. An event only
  // gets a listener once there is one for it, since some are worked out for their listeners alone
  const listen = (made: Chart): void => {
    for (const name of EVENT_NAMES) {
      if (listening.has(name) || !props.events?.[name]) continue
      listening.add(name)
      made.on(name, (event) =>
        (props.events?.[name] as ((e: unknown) => void) | undefined)?.(event),
      )
    }
  }

  const follow = (made: Chart): void => {
    const before = applied
    applied = props
    listen(made)
    const changed = NAMES.filter((name) =>
      name === 'bars' ? props.bars !== before.bars : !same(props[name], before[name]),
    )
    const options = Object.fromEntries(
      changed.map((name) => [name, props[name] ?? DEFAULTS[name]] as const),
    ) as ChartOptions
    const { bars, ...others } = options
    if (others.timeframe !== undefined) {
      made.apply({ ...others, bars: props.bars ?? DEFAULTS.bars })
      return
    }
    if (Object.keys(others).length > 0) made.apply(others)
    if (bars) {
      const { lastForming = DEFAULTS.lastForming } = props
      showBars(made, before.bars ?? DEFAULTS.bars, bars, lastForming)
    }
  }

  const fail = (error: unknown): void => {
    if (props.onError) props.onError(error)
    else reportError(error)
  }

  const { onReady: _ready, onError: _error, events: _events, ...options } = first
  createChart(container, options).then(
    (made) => {
      if (gone) {
        made.destroy()
        return
      }
      chart = made
      try {
        follow(made)
      } catch (error) {
        fail(error)
      }
      props.onReady?.(made)
    },
    (error: unknown) => {
      if (!gone) fail(error)
    },
  )

  return {
    update(next) {
      props = next
      try {
        if (chart) follow(chart)
      } catch (error) {
        fail(error)
      }
    },
    destroy() {
      gone = true
      chart?.destroy()
      chart = null
    },
  }
}
