import {
  timeframeMs,
  type Chart,
  type ChartEvents,
  type CreateOptions,
  type Drawing,
  type PluginName,
  type SelectedPattern,
} from 'nalgo-charts'

import { compareColors } from './data.js'
import { darkColors, fields, lookOptions, lookTheme, type UiColors } from './look.js'
import {
  DEFAULT_TIMEFRAMES,
  PARTS,
  readSetup,
  shows,
  type ChartPart,
  type ChartSetup,
} from './setup.js'
import type { ChartOrder, ChartSource, ChartSymbol } from './source.js'
import { MemoryChartStorage, Saver, type ChartStorage } from './storage.js'
import { ChartWords, type WordKey, type WordTable } from './words.js'

/** How far a chart is with its bars; `empty` when the source has none, `failed` after an error. */
export type ChartPhase = 'loading' | 'ready' | 'empty' | 'failed'

/** An alert on the chart, its price as a decimal text. */
export interface ChartAlert {
  readonly id: string
  readonly price: string
  readonly fired: boolean
}

/** What a deck is made of; only `source` and `symbol` are needed. */
export interface DeckOptions {
  /** Where the bars, trades and symbols come from. */
  source: ChartSource
  /** The symbol to start with. */
  symbol: ChartSymbol
  /** Where the setup and the drawings are kept; in memory without one. */
  storage?: ChartStorage
  /** The texts of the controls; one left out stays English. */
  words?: WordTable
  /** The timeframes offered. */
  timeframes?: readonly string[]
  /** Begins the keys it saves under, so two charts of a page can keep a setup each. */
  prefix?: string
  /** What the chart itself is made with, such as its `locale`, `font` or `wasm`. */
  chart?: Pick<
    CreateOptions,
    'wasm' | 'indicatorsWasm' | 'renderer' | 'locale' | 'words' | 'font' | 'smoothing'
  >
  /** Listeners on the chart, but for what is the deck's own. */
  events?: { [K in keyof ChartEvents]?: (event: ChartEvents[K]) => void }
  /** Told what went wrong while loading or saving, for the app's log. */
  onError?: (error: unknown) => void
  /** Told of each order the reader sent; without it no order control shows. */
  onOrder?: (order: ChartOrder) => void
}

/** How long a notice stays on the chart, in milliseconds. */
export const NOTICE_TIME = 5000

const DAY = 86_400_000

/** A new id that no other has. */
export const freshId = (kind: string): string =>
  `${kind}-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`

/** What the parts of a deck share. */
export abstract class DeckCore {
  readonly source: ChartSource
  readonly words: ChartWords
  readonly timeframes: readonly string[]
  /** The element the chart draws in, which a view puts on the page. */
  readonly element: HTMLElement
  /** The symbol on show, or on its way. */
  symbol: ChartSymbol
  /** What the reader set up. */
  setup: ChartSetup
  /** How far the bars are. */
  phase: ChartPhase = 'loading'
  /** The chart itself; null until its module is loaded. */
  chart: Chart | null = null
  /** The newest price; null without bars. */
  price: number | null = null
  /** The alerts on the chart. */
  alerts: readonly ChartAlert[] = []
  /** The chart pattern picked; null for none. */
  pattern: SelectedPattern | null = null
  /** The drawings of the symbol. */
  drawings: readonly Drawing[] = []
  /** Whether every drawing is hidden. */
  hidden = false
  /** The selected one. */
  selected: Drawing | null = null
  /** Compared symbols whose bars did not load. */
  readonly comparedFailed = new Set<string>()
  /** What the chart has to say, for a few seconds. */
  notice: string | null = null
  /** Whether the next press on the chart picks the bar to replay from. */
  picking = false

  protected readonly options: DeckOptions
  protected readonly saver: Saver
  protected gone = false
  protected setupRead = false
  /** The symbol whose drawings are on the chart, which is not the one on its way. */
  protected symbolShown: string | null = null
  readonly #listeners = new Set<() => void>()
  #colors: UiColors = darkColors
  #touch: boolean
  #noticeTimer: ReturnType<typeof setTimeout> | undefined
  #play: ReturnType<typeof setInterval> | undefined

  constructor(options: DeckOptions) {
    this.options = options
    this.source = options.source
    this.symbol = options.symbol
    this.words = new ChartWords(options.words)
    this.timeframes = options.timeframes ?? DEFAULT_TIMEFRAMES
    this.setup = readSetup(null, this.timeframes[0])
    this.element = document.createElement('div')
    this.#touch = matchMedia('(pointer: coarse)').matches
    this.saver = new Saver(options.storage ?? new MemoryChartStorage(), (error) => {
      options.onError?.(error)
      this.notify('save.failed')
    })
  }

  /** Puts a changed setup on the chart and saves it; nothing before the saved one is read. */
  abstract change(next: Partial<ChartSetup>): void

  /** Tells the app what went wrong. */
  report(error: unknown): void {
    this.options.onError?.(error)
  }

  /** Calls a listener when a control has something new to show, which a trade is not. */
  subscribe(listener: () => void): () => void {
    this.#listeners.add(listener)
    return () => this.#listeners.delete(listener)
  }

  /** The colors of the controls, which the default palette follows. */
  get colors(): UiColors {
    return this.#colors
  }

