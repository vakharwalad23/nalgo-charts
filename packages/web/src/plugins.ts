import type { ChartExports } from './engine.js'
import { decimal, type Bars } from './options.js'
import { cell, Part } from './part.js'
import { colorWord } from './theme.js'

/** The plugins by name. */
export type PluginName =
  | 'renko'
  | 'sessions'
  | 'volume-profile'
  | 'compare'
  | 'indicators'
  | 'patterns'
  | 'shapes'
  | 'drawings'
  | 'replay'
  | 'alerts'
  | 'trading'

/** An export each plugin has, which tells whether a build holds it. */
export const PLUGINS: Readonly<Record<PluginName, keyof ChartExports>> = {
  renko: 'nalgo_chart_brick_size',
  sessions: 'nalgo_chart_set_bands',
  'volume-profile': 'nalgo_chart_set_volume_profile',
  compare: 'nalgo_chart_set_compare',
  indicators: 'nalgo_chart_set_indicator',
  patterns: 'nalgo_chart_set_patterns',
  shapes: 'nalgo_chart_set_shapes',
  drawings: 'nalgo_chart_set_drawings',
  replay: 'nalgo_chart_start_replay',
  alerts: 'nalgo_chart_set_alert',
  trading: 'nalgo_chart_set_lines',
}

/** Price alert lines, which fire on trades. */
export class Alerts extends Part {
  /** Adds an alert or changes the one of its id; false when the price does not read. */
  set(alert: { id: string; price: number | string; label?: string; triggered?: boolean }): boolean {
    const { id, label = '', triggered = false } = alert
    const text = [id, label, decimal(alert.price), triggered ? '1' : '0'].map(cell).join('\t')
    return this.changed(this.x.nalgo_chart_set_alert?.(this.h, this.text(text)))
  }

  remove(id: string): boolean {
    return this.changed(this.x.nalgo_chart_remove_alert?.(this.h, this.text(id)))
  }
}

/** Other symbols as lines on the price pane. */
export class Compare extends Part {
  /** Shows a symbol, in place of an earlier one of the same id. */
  set(id: string, label: string, color: string, bars: Bars): boolean {
    if (!this.x.nalgo_chart_set_compare) return false
    const word = colorWord(color)
    const count = this.host.bars(bars)
    const text = this.text(`${cell(id)}\t${cell(label)}`)
    return this.changed(this.x.nalgo_chart_set_compare(this.h, text, count, word))
  }

  remove(id: string): boolean {
    return this.changed(this.x.nalgo_chart_remove_compare?.(this.h, this.text(id)))
  }

  /** A trade of a compared symbol. */
  tick(id: string, time: number, price: number): void {
    this.changed(this.x.nalgo_chart_compare_tick?.(this.h, this.text(id), time, price))
  }
}

/** Past bars shown one by one. */
export class Replay extends Part {
  /** Starts at the last bar that opened at or before a time; false without bars. */
  start(time: number): boolean {
    return this.changed(this.x.nalgo_chart_start_replay?.(this.h, time))
  }

  /** Shows the next bar; stepping on the newest one ends the replay. */
  step(): boolean {
    return this.changed(this.x.nalgo_chart_replay_step?.(this.h))
  }

  /** Hides the newest shown bar. */
  back(): boolean {
    return this.changed(this.x.nalgo_chart_replay_back?.(this.h))
  }

  stop(): boolean {
    return this.changed(this.x.nalgo_chart_stop_replay?.(this.h))
  }

  /** Lets the next press start the replay at its bar. */
  pick(on: boolean): void {
    this.x.nalgo_chart_set_replay_pick?.(this.h, on ? 1 : 0)
    this.host.redraw()
  }

  /** Bars shown now; 0 while nothing replays. */
  get shown(): number {
    return this.x.nalgo_chart_replay_shown?.(this.h) ?? 0
  }
}

const SIZES = { small: 1, medium: 2, large: 4 } as const

/** Chart patterns. */
export class Patterns extends Part {
  /** Shows patterns of these sizes with at least a quality of 1 to 10; no size hides them. */
  show(sizes: readonly (keyof typeof SIZES)[], minQuality = 1): void {
    const bits = sizes.reduce((sum, size) => sum | SIZES[size], 0)
    this.x.nalgo_chart_set_patterns?.(this.h, bits, minQuality)
    this.host.redraw()
  }

  /** Selects a pattern and brings it on screen; false when it is not on the loaded bars. */
  select(id: number): boolean {
    const found = this.changed(this.x.nalgo_chart_focus_pattern?.(this.h, id))
    this.host.deliver()
    return found
  }

  /** Lets go of the selected pattern. */
  clear(): boolean {
    return this.changed(this.x.nalgo_chart_clear_pattern?.(this.h))
  }

  /** Adds the lines of the selected pattern as drawings. */
  copyToDrawings(): boolean {
    return this.changed(this.x.nalgo_chart_copy_pattern?.(this.h))
  }
}

/** Shaded and labelled time ranges, such as an auction. */
export class Bands extends Part {
  #bands: readonly { from: number; to: number; label: string }[] = []

  set(bands: readonly { from: number; to: number; label: string }[]): boolean {
    this.#bands = bands
    const lines = bands.map(({ from, to, label }) => `${from}\t${to}\t${cell(label)}`)
    return this.changed(this.x.nalgo_chart_set_bands?.(this.h, this.text(lines.join('\n'))))
  }

  show(on: boolean): void {
    this.x.nalgo_chart_set_bands_visible?.(this.h, on ? 1 : 0)
    this.host.redraw()
  }

  override resend(): void {
    if (this.#bands.length > 0) this.set(this.#bands)
  }
}

/** Volume by price of the bars on screen. */
export class VolumeProfile extends Part {
  /** Shows it in 4 to 200 rows; 0 hides it. */
  show(rows: number): void {
    this.x.nalgo_chart_set_volume_profile?.(this.h, Math.max(0, Math.round(rows)))
    this.host.redraw()
  }
}
