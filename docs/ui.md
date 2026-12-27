# Ready-made controls

Two optional packages put a toolbar, drawing tools, indicators with an editor, settings, looks,
replay, comparison, alerts and an order bar around the chart: `nalgo-charts-ui` for the web and
`nalgo_charts_ui` for Flutter. Both show the same controls and save the same documents, so a reader
finds their setup on either. There are none for React Native yet.

A control shows only when the engine holds its plugin. The packages call no server, and an order is only
an event for the app.

## On a web page

```bash
npm install nalgo-charts nalgo-charts-ui
```

```js
import { ChartDeck, defineChartUi, LocalChartStorage } from 'nalgo-charts-ui'

defineChartUi()
document.querySelector('nalgo-chart-deck').deck = new ChartDeck({
  source: {
    bars: async (symbol, timeframe, before) => ({ bars: await loadBars(symbol.id, timeframe, before) }),
    search: (text) => findSymbols(text),
    trades: (symbol, listener) => subscribe(symbol.id, listener),
  },
  symbol: { id: 'acme', label: 'ACME', tickSize: '0.05', zone: 'Europe/Berlin' },
  storage: new LocalChartStorage(),
  onOrder: (order) => send(order),
})
```

`<nalgo-chart-deck>` fills the size the page gives it. It is a custom element, so it works in every
framework; set `deck` as a property. `defineChartUi` is a call, so an import alone changes nothing and
works in a server render. The content security policy of the [chart](web.md) is enough: no inline script
or style is used.

## In a Flutter app

```bash
flutter pub add nalgo_charts nalgo_charts_ui
```

```dart
final deck = ChartDeck(
  source: ChartSource(
    bars: (symbol, timeframe, {before}) => loadBars(symbol.id, timeframe, before),
    search: findSymbols,
    trades: (symbol) => tradesOf(symbol.id),
  ),
  symbol: const ChartSymbol(id: 'acme', label: 'ACME', tickSize: '0.05', zone: 'Europe/Berlin'),
  storage: LocalChartStorage(folder),
  onOrder: send,
);

// Inside a MaterialApp
ChartDeckView(deck: deck);
```

Menus and dialogs need a `Navigator` and the Material localizations above the view. A `MaterialApp`
brings both. `onImage` takes a picture of the chart; without it there is no button for one.

## The source

`bars` answers with the newest bars, oldest first, and `lastForming`, which tells whether the last one is
still open. With `before` it answers with the bars older than that one, and with none when there are no
more. The answer can also hold trading sessions and time ranges to shade.

`search` finds symbols, for the symbol button and for comparisons. Without it neither shows. `trades`
calls back with each trade until it is stopped.

`deck.open(symbol)` shows another symbol, `deck.refresh()` fills in what a lost connection missed, and
`deck.retry()` loads anew. `deck.chart` is the chart itself, with everything the
[web](web.md) and [Flutter](flutter.md) pages tell of it.

## What is saved

A chart keeps two kinds of documents in its storage, as JSON text:

| Key | Holds |
|---|---|
| `nalgo-charts/setup` | timeframe, chart type, scale, look, visible parts, indicators with their inputs, own indicators, compared symbols, pane heights, drawing styles, order quantity |
| `nalgo-charts/symbol/<id>` | the drawings and alerts of one symbol |

They are written a second after the last change, and at once when the page or app goes out of sight.
`prefix` replaces `nalgo-charts`, so two charts can keep a setup each. Without a `storage` everything is
gone when the page or app closes. To keep it on a server, write the two methods of `ChartStorage`:
`read(key)` and `write(key, text)`.

A document that is broken, or from another version, is read as far as it makes sense.

## Orders

With `onOrder` the order bar shows, but not on a chart under 320 by 300 pixels, where it would leave no
room for the bars. It asks before an order at market, unless the reader turned on
one-click orders. A press on the chart prices an order, which then waits as a draft line until the reader
sends it. Each order arrives as symbol, side, kind (`market`, `limit` or `stop-limit`), quantity and
price, the last two as decimal texts.

Nothing is sent by the package. An app shows its working orders with `deck.lines`, and hears of a line that
was dragged or cancelled from the events of the chart.

## Words and colors

`words` replaces any text of the controls; `englishWords` lists them all. No text is put together from
single words, so each can be translated as a whole. Words the chart itself draws have a list of their
own, see [Markets](markets.md).

Colors come from tokens, dark or light by the setting of the system. The web element takes `theme="light"`
or `theme="dark"`; a Flutter app decides by its own theme. On both sides `colors` replaces the tokens, as in
`{ ...darkColors, accent: '#e0a030' }` or with a `ChartUiColors` of your own. The chart follows them until
the reader picks a palette.

## Keys

Menus, dialogs and every button work from the keyboard. While the chart has the focus, these come on top of
[its own keys](web.md#input):

| Key | Does |
|---|---|
| Alt+I | turns the price scale upside down |
| Alt+P, Alt+L | percent or logarithmic scale, and back |
| Shift+B, Shift+S | prices a buy or a sell with the next press |
| Escape | lets go of what is in hand, then leaves full screen |

Full screen fills the window of the browser or app, not the whole screen of the computer.

## A layout of your own

The parts can also be used one by one, each around the same deck. On the web they are elements with a
`deck` property: `nalgo-chart-toolbar`, `nalgo-chart-rail`, `nalgo-chart-drawing-bar`,
`nalgo-chart-orders`, `nalgo-chart-notes`, `nalgo-chart-status` and `nalgo-chart-pattern`. The chart is in
`deck.element`. In Flutter they are widgets under a `ChartUi`, such as `ChartToolbar`, `DrawingRail` and
`OrderBar`.
