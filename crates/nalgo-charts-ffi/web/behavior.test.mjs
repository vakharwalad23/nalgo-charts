// How the features of the chart work together: whose turn a key or a finger is, which price an
// alert reads and what is painted over what.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { BARS, DOWN, LEAVE, MINUTE, MOVE, RSI, TOUCH, UP, session, walk } from './session.mjs';

const bars = walk(BARS, 7, 100);
const [last, , , , near] = bars.at(-1);
const RENKO = 8;
// A row on the time axis
const H_AXIS = 590;
const FIRED = /^3/;

const start = () => session('behavior', [], bars);
const alert = (s, id, price) => s.c.set_alert(s.text(`${id}\t${id}\t${price.toFixed(2)}\t0`));
const order = (price) => ({
  id: 'o', kind: 'order', price: price.toFixed(2), label: 'o', tone: 'buy', draggable: true, status: 'confirmed',
});
const segment = (id, up) => ({
  id,
  tool: 'segment',
  points: [320, 370].map((i) => ({ timestamp: bars[i][0], value: near + up })),
});

test('replay plays bricks back while the bars below them go on', async () => {
  const [played, plain] = [await start(), await start()];
  for (const s of [played, plain]) s.c.set_chart_type(RENKO);
  const shown = played.c.start_replay(bars[200][0]) && played.c.replay_shown();
  assert.ok(shown > 1 && shown < BARS);
  assert.equal(played.c.replay_step(), 1);
  const before = played.picture();

  for (const s of [played, plain]) {
    for (let i = 1; i <= 30; i++) s.c.tick(last + i * MINUTE, near + i, 5);
  }
  assert.equal(played.c.replay_shown(), shown + 1);
  assert.equal(played.picture(), before, 'a tick reaches nothing that is shown');
  assert.notEqual(plain.picture(), before);

  assert.equal(played.c.stop_replay(), 1);
  // Both size their bricks from all the bars, as picking the type does
  plain.c.set_chart_type(0);
  plain.c.set_chart_type(RENKO);
  assert.equal(played.c.brick_size(), plain.c.brick_size());
  played.c.reset_view();
  plain.c.reset_view();
  assert.equal(played.picture(), plain.picture(), 'as if it had never been replayed');
});

test('escape lets go of one thing at a time and ends the replay last', async () => {
  const s = await start();
  s.c.set_drawings(s.text([segment('a', 2)]));
  s.c.start_replay(bars[390][0]);
  const shown = s.c.replay_shown();
  const playing = () => s.c.replay_shown() === shown;

  s.c.set_tool(s.text('triangle'));
  s.click(300, 200);
  s.c.set_replay_pick(1);
  s.pointer(MOVE, 340, 220);
  const drafting = s.picture();
  s.key('Escape');
  assert.ok(playing());
  assert.equal(s.picture(), drafting, 'the first takes only the pick, so the draft stays');
  s.key('Escape');
  assert.ok(playing());
  assert.notEqual(s.picture(), drafting, 'the second takes the tool and its draft');

  s.c.reset_view();
  const column = s.find(400, s.row(near + 2));
  s.events();
  s.click(...column);
  assert.match(s.events(), /"id":"a"/);
  s.key('Escape');
  assert.match(s.events(), /"id":null/);
  assert.ok(playing());

  s.key('Escape');
  assert.equal(s.c.replay_shown(), 0);
});

test('a held trade line is not what escape lets go of during a replay', async () => {
  const s = await start();
  s.c.set_lines(s.text([order(near)]));
  s.c.start_replay(bars[390][0]);
  const y = s.row(near);
  s.pointer(DOWN, 300, y);
  s.pointer(MOVE, 302, y - 20);
  assert.equal(s.c.holding(), 1);
  s.key('Escape');
  assert.equal(s.c.replay_shown(), 0);
  assert.equal(s.c.holding(), 1);
  s.key('Escape');
  assert.equal(s.c.holding(), 0);
});

