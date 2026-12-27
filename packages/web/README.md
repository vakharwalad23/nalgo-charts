# nalgo-charts

A candle chart for any web page, drawn with WebGL2 by an engine written in Rust.

```bash
npm install nalgo-charts
```

```js
import { createChart } from 'nalgo-charts'

const chart = await createChart(document.querySelector('#chart'), {
  timeframe: '5m',
  bars: [{ time: 1767225600000, open: 100, high: 104, low: 99, close: 103, volume: 1200 }],
})
chart.tick(Date.now(), 103.5, 10)
```

The element needs a height of its own. React, Vue, Svelte and Angular wrappers and a custom element
are in the same package, as `nalgo-charts/react` and so on.

The [guide](https://github.com/vakharwalad23/nalgo-charts/blob/main/docs/web.md) covers live data,
plugins, saving state, frameworks and content security policies.

## Tested on

One [list of steps](https://github.com/vakharwalad23/nalgo-charts/blob/main/test/devices/README.md) ran
on each for 0.1.0:

| Where                            | Versions       |
| -------------------------------- | -------------- |
| Chrome, Firefox, Safari on macOS | 159, 162, 27.0 |

No real phone was tested yet. Also not tested: browsers on Windows and on Linux.

License: Apache-2.0. Copyright 2026 Dhruv Vakharwala.
