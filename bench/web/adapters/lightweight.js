// Lightweight Charts by TradingView (https://www.tradingview.com). It has no indicators or drawings of
// its own: the app works the values out and draws lines as a series primitive, as its docs show
import {
  CandlestickSeries,
  ColorType,
  createChart,
  HistogramSeries,
  LineSeries,
} from 'lightweight-charts'

import { studies as makeStudies } from '../studies.js'

const UP = '#26a69a'
const DOWN = '#ef5350'
const seconds = (ms) => ms / 1000
const candle = ({ time, open, high, low, close }) => ({
  time: seconds(time),
  open,
  high,
  low,
  close,
})
const volumeOf = ({ time, open, close, volume }) => ({
  time: seconds(time),
  value: volume,
  color: close >= open ? '#26a69a80' : '#ef535080',
})
const PLOTS = [
  ['ema9', 0, '#f0b90b'],
  ['ema21', 0, '#2962ff'],
  ['ema50', 0, '#e040fb'],
  ['rsi', 1, '#7e57c2'],
  ['macd', 2, '#2962ff'],
  ['signal', 2, '#ff6d00'],
]

class Segment {
  #points
  #at = null
  #ends = []
  #views

  constructor(points) {
    this.#points = points
    const renderer = {
      draw: (target) =>
        target.useBitmapCoordinateSpace(
          ({ context, horizontalPixelRatio: h, verticalPixelRatio: v }) => {
            const [a, b] = this.#ends
            if (a?.x == null || b?.x == null || a.y == null || b.y == null) return
            context.beginPath()
            context.lineWidth = 2 * h
            context.strokeStyle = '#2962ff'
            context.moveTo(a.x * h, a.y * v)
            context.lineTo(b.x * h, b.y * v)
            context.stroke()
          },
        ),
    }
    this.#views = [{ renderer: () => renderer }]
  }

  attached(at) {
    this.#at = at
  }

  detached() {
    this.#at = null
  }

  updateAllViews() {
    const { chart, series } = this.#at
    this.#ends = this.#points.map(({ time, price }) => ({
      x: chart.timeScale().timeToCoordinate(seconds(time)),
      y: series.priceToCoordinate(price),
    }))
  }

  paneViews() {
    return this.#views
  }
}

export const lightweight = {
  plugins: true,
  prepare: (bars) => ({ bars, candles: bars.map(candle), volumes: bars.map(volumeOf) }),
  async create(box, data, { spacing, studies = false, lines = [] } = {}) {
    const chart = createChart(box, {
      autoSize: true,
      layout: { background: { type: ColorType.Solid, color: '#101114' }, textColor: '#d1d4dc' },
      grid: { vertLines: { color: '#1f2228' }, horzLines: { color: '#1f2228' } },
      timeScale: { timeVisible: true, barSpacing: spacing },
    })
    const colors = { upColor: UP, downColor: DOWN, wickUpColor: UP, wickDownColor: DOWN }
    const series = chart.addSeries(CandlestickSeries, { ...colors, borderVisible: false })
    const volume = chart.addSeries(HistogramSeries, {
      priceScaleId: '',
      priceFormat: { type: 'volume' },
      lastValueVisible: false,
      priceLineVisible: false,
    })
    volume.priceScale().applyOptions({ scaleMargins: { top: 0.8, bottom: 0 } })
    const quiet = { lineWidth: 1, priceLineVisible: false }
    const plots = studies
      ? PLOTS.map(([key, pane, color]) => [
          key,
          chart.addSeries(LineSeries, { ...quiet, color }, pane),
        ])
      : []
    const columns = studies ? chart.addSeries(HistogramSeries, quiet, 2) : null
    const column = (time, value) => ({ time, value, color: value >= 0 ? UP : '#ff6d00' })
    let study = null
    let newest = null

    const load = ({ bars, candles, volumes }) => {
      series.setData(candles)
      volume.setData(volumes)
      if (!studies) return
      study = makeStudies()
      const rows = bars.map(({ time, close }, i) => ({
        time: seconds(time),
        ...study(close, i < bars.length - 1),
      }))
      for (const [key, plot] of plots) {
        plot.setData(rows.map((row) => ({ time: row.time, value: row[key] })))
      }
      columns.setData(rows.map(({ time, hist }) => column(time, hist)))
      newest = bars.at(-1)
    }
    load(data)
    for (const points of lines) series.attachPrimitive(new Segment(points))
    return {
      load,
      tick(_, bar) {
        series.update(candle(bar))
        volume.update(volumeOf(bar))
        if (!study) return
        if (bar.time !== newest.time) study(newest.close, true)
        newest = { ...bar }
        const row = study(bar.close, false)
        const time = seconds(bar.time)
        for (const [key, plot] of plots) plot.update({ time, value: row[key] })
        columns.update(column(time, row.hist))
      },
      range: () => {
        const { from, to } = chart.timeScale().getVisibleLogicalRange()
        const first = series.dataByIndex(0).time * 1000
        return { from: first + from * 60_000, to: first + to * 60_000 }
      },
      destroy: () => chart.remove(),
    }
  },
}
