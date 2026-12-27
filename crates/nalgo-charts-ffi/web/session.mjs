// A chart for the tests that play a session: made bars, pointers and keys, and what it draws and
// answers as short text.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { loadChart } from './nalgo_chart.mjs';

const dir = process.env.NALGO_CHART_DIR;
assert.ok(dir, 'NALGO_CHART_DIR names the folder of the built modules');
const read = (name) => fs.readFileSync(path.join(dir, name));

export const MINUTE = 60_000;
export const START = 1_792_122_300_000;
export const BARS = 400;
export const [W, H] = [900, 600];
export const [DOWN, MOVE, UP, CANCEL, LEAVE] = [0, 1, 2, 3, 4];
export const [MOUSE, TOUCH] = [0, 1];
export const [SHIFT, CTRL, ALT] = [8, 2, 1];

export const RIBBON = `indicator "Ribbon"
overlay
let a = ema(chart.close, 9)
let b = ema(chart.close, 21)
plot a "Fast" color green
plot b "Slow" color red
fill a b color blue
`;
export const RSI = `indicator "RSI"
pane
let r = rsi(chart.close, 14)
plot r "RSI" color purple
hline 70 "Upper" color red
hline 30 "Lower" color green
`;

/** Bars that wander, the same on every run. */
export const walk = (count, seed, from, step = MINUTE) => {
  let state = seed;
  const random = () => (state = (state * 48271) % 2147483647) / 2147483647;
  let close = from;
  return Array.from({ length: count }, (_, i) => {
    const open = close;
    close = Math.round((open + (random() - 0.48) * 4) * 20) / 20;
    const high = Math.max(open, close) + Math.round(random() * 20) / 20;
    const low = Math.min(open, close) - Math.round(random() * 20) / 20;
    return [START + i * step, open, high, low, close, Math.round(random() * 900) + 100];
  });
};

/** FNV-1a over 32-bit words, or over bytes for text. */
const hash = (...lists) => {
  let h = 0x811c9dc5;
  for (const list of lists) {
    h = Math.imul(h ^ list.length, 0x01000193);
    for (const word of list) h = Math.imul(h ^ word, 0x01000193);
  }
  return (h >>> 0).toString(16).padStart(8, '0');
};

