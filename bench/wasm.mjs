// Size and frame times of the WebAssembly modules, driven through their exports as a web host does
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { loadChart } from '../crates/nalgo-charts-ffi/web/nalgo_chart.mjs';

const args = process.argv.slice(2);
const file = args.find((a) => !a.startsWith('--'));
if (!file) {
  console.error(
    'usage: wasm.mjs <chart.wasm> [--indicators=<indicators.wasm>] [--no-indicators] [--ops]',
  );
  process.exit(2);
}
const withIndicators = !args.includes('--no-indicators');
const bytes = fs.readFileSync(file);
const templates = new URL('../crates/nalgo-charts-indicators/indicators/', import.meta.url).pathname;

const BARS = 2000;
const PERIOD_MS = 60000;
const WIDTH = 1600;
const HEIGHT = 900;
const WARMUP = 50;

const plugin = args.find((a) => a.startsWith('--indicators='))?.slice('--indicators='.length);

const sizes = (data) => ({
  raw: data.length,
  gzip9: zlib.gzipSync(data, { level: 9 }).length,
  brotli11: zlib.brotliCompressSync(data, {
    params: { [zlib.constants.BROTLI_PARAM_QUALITY]: 11 },
  }).length,
});

const module = await loadChart(bytes);
const e = module.exports;
// Scene exports are absent from a module built without the GPU scene builder
const scenes = typeof e.nalgo_chart_render_scenes === 'function' && !args.includes('--ops');
const h = e.nalgo_chart_new();
const text = (s) => {
  const b = Buffer.from(s);
  const p = e.nalgo_chart_text_input(h, b.length);
  new Uint8Array(e.memory.buffer, p, b.length).set(b);
  return b.length;
};

// Seeded so every run draws the same bars
let seed = 7;
const rnd = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
let price = 1000;
const start = 1.7e12;
e.nalgo_chart_resize(h, WIDTH, HEIGHT);
e.nalgo_chart_configure(h, PERIOD_MS, text('1m'));
// The call can grow memory, so the view is made after it
const numbers = e.nalgo_chart_numbers(h, BARS * 6);
const input = new Float64Array(e.memory.buffer, numbers, BARS * 6);
for (let i = 0; i < BARS; i++) {
  const open = price;
  price += (rnd() - 0.5) * 4;
  const high = Math.max(open, price) + rnd() * 2;
  const low = Math.min(open, price) - rnd() * 2;
  input.set([start + i * PERIOD_MS, open, high, low, price, 1000 + rnd() * 500], i * 6);
}
e.nalgo_chart_load(h, BARS, 0);

const time = (runs, fn) => {
  for (let i = 0; i < WARMUP; i++) fn(i);
  const v = [];
  for (let i = 0; i < runs; i++) {
    const t = process.hrtime.bigint();
    fn(i);
    v.push(Number(process.hrtime.bigint() - t) / 1e3);
  }
  v.sort((a, b) => a - b);
  return { p50_us: +v[runs >> 1].toFixed(1), p95_us: +v[Math.floor(runs * 0.95)].toFixed(1) };
};

const out = { file: path.basename(file), ...sizes(bytes) };
if (plugin) {
  const data = fs.readFileSync(plugin);
  out.indicators = sizes(data);
  if (withIndicators) await module.loadIndicators(data);
}
if (withIndicators) {
  const t = process.hrtime.bigint();
  for (const [id, name] of [['ribbon', 'ema-ribbon.nsl'], ['rsi', 'rsi-levels.nsl']]) {
    const source = fs.readFileSync(path.join(templates, name), 'utf8');
    if (!e.nalgo_chart_set_indicator(h, text(`${id}\t\t${source}`))) {
      throw new Error(`indicator ${id} did not compile`);
    }
  }
  out.indicators_ms = +(Number(process.hrtime.bigint() - t) / 1e6).toFixed(2);
}
const frame = () => (scenes ? e.nalgo_chart_render_scenes(h, 2) : e.nalgo_chart_render_layers(h));
out.renderer = scenes ? 'scenes' : 'ops';
// The engine swaps in optimized code while the first frames run, so those are not counted
for (let i = 0; i < 4000; i++) {
  e.nalgo_chart_reset_view(h);
  e.nalgo_chart_render(h);
  if (scenes) e.nalgo_chart_render_scenes(h, 2);
}
out.full_ops = time(400, () => {
  e.nalgo_chart_reset_view(h);
  e.nalgo_chart_render(h);
});
if (scenes) {
  out.full_scene = time(400, () => {
    e.nalgo_chart_reset_view(h);
    e.nalgo_chart_render_scenes(h, 2);
  });
}
out.hover = time(2000, (i) => {
  e.nalgo_chart_pointer(h, 1, 1, 0, 200 + (i % 900), 300);
  frame();
});
let at = start + BARS * PERIOD_MS;
out.tick = time(2000, () => {
  at += 250;
  e.nalgo_chart_tick(h, at, price + (rnd() - 0.5), 1);
  frame();
});
console.log(JSON.stringify(out));
