// Times frames from inside the page

// A chart that is still moving asks for its next frame before the suite does, and draws first. So the
// start of a frame is taken before whatever runs first in it, which shares its time with all the rest
let began = 0
let current = null
const ask = window.requestAnimationFrame.bind(window)
window.requestAnimationFrame = (call) =>
  ask((now) => {
    if (now !== current) {
      current = now
      began = performance.now()
    }
    call(now)
  })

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
 * Runs `step` once a frame for `ms`. `work` is the time in each frame the page can do nothing else, from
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
    port1.onmessage = () => {
      work.push(performance.now() - began)
      if (last - first >= ms) done({ work, gaps })
    }
    const next = (now) => {
      first ??= now
      if (last !== null) gaps.push(now - last)
      last = now
      if (now - first < ms) requestAnimationFrame(next)
      step(now, i++)
      port2.postMessage(0)
    }
    requestAnimationFrame(next)
  })

/** The figures of one run; `period` is the time one frame shows. */
export const sum = ({ work, gaps }, period) => {
  const missed = gaps.reduce((all, gap) => all + Math.max(0, Math.round(gap / period) - 1), 0)
  return {
    frames: work.length,
    work_mean: work.reduce((all, ms) => all + ms, 0) / work.length,
    work_p50: quantile(work, 0.5),
    work_p95: quantile(work, 0.95),
    work_p99: quantile(work, 0.99),
    dropped: missed / (gaps.length + missed),
  }
}
