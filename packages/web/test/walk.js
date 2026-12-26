// Bars that are the same on every run
export const MINUTE = 60_000
export const START = 1_792_122_300_000

export const walk = (count, seed = 7, from = 100, step = MINUTE) => {
  let state = seed
  const random = () => (state = (state * 48271) % 2147483647) / 2147483647
  let close = from
  return Array.from({ length: count }, (_, i) => {
    const open = close
    close = Math.round((open + (random() - 0.48) * 4) * 20) / 20
    const high = Math.max(open, close) + Math.round(random() * 20) / 20
    const low = Math.min(open, close) - Math.round(random() * 20) / 20
    const volume = Math.round(random() * 900) + 100
    return { time: START + i * step, open, high, low, close, volume }
  })
}
