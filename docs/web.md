# The chart on a web page

```bash
npm install nalgo-charts
```

```js
import { createChart } from 'nalgo-charts'

const chart = await createChart(document.querySelector('#chart'), {
  timeframe: '5m',
  bars: [{ time: 1767225600000, open: 100, high: 104, low: 99, close: 103, volume: 1200 }],
  theme: 'light',
  zone: 'Europe/Berlin',
  label: 'ACME, 5 minutes',
})
```

The chart fills its element, which needs a height of its own. Times are milliseconds since 1970. Bars
come oldest first, as objects or as a `Float64Array` of time, open, high, low, close and volume, which
spares reading an object for each. `apply` changes any option later; one left out stays as it is.

## Live data

```js
chart.tick(time, price, volume) // a trade
chart.update(bar) // the newest bar again, or the next one
chart.update(bars) // the newest bars after a lost connection
chart.on('needHistory', async () => chart.prepend(await olderBars()))
```

`update` with a list answers `false` when the list does not reach back to the bars on the chart. Then
some are missing in between: load the bars anew.

## Plugins

Every plugin is a property of the chart: `drawings`, `indicators`, `alerts`, `compare`, `replay`,
`patterns`, `bands`, `volumeProfile`, `shapes` and `trading`.

```js
import { builtIns } from 'nalgo-charts/indicators'

await chart.indicators.set('average', builtIns[0].source)
chart.drawings.setTool('segment')
chart.alerts.set({ id: 'high', price: 120, label: 'High' })
chart.on('alertFired', ({ id, price }) => console.log(id, price))
```

The indicator language is a module of its own, loaded with the first indicator. The chart sends no
order: `trading` shows what an app gives it, and a reader's wishes arrive as events.

A page that needs no plugin can load the core, about half the size. The calls of plugins then do nothing,
and `chart.has('drawings')` is `false`:

```js
import { coreWasm } from 'nalgo-charts/core'

await createChart(element, { bars, wasm: coreWasm() })
```

`wasm` also takes the address or the bytes of a [build of your own](builds.md).

## Saved state

`saveState()` returns what the reader changed as plain JSON, and `restoreState(state)` puts it back once
the bars are loaded. The event `stateChanged` says when to save. [Plugins](plugins.md) lists what is in
it; options, compared symbols, shapes and orders are the app's own to keep.

A new `timeframe` keeps this state, the shapes, the bands and the orders. Compared symbols need new bars,
so they go.

## Frameworks

All wrappers take the same options, plus `onReady`, `onError` and `events`. A new list of bars that goes
on from the old one keeps the reader's place. Send trades to the chart itself, not through the options.

React:

```jsx
import { NalgoChart } from 'nalgo-charts/react'

<NalgoChart timeframe="5m" bars={bars} onReady={(chart) => (ref.current = chart)} />
```

Vue:

```vue
<script setup>
import { NalgoChart } from 'nalgo-charts/vue'
</script>
<template><NalgoChart :options="{ timeframe: '5m', bars }" @ready="onReady" /></template>
```

Svelte:

```svelte
<script>
  import { chart } from 'nalgo-charts/svelte'
</script>
<div style:height="400px" use:chart={{ timeframe: '5m', bars, onReady }}></div>
```

Angular, with `NalgoChart` from `nalgo-charts/angular` in the `imports` of a component:

```html
<nalgo-chart [options]="{ timeframe: '5m', bars }" (ready)="onReady($event)" />
```

Everything else, with a custom element:

```html
<nalgo-chart timeframe="5m" theme="light" style="height: 400px"></nalgo-chart>
<script type="module">
  import { defineChart } from 'nalgo-charts/element'

  defineChart()
  const element = document.querySelector('nalgo-chart')
  element.options = { bars }
  element.addEventListener('ready', () => element.chart.tick(time, price))
</script>
```

No entry touches the page when it is imported, so all of them load in a server render. The chart itself
starts in the browser.

## Content security policy

The chart needs no inline script or style and no `unsafe-eval`. Compiling WebAssembly needs
`wasm-unsafe-eval`, and the modules are fetched:

```text
script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'
```

The modules lie in the package's `wasm` folder. Vite and webpack copy them by themselves. For another
setup, serve the folder and name the files:

```js
await createChart(element, {
  wasm: '/charts/nalgo_chart.wasm',
  indicatorsWasm: '/charts/nalgo_indicators.wasm',
})
```

## Input

| Input | Does |
|---|---|
| drag, wheel, trackpad | pans and zooms |
| pinch on a screen or a trackpad | zooms |
| a finger that rests | moves the crosshair |
| two taps | shows the newest bars again |
| keys, once the chart has the focus | pan, zoom, undo, delete a drawing and more |

A screen reader hears the label, the newest price and the range on screen. `describe` writes that text
in another language.

## Painting

The chart draws with WebGL2 on a graphics card. Where the browser says WebGL would run in software, where
there is none, and while a context is lost, a second painter draws the same picture with the processor,
which takes [far less work](benchmarks.md#without-a-graphics-card) than WebGL in software.
`createChart(box, { renderer: 'canvas' })` or `'webgl2'` chooses one, and `chart.renderer` says which is
in use. A browser that hides its graphics card counts as having one.

Up to four charts have a WebGL context of their own; more share one, because a browser takes contexts away
when a page has too many. A frame is drawn only when something changed, and none while the chart is out
of sight. `destroy()` takes the chart off the page and lets go of everything.
