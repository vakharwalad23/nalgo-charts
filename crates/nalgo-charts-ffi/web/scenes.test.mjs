// Plays a session through every feature of the chart and compares what it draws and answers with
// the record in scenes.txt, one line per step. WebAssembly computes alike on every machine, so the
// record holds everywhere. RECORD_SCENES=1 writes it again, for a change that means to draw
// something else.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { test } from 'node:test';
import {
  ALT, BARS, CTRL, DOWN, H, LEAVE, MINUTE, MOVE, RIBBON, RSI, SHIFT, START, TOUCH, UP, W, session, walk,
} from './session.mjs';

const RECORD = new URL('./scenes.txt', import.meta.url);

const TWO = ['segment', 'rayLine', 'straightLine', 'horizontalRayLine', 'fibonacciLine', 'rect', 'measure', 'arrow', 'ellipse', 'priceRange', 'dateRange', 'callout', 'gannFan', 'gannBox', 'path', 'brush'];
const ONE = ['horizontalStraightLine', 'verticalStraightLine', 'text', 'arrowUp', 'arrowDown', 'anchoredVwap'];
const THREE = ['parallelStraightLine', 'priceChannelLine', 'longPosition', 'shortPosition', 'fibonacciExtension', 'andrewsPitchfork', 'triangle'];
const MANY = { elliottCorrection: 4, elliottDoubleCombo: 4, elliottImpulse: 6, elliottTriangle: 6, elliottTripleCombo: 6 };

const line = (id, kind, price, tone, extra = {}) => ({
  id, kind, price: String(price), label: id, tone, draggable: true, status: 'confirmed', buttons: ['cancel'], group: 'g', ...extra,
});

