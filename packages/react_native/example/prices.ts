// Made-up prices, the same on every run. A price is a sum of waves over time, so bars of any length
// agree with each other.

import type { Bar } from 'nalgo-charts-react-native'

const UNITS: Record<string, number> = { s: 1000, m: 60_000, h: 3_600_000, d: 86_400_000 }
const WAVES = [
  [4000 * 86_400_000, 24],
  [90 * 86_400_000, 8],
  [5 * 86_400_000, 2.5],
  [9 * 3_600_000, 0.8],
  [35 * 60_000, 0.25],
  [47_000, 0.06],
  [2300, 0.02],
] as const

/** The price at a time, in milliseconds. */
export const priceAt = (time: number, symbol = 0): number =>
  WAVES.reduce((sum, [length, height], i) => {
    const phase = (time / length) * 2 * Math.PI + i * (1.7 + symbol)
    return sum + height * (Math.sin(phase) + 0.5 * Math.sin(phase * 2.618 + 1))
  }, 100)

const months = (time: number, back: number): number => {
  const date = new Date(time)
  return Date.UTC(date.getUTCFullYear(), date.getUTCMonth() - back)
}

/** The newest `count` bars of a timeframe such as `1h` or `1mo`. */
export const barsOf = (timeframe: string, count: number, symbol = 0): Bar[] => {
  const now = Date.now()
  const length = UNITS[timeframe.slice(-1)] ?? 0
  const openOf = (back: number): number =>
    timeframe === '1mo'
      ? months(now, back)
      : (Math.floor(now / (parseInt(timeframe) * length)) - back) * parseInt(timeframe) * length
  return Array.from({ length: count }, (_, i) => {
    const time = openOf(count - 1 - i)
    const end = Math.min(openOf(count - 2 - i), now)
    const path = Array.from({ length: 9 }, (_, k) => priceAt(time + ((end - time) * k) / 8, symbol))
    const [open = 0, close = 0] = [path[0], path[8]]
    const volume = 500 + 400 * Math.sin(i * 1.3) * Math.sin(i * 0.7)
    return { time, open, high: Math.max(...path), low: Math.min(...path), close, volume }
  })
}
