// Times frames from inside the page

// A browser hands over the mouse and the touches of a frame first and then runs what waits for the frame,
// so a chart draws a move in the frame it came in. A page that sends its own events from inside a frame
// would be a frame late, and charts that draw only when asked would skip every second one. So the frames
// of the page are given out here: first the step of the suite, then every library's own callbacks.
let waiting = new Map()
let running = new Map()
let given = 0
let asked = false
let began = 0
let input = null
let ended = null
let tell = null
// Whether anything was drawn since the last frame was over
let touched = false

// A picture on the page starts with one of these calls in every library here. Counting them takes no time
// that can be measured
const note = (kind, name, counts) => {
  const own = kind[name]
  kind[name] = function (...all) {
    if (!touched && counts(this)) touched = true
    return own.apply(this, all)
  }
}
const onPage = ({ canvas }) => canvas.isConnected
note(CanvasRenderingContext2D.prototype, 'clearRect', onPage)
note(CanvasRenderingContext2D.prototype, 'fillRect', onPage)
note(CanvasRenderingContext2D.prototype, 'putImageData', onPage)
note(WebGL2RenderingContext.prototype, 'clear', () => true)

const ask = window.requestAnimationFrame.bind(window)
const turn = (now) => {
  asked = false
  const start = performance.now()
  // The page never came to rest after the frame before
  ended?.(start)
  began = start
  input?.(now)
  running = waiting
  waiting = new Map()
  for (const [id, call] of running) {
    running.delete(id)
    try {
      call(now)
    } catch (error) {
      reportError(error)
    }
  }
  tell?.()
}
const wake = () => {
  if (!asked) ask(turn)
  asked = true
}
window.requestAnimationFrame = (call) => {
  waiting.set(++given, call)
  wake()
  return given
}
window.cancelAnimationFrame = (id) => {
  waiting.delete(id)
  running.delete(id)
}

const frame = () => new Promise((done) => requestAnimationFrame(done))

/** Resolves once what was drawn last has left the page. */
export const shown = async () => {
  await frame()
  await frame()
  await new Promise((done) => {
    const { port1, port2 } = new MessageChannel()
    port1.onmessage = done
    port2.postMessage(0)
  })
}

export const quantile = (values, q) => {
  const sorted = Float64Array.from(values).sort()
  return sorted[Math.floor((sorted.length - 1) * q)] ?? NaN
}

/** How long the screen shows one frame, with nothing going on. */
export const refresh = async (count = 40) => {
  const gaps = []
  let last = await frame()
  for (let i = 0; i < count; i++) {
    const now = await frame()
    gaps.push(now - last)
    last = now
  }
  return quantile(gaps, 0.5)
}

/**
 * Runs `step` at the start of every frame for `ms`. `work` is the time in each frame the page can do nothing else, from
 * its start until the browser has taken the picture over; `gaps` the time between two frames.
 */
export const run = (ms, step) =>
  new Promise((done) => {
    const work = []
    const gaps = []
    const { port1, port2 } = new MessageChannel()
    let first = null
    let last = null
    let i = 0
    let pictures = 0
    let open = false
    ended = (at) => {
      if (!open) return
      open = false
      work.push(at - began)
      if (touched) pictures++
      touched = false
      if (last - first >= ms) {
        ended = null
        done({ work, gaps, pictures })
      }
    }
    port1.onmessage = ({ data }) => {
      if (data === i) ended?.(performance.now())
    }
    input = (now) => {
      first ??= now
      if (last !== null) gaps.push(now - last)
      last = now
      if (now - first < ms) wake()
      else input = null
      open = true
      step(now, i++)
    }
    tell = () => {
      port2.postMessage(i)
      if (input === null) tell = null
    }
    touched = false
    wake()
  })

/** The figures of one run; `period` is the time one frame shows. */
export const sum = ({ work, gaps, pictures }, period) => {
  const missed = gaps.reduce((all, gap) => all + Math.max(0, Math.round(gap / period) - 1), 0)
  return {
    frames: work.length,
    pictures,
    work_mean: work.reduce((all, ms) => all + ms, 0) / work.length,
    work_p50: quantile(work, 0.5),
    work_p95: quantile(work, 0.95),
    work_p99: quantile(work, 0.99),
    dropped: missed / (gaps.length + missed),
  }
}
