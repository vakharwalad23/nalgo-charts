// What a chart does on every platform: its options, bars, trades, parts, events and saved state. The
// platform brings the engine's calls, a surface to draw on and the frames.

import { countBars, fillBars } from './bars.js'
import { FLAG, MAX_BARS } from './calls.js'
import { Drawings } from './drawings.js'
import type { Engine } from './engine.js'
import { Emitter, type ChartEventName, type ChartListener, type ChartView } from './events.js'
import { Indicators } from './indicators.js'
import { DEFAULTS, type Bar, type Bars, type ChartOptions } from './options.js'
import type { PluginHost } from './part.js'
import {
  Alerts,
  Bands,
  Compare,
  Patterns,
  PLUGINS,
  Replay,
  VolumeProfile,
  type PluginName,
} from './plugins.js'
import { defined, SETTERS, themeWords, type AllOptions } from './settings.js'
import { Shapes } from './shapes.js'
import { describeChart } from './summary.js'
import { timeframeMs } from './timeframe.js'
import { Trading } from './trading.js'

/** What a reader changed on a chart, to store as JSON. */
export type ChartState = Readonly<Record<string, unknown>>

const SECOND = 1000

/** A chart on any platform. */
export abstract class BaseChart {
  readonly drawings: Drawings
  readonly indicators: Indicators
  readonly alerts: Alerts
  readonly compare: Compare
  readonly replay: Replay
  readonly patterns: Patterns
  readonly bands: Bands
  readonly volumeProfile: VolumeProfile
  readonly shapes: Shapes
  readonly trading: Trading

  /** @internal */
  protected readonly engine: Engine
  /** @internal */
  protected readonly events = new Emitter()
  /** @internal */
  protected gone = false
  /** @internal */
  protected shown = true
  #options: AllOptions
  #price: number | null = null
  #countdown: ReturnType<typeof setTimeout> | undefined
  #describe: ReturnType<typeof setTimeout> | undefined
  #described = false
  #lastView: ChartView | null = null

  /** @internal */
  constructor(engine: Engine, options: ChartOptions) {
    this.engine = engine
    this.#options = { ...DEFAULTS, ...defined(options) }
    const live = (): AllOptions => this.#options
    const host: PluginHost = {
      engine,
      redraw: () => this.redraw(),
      respond: (flags) => this.respond(flags),
      deliver: () => this.deliver(),
      bars: (bars) => {
        const count = Math.min(countBars(bars), MAX_BARS)
        fillBars(engine, bars, countBars(bars) - count, count)
        return count
      },
      get timeframe() {
        return live().timeframe
      },
    }
    this.drawings = new Drawings(host)
    this.indicators = new Indicators(host)
    this.alerts = new Alerts(host)
    this.compare = new Compare(host)
    this.replay = new Replay(host)
    this.patterns = new Patterns(host)
    this.bands = new Bands(host)
    this.volumeProfile = new VolumeProfile(host)
    this.shapes = new Shapes(host)
    this.trading = new Trading(host)
    this.events.on('shape', (event) => {
      if (event.type === 'drop') this.shapes.moved(event.id, event.points)
    })
  }

  /** Asks for a frame; many calls before the next one draw once. */
  abstract redraw(): void

  /**
   * Gives the text a screen reader reads to the platform.
   * @internal
   */
  protected abstract say(text: string): void

  /** The options in force. */
  get options(): Readonly<Required<ChartOptions>> {
    return this.#options
  }

  /** Whether this build of the engine holds a plugin. */
  has(plugin: PluginName): boolean {
    return PLUGINS[plugin] in this.engine.x
  }

  /** Calls a listener on each event of a name; returns what stops it. */
  on<K extends ChartEventName>(name: K, listener: ChartListener<K>): () => void {
    return this.events.on(name, listener)
  }

  /**
   * Changes options; one left out stays as it is. A new timeframe keeps what the reader drew and
   * set, and needs `bars` of its own. Compared symbols go with the old timeframe.
   */
  apply(options: ChartOptions): void {
    if (this.gone) return
    const before = this.#options
    const next: AllOptions = { ...before, ...defined(options) }
    const changed = (name: keyof ChartOptions): boolean => before[name] !== next[name]
    // Read before anything changes, so a wrong one leaves the chart as it was
    timeframeMs(next.timeframe)
    const theme = themeWords(next.theme)
    this.#options = next
    if (changed('timeframe')) {
      if (!changed('bars')) next.bars = DEFAULTS.bars
      const state = this.saveState()
      this.start()
      this.load(next.bars)
      this.#restore(state)
      for (const part of [this.bands, this.shapes, this.trading]) part.resend()
    } else {
      if (changed('theme')) this.engine.x.nalgo_chart_theme(this.engine.h, ...theme)
      const due = SETTERS.filter(([names]) => names.some(changed))
      try {
        for (const [, run] of due) run(this.engine, next)
      } catch (error) {
        this.#options = before
        if (changed('theme'))
          this.engine.x.nalgo_chart_theme(this.engine.h, ...themeWords(before.theme))
        for (const [, run] of due) run(this.engine, before)
        throw error
      }
      if (changed('bars')) this.load(next.bars)
    }
    if (changed('countdown')) this.tellTime()
    this.describeSoon()
    this.redraw()
  }

