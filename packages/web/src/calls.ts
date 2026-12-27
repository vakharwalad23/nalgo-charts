// The calls of the engine that are the same on every platform, whose arguments and answers are numbers.
// Texts and lists of numbers go in and out through `Engine`.

/** A chart in the engine. */
export type Handle = number

/** What every build of the engine has. */
export interface CoreCalls {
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
  nalgo_chart_holding(h: Handle): number
  nalgo_chart_advance(h: Handle, now: number): number
}

/** What a plugin adds; a build without the plugin has none of its calls. */
interface PluginCalls {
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

/** The calls of a chart. */
export type ChartCalls = CoreCalls & Partial<PluginCalls>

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
