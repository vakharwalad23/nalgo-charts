import { ChartDeck, defineChartUi, LocalChartStorage } from 'nalgo-charts-ui'

import { madeUp, symbols } from './made_up.js'

const said = document.querySelector('output')

defineChartUi()
document.querySelector('nalgo-chart-deck').deck = new ChartDeck({
  source: madeUp,
  symbol: symbols[0],
  storage: new LocalChartStorage(),
  onOrder: ({ side, quantity, symbol, kind, price }) => {
    said.textContent = `${side} ${quantity} ${symbol.label} ${kind} ${price ?? ''}`
    setTimeout(() => (said.textContent = ''), 4000)
  },
  onError: (error) => console.warn(error),
})
