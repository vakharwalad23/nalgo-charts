// What every library is put through. Input arrives as the events a browser sends, on the element under
// the pointer, one per frame
import { MINUTE, walk } from '../../packages/web/test/walk.js'

/** Pixels a bar takes, for the same number of bars on every chart. */
export const SPACING = 6
const HISTORY = 2_000
const LONG_HISTORY = 50_000
export const LOADS = [2_000, 50_000, 200_000]
const TICKS_PER_BAR = 120
// The time in each frame that is spent on trades when they come as fast as they can
const BURST_MS = 4

const kept = new Map()
/** The same made-up bars on every run. */
export const barsOf = (count) => {
  if (!kept.has(count)) kept.set(count, walk(count))
  return kept.get(count)
}

/** Trades after the last of `bars`, with the bar an app would keep from them. */
export const feed = (bars) => {
  let state = 99
  let bar = { ...bars.at(-1) }
  let count = 0
  return () => {
    state = (state * 48271) % 2147483647
    const price = Math.round((bar.close + (state / 2147483647 - 0.5) * 0.4) * 20) / 20
    count++
    const slot = bars.at(-1).time + Math.floor(count / TICKS_PER_BAR) * MINUTE
    const time = slot + ((count % TICKS_PER_BAR) * MINUTE) / TICKS_PER_BAR
    if (slot === bar.time) {
      bar.high = Math.max(bar.high, price)
      bar.low = Math.min(bar.low, price)
      bar.close = price
      bar.volume += 1
    } else {
      bar = { time: slot, open: price, high: price, low: price, close: price, volume: 1 }
    }
    return [{ time, price, volume: 1 }, bar]
  }
}

// Ten lines over the bars that show
const linesOver = (bars) =>
  Array.from({ length: 10 }, (_, i) => {
    const [from, to] = [bars.at(-110 + i * 9), bars.at(-80 + i * 7)]
    return [
      { time: from.time, price: from.high + 1 },
      { time: to.time, price: to.low - 1 },
    ]
  })

/** A pointer over `box` that sends what a browser sends; `count` hears of every move, press or notch. */
export const pointer = (box, count = () => {}) => {
  let on = null
  let touched = null
  const spot = (x, y) => {
    const { left, top } = box.getBoundingClientRect()
    return { clientX: left + x, clientY: top + y }
  }
  const under = ({ clientX, clientY }) => document.elementFromPoint(clientX, clientY)
  const within = (node) => (node && box.contains(node) ? [...within(node.parentElement), node] : [])
  // Out of one element and into another: `kinds` are the events of a mouse, or those of a finger alone
  const change = (from, to, at, id, kinds) => {
    const [old, next] = [within(from), within(to)]
    const send = (kind, name, node, bubbles) => {
      const Kind = kind === 'pointer' ? PointerEvent : MouseEvent
      node.dispatchEvent(new Kind(kind + name, { ...at, ...id, bubbles, composed: bubbles }))
    }
    for (const kind of from ? kinds : []) {
      send(kind, 'out', from, true)
      for (const node of old.reverse()) if (!next.includes(node)) send(kind, 'leave', node, false)
    }
    for (const kind of to ? kinds : []) {
      send(kind, 'over', to, true)
      for (const node of next) if (!old.includes(node)) send(kind, 'enter', node, false)
    }
  }
  const mouse = (kind, x, y, buttons = 0) => {
    count()
    const at = spot(x, y)
    const id = { pointerId: 1, pointerType: 'mouse', isPrimary: true }
    const target = under(at)
    if (target !== on) change(on, target, { ...at, buttons }, id, ['pointer', 'mouse'])
    on = target
    const event = { ...at, buttons, button: 0, bubbles: true, cancelable: true, composed: true }
    target.dispatchEvent(new PointerEvent(`pointer${kind}`, { ...event, ...id }))
    target.dispatchEvent(new MouseEvent(`mouse${kind}`, event))
  }
  const touch = (kind, x, y) => {
    count()
    const at = spot(x, y)
    if (kind === 'down') touched = under(at)
    const target = touched
    const event = { bubbles: true, cancelable: true, composed: true }
    const id = { pointerId: 2, pointerType: 'touch', isPrimary: true }
    const buttons = kind === 'up' ? 0 : 1
    if (kind === 'down') change(null, target, { ...at, buttons }, id, ['pointer'])
    target.dispatchEvent(new PointerEvent(`pointer${kind}`, { ...event, ...at, ...id, buttons }))
    if (kind === 'up') change(target, null, at, id, ['pointer'])
    const finger = new Touch({
      identifier: 2,
      target,
      ...at,
      pageX: at.clientX + scrollX,
      pageY: at.clientY + scrollY,
      screenX: at.clientX,
      screenY: at.clientY,
    })
    const down = kind === 'up' ? [] : [finger]
    const name = { down: 'touchstart', move: 'touchmove', up: 'touchend' }[kind]
    const lists = { touches: down, targetTouches: down, changedTouches: [finger] }
    target.dispatchEvent(new TouchEvent(name, { ...event, ...lists }))
  }
  const wheel = (deltaY, x, y) => {
    count()
    const at = spot(x, y)
    const event = { ...at, deltaY, bubbles: true, cancelable: true, composed: true }
    under(at).dispatchEvent(new WheelEvent('wheel', event))
  }
  return { mouse, touch, wheel }
}