  set colors(next: UiColors) {
    if (next === this.#colors) return
    this.#colors = next
    this.applyLook()
    this.changed()
  }

  /** Whether a finger presses the controls. */
  get touch(): boolean {
    return this.#touch
  }

  set touch(next: boolean) {
    if (next === this.#touch) return
    this.#touch = next
    this.changed()
  }

  /** Whether orders can be asked for. */
  get trades(): boolean {
    return this.options.onOrder !== undefined && this.has('trading')
  }

  /** Whether a replay steps by itself. */
  get playing(): boolean {
    return this.#play !== undefined
  }

  /** Whether past bars are being replayed. */
  get replaying(): boolean {
    return (this.chart?.replay.shown ?? 0) > 0
  }

  /** Whether this build of the engine holds a plugin; false before it is loaded. */
  has(plugin: PluginName): boolean {
    return this.chart?.has(plugin) ?? false
  }

  /** Whether this chart can ever show a part: its plugin is there, and the app takes orders. */
  offers(part: ChartPart): boolean {
    const { plugin } = PARTS[part]
    return part === 'trading' ? this.trades : plugin === null || this.has(plugin)
  }

  /** Whether the bars on show allow a part: patterns are found on bars of time, not on bricks. */
  allows(part: ChartPart): boolean {
    return this.offers(part) && (part !== 'patterns' || this.setup.type !== 'renko')
  }

  /** Whether a part is on the chart now. */
  shows(part: ChartPart): boolean {
    return shows(this.setup, part) && this.allows(part)
  }

  /** Shows a text of the words for a few seconds. */
  notify(key: WordKey, values?: Record<string, string | number>): void {
    if (this.gone) return
    this.notice = this.words.get(key, values)
    clearTimeout(this.#noticeTimer)
    this.#noticeTimer = setTimeout(() => {
      this.notice = null
      this.changed()
    }, NOTICE_TIME)
    this.changed()
  }

  /** The color of a compared symbol. */
  comparedColor(id: string): string {
    const at = this.setup.compared.findIndex((one) => one.id === id)
    return compareColors[Math.max(at, 0) % compareColors.length] ?? compareColors[0]
  }

  /** A price as a decimal text with the digits of the symbol's tick. */
  priceText(price: number): string {
    const [, digits = ''] = (this.symbol.tickSize ?? '0.01').split('.')
    return price.toFixed(digits.length)
  }

  /** Adds an alert at a price, a decimal text; at the newest one without. */
  addAlert(price?: string): void {
    if (!this.chart || this.price === null) return
    this.chart.alerts.set({
      id: freshId('alert'),
      price: price ?? this.priceText(this.price),
      label: this.words.get('alert.label'),
    })
    this.readState()
    this.changed()
  }

  /** Takes an alert off. */
  removeAlert(id: string): void {
    this.chart?.alerts.remove(id)
    this.readState()
    this.changed()
  }

  /** Lets the next press on the chart start a replay at its bar. */
  pickReplay(): void {
    this.chart?.replay.pick(true)
    this.picking = true
    this.changed()
  }

  /** Shows the next bar of the replay. */
  stepReplay(): void {
    this.chart?.replay.step()
    if (!this.replaying) this.endReplay()
    this.changed()
  }

  /** Hides the newest bar of the replay. */
  backReplay(): void {
    this.chart?.replay.back()
    this.changed()
  }

  /** Lets the replay step by itself, or stops it. */
  playReplay(): void {
    if (this.playing) this.#pause()
    else this.#play = setInterval(() => this.stepReplay(), 800)
    this.changed()
  }

  /** Leaves the replay. */
  stopReplay(): void {
    this.endReplay()
    this.changed()
  }

  #pause(): void {
    clearInterval(this.#play)
    this.#play = undefined
  }

  protected endReplay(): void {
    this.#pause()
    if (this.picking) this.chart?.replay.pick(false)
    this.picking = false
    if (this.replaying) this.chart?.replay.stop()
  }

  protected applyLook(): void {
    this.chart?.apply({
      theme: lookTheme(this.setup.look, this.colors),
      look: lookOptions(this.setup.look, this.colors, this.symbol.label),
    })
  }

  /** Whether the time left in the newest bar is worth a clock: a day or more is not. */
  protected get counts(): boolean {
    return shows(this.setup, 'countdown') && timeframeMs(this.setup.timeframe) < DAY
  }

  /** Reads back from the engine what changes only for a reader's own act, and saves it. */
  protected readState(): void {
    const { chart } = this
    if (!chart) return
    const state = chart.saveState()
    const plugins = fields(state.plugins)
    this.drawings = chart.has('drawings') ? chart.drawings.all() : []
    this.selected = this.drawings.find(({ id }) => id === this.selected?.id) ?? null
    this.hidden = fields(plugins.drawings).hidden === true
    const alerts = Array.isArray(plugins.alerts) ? (plugins.alerts as unknown[]) : []
    this.alerts = alerts.map(fields).map(({ id, price, triggered }) => ({
      id: String(id),
      price: String(price),
      fired: triggered === true,
    }))
    const panes = fields(state.panes) as ChartSetup['panes']
    if (JSON.stringify(panes) !== JSON.stringify(this.setup.panes)) {
      this.setup = { ...this.setup, panes }
      this.saveSetup()
    }
    if (this.symbolShown !== null) {
      const { drawings, alerts: kept } = plugins
      this.saver.write(this.symbolKey(this.symbolShown), { drawings, alerts: kept })
    }
  }

  protected changed(): void {
    if (!this.gone) for (const listener of this.#listeners) listener()
  }

  protected saveSetup(): void {
    if (this.setupRead) this.saver.write(this.setupKey, this.setup)
  }

  protected get setupKey(): string {
    return `${this.options.prefix ?? 'nalgo-charts'}/setup`
  }

  protected symbolKey(id: string): string {
    return `${this.options.prefix ?? 'nalgo-charts'}/symbol/${id}`
  }

  protected stop(): void {
    this.gone = true
    this.#listeners.clear()
    clearTimeout(this.#noticeTimer)
    this.#pause()
  }
}
