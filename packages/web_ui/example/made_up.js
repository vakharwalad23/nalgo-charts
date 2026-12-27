// Prices of three made-up companies, each in a time zone of its own
import { timeframeMs } from 'nalgo-charts'

export const symbols = [
  { id: 'acme', label: 'ACME', name: 'Acme Works', zone: 'America/New_York' },
  { id: 'birch', label: 'BIRCH', name: 'Birch Mills', zone: 'Asia/Kolkata' },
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
  const ripple = Math.sin(ms / 23_000) * 0.12 + Math.sin(ms / 5_100) * 0.05
  return 100 + seed / 20 + slow + fast + ripple + noise(Math.floor(ms / 125) + seed) * 0.1
}

/** A source a real app writes around its own server, with `count` bars at a time. */
export const madeUpSource = (count) => ({
  bars: async (symbol, timeframe, before) => {
    const step = timeframeMs(timeframe)
    const end = Math.floor((before ?? Date.now()) / step) - (before ? 1 : 0)
    const bars = Array.from({ length: count }, (_, i) => {
      const time = (end - count + 1 + i) * step
      const path = Array.from({ length: 9 }, (_, part) => priceAt(symbol, time + (part * step) / 8))
      const [high, low] = [Math.max(...path), Math.min(...path)]
      const volume = (step / 200) * (0.6 + 0.2 * (high - low))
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
    let i = 0
    const timer = setInterval(() => {
      const time = Date.now()
      const price = priceAt(symbol, time) + noise(i++) * 0.1
      listener({ time, price, volume: 0.8 + 0.8 * noise(i) })
    }, 200)
    return () => clearInterval(timer)
  },
})

export const madeUp = madeUpSource(1500)
