import {
  createChart,
  type Bars,
  type Chart,
  type ChartEventName,
  type ChartEvents,
  type ChartSummary,
} from 'nalgo-charts'

import type { DeckOptions } from './deck_core.js'
import { DeckTrading } from './deck_trade.js'
import { fields, lookWith } from './look.js'
import { MAX_COMPARED, readSetup, shows, type ChartPart, type ChartSetup } from './setup.js'
import type { ChartHistory, ChartSymbol } from './source.js'

const PROFILE_ROWS = 24

const firstTime = (bars: Bars): number | undefined =>
  bars instanceof Float64Array ? bars[0] : bars[0]?.time

const lastClose = (bars: Bars): number | undefined =>
  bars instanceof Float64Array ? bars.at(-2) : bars.at(-1)?.close

/**
 * A chart with everything its reader set up: it loads bars, keeps the setup saved, and does what the
 * controls ask for. It starts loading at once; `destroy` lets go of it.
 */
export class ChartDeck extends DeckTrading {
  // Goes up with each load, so an answer to an older question is dropped
  #turn = 0
  #making: Promise<Chart> | null = null
  #oldest: number | undefined
  #noOlder = false
  #loadingOlder = false
  #stopTrades: (() => void) | undefined
  readonly #compared = new Map<string, (() => void) | undefined>()
  readonly #hidden = (): void => {
    if (document.visibilityState === 'hidden') this.saver.flush()
  }

  constructor(options: DeckOptions) {
    super(options)
    // The last moment a page is sure to get before it is closed
    document.addEventListener('visibilitychange', this.#hidden)
    void this.#load()
  }

  /** Shows another symbol with what was drawn on it. */
  open(next: ChartSymbol): void {
    if (next.id === this.symbol.id) return
    this.saver.flush()
    this.symbol = next
    void this.#load()
  }

  /** Loads the bars again, as after an error. */
  retry(): void {
    void this.#load()
  }

  /** Fills in what a lost connection missed and keeps the view. */
  async refresh(): Promise<void> {
    const { chart, symbol } = this
    const turn = this.#turn
    if (!chart || this.phase !== 'ready') return this.retry()
    try {
      const { bars, lastForming = true } = await this.source.bars(symbol, this.setup.timeframe)
      if (turn !== this.#turn) return
      if (chart.update(bars, lastForming)) this.price = lastClose(bars) ?? this.price
      else this.retry()
    } catch (error) {
      this.options.onError?.(error)
    }
  }

  /**
   * Whether something else must stand in place of the chart while it loads: there are no bars yet,
   * or those of another symbol. A new timeframe keeps the old bars until the new ones are there.
   */
  get waiting(): boolean {
    return this.phase === 'loading' && (this.price === null || this.symbolShown !== this.symbol.id)
  }

  /**
   * Follows Escape, with which the engine lets go of everything itself; false when nothing was in
   * hand, so the key may mean something else.
   */
  escape(): boolean {
    const busy =
      this.picking ||
      this.replaying ||
      [this.tool, this.armed, this.selected].some((held) => held !== null)
    if (this.armed) this.arm(null)
    this.dropTool()
    this.picking = false
    this.changed()
    return busy
  }

  change(changes: Partial<ChartSetup>): void {
    if (!this.setupRead || this.gone) return
    const before = this.setup
    this.setup = { ...before, ...changes }
    this.#apply(before)
    this.saveSetup()
    if (this.setup.timeframe !== before.timeframe) void this.#load()
    this.changed()
  }

  /** Shows or hides a part of the chart. */
  toggle(part: ChartPart): void {
    this.change({ parts: { ...this.setup.parts, [part]: !shows(this.setup, part) } })
  }

  /** Changes one value of the look, by a path such as `grid.style`. */
  restyle(path: string, value: unknown): void {
    this.change({ look: lookWith(this.setup.look, path, value) })
  }

  /** Compares another symbol with the one on show. */
  compare({ id, label }: ChartSymbol): void {
    const { compared } = this.setup
    if (id === this.symbol.id || compared.some((one) => one.id === id)) return
    if (compared.length < MAX_COMPARED) this.change({ compared: [...compared, { id, label }] })
  }

  /** Takes a compared symbol off. */
  uncompare(id: string): void {
    this.change({ compared: this.setup.compared.filter((one) => one.id !== id) })
  }

  /** Lets go of the chart and stops everything; what is not saved yet is saved. */
  destroy(): void {
    if (this.gone) return
    this.#turn++
    document.removeEventListener('visibilitychange', this.#hidden)
    this.saver.flush()
    this.#stopFeeds()
    this.stop()
    this.chart?.destroy()
    this.element.remove()
  }

  async #load(): Promise<void> {
    const turn = ++this.#turn
    const stale = (): boolean => turn !== this.#turn || this.gone
    this.#stopFeeds()
    this.endReplay()
    this.phase = 'loading'
    this.changed()
    try {
      if (!this.setupRead) {
        const stored = await this.saver.read(this.setupKey)
        if (stale()) return
        this.setup = readSetup(stored, this.timeframes[0])
        this.setupRead = true
        this.changed()
      }
      const { symbol } = this
      const { timeframe } = this.setup
      const [chart, history, saved] = await Promise.all([
        this.#make(),
        this.source.bars(symbol, timeframe),
        this.symbolShown === symbol.id ? undefined : this.saver.read(this.symbolKey(symbol.id)),
      ])
      if (stale()) return
      this.#show(chart, symbol, timeframe, history, saved)
      this.phase = this.price === null ? 'empty' : 'ready'
      this.#stopTrades = this.source.trades?.(symbol, ({ time, price, volume }) => {
        if (stale()) return
        this.price = price
        chart.tick(time, price, volume)
      })
    } catch (error) {
      if (stale()) return
      this.phase = 'failed'
      this.options.onError?.(error)
    }
    this.changed()
  }

  // One chart for the life of the deck; after a failure the next load tries again
  #make(): Promise<Chart> {
    this.#making ??= createChart(this.element, this.options.chart).then(
      (chart) => {
        if (this.gone) {
          chart.destroy()
          return chart
        }
        this.chart = chart
        this.#listen(chart)
        this.#apply(null)
        return chart
      },
      (error: unknown) => {
        this.#making = null
        throw error
      },
    )
    return this.#making
  }

  #show(
    chart: Chart,
    symbol: ChartSymbol,
    timeframe: string,
    history: ChartHistory,
    saved: unknown,
  ): void {
    const { bars, lastForming = true } = history
    const label = this.words.get('chart', { symbol: symbol.label, timeframe })
    const terms = {
      label,
      describe: ({ price, low, high }: ChartSummary) =>
        price === null || low === null || high === null
          ? label
          : `${label}. ${this.words.get('chart.summary', {
              price: this.priceText(price),
              low: this.priceText(low),
              high: this.priceText(high),
            })}`,
      tickSize: symbol.tickSize ?? '0.01',
      upperLimit: symbol.upperLimit ?? null,
      lowerLimit: symbol.lowerLimit ?? null,
      zone: symbol.zone ?? null,
      exchangeZone: symbol.exchangeZone ?? null,
      sessions: history.sessions ?? [],
      sessionOpen: history.sessionOpen ?? null,
      countdown: this.counts,
    }
    if (chart.options.timeframe === timeframe) {
      chart.apply(terms)
      // The same list can hold other bars by now
      chart.load(bars, lastForming)
    } else {
      chart.apply({ ...terms, timeframe, bars, lastForming })
    }
    chart.bands.set(history.bands ?? [])
    this.price = lastClose(bars) ?? null
    this.#noOlder = false
    this.#oldest = firstTime(bars)
    if (saved !== undefined) {
      const { drawings = {}, alerts = {} } = fields(saved)
      void chart.restoreState({
        version: 1,
        panes: this.setup.panes,
        plugins: { drawings, alerts },
      })
      this.symbolShown = symbol.id
      this.dropTool()
      this.selected = null
      this.draft = null
      this.sendLines()
    }
    this.applyLook()
    this.readState()
    this.applyIndicators()
    this.#stopCompared()
    this.comparedFailed.clear()
    this.#loadCompared()
  }

  #apply(before: ChartSetup | null): void {
    const { chart, setup } = this
    if (!chart) return
    const { type, scale, magnet } = setup
    chart.apply({ type, scale, magnet, volume: shows(setup, 'volume'), countdown: this.counts })
    if (before?.look !== setup.look) this.applyLook()
    chart.bands.show(shows(setup, 'bands'))
    chart.volumeProfile.show(shows(setup, 'profile') ? PROFILE_ROWS : 0)
    chart.patterns.show(this.shows('patterns') ? setup.pattern_sizes : [], setup.pattern_quality)
    if (before && before.indicators !== setup.indicators) this.applyIndicators()
    if (before && before.compared !== setup.compared) this.#loadCompared()
  }

  #listen(chart: Chart): void {
    const { events = {} } = this.options
    // Takes an event; true keeps it from the app
    const own: { [K in ChartEventName]?: (event: ChartEvents[K]) => boolean | void } = {
      needHistory: () => void this.#older(),
      stateChanged: () => this.stateChanged(),
      replayChanged: () => {
        this.picking = false
        if (!this.replaying) this.endReplay()
        this.changed()
      },
      alertRequested: ({ price }) => this.addAlert(price),
      alertFired: ({ price }) => {
        this.readState()
        this.notify('alert.fired', { price })
      },
      drawingSelected: ({ id }) => {
        this.selected = chart.drawings.all().find((one) => one.id === id) ?? null
        this.changed()
      },
      patternSelected: (pattern) => {
        this.pattern = pattern.id === null ? null : pattern
        this.changed()
      },
      tradeAt: (event) => {
        this.tradeAt(event)
        return true
      },
      lineDropped: (event) => this.draftDropped(event),
      lineButton: (event) => this.draftButton(event),
    }
    const join = <K extends ChartEventName>(name: K): void => {
      const [first, then] = [own[name], events[name]]
      if (!first && !then) return
      chart.on(name, (event) => {
        if (first?.(event) !== true) then?.(event)
      })
    }
    for (const name of new Set([...Object.keys(own), ...Object.keys(events)])) {
      join(name as ChartEventName)
    }
  }

  async #older(): Promise<void> {
    const { chart } = this
    const [turn, before] = [this.#turn, this.#oldest]
    if (!chart || before === undefined || this.#loadingOlder || this.#noOlder) return
    this.#loadingOlder = true
    try {
      const { bars } = await this.source.bars(this.symbol, this.setup.timeframe, before)
      if (turn !== this.#turn || this.gone) return
      this.#noOlder = chart.prepend(bars) === 0
      this.#oldest = firstTime(bars) ?? before
    } catch (error) {
      // The next pan near the edge asks again
      this.options.onError?.(error)
    } finally {
      this.#loadingOlder = false
    }
  }

  #stopFeeds(): void {
    this.#stopTrades?.()
    this.#stopTrades = undefined
    for (const [id, stop] of this.#compared) {
      stop?.()
      this.#compared.set(id, undefined)
    }
  }

  #stopCompared(): void {
    for (const [id, stop] of this.#compared) {
      stop?.()
      this.chart?.compare.remove(id)
    }
    this.#compared.clear()
  }

  #loadCompared(): void {
    if (!this.has('compare')) return
    const wanted = new Set(this.setup.compared.map(({ id }) => id))
    for (const [id, stop] of this.#compared) {
      if (wanted.has(id)) continue
      stop?.()
      this.chart?.compare.remove(id)
      this.#compared.delete(id)
      this.comparedFailed.delete(id)
    }
    for (const other of this.setup.compared) {
      if (this.#compared.has(other.id)) continue
      this.#compared.set(other.id, undefined)
      void this.#loadOther(other)
    }
  }

  async #loadOther(other: ChartSymbol): Promise<void> {
    const { chart } = this
    const { id, label } = other
    const turn = this.#turn
    const stale = (): boolean => turn !== this.#turn || this.gone || !this.#compared.has(id)
    if (!chart) return
    try {
      const { bars } = await this.source.bars(other, this.setup.timeframe)
      if (stale()) return
      if (chart.compare.set(id, label, this.comparedColor(id), bars)) {
        const stop = this.source.trades?.(other, ({ time, price }) => {
          if (!stale()) chart.compare.tick(id, time, price)
        })
        this.#compared.set(id, stop)
      } else {
        this.comparedFailed.add(id)
      }
    } catch (error) {
      if (stale()) return
      this.comparedFailed.add(id)
      this.options.onError?.(error)
    }
    this.changed()
  }
}
