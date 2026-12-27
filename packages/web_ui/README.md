# nalgo-charts-ui

Ready-made controls around [nalgo-charts](https://www.npmjs.com/package/nalgo-charts), as custom elements
for any web page: toolbar, drawing tools, indicators with an editor, settings, replay, comparison, alerts
and an order bar.

```bash
npm install nalgo-charts nalgo-charts-ui
```

```js
import { ChartDeck, defineChartUi, LocalChartStorage } from 'nalgo-charts-ui'

defineChartUi()
document.querySelector('nalgo-chart-deck').deck = new ChartDeck({
  source: {
    bars: async (symbol, timeframe, before) => ({
      bars: await loadBars(symbol.id, timeframe, before),
    }),
  },
  symbol: { id: 'acme', label: 'ACME' },
  storage: new LocalChartStorage(),
})
```

The element needs a height of its own. The package calls no server: bars come from the app, and an order
is only an event for it.

The [guide](https://github.com/vakharwalad23/nalgo-charts/blob/main/docs/ui.md) covers live data, search,
orders, storage, translations, colors and keys.

License: Apache-2.0. Copyright 2026 Dhruv Vakharwala.
