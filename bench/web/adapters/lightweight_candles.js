// Lightweight Charts with candles alone, so a page that shows nothing else loads nothing else
import { CandlestickSeries, ColorType, createChart } from 'lightweight-charts'

export const UP = '#26a69a'
export const DOWN = '#ef5350'
export const CANDLES = {
  upColor: UP,
  downColor: DOWN,
  wickUpColor: UP,
  wickDownColor: DOWN,
  borderVisible: false,
}
export const seconds = (ms) => ms / 1000
export const candle = ({ time, open, high, low, close }) => ({
  time: seconds(time),
  open,
  high,
  low,
  close,
})
export const look = (spacing) => ({
  autoSize: true,
  layout: { background: { type: ColorType.Solid, color: '#101114' }, textColor: '#d1d4dc' },
  grid: { vertLines: { color: '#1f2228' }, horzLines: { color: '#1f2228' } },
  timeScale: { timeVisible: true, barSpacing: spacing },
})

export const candles = {
  prepare: (bars) => bars.map(candle),
  async create(box, data, { spacing }) {
    createChart(box, look(spacing)).addSeries(CandlestickSeries, CANDLES).setData(data)
  },
}
