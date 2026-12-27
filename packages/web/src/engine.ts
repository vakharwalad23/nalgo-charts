// One chart inside the WebAssembly module: its exports with types, and the texts and numbers that
// go in and out of its memory. The memory can grow in any call, which detaches the views over it,
// so a view is taken after the call and used before the next one.

import {
  loadChart,
  type ChartModule,
  type IndicatorCheck,
  type IndicatorOptions,
  type WasmSource,
} from '../wasm/nalgo_chart.mjs'
import { zoneOffsets } from '../wasm/zone.mjs'
import type { ChartCalls, Handle } from './calls.js'

/** What only a module with memory of its own exports. */
interface MemoryExports {
  memory: WebAssembly.Memory
  nalgo_chart_new(): Handle
  nalgo_chart_free(h: Handle): void
  nalgo_chart_numbers(h: Handle, count: number): number
  nalgo_chart_text_input(h: Handle, bytes: number): number
  nalgo_chart_out_text(h: Handle): number
  nalgo_chart_out_len(h: Handle): number
  nalgo_chart_set_zones(h: Handle, shown: number, exchange: number): number
  nalgo_chart_view(h: Handle): number
  nalgo_chart_cursor(h: Handle): number
  nalgo_chart_next_event(h: Handle): number
  nalgo_chart_event_text(h: Handle): number
  nalgo_chart_event_text_len(h: Handle): number
  nalgo_chart_render_scenes(h: Handle, scale: number): number
  nalgo_chart_wanted_texts(h: Handle): number
  nalgo_chart_supply_text(
    h: Handle,
    width: number,
    height: number,
    left: number,
    top: number,
    advance: number,
  ): number
  nalgo_chart_scene_vertex_count(h: Handle, which: number): number
  nalgo_chart_scene_positions(h: Handle, which: number): number
  nalgo_chart_scene_uvs(h: Handle, which: number): number
  nalgo_chart_scene_colors(h: Handle, which: number): number
  nalgo_chart_scene_index_count(h: Handle, which: number): number
  nalgo_chart_scene_indices(h: Handle, which: number): number
  nalgo_chart_scene_batch_count(h: Handle, which: number): number
  nalgo_chart_scene_batches(h: Handle, which: number): number
  nalgo_chart_scene_split(h: Handle, which: number): number
  nalgo_chart_atlas_rgba(h: Handle): number
  nalgo_chart_atlas_rows(h: Handle): number
}

/** The exports of the chart module. */
export type ChartExports = MemoryExports & ChartCalls

const zones = new Map<string, Float64Array>()

const offsets = (zone: string): Float64Array => {
  let pairs = zones.get(zone)
  if (!pairs) zones.set(zone, (pairs = zoneOffsets(zone)))
  return pairs
}

const encoder = new TextEncoder()
const decoder = new TextDecoder()

const modules = new Map<unknown, Promise<ChartModule>>()

/** The module of a source, loaded once per page; a failed load is tried again on the next call. */
export const chartModule = (source?: WasmSource): Promise<ChartModule> => {
  const key = source instanceof URL ? source.href : source
  let module = modules.get(key)
  if (module === undefined) {
    module = loadChart(source)
    modules.set(key, module)
    module.catch(() => modules.delete(key))
  }
  return module
}

/** One chart in a module. */
export class Engine {
  readonly x: ChartExports
  /** Zero once the chart is gone, which every call takes for "do nothing". */
  h: Handle

  constructor(
    readonly module: ChartModule,
    /** Where the indicator module is, when it is not beside the package. */
    private readonly indicators?: WasmSource,
  ) {
    // The loader has checked the version of these exports
    this.x = module.exports as unknown as ChartExports
    this.h = this.x.nalgo_chart_new()
  }

  /** Puts a text in the text input and returns its length in bytes. */
  text(value: string): number {
    return this.bytes(encoder.encode(value))
  }

  /** Puts bytes in the text input and returns their count. */
  bytes(value: Uint8Array): number {
    const at = this.x.nalgo_chart_text_input(this.h, value.length)
    if (at === 0) return 0
    new Uint8Array(this.x.memory.buffer, at, value.length).set(value)
    return value.length
  }

  /** Has `fill` write `count` numbers into the number input. */
  numbers(count: number, fill: (to: Float64Array) => void): void {
    const at = this.x.nalgo_chart_numbers(this.h, count)
    if (at !== 0) fill(new Float64Array(this.x.memory.buffer, at, count))
  }

  /** The eight numbers of the view; none once the chart is gone. */
  view(): ArrayLike<number> {
    const at = this.x.nalgo_chart_view(this.h)
    return at === 0 ? [] : new Float64Array(this.x.memory.buffer, at, 8)
  }

  /** Sets the zone times are shown in and the one of the exchange, null for the same. */
  setZones(shown: string, exchange: string | null): void {
    const first = offsets(shown)
    const second = exchange === null ? new Float64Array(0) : offsets(exchange)
    this.numbers(first.length + second.length, (to) => {
      to.set(first)
      to.set(second, first.length)
    })
    this.x.nalgo_chart_set_zones(this.h, first.length / 2, second.length / 2)
  }

  /** Loads the indicator language, once for all charts. */
  loadIndicators(): Promise<void> {
    return this.module.loadIndicators(this.indicators)
  }

  /** What compiling an indicator's text finds. */
  check(source: string, options: IndicatorOptions): IndicatorCheck {
    return this.module.check(source, options)
  }

  /** The text the last call wrote. */
  out(): string {
    return this.read(this.x.nalgo_chart_out_text(this.h), this.x.nalgo_chart_out_len(this.h))
  }

  /** The oldest event not read yet as its number and its fields as JSON; null when there is none. */
  nextEvent(): [kind: number, fields: string] | null {
    const kind = this.x.nalgo_chart_next_event(this.h)
    if (kind === 0) return null
    const at = this.x.nalgo_chart_event_text(this.h)
    return [kind, this.read(at, this.x.nalgo_chart_event_text_len(this.h))]
  }

  /** The text at an address of the module's memory. */
  read(at: number, length: number): string {
    return decoder.decode(new Uint8Array(this.x.memory.buffer, at, length))
  }

  free(): void {
    this.x.nalgo_chart_free(this.h)
    this.h = 0
  }
}
