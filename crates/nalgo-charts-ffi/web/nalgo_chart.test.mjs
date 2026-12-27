// Runs the loader over the built modules; NALGO_CHART_DIR is the folder `make wasm` fills
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { chartLocale } from './locale.mjs';
import { loadChart } from './nalgo_chart.mjs';
import { zoneOffsets } from './zone.mjs';

const dir = process.env.NALGO_CHART_DIR;
assert.ok(dir, 'NALGO_CHART_DIR names the folder of the built modules');
const read = (name) => fs.readFileSync(path.join(dir, name));
const chart = read('nalgo_chart.wasm');
const indicators = read('nalgo_indicators.wasm');

const AVERAGE = 'indicator "Average"\noverlay\nlet a = sma(chart.close, 3)\nplot a "A" color purple\n';
const BARS = 50;
const START = 1.7e12;

/** One chart with a run of rising bars. */
const page = async () => {
  const module = await loadChart(chart);
  const e = module.exports;
  const h = e.nalgo_chart_new();
  const text = (s) => {
    const bytes = Buffer.from(s);
    const at = e.nalgo_chart_text_input(h, bytes.length);
    new Uint8Array(e.memory.buffer, at, bytes.length).set(bytes);
    return bytes.length;
  };
  e.nalgo_chart_resize(h, 800, 600);
  e.nalgo_chart_configure(h, 60000, text('1m'));
  const at = e.nalgo_chart_numbers(h, BARS * 6);
  const bars = new Float64Array(e.memory.buffer, at, BARS * 6);
  for (let i = 0; i < BARS; i++) bars.set([START + i * 60000, 100 + i, 102 + i, 99 + i, 101 + i, 10], i * 6);
  e.nalgo_chart_load(h, BARS, 0);
  const add = (id, source) => {
    if (e.nalgo_chart_set_indicator(h, text(`${id}\t\t${source}`)) === 1) return null;
    const from = e.nalgo_chart_out_text(h);
    return JSON.parse(Buffer.from(e.memory.buffer, from, e.nalgo_chart_out_len(h)).toString());
  };
  const labels = () => {
    e.nalgo_chart_render(h);
    return Buffer.from(e.memory.buffer, e.nalgo_chart_text(h), e.nalgo_chart_text_len(h)).toString();
  };
  const zone = (name) => {
    const pairs = zoneOffsets(name, START);
    const at = e.nalgo_chart_numbers(h, pairs.length);
    new Float64Array(e.memory.buffer, at, pairs.length).set(pairs);
    return e.nalgo_chart_set_zones(h, pairs.length / 2, 0);
  };
  const locale = (name, words) => e.nalgo_chart_locale(h, text(JSON.stringify(chartLocale(name, words))));
  return { module, e, h, add, labels, zone, locale };
};

test('a chart draws without the indicator module and says when one is needed', async () => {
  const { module, add, labels } = await page();
  assert.equal(module.indicatorsReady, false);
  assert.match(labels(), /151\.00/);
  assert.equal(add('a', AVERAGE).error, 'unavailable');
});

test('a failed load is tried again and then indicators follow each tick', async () => {
  const { module, e, h, add, labels } = await page();
  await assert.rejects(module.loadIndicators(new URL('./absent.wasm', import.meta.url)));
  assert.equal(module.indicatorsReady, false);

  await Promise.all([module.loadIndicators(indicators), module.loadIndicators(indicators)]);
  assert.equal(module.indicatorsReady, true);
  assert.equal(add('a', AVERAGE), null);
  assert.match(labels(), /A 149\.00/);

  e.nalgo_chart_tick(h, START + BARS * 60000, 160, 1);
  assert.match(labels(), /A 153\.00/);
});

test('labels and indicators follow the time zone', async () => {
  const { module, add, labels, zone } = await page();
  await module.loadIndicators(indicators);
  assert.equal(add('d', 'indicator "Day"\noverlay\nplot session_open(chart) "Day open" color blue\n'), null);
  assert.match(labels(), /22:\d\d/);
  // The bars start inside a day, whose open is not known
  assert.match(labels(), /Day open -/);
  // Midnight in Paris falls on the 48th bar, at 23:00 UTC
  assert.equal(zone('Europe/Paris'), 1);
  const paris = labels();
  assert.match(paris, /23:\d\d/);
  assert.doesNotMatch(paris, /22:\d\d/);
  assert.match(paris, /Day open 147\.00/);
});

test('numbers and words follow the language', async () => {
  const { e, h, labels, locale } = await page();
  assert.equal(locale('de-DE', { open: 'Er' }), 1);
  e.nalgo_chart_tick(h, START + BARS * 60000, 1234.5, 1);
  const german = labels();
  assert.match(german, /1\.234,50/);
  assert.match(german, /Er/);
  assert.equal(locale('en-US'), 1);
  assert.match(labels(), /1,234\.50/);
});

test('a source that does not compile keeps its diagnostics across the modules', async () => {
  const { module, add } = await page();
  await module.loadIndicators(indicators);
  const refused = add('b', 'plot nonsense(');
  assert.equal(refused.error, 'invalid');
  assert.ok(refused.diagnostics.length > 0);
});

test('a module of another version is refused', async () => {
  const { module } = await page();
  const empty = Uint8Array.of(0, 0x61, 0x73, 0x6d, 1, 0, 0, 0);
  await assert.rejects(module.loadIndicators(empty), /version mismatch/);
  assert.equal(module.indicatorsReady, false);
});

test('the chart module carries no standard float formatter', () => {
  // `f64::clamp` with bounds known only at run time prints them when they are wrong
  assert.ok(!chart.includes('or either was NaN'), 'use number::within for bounds found at run time');
});

test('the language module holds no strategy code', () => {
  const held = read('nalgo_indicators.wasm').toString('latin1');
  assert.ok(held.includes('unknown_statement'), 'the search finds the texts of the module');
  // Codes and words of strategies that are not on the list of reserved words
  const words = ['square_off', 'max_loss_day', 'lock_profit', 'expiry_day', 'carryforward', 'intraday_orders'];
  const codes = ['risk_size_needs_stop', 'not_an_underlying', 'universe_outside_loop', 'not_in_strategy', 'no_square_off'];
  const functions = ['consecutive_losses', 'days_to_expiry', 'entry_price', 'day_change_pct', 'round_to_tick'];
  const found = [...words, ...codes, ...functions].filter((word) => held.includes(word));
  assert.deepEqual(found, []);
});
