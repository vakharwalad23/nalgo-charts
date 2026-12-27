// KLineChart. Its indicators and drawings are built in
import { dispose, init } from 'klinecharts'

export const klinecharts = {
  plugins: true,
  prepare: (bars) => bars.map(({ time, ...rest }) => ({ timestamp: time, ...rest })),
  async create(box, data, { spacing, volume = true, studies = false, lines = [] } = {}) {
    let bars = data
    let send = null
    const chart = init(box, { styles: 'dark', timezone: 'UTC' })
    chart.setBarSpace(spacing)
    chart.setSymbol({ ticker: 'ACME', pricePrecision: 2, volumePrecision: 0 })
    chart.setPeriod({ type: 'minute', span: 1 })
    const loader = {
      getBars: ({ type, callback }) => {
        callback(type === 'init' ? bars : [], false)
        bars = []
      },
      subscribeBar: ({ callback }) => (send = callback),
      unsubscribeBar: () => (send = null),
    }
    chart.setDataLoader(loader)
    // Volume in its own pane, where this library has it, and without the averages it adds
    if (volume) chart.createIndicator({ name: 'VOL', calcParams: [] })
    if (studies) {
      chart.createIndicator({ name: 'EMA', calcParams: [9, 21, 50], paneId: 'candle_pane' }, true)
      chart.createIndicator({ name: 'RSI', calcParams: [14] })
      chart.createIndicator({ name: 'MACD', calcParams: [12, 26, 9] })
    }
    for (const points of lines) {
      chart.createOverlay({
        name: 'segment',
        points: points.map(({ time, price }) => ({ timestamp: time, value: price })),
      })
    }
    return {
      load(next) {
        bars = next
        chart.setDataLoader(loader)
      },
      tick: (_, { time, ...bar }) => send({ timestamp: time, ...bar }),
      range: () => {
        const { from, to } = chart.getVisibleRange()
        const list = chart.getDataList()
        const first = list[0].timestamp
        return { from: first + from * 60_000, to: first + to * 60_000 }
      },
      destroy: () => dispose(box),
    }
  },
}