/** A chart over the bars, driven the way a host drives one; each shot adds a line to `lines`. */
export const session = async (name, lines, bars) => {
  const module = await loadChart(read('nalgo_chart.wasm'));
  await module.loadIndicators(read('nalgo_indicators.wasm'));
  const raw = module.exports;
  const h = raw.nalgo_chart_new();
  const c = new Proxy({}, { get: (_, key) => (...args) => raw[`nalgo_chart_${key}`](h, ...args) });
  const words = (at, count) => new Uint32Array(raw.memory.buffer, at, count);
  const halves = (at, count) => new Uint16Array(raw.memory.buffer, at, count);
  const bytes = (at, count) => new Uint8Array(raw.memory.buffer, at, count);
  const text = (value) => {
    const all = Buffer.from(typeof value === 'string' ? value : JSON.stringify(value));
    bytes(c.text_input(all.length), all.length).set(all);
    return all.length;
  };
  const numbers = (list) => {
    new Float64Array(raw.memory.buffer, c.numbers(list.length), list.length).set(list);
    return list.length;
  };
  const load = (list, forming) => c.load(numbers(list.flat()) / 6, forming);
  let clock = 0;
  const pointer = (kind, x, y, id = 1, device = MOUSE) => c.pointer(kind, id, device, x, y, (clock += 16));
  const drag = (from, to, device = MOUSE) => {
    const flags = [pointer(DOWN, ...from, 1, device)];
    for (let i = 1; i <= 4; i++) {
      flags.push(pointer(MOVE, from[0] + ((to[0] - from[0]) * i) / 4, from[1] + ((to[1] - from[1]) * i) / 4, 1, device));
    }
    return [...flags, pointer(UP, ...to, 1, device)];
  };
  const click = (x, y, device) => [pointer(DOWN, x, y, 1, device), pointer(UP, x, y, 1, device)];
  const key = (code, mods = 0) => c.key(text(code), mods, 0);
  const events = () => {
    const all = [];
    for (let kind = c.next_event(); kind !== 0; kind = c.next_event()) {
      all.push(`${kind}${Buffer.from(bytes(c.event_text(), c.event_text_len()))}`);
    }
    return all.join(' ');
  };
  const layer = (n) => [
    words(c.layer_words(n), c.layer_word_count(n)),
    bytes(c.layer_text(n), c.layer_text_len(n)),
    [c.layer_split(n)],
  ];
  const scene = (n) => {
    const vertices = c.scene_vertex_count(n);
    return [
      words(c.scene_positions(n), vertices * 2),
      words(c.scene_uvs(n), vertices * 2),
      words(c.scene_colors(n), vertices),
      halves(c.scene_indices(n), c.scene_index_count(n)),
      words(c.scene_batches(n), c.scene_batch_count(n) * 8),
      [c.scene_split(n)],
    ];
  };
  const shot = (what, ...answers) => {
    const fresh = c.render_layers();
    const calls = [hash(...layer(0)), hash(...layer(1))];
    const full = c.render();
    const whole = hash(words(c.words(), full), bytes(c.text(), c.text_len()));
    const flags = c.render_scenes(2);
    const said = answers.flat().join(',');
    const state = `fresh=${fresh} scenes=${flags} cursor=${c.cursor()} holding=${c.holding()}`;
    lines.push(
      `${name}: ${what} | ${calls.join(' ')} ${whole} ${hash(...scene(0))} ${hash(...scene(1))} | ${state} | ${said} | ${events()}`,
    );
  };
  /** Runs frames until nothing moves, with a shot of the first few. */
  const settle = (what, shots = 2) => {
    let state = 0;
    for (let i = 0; i < 200; i++) {
      state = c.advance((clock += 16));
      if (i < shots) shot(`${what}, frame ${i + 1}`, state);
      if ((state & 2) === 0) break;
    }
    shot(`${what}, at rest`, state);
  };
  c.resize(W, H);
  c.configure(MINUTE, text('1m'));
  c.set_terms(text('0.05\t160\t20'));
  load(bars, 1);
  /** The drawings as the host saves them. */
  const saved = () => {
    const count = c.drawings();
    return Buffer.from(bytes(c.out_text(), count)).toString();
  };
  /** The row a price is on; the time axis takes 22 pixels. */
  const row = (value, foot = H - 22) => {
    const [top, low] = [c.screen_price(1), c.screen_price(0)];
    return ((top - value) / (top - low)) * foot;
  };
  /** The middle of a bar, read back from the time a drawing takes when placed there. */
  const column = (time) => {
    const step = (at) => {
      c.set_drawings(text([]));
      c.set_tool(text('verticalStraightLine'));
      click(at, 100);
      events();
      return JSON.parse(saved())[0].points[0].timestamp;
    };
    const [a, b] = [step(100), step(600)];
    c.set_drawings(text([]));
    return 100 + ((time - a) / (b - a)) * 500;
  };
  /** Where the pointer first finds a drawing, on squares growing around its first point. */
  const find = (x, y) => {
    for (let far = 0; far < 200; far += 4) {
      for (let dx = -far; dx <= far; dx += 4) {
        const side = Math.abs(dx) === far ? 4 : far * 2;
        for (let dy = -far; dy <= far; dy += side || 1) {
          pointer(MOVE, x + dx, y + dy);
          if (c.cursor() === 2) return [x + dx, y + dy];
        }
      }
    }
    assert.fail(`no drawing around ${x}, ${y}: ${saved()}`);
  };
  /** The whole picture as one value, to compare two moments or two charts. */
  const picture = () => {
    const full = c.render();
    return hash(words(c.words(), full), bytes(c.text(), c.text_len()));
  };
  /** Every number of the live layer, in the order it is painted. */
  const live = () => {
    c.render_layers();
    return [...layer(1)[0]];
  };
  /** The times at the edges, the prices at top and bottom, and the pane itself. */
  const view = () => [...new Float64Array(raw.memory.buffer, c.view(), 8)];
  /** What the host would save, as text. */
  const state = () => {
    const count = c.save_state();
    return Buffer.from(bytes(c.out_text(), count)).toString();
  };
  return { picture, live, events, view, state, row, column, saved, find, c, text, numbers, load, pointer, drag, click, key, shot, settle };
};