const play = async () => {
  const lines = [];
  const bars = walk(BARS, 7, 100);
  const last = bars.at(-1);
  const near = last[4];
  const lineSet = [
    line('Entry', 'bracket-entry', near.toFixed(2), 'buy'),
    line('Stop', 'bracket-stop', (near - 6).toFixed(2), 'stop', { status: 'sending' }),
    line('Target', 'bracket-target', (near + 6).toFixed(2), 'target'),
    line('Held', 'position', (near - 3).toFixed(2), 'position', { draggable: false, lock_reason: 'filled', buttons: ['exit', 'reverse'], group: undefined }),
  ];

  // The series itself: types, scales, looks, sessions and bands
  {
    const s = await session('series', lines, bars);
    s.shot('loaded');
    for (const kind of [1, 2, 3, 4, 5, 6, 7, 8, 0]) {
      s.c.set_chart_type(kind);
      s.shot(`type ${kind}`, s.c.brick_size());
      s.shot('tick', s.c.tick(last[0] + 1000 + kind, near + kind / 4, 5));
    }
    for (const mode of [1, 2, 3, 0]) {
      s.c.set_scale_mode(mode);
      s.shot(`scale ${mode}`);
    }
    s.c.set_sessions(s.numbers([START, START + 200 * MINUTE, START + 260 * MINUTE, START + 500 * MINUTE]) / 2);
    s.c.set_bands(s.text(`${START + 30 * MINUTE}\t${START + 90 * MINUTE}\tEarly\n${START + 300 * MINUTE}\t${START + 390 * MINUTE}\tLate`));
    s.shot('sessions and bands');
    s.c.set_bands_visible(0);
    s.shot('bands hidden');
    s.c.set_bands_visible(1);
    s.c.set_volume_profile(24);
    s.shot('volume profile');
    s.c.set_volume(0);
    s.shot('no volume');
    const look = { borders: true, watermark: 'SAMPLE', colors: { up_border: '#ffffff' }, grid: { sessions: true, style: 'dotted' }, axis: { left: true, inverted: true }, labels: { high_low: true, previous_close: true, bid_ask: true, bid_ask_lines: true, indicator_values: true, indicator_names: true }, legend: { change: true } };
    s.shot('look', s.c.look(s.text(look)));
    s.shot('quote', s.c.quote(near - 0.05, near + 0.05, near - 5));
    s.shot('countdown', s.c.set_now(last[0] + 20_000));
    s.shot('unit', s.c.look(s.text({ unit: { kind: 'price', prefix: 'EUR ', decimals: 2 }, axis: { locked_ratio: true } })));
    s.shot('locked zoom', s.c.wheel(0, -120, 500, 200, 5000));
  }

  // Moving the view, with and without smoothing
  {
    const s = await session('view', lines, bars);
    s.shot('hover', s.pointer(MOVE, 400, 200));
    s.shot('axis hover', s.pointer(MOVE, W - 10, 200));
    s.shot('leave', s.pointer(LEAVE, 0, 0));
    s.shot('pan', s.drag([500, 200], [650, 210]));
    s.shot('free scale', s.drag([500, 200], [510, 300]));
    s.shot('axis stretch', s.drag([W - 10, 200], [W - 10, 260]));
    s.shot('fit', s.c.reset_view());
    s.shot('pinch', s.pointer(DOWN, 300, 200, 1, TOUCH), s.pointer(DOWN, 500, 200, 2, TOUCH), s.pointer(MOVE, 600, 220, 2, TOUCH));
    s.shot('one finger left', s.pointer(UP, 600, 220, 2, TOUCH), s.pointer(MOVE, 340, 210, 1, TOUCH), s.pointer(UP, 340, 210, 1, TOUCH));
    s.shot('keys', s.key('ArrowLeft'), s.key('Equal'), s.key('Minus'), s.key('KeyR', ALT));
    s.c.set_smoothing(40);
    s.settle('smoothing on');
    s.shot('tick', s.c.tick(last[0] + 2000, near + 3, 40));
    s.settle('after a tick');
    s.shot('open', s.c.tick(last[0] + MINUTE + 500, near + 4, 10));
    s.settle('after an open');
    s.shot('flick', s.drag([300, 200], [520, 200], TOUCH));
    s.settle('flick', 3);
    s.shot('zoom', s.c.wheel(0, -240, 400, 200, 90_000));
    s.settle('zoom');
    s.c.reset_view();
    s.settle('home');
    const older = walk(120, 11, 80).map(([t, ...rest]) => [t - 120 * MINUTE, ...rest]);
    s.shot('prepend', s.c.prepend(s.numbers(older.flat()) / 6));
    s.settle('older bars');
    s.shot('catch up', s.c.catch_up(s.numbers(bars.slice(-40).map((b) => [...b]).flat()) / 6, 1));
  }

  // Indicators, compare series and the panes between them
  {
    const s = await session('studies', lines, bars);
    s.shot('ribbon', s.c.set_indicator(s.text(`ribbon\t\t${RIBBON}`)));
    s.shot('rsi', s.c.set_indicator(s.text(`rsi\t\t${RSI}`)));
    s.shot('labels', s.c.look(s.text({ labels: { indicator_values: true, indicator_names: true } })));
    s.shot('hover the pane', s.pointer(MOVE, 420, 520));
    s.shot('divider', s.drag([400, 432], [400, 380]), s.c.pane_share(s.text('rsi')));
    s.shot('colors', s.c.set_indicator_colors(s.text('ribbon\t#ff0000,#00ff00')));
    s.shot('hidden', s.c.set_indicator_visible(s.text('ribbon'), 0));
    s.shot('shown', s.c.set_indicator_visible(s.text('ribbon'), 1));
    const other = walk(BARS, 19, 40);
    s.shot('compare', s.c.set_compare(s.text('b\tOther'), s.numbers(other.flat()) / 6, 0xff8800ff));
    s.shot('compare tick', s.c.compare_tick(s.text('b'), last[0] + 5000, 47));
    s.shot('drawing under the legend', s.c.set_drawings(s.text([{ id: 'h', tool: 'horizontalStraightLine', points: [{ timestamp: last[0], value: near + 12 }], text: 'Level' }])));
    s.c.set_smoothing(40);
    s.settle('smoothing on');
    s.shot('tick', s.c.tick(last[0] + 3000, near - 4, 12));
    s.settle('after a tick');
    const older = walk(500, 13, 90).map(([t, ...rest]) => [t - 500 * MINUTE, ...rest]);
    s.shot('prepend', s.c.prepend(s.numbers(older.flat()) / 6));
    s.settle('older bars', 3);
    s.shot('sessions', s.c.set_sessions(s.numbers([START, START + 500 * MINUTE]) / 2));
    s.settle('sessions');
    s.shot('gone', s.c.remove_compare(s.text('b')), s.c.remove_indicator(s.text('rsi')));
  }

  // Drawings: each tool saved, then placing, moving and changing them
  {
    const s = await session('drawings', lines, bars);
    const at = (i, up) => ({ timestamp: bars[BARS - 100 + i][0], value: near + up });
    const spread = (count) => Array.from({ length: count }, (_, k) => at(10 + k * 12, k % 2 === 0 ? -3 : 5));
    const all = [...TWO.map((t) => [t, 2]), ...ONE.map((t) => [t, 1]), ...THREE.map((t) => [t, 3]), ...Object.entries(MANY)];
    const x = s.column(at(10, 0).timestamp);
    for (const [tool, count] of all) {
      const saved = { id: tool, tool, points: spread(count), text: 'Note' };
      const kept = s.c.set_drawings(s.text([saved]));
      s.c.reset_view();
      s.shot(`saved ${tool}`, kept);
      // An anchored VWAP is drawn at the price of its bar, wherever its point was put
      const y = s.row(tool === 'anchoredVwap' ? bars[BARS - 90][4] : near - 3);
      const [bodyX, bodyY] = s.find(x, y);
      s.shot(`picked ${tool}`, s.click(bodyX, bodyY));
      s.shot(`moved ${tool}`, s.drag([bodyX, bodyY], [bodyX + 25, bodyY - 30]));
      s.shot(`last of ${tool}`, s.saved(), s.key('KeyZ', CTRL), s.drag([x, y], [x - 20, y + 25]), s.saved());
    }
    s.c.set_drawings(s.text([]));
    s.c.reset_view();
    for (const tool of ['segment', 'longPosition', 'triangle', 'text', 'anchoredVwap']) {
      s.shot(`tool ${tool}`, s.c.set_tool(s.text(tool)), s.click(300, 200), s.pointer(MOVE, 380, 260));
      s.shot(`second point ${tool}`, s.click(400, 280), s.pointer(MOVE, 450, 180));
      s.shot(`third point ${tool}`, s.click(450, 180));
      s.shot(`let go ${tool}`, s.key('Escape'), s.key('Escape'));
    }
    s.shot('path', s.c.set_tool(s.text('path')), s.click(300, 300), s.click(350, 250), s.click(420, 320), s.key('Backspace'), s.key('Enter'));
    s.shot('brush', s.c.set_tool(s.text('brush')), s.pointer(DOWN, 500, 300), s.pointer(MOVE, 520, 280), s.pointer(MOVE, 540, 310), s.pointer(MOVE, 580, 260));
    s.shot('brush let go', s.pointer(UP, 580, 260));
    s.c.set_drawings(s.text([{ id: 'v', tool: 'anchoredVwap', points: [at(20, 0)] }, { id: 'a', tool: 'segment', points: [at(20, 2), at(70, 2)] }, { id: 'l', tool: 'segment', points: [at(20, 4), at(70, 4)], locked: true }]));
    s.c.reset_view();
    const row = (up) => s.row(near + up);
    s.shot('three', s.pointer(MOVE, 500, row(2)));
    s.shot('grab', s.pointer(DOWN, 500, row(2)), s.pointer(MOVE, 530, row(1)), s.pointer(MOVE, 541, row(-1)));
    s.shot('drop', s.pointer(UP, 541, row(-1)));
    s.shot('undo', s.key('KeyZ', CTRL));
    s.shot('redo', s.key('KeyZ', CTRL | SHIFT));
    s.shot('copy and paste', s.key('KeyC', CTRL), s.key('KeyV', CTRL));
    s.shot('delete', s.key('Delete'));
    s.shot('locked', s.click(500, row(4)));
    s.shot('edit', s.c.edit_drawings(s.text({ id: 'a', style: { color: '#ff00ff', width: 3, dash: 'dashed' }, text: 'Up', do: 'front' })));
    s.shot('duplicate', s.c.edit_drawings(s.text({ id: 'a', do: 'duplicate' })));
    s.shot('hide', s.c.edit_drawings(s.text({ hidden: true })));
    s.shot('show', s.c.edit_drawings(s.text({ hidden: false, locked: true })));
    s.shot('kept', s.saved());
    s.shot('tick', s.c.tick(last[0] + 1000, near + 2, 90));
    s.c.edit_drawings(s.text({ locked: false }));
    s.c.set_smoothing(40);
    s.c.set_magnet(2);
    s.shot('magnet', s.pointer(MOVE, 430, 200));
    s.c.set_magnet(0);
    s.settle('smoothing on');
    s.c.reset_view();
    s.settle('home');
    s.shot('moved between bars', s.pointer(DOWN, 500, row(4)), s.pointer(MOVE, 517, row(3)), s.pointer(MOVE, 533, row(2.5)), s.pointer(UP, 533, row(2.5)));
    s.settle('drift', 3);
  }

  // Orders, alerts and trades on the chart
  {
    const s = await session('trading', lines, bars);
    const price = (up) => s.row(near + up);
    s.shot('lines', s.c.set_lines(s.text(lineSet)));
    s.c.set_follow_exits(1);
    s.shot('hover a line', s.pointer(MOVE, 300, price(0)));
    s.shot('hold the entry', s.pointer(DOWN, 300, price(0)), s.pointer(MOVE, 305, price(1)), s.pointer(MOVE, 306, price(2)));
    s.shot('second finger', s.pointer(DOWN, 500, 300, 2));
    s.shot('fingers up', s.pointer(UP, 500, 300, 2), s.pointer(UP, 306, 200));
    s.shot('drop the entry', s.drag([300, price(0)], [302, price(1.5)]));
    s.shot('a flat drag pans', s.drag([300, price(-4.75)], [420, price(-4.75)]));
    s.shot('locked line', s.click(300, price(-3)));
    s.shot('past the limit', s.drag([300, price(7.25)], [302, price(80)]));
    for (let x = W - 90; x > W - 260; x -= 14) s.click(x, price(-3));
    s.shot('buttons');
    s.c.reset_view();
    s.shot('alerts', s.c.set_alert(s.text(`a\tAbove\t${(near + 2).toFixed(2)}\t0`)), s.c.set_alert(s.text(`b\tBelow\t${(near - 4).toFixed(2)}\t0`)), s.c.set_alert(s.text(`z\t\t${(near + 4).toFixed(2)}\t1`)));
    s.shot('hold an alert', s.pointer(DOWN, 200, price(-4)), s.pointer(MOVE, 200, price(-5)), s.pointer(MOVE, 201, price(-5.5)));
    s.shot('second finger', s.pointer(DOWN, 500, 300, 2), s.pointer(UP, 500, 300, 2), s.pointer(UP, 201, price(-5.5)));
    s.shot('drop an alert', s.drag([200, price(-4)], [201, price(-5)]));
    s.shot('ask for an alert', s.pointer(MOVE, 333, 222), s.key('KeyA', ALT));
    s.shot('fire', s.c.tick(last[0] + 1000, near + 3, 1));
    s.shot('trade marks', s.c.set_trade_marks(s.text([{ time: bars[360][0] + 10, price: near, side: 'buy', label: 'In' }, { time: bars[360][0] + 20, price: near + 1, side: 'buy', label: 'More' }, { time: bars[380][0], price: near + 2, side: 'sell', label: 'Out' }])));
    s.c.set_click_trade(1);
    s.shot('click to buy', s.click(420, 140));
    s.c.set_click_trade(2);
    s.shot('click to sell', s.click(420, 140));
    s.c.set_click_trade(0);
    s.shot('alert gone', s.c.remove_alert(s.text('a')));
  }

  // Chart patterns
  {
    const s = await session('patterns', lines, bars);
    s.c.set_patterns(7, 1);
    s.shot('on', s.pointer(MOVE, 450, 200));
    for (let y = 60; y < 500; y += 40) for (let x = 60; x < 780; x += 60) s.click(x, y);
    s.shot('pressed');
    s.shot('drawings then patterns', s.c.set_drawings(s.text([{ id: 'a', tool: 'straightLine', points: [{ timestamp: bars[330][0], value: near }, { timestamp: bars[390][0], value: near }] }])));
    for (let y = 60; y < 500; y += 40) for (let x = 60; x < 780; x += 60) s.click(x, y);
    s.shot('pressed again', s.c.copy_pattern());
    s.shot('undo the copy', s.c.undo());
    let answers = 0;
    for (let i = 1; i <= 30; i++) answers |= s.c.tick(last[0] + i * MINUTE, near + Math.sin(i) * 5, 10);
    s.shot('thirty bars on', answers);
    s.shot('let go', s.key('Escape'), s.c.clear_pattern());
    s.c.set_patterns(0, 1);
    s.shot('off');
  }

  // Replay and Renko, alone and one on the other, with an alert on the real price
  {
    const s = await session('replay', lines, bars);
    s.c.set_indicator(s.text(`ribbon\t\t${RIBBON}`));
    s.c.set_alert(s.text(`up\tUp\t${(near + 2).toFixed(2)}\t0`));
    s.c.set_drawings(s.text([{ id: 'a', tool: 'segment', points: [{ timestamp: bars[200][0], value: near }, { timestamp: bars[240][0], value: near }] }]));
    s.shot('start', s.c.start_replay(bars[250][0]), s.c.replay_shown());
    s.shot('step', s.c.replay_step(), s.c.replay_step(), s.c.replay_back(), s.c.replay_shown());
    s.shot('tick behind', s.c.tick(last[0] + 1000, near + 3, 5));
    s.shot('keys', s.key('ArrowRight', SHIFT), s.key('ArrowLeft', SHIFT));
    s.shot('older bars', s.c.prepend(s.numbers(walk(50, 3, 95).map(([t, ...r]) => [t - 50 * MINUTE, ...r]).flat()) / 6));
    s.shot('escape', s.key('Escape'), s.c.replay_shown());
    s.c.set_replay_pick(1);
    s.shot('pick', s.pointer(MOVE, 350, 200), s.click(350, 200));
    s.c.set_replay_pick(1);
    s.shot('escape the pick', s.key('Escape'), s.c.replay_shown());
    s.shot('escape the replay', s.key('Escape'), s.c.replay_shown());
    s.c.set_chart_type(8);
    s.shot('bricks', s.c.brick_size());
    s.c.set_alert(s.text(`down\tDown\t${(near - 1).toFixed(2)}\t0`));
    s.shot('replay on bricks', s.c.start_replay(bars[200][0]), s.c.replay_shown(), s.c.replay_step());
    s.shot('tick behind both', s.c.tick(last[0] + 2000, near - 2, 5));
    s.shot('new bars behind both', s.c.tick(last[0] + MINUTE, near - 6, 5), s.c.tick(last[0] + 2 * MINUTE, near + 9, 5));
    s.shot('older bars behind both', s.c.prepend(s.numbers(walk(30, 5, 90).map(([t, ...r]) => [t - 200 * MINUTE, ...r]).flat()) / 6));
    s.shot('stop on bricks', s.c.stop_replay(), s.c.brick_size());
    s.shot('bricks tick', s.c.tick(last[0] + 2 * MINUTE + 10, near + 20, 5), s.c.tick(last[0] + 2 * MINUTE + 20, near + 15, 5));
    s.shot('bricks catch up', s.c.catch_up(s.numbers(bars.slice(-30).flat()) / 6, 1));
    s.shot('new tick size', s.c.set_terms(s.text('0.25\t\t')), s.c.brick_size());
    s.c.set_chart_type(0);
    s.shot('bars again');
  }
  return lines;
};

test('every step draws and answers what the record says', async () => {
  const lines = await play();
  if (process.env.RECORD_SCENES) fs.writeFileSync(RECORD, `${lines.join('\n')}\n`);
  const record = fs.readFileSync(RECORD, 'utf8').split('\n').slice(0, -1);
  const at = lines.findIndex((l, i) => l !== record[i]);
  const wrong = lines.filter((l, i) => l !== record[i]).map((l) => l.split(' | ')[0]);
  assert.equal(at === -1 ? '' : lines[at], at === -1 ? '' : record[at], `${wrong.length} steps differ: ${wrong.slice(0, 12).join('; ')}`);
  assert.equal(lines.length, record.length);
});
