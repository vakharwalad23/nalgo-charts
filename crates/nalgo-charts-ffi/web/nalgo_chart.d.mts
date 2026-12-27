/** A WebAssembly module: where it is, or its bytes. */
export type WasmSource = string | URL | ArrayBuffer | ArrayBufferView<ArrayBuffer>

/** An error or a warning in an indicator's text. */
export interface Diagnostic {
  code: string
  severity: 'error' | 'warning'
  message: string
  /** Where in the text; lines and columns count from 1. */
  span?: { line: number; column: number; length: number; offset: number }
  path: string
  suggestions?: string[]
}

/** An input an indicator offers. */
export interface IndicatorInput {
  name: string
  ty: 'number' | 'percent' | 'bool' | 'time' | 'duration' | 'date' | 'text' | 'color'
  default: unknown
  min?: unknown
  max?: unknown
  step?: unknown
  choices?: string[]
}

/** What an indicator draws and what it can be given. */
export interface IndicatorSummary {
  placement: 'overlay' | 'pane'
  plots: {
    title: string
    style: 'line' | 'step' | 'histogram' | 'columns' | 'circles' | 'area' | 'crosses'
    width: number
    /** `#rrggbb` when it never changes. */
    color: string | null
    precision: number | null
  }[]
  hlines: { title: string; value: number; color: string; style: string }[]
  inputs: IndicatorInput[]
}

/** What compiling an indicator's text found; `summary` is null when it has an error. */
export interface IndicatorCheck {
  diagnostics: Diagnostic[]
  summary: IndicatorSummary | null
}

/** Input values by name and the timeframe an indicator is compiled for. */
export interface IndicatorOptions {
  inputs?: Readonly<Record<string, unknown>>
  timeframe?: string
}

/** One chart module for the page, with a slot for the indicator module. */
export interface ChartModule {
  /** The chart's exports. */
  readonly exports: WebAssembly.Exports
  /** Whether indicators can compile. */
  readonly indicatorsReady: boolean
  /** Loads the indicator module once; after a failure the next call tries again. */
  loadIndicators(source?: WasmSource): Promise<void>
  /** What compiling a text finds; throws before the indicator module is loaded. */
  check(text: string, options?: IndicatorOptions): IndicatorCheck
}

/** Loads the chart module from beside this file, or from a given URL or bytes. */
export function loadChart(source?: WasmSource): Promise<ChartModule>
