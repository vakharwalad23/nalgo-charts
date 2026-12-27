// The build without plugins: it draws a chart, holds no plugin's exports and stays small
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import zlib from 'node:zlib';
import { loadChart } from './nalgo_chart.mjs';
import { BARS, H, MINUTE, W, walk } from './session.mjs';

const read = (name) => fs.readFileSync(path.join(process.env.NALGO_CHART_DIR, name));
const bytes = read('nalgo_chart_core.wasm');
// The most a page downloads, in bytes: one that only wants candles, and one with every plugin
const MOST_CORE = 135_000;
const MOST_FULL = 255_000;

test('no module names the folders of the machine that built it', () => {
  for (const name of ['nalgo_chart_core.wasm', 'nalgo_chart.wasm', 'nalgo_indicators.wasm']) {
    assert.doesNotMatch(read(name).toString('latin1'), /\/Users\/|\/home\/|\.cargo|\.rustup/, name);
  }
});

test('the core draws a chart without any plugin', async () => {
  const { exports: e } = await loadChart(bytes);
  const absent = [
    'set_drawings', 'set_lines', 'set_alert', 'set_indicator', 'set_patterns', 'set_compare',
    'start_replay', 'set_bands', 'set_volume_profile', 'brick_size', 'set_shapes',
  ];
  assert.deepEqual(absent.filter((name) => `nalgo_chart_${name}` in e), []);
  assert.equal(e.nalgo_chart_plugins(), 0);
  const full = await loadChart(read('nalgo_chart.wasm'));
  assert.equal(full.exports.nalgo_chart_plugins(), 0b111_1111_1111);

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

test('the modules stay within their sizes', () => {
  const size = (data) => zlib.gzipSync(data, { level: 9 }).length;
  assert.ok(size(bytes) <= MOST_CORE, `${size(bytes)} bytes gzip for the core`);
  const full = size(read('nalgo_chart.wasm'));
  assert.ok(full <= MOST_FULL, `${full} bytes gzip with every plugin`);
});
