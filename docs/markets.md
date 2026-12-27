# Any market, any language

The chart assumes no country, exchange, currency or language. The app tells it what it needs, and
every part has a plain default.

## Time

Bars and trades carry UTC milliseconds. A chart reads them in two zones:

- the reader's, for every clock on screen;
- the exchange's, for dates of bars of a day or longer, for sessions and for indicators.

A zone is a table of UTC offsets and the moments they change. The chart holds no zone data of its
own. In a browser `zoneOffsets('America/New_York')` from `zone.mjs` makes the table; in Rust the
`zones` feature adds `Zone::named`, and native libraries take names through
`nalgo_chart_set_zone_names`. Without a zone everything reads in UTC.

Sessions are pairs of an open and a close. They may run over midnight, leave weekends out and change
from day to day. A session that opens on Sunday evening for Monday belongs to Monday. Without
sessions a trading day is a date in the exchange's zone, which suits markets that never close.

## Timeframes

Any length from a millisecond to a hundred years, and bars of a number of trades. How they are
written is in [language.md](language.md#slower-bars).

- Bars shorter than a day step by a fixed time.
- Bars of days, weeks, months and years open on the exchange's calendar, from live trades too. The
  time of such a bar is any moment inside its trading day.
- In bars of trades one tick is one trade. Bars may share a millisecond, and a drawing placed on
  such bars stands on the last of them. When the last loaded bar is not full, tell the chart how many
  trades it holds with `set_trades`.

## Prices

Ticks go from 0.00000001 to 1000, and the default is 0.01. Prices may be zero or negative. If the
market takes none below zero, set the lower limit of the instrument; a line dropped past a limit
springs back and the event carries `above_upper_limit` or `below_lower_limit`. A percent change
counts from the size of the first price, so a rise is always above zero.

## Numbers and words

`Chart::set_locale`, or `nalgo_chart_locale` with a JSON document:

```json
{
  "numbers": {
    "grouping": "thousands",
    "group": ",",
    "decimal": ".",
    "short_form": "western"
  },
  "words": {
    "clock": "{hour12}:{minute} {half}",
    "open": "Open"
  }
}
```

`grouping` is `thousands`, `indian` or `none`. `short_form` is `western` (K, M, B), `indian` (K, L,
Cr) or `none`. A missing field keeps its default, and a key this build does not use is ignored.

In a browser `chartLocale('de-DE', { open: 'E' })` from `locale.mjs` fills in separators, months,
weekdays, clocks and percents from the browser's own tables, and lays the app's words over them.
Every key with its English text is in `nalgo_charts::locale::words::ALL`. Chart patterns are named
by the keys their events carry, such as `double_top`.

A currency or a rate belongs to the unit in the look document: `prefix`, `suffix`, `rate`,
`decimals`.

## Scripts

The chart's own face covers ASCII, currency signs and the separators of number formats. Any other
word is drawn by the app's text engine:

1. `nalgo_chart_render_scenes` answers with 8 among its bits.
2. `nalgo_chart_wanted_texts` lists the words with their size in device pixels.
3. The app draws each word and hands over its coverage with `nalgo_chart_supply_text`, in the order
   of the list.
4. The app builds the scenes again before it shows the frame.

A word is drawn once per size, and figures next to it take the same way as without it.
