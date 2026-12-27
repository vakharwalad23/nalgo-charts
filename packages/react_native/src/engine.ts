// One chart of the native library. What `packages/web/src/engine.ts` does with the memory of a
// WebAssembly module, the C++ of this package does here.

import type { SkCanvas, SkPaint, SkVertices } from '@shopify/react-native-skia'

import type { IndicatorCheck, IndicatorOptions } from '../wasm/nalgo_chart.mjs'
import type { ChartCalls } from './calls.js'
import module from './NativeNalgoCharts.js'

const ABI = 1

/** A chart as the native module hands it over, for any thread. */
export interface NativeChart extends ChartCalls {
  /** Keeps a text for the next call and returns its length in bytes. */
  text(value: string): number
  numbers(values: Float64Array): boolean
  out(): string
  nextEvent(): [kind: number, fields: string] | null
  view(): number[]
  /** Builds the picture; the bits say whether there is one, 1, and whether words are missing, 8. */
  render(scale: number): number
  /** The letters and marks as an image, unless `known` is the version there is. */
  atlas(
    known: number,
  ): { version: number; width: number; height: number; bytes: ArrayBuffer } | null
  /** Draws what `render` built, through an empty object for its triangles. */
  draw(canvas: SkCanvas, triangles: SkVertices, paint: SkPaint): void
  wanted(): string
  supply(
    alpha: Uint8Array,
    width: number,
    height: number,
    left: number,
    top: number,
    advance: number,
  ): boolean
  free(): void
  nalgo_chart_set_zone_names(h: number, textLen: number): number
  nalgo_chart_check_indicator(h: number, textLen: number): number
}

declare global {
  var __nalgoCharts: (() => NativeChart) | undefined
}

const make = (): NativeChart => {
  if (!module || !globalThis.__nalgoCharts) {
    throw new Error(
      'nalgo-charts-react-native: the native module is not in this app. Expo Go cannot load it: ' +
        'make a development build. In any other app, build it again after installing the package.',
    )
  }
  if (module.abi() !== ABI) {
    throw new Error('nalgo-charts-react-native: build the app again, its engine is another version')
  }
  return globalThis.__nalgoCharts()
}

/** One chart in the native library. */
export class Engine {
  /** The chart itself, to hand to the UI thread. */
  readonly native = make()
  /** Its calls, looked up once, as each look into the native object makes a function. */
  readonly x: NativeChart
  /** Zero once the chart is gone, which every call takes for "do nothing". */
  h = 1

  constructor() {
    const native = this.native as unknown as Record<string, unknown>
    const names = [...Object.keys(native), ...METHODS]
    this.x = Object.fromEntries(names.map((name) => [name, native[name]])) as unknown as NativeChart
  }

  /** Puts a text in the text input and returns its length in bytes. */
  text(value: string): number {
    return this.x.text(value)
  }

  /** Has `fill` write `count` numbers into the number input. */
  numbers(count: number, fill: (to: Float64Array) => void): void {
    const values = new Float64Array(count)
    fill(values)
    this.x.numbers(values)
  }

  /** The text the last call wrote. */
  out(): string {
    return this.x.out()
  }

  /** The oldest event not read yet as its number and its fields as JSON; null when there is none. */
  nextEvent(): [kind: number, fields: string] | null {
    return this.x.nextEvent()
  }

  /** The eight numbers of the view; none once the chart is gone. */
  view(): ArrayLike<number> {
    return this.x.view()
  }

  /** Sets the zone times are shown in and the one of the exchange, null for the same. */
  setZones(shown: string, exchange: string | null): void {
    if (!this.x.nalgo_chart_set_zone_names(this.h, this.text(`${shown}\t${exchange ?? ''}`))) {
      throw new RangeError(`unknown time zone: ${shown} or ${exchange ?? shown}`)
    }
  }

  /** The language is part of the library. */
  loadIndicators(): Promise<void> {
    return Promise.resolve()
  }

  /** What compiling an indicator's text finds. */
  check(source: string, { inputs = {} }: IndicatorOptions): IndicatorCheck {
    const text = this.text(`${JSON.stringify(inputs)}\t${source}`)
    if (!this.x.nalgo_chart_check_indicator(this.h, text)) {
      throw new TypeError('the inputs do not read')
    }
    return JSON.parse(this.out()) as IndicatorCheck
  }

  free(): void {
    this.h = 0
    this.x.free()
  }
}

const METHODS = [
  'text',
  'numbers',
  'out',
  'nextEvent',
  'view',
  'render',
  'atlas',
  'draw',
  'wanted',
  'supply',
  'free',
]
