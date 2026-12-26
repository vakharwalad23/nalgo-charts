import type { Diagnostic, IndicatorCheck, WasmSource } from '../wasm/nalgo_chart.mjs'
import { Part, type PluginHost } from './part.js'

/** Why a chart refused an indicator. */
export class IndicatorError extends Error {
  override readonly name = 'IndicatorError'

  constructor(
    /** `invalid` for a text with errors, `inputs_invalid`, `unavailable` or another reason. */
    readonly code: string,
    /** The errors in the text. */
    readonly diagnostics: readonly Diagnostic[],
  ) {
    super(diagnostics.map((found) => found.message).join('\n') || code)
  }
}

/** How an indicator is shown. */
export interface IndicatorSettings {
  /** Values of its inputs by name. */
  inputs?: Readonly<Record<string, unknown>>
  /** A color per plot as `#rrggbb`, null for the indicator's own. */
  colors?: readonly (string | null)[]
  visible?: boolean
}

/** Indicators over the bars and in panes of their own. */
export class Indicators extends Part {
  readonly #source: WasmSource | undefined

  constructor(host: PluginHost, source: WasmSource | undefined) {
    super(host)
    this.#source = source
  }

  /** Loads the indicator language, which `set` does by itself. */
  async load(): Promise<void> {
    await this.host.engine.module.loadIndicators(this.#source)
  }

  /**
   * Shows an indicator, in place of an earlier one of the same id.
   * @throws IndicatorError when the text or an input has an error
   */
  async set(id: string, source: string, settings: IndicatorSettings = {}): Promise<void> {
    if (!this.x.nalgo_chart_set_indicator) return
    await this.load()
    // The chart may be gone by now
    if (this.h === 0) return
    const inputs = JSON.stringify(settings.inputs ?? {})
    const taken = this.x.nalgo_chart_set_indicator(this.h, this.text(`${id}\t${inputs}\t${source}`))
    if (!taken) {
      const refused = JSON.parse(this.host.engine.out() || '{}') as {
        error?: string
        diagnostics?: Diagnostic[]
      }
      throw new IndicatorError(refused.error ?? 'refused', refused.diagnostics ?? [])
    }
    if (settings.colors) this.setColors(id, settings.colors)
    if (settings.visible === false) this.show(id, false)
    this.host.redraw()
  }

  /** What a text would draw, its inputs and its errors, without showing it. */
  async check(source: string, inputs: IndicatorSettings['inputs'] = {}): Promise<IndicatorCheck> {
    await this.load()
    const { module } = this.host.engine
    return module.check(source, { inputs, timeframe: this.host.timeframe })
  }

  /** Takes an indicator off; false when there is none of that id. */
  remove(id: string): boolean {
    return this.changed(this.x.nalgo_chart_remove_indicator?.(this.h, this.text(id)))
  }

  /** Shows or hides an indicator. */
  show(id: string, visible: boolean): boolean {
    const on = visible ? 1 : 0
    return this.changed(this.x.nalgo_chart_set_indicator_visible?.(this.h, this.text(id), on))
  }

  /** Sets a color per plot, null for the indicator's own. */
  setColors(id: string, colors: readonly (string | null)[]): boolean {
    const text = this.text(`${id}\t${colors.map((color) => color ?? '').join(',')}`)
    return this.changed(this.x.nalgo_chart_set_indicator_colors?.(this.h, text))
  }
}