  /**
   * Starts the engine's chart over with every option but the bars.
   * @internal
   */
  protected start(): void {
    const { x, h } = this.engine
    const options = this.#options
    const period = timeframeMs(options.timeframe)
    x.nalgo_chart_configure(h, period, this.engine.text(options.timeframe))
    x.nalgo_chart_theme(h, ...themeWords(options.theme))
    for (const [, run] of SETTERS) run(this.engine, options)
    this.tellTime()
  }

  /** Replaces the bars, oldest first. */
  load(bars: Bars, lastForming = this.#options.lastForming): void {
    if (this.gone) return
    const { x, h } = this.engine
    const count = countBars(bars)
    // The newest ones first; what one call cannot take goes in front of them
    let from = Math.max(0, count - MAX_BARS)
    fillBars(this.engine, bars, from, count - from)
    x.nalgo_chart_load(h, count - from, lastForming ? 1 : 0)
    while (from > 0) {
      const end = from
      from = Math.max(0, end - MAX_BARS)
      fillBars(this.engine, bars, from, end - from)
      x.nalgo_chart_prepend(h, end - from)
    }
    this.#options = { ...this.#options, bars, lastForming }
    this.#keepPrice(bars)
    this.redraw()
  }

  /** Adds older bars in front, as after `needHistory`; how many were new. */
  prepend(bars: Bars): number {
    const count = Math.min(countBars(bars), MAX_BARS)
    fillBars(this.engine, bars, countBars(bars) - count, count)
    const added = this.engine.x.nalgo_chart_prepend(this.engine.h, count)
    this.redraw()
    return added
  }

  /**
   * Replaces the newest bars with fresh ones and keeps the view, as for a feed that sends bars or
   * after a lost connection. One bar alone may also be the next one. False, with nothing changed,
   * when a list does not reach back to the bars on the chart; then `load` them.
   */
  update(bars: Bars | Bar, lastForming = this.#options.lastForming): boolean {
    if (!('time' in bars)) return this.#catchUp(bars, lastForming)
    if (this.#catchUp([bars], lastForming)) return true
    // Its first trade opens the bar, which then is there to be replaced
    this.tick(bars.time, bars.open)
    return this.#catchUp([bars], lastForming)
  }

  #catchUp(bars: Bars, lastForming: boolean): boolean {
    const count = Math.min(countBars(bars), MAX_BARS)
    fillBars(this.engine, bars, countBars(bars) - count, count)
    const { x, h } = this.engine
    if (!x.nalgo_chart_catch_up(h, count, lastForming ? 1 : 0)) return false
    this.#keepPrice(bars)
    this.redraw()
    return true
  }

  /** A trade at a time in milliseconds; true when it opened a bar. */
  tick(time: number, price: number, volume = 0): boolean {
    if (this.gone) return false
    const flags = this.engine.x.nalgo_chart_tick(this.engine.h, time, price, volume)
    this.#price = price
    this.respond(flags)
    return (flags & FLAG.barOpened) !== 0
  }

  /** How many trades the newest bar holds, on a chart whose bars count them. */
  setTrades(trades: number): void {
    this.engine.x.nalgo_chart_set_trades(this.engine.h, trades)
  }

  /** The best bid, the best ask and the previous close, which the look can show. */
  quote(quote: { bid?: number; ask?: number; previousClose?: number }): void {
    const { bid = NaN, ask = NaN, previousClose = NaN } = quote
    if (this.engine.x.nalgo_chart_quote(this.engine.h, bid, ask, previousClose)) this.redraw()
  }

  /** What the price pane shows. */
  view(): ChartView {
    const v = this.engine.view()
    const { 0: from = NaN, 1: to = NaN, 2: top = NaN, 3: bottom = NaN } = v
    const { 4: x = 0, 5: y = 0, 6: width = 0, 7: height = 0 } = v
    return { from, to, top, bottom, x, y, width, height }
  }

  /** Shows the newest bars again. */
  resetView(): void {
    this.engine.x.nalgo_chart_reset_view(this.engine.h)
    this.redraw()
  }

  /** The size of a brick on a chart of type `renko`, else null. */
  get brickSize(): number | null {
    const size = this.engine.x.nalgo_chart_brick_size?.(this.engine.h) ?? NaN
    return Number.isNaN(size) ? null : size
  }

  /** The share of the height the pane of an indicator was given, null for the default. */
  paneShare(id: string): number | null {
    const share = this.engine.x.nalgo_chart_pane_share(this.engine.h, this.engine.text(id))
    return Number.isNaN(share) ? null : share
  }

  setPaneShare(id: string, share: number | null): void {
    const { x, h } = this.engine
    x.nalgo_chart_set_pane_share(h, this.engine.text(id), share ?? NaN)
    this.redraw()
  }