test('escape lets go of a pattern before it ends the replay', async () => {
  const s = await start();
  s.c.set_patterns(7, 1);
  s.c.start_replay(bars[390][0]);
  s.events();
  let picked = '';
  for (let y = 60; y < 500 && !picked; y += 20) {
    for (let x = 60; x < 780 && !picked; x += 20) {
      s.click(x, y);
      picked = s.events();
    }
  }
  assert.match(picked, /^9/);
  s.key('Escape');
  assert.notEqual(s.c.replay_shown(), 0);
  s.key('Escape');
  assert.equal(s.c.replay_shown(), 0);
});

for (const [name, kind, replay] of [
  ['replay', 0, true],
  ['bricks', RENKO, false],
  ['a replay of bricks', RENKO, true],
]) {
  test(`alerts read the market price behind ${name}`, async () => {
    const s = await start();
    s.c.set_chart_type(kind);
    if (replay) assert.equal(s.c.start_replay(bars[250][0]), 1);
    const [low, high] = [near - 0.3, near + 0.3];
    alert(s, 'up', high);
    alert(s, 'down', low);
    // Playing past an alert is not the market reaching it
    if (replay) for (let i = 0; i < 40; i++) s.c.replay_step();
    assert.doesNotMatch(s.events(), FIRED);

    s.c.tick(last + 1000, near + 0.1, 1);
    assert.equal(s.events(), '');
    s.c.tick(last + 2000, near + 0.5, 1);
    assert.match(s.events(), /^3{"id":"up"[^ ]*$/);
    s.c.tick(last + 3000, near - 0.5, 1);
    assert.match(s.events(), /^3{"id":"down"[^ ]*$/);
  });
}

test('the newest piece of an anchored VWAP lies under every price line', async () => {
  const s = await start();
  const [tail, accent] = [0x12fe56ff, 0xab34cdff];
  const color = '#12fe56';
  s.c.theme(0x000000ff, 0x111111ff, 0xeeeeeeff, 0x888888ff, 0x00ff01ff, 0xff0001ff, accent, 0x222222ff);
  s.c.set_drawings(
    s.text([{ id: 'v', tool: 'anchoredVwap', points: [{ timestamp: bars[300][0], value: near }], style: { color } }]),
  );
  alert(s, 'a', near + 1);
  s.c.set_lines(s.text([order(near - 1)]));
  s.pointer(LEAVE, 0, 0);
  const painted = s.live();
  const [first, final] = [painted.indexOf(tail), painted.lastIndexOf(tail)];
  assert.ok(first >= 0, 'the tail is in the live layer');
  // Only the forming candle is before it; the last price, the order and the alert come after
  assert.ok(final < painted.indexOf(accent), 'under the alert');
  const up = [0x00ff01ff, 0xff0001ff];
  assert.ok(painted.slice(final).some((word) => up.includes(word)), 'under the last price and the order');
});

test('a second finger puts back what the first one held', async () => {
  const s = await start();
  s.c.set_indicator(s.text(`rsi\t\t${RSI}`));
  s.c.set_drawings(s.text([segment('a', 3)]));
  alert(s, 'a', near - 3);
  s.c.set_lines(s.text([order(near)]));
  s.pointer(LEAVE, 0, 0, 1, TOUCH);

  /** Presses, drags, lands a second finger and lifts both; the picture must be the one before. */
  const refuse = (what, from, to) => {
    s.events();
    const before = s.picture();
    s.pointer(DOWN, ...from, 1, TOUCH);
    s.pointer(MOVE, (from[0] + to[0]) / 2, (from[1] + to[1]) / 2, 1, TOUCH);
    s.pointer(MOVE, ...to, 1, TOUCH);
    assert.notEqual(s.picture(), before, `${what} moves`);
    s.pointer(DOWN, 600, 60, 2, TOUCH);
    s.pointer(UP, 600, 60, 2, TOUCH);
    s.pointer(UP, ...to, 1, TOUCH);
    s.pointer(LEAVE, 0, 0, 1, TOUCH);
    assert.equal(s.c.holding(), 0);
    assert.equal(s.events(), '', `${what} tells the host nothing`);
    assert.equal(s.picture(), before, `${what} is back`);
  };

  // Prices are read against the pane above the divider, whose row the cursor gives away
  let divider = 380;
  do s.pointer(MOVE, 400, ++divider);
  while (s.c.cursor() !== 1 && divider < 560);
  s.pointer(LEAVE, 0, 0);
  const rowOf = (up) => s.row(near + up, divider);
  refuse('a trade line', [300, rowOf(0)], [303, rowOf(0) - 40]);
  refuse('an alert', [300, rowOf(-3)], [303, rowOf(-3) + 30]);
  const [x, y] = s.find(500, rowOf(3));
  // With a finger, as handles are larger under one
  s.click(x, y, TOUCH);
  s.pointer(LEAVE, 0, 0, 1, TOUCH);
  const saved = s.saved();
  refuse('a drawing', [x, y], [x + 40, y - 40]);
  assert.equal(s.saved(), saved);
  refuse('a divider', [400, divider], [400, divider - 60]);
  s.key('Escape');

  s.c.set_tool(s.text('segment'));
  refuse('a point of a tool', [300, 200], [380, 260]);
  s.key('Escape');
  s.c.set_tool(s.text('brush'));
  refuse('a brush stroke', [300, 200], [380, 260]);
  s.key('Escape');
  s.key('Escape');
  assert.equal(s.saved(), saved);
});

test('a chart is saved, put back on another and undone across plugins', async () => {
  const [s, other] = [await start(), await start()];
  s.c.set_indicator(s.text(`r\n\n${RSI}`));
  s.c.set_volume_profile(24);
  s.c.set_shapes(s.text([{ id: 'x', kind: 'circle', radius: 9, points: [{ x: 0.5, y: 0.5 }] }]));
  alert(s, 'a', near + 2);
  s.c.set_tool(s.text('segment'));
  s.click(300, 200);
  s.click(420, 240);
  const saved = s.state();
  assert.deepEqual(Object.keys(JSON.parse(saved).plugins), [
    'sessions', 'volume-profile', 'indicators', 'patterns', 'drawings', 'alerts',
  ]);
  assert.equal(other.c.restore_state(other.text(saved)), 1);
  assert.equal(other.state(), saved);
  assert.equal(other.c.undo(), 0, 'nothing to take back after a load');

  assert.equal(s.c.undo(), 1);
  assert.notEqual(s.state(), saved);
  assert.equal(s.c.redo(), 1);
  assert.equal(s.state(), saved);
  assert.equal(other.c.restore_state(other.text('{')), 0);
  assert.equal(other.state(), saved);
});

test('a shape of the app stays on its bars and tells what the reader does with it', async () => {
  const s = await start();
  const bar = 340;
  const at = (i) => bars[i][0];
  const box = {
    id: 'zone', kind: 'rect', fill: '#2d7ff966', drag: 'both',
    points: [{ time: at(bar - 8), price: near + 6 }, { time: at(bar + 8), price: near + 2 }],
  };
  const plain = s.picture();
  assert.equal(s.c.set_shapes(s.text([box, { id: 'bad', kind: 'star', points: [] }])), 1);
  assert.notEqual(s.picture(), plain);

  const spot = () => {
    const [from, to, top, bottom, x, y, wide, tall] = s.view();
    return [x + ((at(bar) - from) / (to - from)) * wide, y + ((top - near - 4) / (top - bottom)) * tall];
  };
  const [x, y] = spot();
  s.pointer(MOVE, x, y);
  const told = (text) => text.split(' 10').map((one) => JSON.parse(one.replace(/^10/, '')));
  assert.deepEqual(told(s.events()), [{ plugin: 'shapes', name: 'hover', data: { id: 'zone' } }]);
  s.drag([x, y], [x + 80, y]);
  const events = told(s.events());
  assert.deepEqual([...new Set(events.map((e) => e.name))], ['press', 'drag', 'drop']);
  const moved = events.at(-1).data.points;
  assert.ok(moved[0].time > at(bar - 8));
  assert.equal((moved[1].time - moved[0].time) / MINUTE, 16);
  assert.equal(moved[0].price, near + 6);

  // Panned by the time axis, the shape goes with its bars and the app is not asked
  s.pointer(MOVE, 300, H_AXIS);
  assert.match(s.events(), /"id":null/);
  const before = s.view();
  s.drag([300, H_AXIS], [420, H_AXIS]);
  assert.ok(s.view()[0] < before[0]);
  assert.equal(s.events(), '');
  assert.equal(s.c.remove_shape(s.text('zone')), 1);
  assert.equal(s.c.put_shape(s.text('{}')), 0);
});
