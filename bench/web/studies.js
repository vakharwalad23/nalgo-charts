// The indicators of the suite for a library that has none, worked out the way an app would: once over
// the bars, then only for the newest one

const ema = (length) => {
  const k = 2 / (length + 1)
  let kept = null
  return (value, closed) => {
    const now = kept === null ? value : kept + k * (value - kept)
    if (closed) kept = now
    return now
  }
}

const rsi = (length) => {
  let last = null
  let gain = 0
  let loss = 0
  return (close, closed) => {
    const change = last === null ? 0 : close - last
    const up = gain + (Math.max(change, 0) - gain) / length
    const down = loss + (Math.max(-change, 0) - loss) / length
    if (closed) [last, gain, loss] = [close, up, down]
    return up + down === 0 ? 50 : (100 * up) / (up + down)
  }
}

/** Takes closes in turn, `closed` once a bar is over, and gives the value of every plot. */
export const studies = () => {
  const [short, middle, long, fast, slow, signal] = [9, 21, 50, 12, 26, 9].map(ema)
  const strength = rsi(14)
  return (close, closed) => {
    const line = fast(close, closed) - slow(close, closed)
    const smooth = signal(line, closed)
    return {
      ema9: short(close, closed),
      ema21: middle(close, closed),
      ema50: long(close, closed),
      rsi: strength(close, closed),
      macd: line,
      signal: smooth,
      hist: line - smooth,
    }
  }
}
