#pragma once

#include <cstdint>

// The part of the engine's C interface this package calls. Handles belong to one thread at a time;
// `Chart` sees to that.
struct ChartHost;

extern "C" {
uint32_t nalgo_chart_abi();
uint32_t nalgo_chart_plugins();
ChartHost *nalgo_chart_new();
void nalgo_chart_free(ChartHost *);
double *nalgo_chart_numbers(ChartHost *, uint32_t count);
uint8_t *nalgo_chart_text_input(ChartHost *, uint32_t bytes);
const uint8_t *nalgo_chart_out_text(ChartHost *);
uint32_t nalgo_chart_out_len(ChartHost *);
uint32_t nalgo_chart_next_event(ChartHost *);
const uint8_t *nalgo_chart_event_text(ChartHost *);
uint32_t nalgo_chart_event_text_len(ChartHost *);
const double *nalgo_chart_view(ChartHost *);

uint32_t nalgo_chart_configure(ChartHost *, double period, uint32_t text);
void nalgo_chart_theme(ChartHost *, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t,
                       uint32_t, uint32_t);
void nalgo_chart_resize(ChartHost *, double width, double height);
void nalgo_chart_load(ChartHost *, uint32_t count, uint32_t forming);
uint32_t nalgo_chart_catch_up(ChartHost *, uint32_t count, uint32_t forming);
uint32_t nalgo_chart_prepend(ChartHost *, uint32_t count);
uint32_t nalgo_chart_tick(ChartHost *, double at, double price, double volume);
uint32_t nalgo_chart_quote(ChartHost *, double bid, double ask, double close);
void nalgo_chart_set_trades(ChartHost *, uint32_t);
uint32_t nalgo_chart_set_zone_names(ChartHost *, uint32_t text);
void nalgo_chart_set_sessions(ChartHost *, uint32_t count);
void nalgo_chart_set_session_open(ChartHost *, double);
uint32_t nalgo_chart_set_terms(ChartHost *, uint32_t text);
void nalgo_chart_set_volume(ChartHost *, uint32_t);
void nalgo_chart_set_scale_mode(ChartHost *, uint32_t);
void nalgo_chart_set_chart_type(ChartHost *, uint32_t);
void nalgo_chart_set_magnet(ChartHost *, uint32_t);
uint32_t nalgo_chart_set_now(ChartHost *, double);
void nalgo_chart_set_smoothing(ChartHost *, double);
uint32_t nalgo_chart_look(ChartHost *, uint32_t text);
uint32_t nalgo_chart_locale(ChartHost *, uint32_t text);
double nalgo_chart_screen_price(ChartHost *, uint32_t top);
void nalgo_chart_reset_view(ChartHost *);
double nalgo_chart_pane_share(ChartHost *, uint32_t text);
uint32_t nalgo_chart_set_pane_share(ChartHost *, uint32_t text, double share);
uint32_t nalgo_chart_save_state(ChartHost *);
uint32_t nalgo_chart_restore_state(ChartHost *, uint32_t text);
uint32_t nalgo_chart_undo(ChartHost *);
uint32_t nalgo_chart_redo(ChartHost *);
uint32_t nalgo_chart_key(ChartHost *, uint32_t text, uint32_t modifiers, uint32_t repeat);
uint32_t nalgo_chart_holding(ChartHost *);

double nalgo_chart_brick_size(ChartHost *);
uint32_t nalgo_chart_set_bands(ChartHost *, uint32_t text);
void nalgo_chart_set_bands_visible(ChartHost *, uint32_t);
void nalgo_chart_set_volume_profile(ChartHost *, uint32_t rows);
uint32_t nalgo_chart_set_compare(ChartHost *, uint32_t text, uint32_t count, uint32_t color);
uint32_t nalgo_chart_remove_compare(ChartHost *, uint32_t text);
uint32_t nalgo_chart_compare_tick(ChartHost *, uint32_t text, double at, double price);
uint32_t nalgo_chart_set_indicator(ChartHost *, uint32_t text);
uint32_t nalgo_chart_check_indicator(ChartHost *, uint32_t text);
uint32_t nalgo_chart_remove_indicator(ChartHost *, uint32_t text);
uint32_t nalgo_chart_set_indicator_visible(ChartHost *, uint32_t text, uint32_t on);
uint32_t nalgo_chart_set_indicator_colors(ChartHost *, uint32_t text);
void nalgo_chart_set_patterns(ChartHost *, uint32_t scales, uint32_t quality);
uint32_t nalgo_chart_focus_pattern(ChartHost *, double id);
uint32_t nalgo_chart_clear_pattern(ChartHost *);
uint32_t nalgo_chart_copy_pattern(ChartHost *);
uint32_t nalgo_chart_set_shapes(ChartHost *, uint32_t text);
uint32_t nalgo_chart_put_shape(ChartHost *, uint32_t text);
uint32_t nalgo_chart_remove_shape(ChartHost *, uint32_t text);
uint32_t nalgo_chart_set_drawings(ChartHost *, uint32_t text);
uint32_t nalgo_chart_drawings(ChartHost *);
uint32_t nalgo_chart_set_tool(ChartHost *, uint32_t text);
uint32_t nalgo_chart_edit_drawings(ChartHost *, uint32_t text);
uint32_t nalgo_chart_copy_drawing(ChartHost *);
uint32_t nalgo_chart_paste_drawing(ChartHost *);
uint32_t nalgo_chart_start_replay(ChartHost *, double at);
uint32_t nalgo_chart_replay_step(ChartHost *);
uint32_t nalgo_chart_replay_back(ChartHost *);
uint32_t nalgo_chart_stop_replay(ChartHost *);
void nalgo_chart_set_replay_pick(ChartHost *, uint32_t);
uint32_t nalgo_chart_replay_shown(ChartHost *);
uint32_t nalgo_chart_set_alert(ChartHost *, uint32_t text);
uint32_t nalgo_chart_remove_alert(ChartHost *, uint32_t text);
uint32_t nalgo_chart_set_lines(ChartHost *, uint32_t text);
void nalgo_chart_set_follow_exits(ChartHost *, uint32_t);
void nalgo_chart_set_click_trade(ChartHost *, uint32_t side);
uint32_t nalgo_chart_set_trade_marks(ChartHost *, uint32_t text);

uint32_t nalgo_chart_pointer(ChartHost *, uint32_t kind, int32_t id, uint32_t device, double x,
                             double y, double at);
uint32_t nalgo_chart_wheel(ChartHost *, double dx, double dy, double x, double y, double at);
uint32_t nalgo_chart_pinch(ChartHost *, double factor, double x, double y);
uint32_t nalgo_chart_advance(ChartHost *, double now);
uint32_t nalgo_chart_render_scenes(ChartHost *, double scale);
uint32_t nalgo_chart_wanted_texts(ChartHost *);
uint32_t nalgo_chart_supply_text(ChartHost *, uint32_t width, uint32_t height, int32_t left,
                                 int32_t top, double advance);
uint32_t nalgo_chart_scene_vertex_count(ChartHost *, uint32_t which);
const float *nalgo_chart_scene_positions(ChartHost *, uint32_t which);
const float *nalgo_chart_scene_uvs(ChartHost *, uint32_t which);
const uint32_t *nalgo_chart_scene_colors(ChartHost *, uint32_t which);
const uint16_t *nalgo_chart_scene_indices(ChartHost *, uint32_t which);
uint32_t nalgo_chart_scene_batch_count(ChartHost *, uint32_t which);
const uint32_t *nalgo_chart_scene_batches(ChartHost *, uint32_t which);
uint32_t nalgo_chart_scene_split(ChartHost *, uint32_t which);
const uint8_t *nalgo_chart_atlas_rgba(ChartHost *);
uint32_t nalgo_chart_atlas_rows(ChartHost *);
}
