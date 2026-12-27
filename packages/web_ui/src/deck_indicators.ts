import { IndicatorError, type IndicatorCheck } from 'nalgo-charts'
import { builtIns } from 'nalgo-charts/indicators'

import { freshId } from './deck_core.js'
import { DeckDrawings } from './deck_draw.js'
import { MAX_INDICATORS, type ShownIndicator } from './setup.js'

/** The indicators of a deck. */
export abstract class DeckIndicators extends DeckDrawings {
  /** Why an indicator does not draw, by its id. */
  readonly problems = new Map<string, string>()
  /** Whether the part of the engine that runs indicators did not load. */
  indicatorsFailed = false

  // The text and inputs each indicator on the chart was compiled from
  readonly #compiled = new Map<string, string>()
  #work = Promise.resolve()

  /** The name of an indicator. */
  indicatorName(id: string): string {
    return (
      this.setup.own.find((one) => one.id === id)?.name ??
      this.words.own[`indicator.${id}`] ??
      builtIns.find((one) => one.id === id)?.name ??
      id
    )
  }

  /** The text of an indicator; null when there is none of that id. */
  indicatorSource(id: string): string | null {
    const all = [...this.setup.own, ...builtIns]
    return all.find((one) => one.id === id)?.source ?? null
  }

  /** Puts an indicator on the chart. */
  addIndicator(id: string): void {
    const { indicators } = this.setup
    if (indicators.length >= MAX_INDICATORS || indicators.some((one) => one.id === id)) return
    this.change({ indicators: [...indicators, { id, inputs: {}, colors: [], visible: true }] })
  }

  /** Replaces an indicator on the chart by a changed copy. */
  setIndicator(next: ShownIndicator): void {
    const { indicators } = this.setup
    this.change({ indicators: indicators.map((one) => (one.id === next.id ? next : one)) })
  }

  /** Takes an indicator off the chart. */
  removeIndicator(id: string): void {
    this.change({ indicators: this.setup.indicators.filter((one) => one.id !== id) })
  }

  /** Keeps an indicator the reader wrote and shows it; without an id it is a new one. */
  saveOwn(name: string, source: string, id = freshId('own')): void {
    const one = { id, name, source }
    const kept = this.setup.own
    this.change({
      own: kept.some((own) => own.id === id)
        ? kept.map((own) => (own.id === id ? one : own))
        : [...kept, one],
      // A new list, so a changed text compiles again
      indicators: [...this.setup.indicators],
    })
    this.addIndicator(id)
  }

  /** Deletes an indicator the reader wrote. */
  removeOwn(id: string): void {
    this.change({
      own: this.setup.own.filter((one) => one.id !== id),
      indicators: this.setup.indicators.filter((one) => one.id !== id),
    })
  }

  /** What a text would draw, its inputs and its problems; null when indicators cannot run. */
  async check(source: string): Promise<IndicatorCheck | null> {
    return this.has('indicators') ? ((await this.chart?.indicators.check(source)) ?? null) : null
  }

  /** Puts the indicators of the setup on the chart; also tries again after their part failed. */
  applyIndicators(): void {
    // One after another, so a change made while a text compiles is not overtaken by it
    this.#work = this.#work.then(() => this.#apply())
  }

  async #apply(): Promise<void> {
    const { chart } = this
    if (!chart || this.gone || !this.has('indicators')) return
    const shown = this.setup.indicators
    try {
      // The bars show at once; the indicators join when the language is there
      if (shown.length > 0) await chart.indicators.load()
    } catch (error) {
      if (this.gone) return
      this.indicatorsFailed = true
      this.options.onError?.(error)
      this.changed()
      return
    }
    this.indicatorsFailed = false
    for (const id of new Set([...this.#compiled.keys(), ...this.problems.keys()])) {
      if (shown.some((one) => one.id === id)) continue
      chart.indicators.remove(id)
      this.#compiled.delete(id)
      this.problems.delete(id)
    }
    for (const { id, inputs, colors, visible } of shown) {
      const source = this.indicatorSource(id) ?? ''
      const made = JSON.stringify([source, inputs])
      if (this.#compiled.get(id) !== made) {
        try {
          await chart.indicators.set(id, source, { inputs })
        } catch (error) {
          if (this.gone) return
          const refused = error instanceof IndicatorError ? error : null
          if (!refused) this.options.onError?.(error)
          this.problems.set(id, refused?.diagnostics[0]?.message ?? refused?.code ?? String(error))
          continue
        }
        if (this.gone) return
        this.problems.delete(id)
        this.#compiled.set(id, made)
      }
      chart.indicators.setColors(id, colors)
      chart.indicators.show(id, visible)
    }
    this.changed()
  }
}