  /**
   * Presses a key by its `KeyboardEvent.code`, as for a button that stands in for one; true when
   * the chart used it. Modifiers add up: 1 Alt, 2 Ctrl, 4 Meta, 8 Shift.
   */
  pressKey(code: string, modifiers = 0, repeat = false): boolean {
    const { x, h } = this.engine
    const flags = x.nalgo_chart_key(h, this.engine.text(code), modifiers, repeat ? 1 : 0)
    this.respond(flags)
    return flags !== 0
  }

  /** Takes back the last change; false when there is none. */
  undo(): boolean {
    return this.#history(this.engine.x.nalgo_chart_undo(this.engine.h))
  }

  /** Makes the last undone change again; false when there is none. */
  redo(): boolean {
    return this.#history(this.engine.x.nalgo_chart_redo(this.engine.h))
  }

  #history(changed: number): boolean {
    if (!changed) return false
    this.deliver()
    this.events.emit('stateChanged', undefined)
    this.redraw()
    return true
  }

  /**
   * What the reader changed: drawings, indicators, alerts, pane heights, the volume profile, session
   * shading and pattern settings. Options, orders, shapes and compared symbols are the app's own.
   */
  saveState(): ChartState {
    this.engine.x.nalgo_chart_save_state(this.engine.h)
    return JSON.parse(this.engine.out() || '{}') as ChartState
  }

  /**
   * Puts back a saved state, with the bars loaded; false when it does not read. One that names
   * indicators waits for their language, any other is back at once.
   */
  async restoreState(state: ChartState): Promise<boolean> {
    const plugins = (state.plugins ?? {}) as object
    if (this.has('indicators') && 'indicators' in plugins) await this.indicators.load()
    return !this.gone && this.#restore(state)
  }

  #restore(state: ChartState): boolean {
    const { x, h } = this.engine
    const read = x.nalgo_chart_restore_state(h, this.engine.text(JSON.stringify(state)))
    this.redraw()
    return read === 1
  }

  /** Lets go of everything the chart holds. */
  destroy(): void {
    if (this.gone) return
    this.gone = true
    clearTimeout(this.#countdown)
    clearTimeout(this.#describe)
    this.events.clear()
    this.engine.free()
  }

  /**
   * Follows a picture that was drawn: tells who listens to the view, and screen readers.
   * @internal
   */
  protected drawn(): void {
    this.describeSoon()
    if (!this.events.has('view')) return
    const view = this.view()
    const last = this.#lastView
    const keys = Object.keys(view) as (keyof ChartView)[]
    if (last && keys.every((key) => Object.is(view[key], last[key]))) return
    this.#lastView = view
    this.events.emit('view', view)
  }

  /**
   * Acts on the bits the engine answered with.
   * @internal
   */
  protected respond(flags: number): void {
    if (flags & FLAG.redraw) this.redraw()
    if (flags & FLAG.event) this.deliver()
    if (flags & (FLAG.drawingsChanged | FLAG.panesChanged)) {
      this.events.emit('stateChanged', undefined)
    }
    if (flags & FLAG.replayChanged) this.events.emit('replayChanged', undefined)
    if (flags & FLAG.barOpened) this.events.emit('barOpened', undefined)
    if (flags & FLAG.needHistory) this.events.emit('needHistory', undefined)
  }

  /**
   * Hands out the events that wait.
   * @internal
   */
  protected deliver(): void {
    // A listener may remove the chart
    while (!this.gone) {
      const event = this.engine.nextEvent()
      if (!event) return
      this.events.emitRaw(...event)
    }
  }

  #keepPrice(bars: Bars): void {
    const last = bars instanceof Float64Array ? bars.at(-2) : bars.at(-1)?.close
    this.#price = last ?? null
  }

  /**
   * Counts the newest bar down, once a second and only while it can be seen.
   * @internal
   */
  protected tellTime(): void {
    clearTimeout(this.#countdown)
    const on = this.#options.countdown
    const now = Date.now()
    if (this.engine.x.nalgo_chart_set_now(this.engine.h, on ? now : -1)) this.redraw()
    if (!on || !this.shown) return
    this.#countdown = setTimeout(() => this.tellTime(), SECOND - (now % SECOND))
  }

  /**
   * Writes the text for screen readers, at most once a second.
   * @internal
   */
  protected describeSoon(): void {
    this.#describe ??= setTimeout(() => {
      this.#describe = undefined
      this.say(this.#summary())
    }, SECOND)
    if (!this.#described) {
      this.#described = true
      this.say(this.#summary())
    }
  }

  #summary(): string {
    const { label, timeframe, zone, locale, describe } = this.#options
    const { from, to } = this.view()
    const { x, h } = this.engine
    const number = (value: number): number | null => (Number.isFinite(value) ? value : null)
    return (describe ?? describeChart)({
      label,
      timeframe,
      price: this.#price,
      high: number(x.nalgo_chart_screen_price(h, 1)),
      low: number(x.nalgo_chart_screen_price(h, 0)),
      from: number(from),
      to: number(to),
      zone: zone ?? 'UTC',
      locale: locale ?? undefined,
    })
  }
}
