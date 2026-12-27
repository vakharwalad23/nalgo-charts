// The build without plugins: it draws a chart, holds no plugin's exports and stays small
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import zlib from 'node:zlib';
import { loadChart } from './nalgo_chart.mjs';
import { BARS, H, MINUTE, W, walk } from './session.mjs';

const bytes = fs.readFileSync(path.join(process.env.NALGO_CHART_DIR, 'nalgo_chart_core.wasm'));
// The most a page that only wants candles downloads, in bytes
const MOST = 135_000;

test('the core draws a chart without any plugin', async () => {
  const { exports: e } = await loadChart(bytes);
  const absent = [
    'set_drawings', 'set_lines', 'set_alert', 'set_indicator', 'set_patterns', 'set_compare',
    'start_replay', 'set_bands', 'set_volume_profile', 'brick_size', 'set_shapes',
  ];
  assert.deepEqual(absent.filter((name) => `nalgo_chart_${name}` in e), []);

  const h = e.nalgo_chart_new();
  e.nalgo_chart_resize(h, W, H);
  const list = walk(BARS, 7, 100).flat();
  new Float64Array(e.memory.buffer, e.nalgo_chart_numbers(h, list.length), list.length).set(list);
  e.nalgo_chart_load(h, BARS, 1);
  assert.ok(e.nalgo_chart_render(h) > 1000);
  e.nalgo_chart_render_scenes(h, 2);
  assert.ok(e.nalgo_chart_scene_index_count(h, 0) > 1000);
  e.nalgo_chart_tick(h, list.at(-6) + MINUTE, 101, 5);
  assert.equal(e.nalgo_chart_undo(h), 0);
  assert.ok(e.nalgo_chart_save_state(h) > 0);
});

test('the core stays within its size', () => {
  const size = zlib.gzipSync(bytes, { level: 9 }).length;
  assert.ok(size <= MOST, `${size} bytes gzip`);
});
