import { ChartDeck, defineChartUi, LocalChartStorage } from 'nalgo-charts-ui'

import { madeUp, madeUpSource, symbols } from './made_up.js'

const screens = [
  { id: 'one', title: 'One chart', charts: 1, source: madeUp },
  { id: 'four', title: 'Four charts', charts: 4, source: madeUp },
  { id: 'many', title: '50,000 bars', charts: 1, source: madeUpSource(50_000) },
]
const said = document.querySelector('output')
const main = document.querySelector('main')

defineChartUi()

const makeDeck = ({ id, source }, i) =>
  new ChartDeck({
    source,
    symbol: symbols[i % symbols.length],
    storage: new LocalChartStorage(),
    prefix: `${id}-${i}`,
    timeframes: ['1s', '1m', '5m', '1h', '1d', '1mo'],
    onOrder: ({ side, quantity, symbol, kind, price }) => {
      said.textContent = `${side} ${quantity} ${symbol.label} ${kind} ${price ?? ''}`
      setTimeout(() => (said.textContent = ''), 4000)
    },
    onError: (error) => console.warn(error),
  })

const show = (screen) => {
  const before = [...main.children]
  main.className = screen.id
  main.replaceChildren(
    ...Array.from({ length: screen.charts }, (_, i) =>
      Object.assign(document.createElement('nalgo-chart-deck'), { deck: makeDeck(screen, i) }),
    ),
  )
  for (const { deck } of before) deck.destroy()
  for (const button of document.querySelectorAll('nav button')) {
    button.disabled = button.textContent === screen.title
  }
}

for (const screen of screens) {
  const button = Object.assign(document.createElement('button'), { textContent: screen.title })
  button.addEventListener('click', () => show(screen))
  document.querySelector('nav').append(button)
}
show(screens[0])
