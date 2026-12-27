// One chart inside the WebAssembly module: its exports with types, and the texts and numbers that
// go in and out of its memory. The memory can grow in any call, which detaches the views over it,
// so a view is taken after the call and used before the next one.

import { loadChart, type ChartModule, type WasmSource } from '../wasm/nalgo_chart.mjs'

type Handle = number

/** What every build of the chart module exports. */
interface CoreExports {
  memory: WebAssembly.Memory
  nalgo_chart_new(): Handle
  nalgo_chart_free(h: Handle): void
  nalgo_chart_numbers(h: Handle, count: number): number
  nalgo_chart_text_input(h: Handle, bytes: number): number
  nalgo_chart_out_text(h: Handle): number
  nalgo_chart_out_len(h: Handle): number
  nalgo_chart_configure(h: Handle, periodMs: number, textLen: number): number
  nalgo_chart_theme(
    h: Handle,
    bg: number,
    grid: number,
    text: number,
    muted: number,
    up: number,
    down: number,
    accent: number,
    line: number,
  ): void
  nalgo_chart_resize(h: Handle, width: number, height: number): void
  nalgo_chart_load(h: Handle, count: number, lastForming: number): void
  nalgo_chart_catch_up(h: Handle, count: number, lastForming: number): number
  nalgo_chart_prepend(h: Handle, count: number): number
  nalgo_chart_tick(h: Handle, at: number, price: number, volume: number): number
  nalgo_chart_quote(h: Handle, bid: number, ask: number, previousClose: number): number
  nalgo_chart_set_trades(h: Handle, trades: number): void
  nalgo_chart_set_zones(h: Handle, shown: number, exchange: number): number
  nalgo_chart_set_sessions(h: Handle, count: number): void
  nalgo_chart_set_session_open(h: Handle, at: number): void
  nalgo_chart_set_terms(h: Handle, textLen: number): number
  nalgo_chart_set_volume(h: Handle, on: number): void
  nalgo_chart_set_scale_mode(h: Handle, mode: number): void
  nalgo_chart_set_chart_type(h: Handle, kind: number): void
  nalgo_chart_set_magnet(h: Handle, mode: number): void
  nalgo_chart_set_now(h: Handle, now: number): number
  nalgo_chart_set_smoothing(h: Handle, ms: number): void
  nalgo_chart_look(h: Handle, textLen: number): number
  nalgo_chart_locale(h: Handle, textLen: number): number
  nalgo_chart_view(h: Handle): number
  nalgo_chart_screen_price(h: Handle, top: number): number
  nalgo_chart_reset_view(h: Handle): void
  nalgo_chart_pane_share(h: Handle, textLen: number): number
  nalgo_chart_set_pane_share(h: Handle, textLen: number, share: number): number
  nalgo_chart_save_state(h: Handle): number
  nalgo_chart_restore_state(h: Handle, textLen: number): number
  nalgo_chart_undo(h: Handle): number
  nalgo_chart_redo(h: Handle): number
  nalgo_chart_pointer(
    h: Handle,
    kind: number,
    id: number,
    device: number,
    x: number,
    y: number,
    at: number,
  ): number
  nalgo_chart_wheel(h: Handle, dx: number, dy: number, x: number, y: number, at: number): number
  nalgo_chart_pinch(h: Handle, factor: number, x: number, y: number): number
  nalgo_chart_key(h: Handle, textLen: number, modifiers: number, repeat: number): number
  nalgo_chart_cursor(h: Handle): number
  nalgo_chart_holding(h: Handle): number
  nalgo_chart_next_event(h: Handle): number
  nalgo_chart_event_text(h: Handle): number
  nalgo_chart_event_text_len(h: Handle): number
  nalgo_chart_advance(h: Handle, now: number): number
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
  nalgo_chart_render_layers(h: Handle): number
  nalgo_chart_layer_split(h: Handle, layer: number): number
  nalgo_chart_layer_words(h: Handle, layer: number): number
  nalgo_chart_layer_word_count(h: Handle, layer: number): number
  nalgo_chart_layer_text(h: Handle, layer: number): number
  nalgo_chart_layer_text_len(h: Handle, layer: number): number
}

/** What a plugin adds; a build without the plugin has none of its exports. */
interface PluginExports {
  nalgo_chart_brick_size(h: Handle): number
  nalgo_chart_set_bands(h: Handle, textLen: number): number
  nalgo_chart_set_bands_visible(h: Handle, on: number): void
  nalgo_chart_set_volume_profile(h: Handle, rows: number): void
  nalgo_chart_set_compare(h: Handle, textLen: number, count: number, color: number): number
  nalgo_chart_remove_compare(h: Handle, textLen: number): number
  nalgo_chart_compare_tick(h: Handle, textLen: number, at: number, price: number): number
  nalgo_chart_set_indicator(h: Handle, textLen: number): number
  nalgo_chart_remove_indicator(h: Handle, textLen: number): number
  nalgo_chart_set_indicator_visible(h: Handle, textLen: number, on: number): number
  nalgo_chart_set_indicator_colors(h: Handle, textLen: number): number
  nalgo_chart_set_patterns(h: Handle, scales: number, minQuality: number): void
  nalgo_chart_focus_pattern(h: Handle, id: number): number
  nalgo_chart_clear_pattern(h: Handle): number
  nalgo_chart_copy_pattern(h: Handle): number
  nalgo_chart_set_shapes(h: Handle, textLen: number): number
  nalgo_chart_put_shape(h: Handle, textLen: number): number
  nalgo_chart_remove_shape(h: Handle, textLen: number): number
  nalgo_chart_set_drawings(h: Handle, textLen: number): number
  nalgo_chart_drawings(h: Handle): number
  nalgo_chart_set_tool(h: Handle, textLen: number): number
  nalgo_chart_edit_drawings(h: Handle, textLen: number): number
  nalgo_chart_copy_drawing(h: Handle): number
  nalgo_chart_paste_drawing(h: Handle): number
  nalgo_chart_start_replay(h: Handle, at: number): number
  nalgo_chart_replay_step(h: Handle): number
  nalgo_chart_replay_back(h: Handle): number
  nalgo_chart_stop_replay(h: Handle): number
  nalgo_chart_set_replay_pick(h: Handle, on: number): void
  nalgo_chart_replay_shown(h: Handle): number
  nalgo_chart_set_alert(h: Handle, textLen: number): number
  nalgo_chart_remove_alert(h: Handle, textLen: number): number
  nalgo_chart_set_lines(h: Handle, textLen: number): number
  nalgo_chart_set_follow_exits(h: Handle, on: number): void
  nalgo_chart_set_click_trade(h: Handle, side: number): void
  nalgo_chart_set_trade_marks(h: Handle, textLen: number): number
}

/** The exports of the chart module. */
export type ChartExports = CoreExports & Partial<PluginExports>

/** Bits an input or a trade answers with. */
export const FLAG = {
  redraw: 1,
  needHistory: 2,
  drawingsChanged: 4,
  panesChanged: 8,
  replayChanged: 32,
  event: 64,
  barOpened: 128,
} as const

/** Numbers of one bar: time, open, high, low, close, volume. */
export const BAR_FIELDS = 6

/** Most bars one call takes. */
export const MAX_BARS = 200_000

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

  constructor(readonly module: ChartModule) {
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

  /** Room for `count` numbers in the number input, to fill before the next call. */
  numbers(count: number): Float64Array {
    const at = this.x.nalgo_chart_numbers(this.h, count)
    return at === 0 ? new Float64Array(count) : new Float64Array(this.x.memory.buffer, at, count)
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
