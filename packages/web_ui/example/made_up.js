// Prices of three made-up companies
import { timeframeMs } from 'nalgo-charts'

export const symbols = [
  { id: 'acme', label: 'ACME', name: 'Acme Works' },
  { id: 'birch', label: 'BIRCH', name: 'Birch Mills' },
  { id: 'cobalt', label: 'COBALT', name: 'Cobalt Shipping' },
]

const HOUR = 3_600_000

const noise = (seed) => {
  const wave = Math.sin(seed * 12.9898) * 43758.5453
  return wave - Math.floor(wave) - 0.5
}

// The same each time it is asked for, so bars of any length fit together
const priceAt = ({ id }, ms) => {
  const seed = [...id].reduce((sum, letter) => (sum * 31 + letter.charCodeAt(0)) % 1000, 7)
  const hours = ms / HOUR + seed
  const slow = Math.sin(hours / 700) * 14 + Math.sin(hours / 90) * 6
  const fast = Math.sin(hours / 11) * 2.5 + Math.sin(hours * 1.7) * 0.8
  return 100 + seed / 20 + slow + fast + noise(Math.floor(ms / 15_000) + seed) * 0.5
}

/** A source a real app writes around its own server. */
export const madeUp = {
  bars: async (symbol, timeframe, before) => {
    const step = timeframeMs(timeframe)
    const end = Math.floor((before ?? Date.now()) / step) - (before ? 1 : 0)
    const bars = Array.from({ length: 1500 }, (_, i) => {
      const time = (end - 1499 + i) * step
      const path = Array.from({ length: 9 }, (_, part) => priceAt(symbol, time + (part * step) / 8))
      const [high, low] = [Math.max(...path), Math.min(...path)]
      const volume = 400 + 600 * (high - low)
      return { time, open: path[0], high, low, close: path[8], volume }
    })
    return { bars, lastForming: !before }
  },

  search: async (text) =>
    symbols.filter(({ label, name }) =>
      `${label} ${name}`.toLowerCase().includes(text.toLowerCase()),
    ),

  // Five trades a second
  trades: (symbol, listener) => {
    let count = 0
    const timer = setInterval(() => {
      const time = Date.now()
      const price = priceAt(symbol, time) + noise(count++) * 0.1
      listener({ time, price, volume: 15 + 20 * noise(count) })
    }, 200)
    return () => clearInterval(timer)
  },
}
