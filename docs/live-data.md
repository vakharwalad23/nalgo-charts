# Live data

The chart opens no connection. The app gets bars and trades from wherever it likes and hands them over.
Times are UTC milliseconds since 1970, and `DateTime` in Flutter.

| What arrives | Web, React Native | Flutter | Rust |
|---|---|---|---|
| all bars | `load(bars)` | `load(bars)` | `load(bars, last_forming)` |
| a trade | `tick(time, price, volume)` | `tick(time, price, volume)` | `tick(ms, price, volume)` |
| the newest bar again, or the next | `update(bar)` | `update(bar)` | `catch_up(bars, last_forming)` |
| the newest bars after a gap | `update(bars)` | `catchUp(bars)` | `catch_up(bars, last_forming)` |
| older bars | `prepend(bars)` | `prepend(bars)` | `prepend(bars)` |

## Trades or bars

A feed of trades goes to `tick`. The chart builds the bars itself, opens the next one on time, and glides to
the new price. Every trade counts for volume, highs and alerts; the screen shows one frame for all that came
since the last.

A feed of bars goes to `update`. Send the running bar as often as it changes. A closed bar and the first
state of the next one may come in one call.

Do not load all bars again for a trade. It works, but costs a load each time and cuts off the glide.

## The last bar

`lastForming` says whether the newest bar is still open. It is by default, so the next trade goes on in it.
Say `false` when a market is closed: then the bar counts for indicators and patterns at once.

## Older bars

The event `needHistory` comes when the view nears the oldest bar. Load older ones and prepend them; the
reader's place stays. Wait for one answer before asking again, and stop when there are no more:

```js
let oldest = bars[0].time
let asking = false
chart.on('needHistory', async () => {
  if (asking) return
  asking = true
  const older = await loadBarsBefore(oldest)
  if (older.length > 0) {
    chart.prepend(older)
    oldest = older[0].time
    asking = false
  }
})
```

## A lost connection

After a gap load the bars since the last trade and hand them to `update`, or `catchUp` in Flutter. It answers
`false` when the bars do not reach back to the ones on the chart. Load all of them anew then: a chart that
hides a gap would show wrong indicators.

```js
socket.addEventListener('open', async () => {
  const missed = await loadBarsSince(lastSeen)
  if (!chart.update(missed)) chart.load(await loadBars())
})
```

## Other symbols, quotes and orders

`compare.tick` sends a trade of a compared symbol, `quote` the bid, the ask and the previous close, and
`trading.setLines` the orders to show. [Plugins](plugins.md) and the pages of the hosts tell more.

## Many bars

On the web, in Flutter and in React Native bars may be numbers in a row, six per bar: time, open, high, low, close, volume.
That spares reading an object for each. [Benchmarks](benchmarks.md) has the time to load 200,000 bars this
way, the most a chart there holds.