// 0 to `span` and back, `step` further each time
const swing = (i, step, span) => {
  const at = (i * step) % (2 * span)
  return at < span ? at : 2 * span - at
}

const live = ({ charts, feeds, count }) => {
  let due = 0
  return (now) => {
    if (now < due) return
    // A slow frame does not make the next ones catch up
    due = Math.max(due + 1000 / 60, now)
    charts.forEach((chart, i) => chart.tick(...feeds[i]()))
    count(charts.length)
  }
}

const hover = ({ pointer, width, height }) => {
  return (i) => pointer.mouse('move', 40 + swing(i, 7, width * 0.7), 60 + swing(i, 3, height * 0.5))
}

const drag = ({ pointer, width, height }) => {
  pointer.mouse('move', width * 0.2, height / 3)
  pointer.mouse('down', width * 0.2, height / 3, 1)
  return (_, i) => pointer.mouse('move', width * 0.2 + swing(i + 1, 9, width * 0.6), height / 3, 1)
}

/** Each gives what one frame does, from the frame's time and number. */
export const SCENARIOS = {
  ticks: { title: '60 trades a second', bars: HISTORY, start: live },
  burst: {
    title: 'Trades as fast as they are taken',
    bars: HISTORY,
    start: ({ charts, feeds, count }) => {
      return () => {
        const until = performance.now() + BURST_MS
        while (performance.now() < until) {
          for (let i = 0; i < 20; i++) charts[0].tick(...feeds[0]())
          count(20)
        }
      }
    },
  },
  drag: { title: 'Drag with the mouse', bars: HISTORY, moves: 'from', start: drag },
  flick: {
    title: 'Flick with a finger',
    bars: HISTORY,
    moves: 'from',
    start: ({ pointer, width, height }) => {
      return (_, i) => {
        const at = i % 90
        // Three back in time, then three forth
        const way = Math.floor(i / 270) % 2 === 0 ? 1 : -1
        const x = width / 2 + way * (Math.min(at, 9) * 18 - 80)
        if (at === 0) pointer.touch('down', x, height / 3)
        else if (at < 10) pointer.touch('move', x, height / 3)
        else if (at === 10) pointer.touch('up', x, height / 3)
      }
    },
  },
  zoom: {
    title: 'Zoom with the wheel',
    bars: HISTORY,
    moves: 'width',
    start: ({ pointer, width, height }) => {
      // A chart may listen to the wheel only once the mouse is over it
      pointer.mouse('move', width / 2, height / 3)
      return (_, i) => pointer.wheel(Math.floor(i / 40) % 2 === 0 ? 30 : -30, width / 2, height / 3)
    },
  },
  crosshair: {
    title: 'Move the crosshair',
    bars: HISTORY,
    start: (at) => {
      const move = hover(at)
      return (_, i) => move(i)
    },
  },
  studies: {
    title: 'Trades and crosshair with 3 indicators and 10 drawings',
    bars: HISTORY,
    plugins: true,
    start: (at) => {
      const [trade, move] = [live(at), hover(at)]
      return (now, i) => {
        trade(now)
        move(i)
      }
    },
  },
  long_ticks: { title: '60 trades a second on 50,000 bars', bars: LONG_HISTORY, start: live },
  long_drag: { title: 'Drag on 50,000 bars', bars: LONG_HISTORY, moves: 'from', start: drag },
  long_studies: {
    title: 'Trades with 3 indicators and 10 drawings on 50,000 bars',
    bars: LONG_HISTORY,
    plugins: true,
    start: live,
  },
  four: { title: '4 charts, 60 trades a second each', bars: HISTORY, charts: 4, start: live },
  nine: { title: '9 charts, 60 trades a second each', bars: HISTORY, charts: 9, start: live },
}

/** Makes the charts of a scenario in `box`; `step` is one frame of it. */
export const stage = async (adapter, name, box) => {
  const { bars: count, charts: number = 1, plugins = false, start } = SCENARIOS[name]
  const bars = barsOf(count)
  const data = adapter.prepare(bars)
  const columns = Math.sqrt(number)
  box.style.setProperty('--columns', columns)
  const cells = Array.from({ length: number }, () => document.createElement('div'))
  box.replaceChildren(...cells)
  const charts = []
  for (const cell of cells) {
    const extras = plugins ? { studies: true, lines: linesOver(bars) } : {}
    charts.push(await adapter.create(cell, data, { spacing: SPACING, ...extras }))
  }
  let taken = 0
  let sent = 0
  const begin = () => {
    const { clientWidth: width, clientHeight: height } = cells[0]
    const feeds = charts.map(() => feed(bars))
    const count = (more) => (taken += more)
    const hand = pointer(cells[0], () => sent++)
    return start({ charts, feeds, pointer: hand, width, height, count })
  }
  return {
    name,
    charts,
    begin,
    taken: () => taken,
    sent: () => sent,
    destroy: () => charts.forEach((c) => c.destroy()),
  }
}
