/* Draws one chart through a built library: the check that it loads and runs on its own system. */
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

typedef struct Chart Chart;
uint32_t nalgo_chart_abi(void);
Chart *nalgo_chart_new(void);
void nalgo_chart_free(Chart *);
uint8_t *nalgo_chart_text_input(Chart *, uint32_t);
double *nalgo_chart_numbers(Chart *, uint32_t);
uint32_t nalgo_chart_configure(Chart *, double, uint32_t);
void nalgo_chart_resize(Chart *, double, double);
void nalgo_chart_load(Chart *, uint32_t, uint32_t);
uint32_t nalgo_chart_set_zone_names(Chart *, uint32_t);
uint32_t nalgo_chart_render_scenes(Chart *, double);
uint32_t nalgo_chart_scene_vertex_count(Chart *, uint32_t);

enum { BARS = 500, FIELDS = 6 };

static uint32_t text(Chart *chart, const char *value) {
  uint32_t length = (uint32_t)strlen(value);
  memcpy(nalgo_chart_text_input(chart, length), value, length);
  return length;
}

int main(void) {
  Chart *chart = nalgo_chart_new();
  uint32_t configured = nalgo_chart_configure(chart, 60000, text(chart, "1m"));
  uint32_t zoned = nalgo_chart_set_zone_names(chart, text(chart, "Asia/Tokyo\tAmerica/New_York"));
  nalgo_chart_resize(chart, 1200, 700);
  double *bar = nalgo_chart_numbers(chart, BARS * FIELDS);
  for (int i = 0; i < BARS; i++, bar += FIELDS) {
    double open = 100 + 5 * sin(i / 20.0), close = 100 + 5 * sin((i + 1) / 20.0);
    double values[FIELDS] = {1767225600000.0 + i * 60000.0, open, fmax(open, close) + 0.3,
                             fmin(open, close) - 0.3, close, 1000};
    memcpy(bar, values, sizeof values);
  }
  nalgo_chart_load(chart, BARS, 1);
  uint32_t ready = nalgo_chart_render_scenes(chart, 2);
  uint32_t corners = nalgo_chart_scene_vertex_count(chart, 0);
  nalgo_chart_free(chart);
  printf("abi %u, zones %u, scenes %u, %u corners\n", nalgo_chart_abi(), zoned, ready, corners);
  return configured && zoned && (ready & 1) && corners > 4 * BARS / 5 ? 0 : 1;
}
