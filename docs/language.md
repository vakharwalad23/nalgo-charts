# Indicator language

An indicator is a short text. It reads the bars of the chart it is put on and says what to draw. The
same text gives the same values in Rust, on the web and in Flutter.

The first half of this page teaches the language. The reference at the end is generated from the
checker's own catalog, so it always matches what the checker accepts. A test checks every example.

## A first indicator

```nsl
indicator "RSI with levels"
pane

input length = 14 min 2 max 200

let r = rsi(chart.close, length)

plot r "RSI" color purple
hline 70 "Upper" color grey style dashed
hline 30 "Lower" color grey style dashed
fill "Upper", "Lower" color purple opacity 10%
marker crosses_above(r, 30) "Up" shape triangle_up at below color green
```

- `indicator` names it. `overlay` draws on the price pane, `pane` in a pane of its own (the default).
- `input` is a value the user can change within its bounds. Its type follows the default.
- `let` names a value. `chart` is the chart's own bars, so `chart.close` is the close of each bar.
- `plot`, `hline`, `fill`, `marker` and `background` draw.

Line breaks and indentation carry no meaning. A comment starts with `#`.

## Values and types

| Type | Written as | Notes |
|---|---|---|
| number | `12`, `0.5`, `1_000_000` | |
| percent | `2%`, `0.25%` | a fraction: `2%` is 0.02 |
| bool | `true`, `false`, comparisons | |
| time | `09:20`, `15:15:30` | exchange time |
| duration | `30s`, `5m`, `2h`, `1d`, `1w` | |
| date | `2026-10-27` | exchange date |
| text | `"text"` | `\"`, `\\` and `\n` escapes |
| color | `#26a69a`, `green` | |

Units are checked before anything runs. `number * percent` is a number, `percent + percent` is a
percent, and comparing a percent with a number is an error.

A value that does not exist yet is `na`, such as an average before it has enough bars. Arithmetic with
`na` gives `na` and every comparison with it is false. `is_na(x)` tests for it and `x ?? y` replaces it.
Division by zero gives `na`.

`x[n]` is the value of a series `n` bars ago. `if c then a else b` picks a value.

## Drawing

```nsl
indicator "Trend ribbon"
overlay

input fast = 10 min 1 max 200
input slow = 30 min 1 max 200
input up = #26a69a

let f = ema(chart.close, fast)
let s = ema(chart.close, slow)

plot f "Fast" color if f > s then up else red width 2
plot s "Slow" color grey
fill "Fast", "Slow" color if f > s then up else red opacity 8%
background crosses_above(f, s) color green opacity 10%
```

- A plot whose value is `na` leaves a gap. A percent is drawn in percent points.
- A color can change on every bar with an `if` expression, and an `input` can hold a color.
- `fill` shades between two plots or lines named by title, or between two values.

## State

```nsl
indicator "Rising closes"
pane

var run = 0

on bar chart
  if chart.close > chart.close[1] then
    set run = run + 1
  else
    set run = 0
  end
end

plot run "Run" style columns
```

A `var` is kept from bar to bar, and `daily` resets it at each session open. A rule runs when a bar
closes and sets vars. While a bar forms, its row is worked out on every tick and then rolled back, so a
counter does not grow on ticks and a marker on the forming bar can come and go.

## Slower bars

```nsl
indicator "Daily average"
overlay

series daily = chart every 1d

plot sma(daily.close, 5) "Five days"
```

A slower series is built from the chart's own bars. Its first bar is left out when the loaded bars
start part way through it, and it reads the last closed bar, never the forming one.

A timeframe is a whole number and a unit, up to a hundred years, or `tick`:

| Written | Bars |
|---|---|
| `tick`, `100t` | One trade, or a number of trades |
| `250ms`, `30s`, `5m`, `4h` | A fixed time from the session's open, cut at its close |
| `24h`, `36h` | A fixed time of a day or more, counted from 1970 in UTC |
| `1d`, `3d` | Trading days |
| `1w`, `1mo`, `3mo`, `1y` | Weeks from Monday, calendar months and years |

Days, weeks, months and years follow the exchange's time zone and sessions.

## Loops and functions

```nsl
indicator "Weighted sum"
pane

input n = 5 min 1 max 20

define weight(i) = n - i

var total = 0

on bar chart
  set total = 0
  for i in 0 to 4
    set total = total + weight(i) * chart.close[i]
  end
end

plot total "Sum"
```

The bounds of a loop are constants or inputs, so no loop can run away.

<!-- reference:start (generated from the catalog) -->

## Reference (nalgo-strategy/2)

### Declarations

| Form | Meaning |
|---|---|
| `description "TEXT"` | What the script does, shown with it. |
| `input NAME = DEFAULT [min A] [max B] [step C] [choices "a", "b"]` | A value a run can change. |
| `let NAME = EXPR` | A named value, recomputed when used. |
| `define NAME(A, B) = EXPR` | A function of your own. |
| `var NAME [: TYPE] = INITIAL [daily]` | A value remembered between rules; daily resets at each open. |
| `on EVENT [when CONDITION] ... end` | A rule: statements run when the event happens and the guard holds. |

### Events

| Form | Meaning |
|---|---|
| `bar SERIES` | A bar of the series closed. |

### Statements

| Form | Meaning |
|---|---|
| `set VAR = EXPR` | Change a var. |
| `if CONDITION then ... [elif CONDITION then ...] [else ...] end` | Choose between bodies. |
| `for NAME in A to B ... end` | Run the body once per whole number from A to B, both included; A and B are constants or inputs. |

### Indicator items

| Form | Meaning |
|---|---|
| `indicator "NAME"` | First line of an indicator; `chart` is the chart's series. |
| `overlay \| pane` | Draw on the price pane or in a pane of its own (pane when absent). |
| `series NAME = chart every TIMEFRAME` | Bars of the chart's instrument at a longer timeframe, a whole multiple of the chart's. |
| `input NAME = #rrggbb` | A color the user can change. |
| `plot EXPR "TITLE" [color COLOR] [width 1-4] [style line\|step\|histogram\|columns\|circles\|area\|crosses] [precision N]` | Draw a value on every bar; na leaves a gap. |
| `hline VALUE "TITLE" [color COLOR] [style solid\|dashed\|dotted]` | A horizontal line at a constant or input. |
| `fill EDGE, EDGE [color COLOR] [opacity P%]` | Shade between two plots or lines (by title) or values. |
| `marker CONDITION "TEXT" [shape triangle_up\|triangle_down\|circle\|square\|cross\|label] [at above\|below\|value EXPR] [color COLOR]` | Mark the bars where the condition holds. |
| `background CONDITION [color COLOR] [opacity P%]` | Tint the bars where the condition holds. |
| `#rrggbb \| gold \| blue \| purple \| orange \| teal \| grey \| green \| red` | Colors; a color can come from an if expression. |

### Bar fields

| Form | Meaning |
|---|---|
| `open` | Open price of the bar. |
| `high` | Highest price of the bar. |
| `low` | Lowest price of the bar. |
| `close` | Close price of the bar. |
| `volume` | Traded quantity in the bar. |
| `oi` | Open interest at the bar close (derivatives); na when not reported. |
| `hl2` | (high + low) / 2. |
| `hlc3` | (high + low + close) / 3. |
| `ohlc4` | (open + high + low + close) / 4. |
| `time` | Time of day the bar opened, in exchange time. |

### Words

Reserved words (not usable as names): `strategy`, `description`, `capital`, `product`, `input`, `instrument`, `future`, `option`, `universe`, `series`, `let`, `define`, `var`, `schedule`, `risk`, `end`, `on`, `when`, `if`, `then`, `elif`, `else`, `for`, `in`, `buy`, `sell`, `exit`, `cancel`, `modify`, `protect`, `resolve`, `set`, `notify`, `stop_entries`, `stop_strategy`, `and`, `or`, `not`, `true`, `false`, `na`, `all`, `any`, `mon`, `tue`, `wed`, `thu`, `fri`, `sat`, `sun`, `as`, `group`, `all_or_none`, `validity`, `after`, `cancel_after`, `stop_loss`, `target`, `trail`, `exit_at`, `on_close`, `tag`, `lots`, `units`, `value`, `market`, `limit`, `stop`, `points`, `at`, `follow`.

Var types: `number`, `percent`, `bool`, `time`, `duration`, `date`, `text`.

### Functions

#### Moving averages

| Function | Parameters | Returns | Warm-up | Meaning | Example |
|---|---|---|---|---|---|
| `sma(x, n)` | x: number; n: bars | same as the first argument | n | Simple moving average of x over the last n bars. | `sma(bars.close, 20)` |
| `ema(x, n)` | x: number; n: bars | same as the first argument | n (3n to settle) | Exponential moving average of x with smoothing 2 / (n + 1), seeded with the first n-bar simple average. | `ema(bars.close, 9)` |
| `wma(x, n)` | x: number; n: bars | same as the first argument | n | Linearly weighted moving average of x over n bars, the newest bar weighted n. | `wma(bars.close, 10)` |
| `rma(x, n)` | x: number; n: bars | same as the first argument | n (3n to settle) | Wilder's smoothed average of x (smoothing 1 / n), as used by RSI and ATR. | `rma(bars.close, 14)` |
| `dema(x, n)` | x: number; n: bars | same as the first argument | 2n - 1 (3n to settle) | Double exponential moving average: 2 * ema(x, n) - ema(ema(x, n), n). | `dema(bars.close, 20)` |
| `tema(x, n)` | x: number; n: bars | same as the first argument | 3n - 2 (3n to settle) | Triple exponential moving average: 3 * e1 - 3 * e2 + e3 of nested EMAs. | `tema(bars.close, 20)` |
| `hma(x, n)` | x: number; n: bars | same as the first argument | n + sqrt(n) - 1 | Hull moving average: wma(2 * wma(x, n / 2) - wma(x, n), sqrt(n)). | `hma(bars.close, 21)` |
| `vwma(series, n)` | series: series; n: bars | number | n | Volume weighted moving average of the close over n bars. | `vwma(bars, 20)` |

#### Oscillators

| Function | Parameters | Returns | Warm-up | Meaning | Example |
|---|---|---|---|---|---|
| `rsi(x, [n])` | x: number; n: bars = 14 | number | n + 1 (3n to settle) | Relative strength index from 0 to 100 with Wilder smoothing. | `rsi(bars.close, 14)` |
| `macd(x, [fast], [slow], [signal])` | x: number; fast: bars = 12; slow: bars = 26; signal: bars = 9 | record: line, signal, hist | slow + signal - 1 | MACD: line = ema(x, fast) - ema(x, slow), signal = ema(line, signal), hist = line - signal. | `macd(bars.close).hist` |
| `stoch(series, [k], [d], [smooth])` | series: series; k: bars = 14; d: bars = 3; smooth: bars = 3 | record: k, d | k + smooth + d - 2 | Stochastic oscillator: k is the smoothed position of the close in the k-bar range (0 to 100), d is its d-bar average. | `stoch(bars).k` |
| `stoch_rsi(x, [rsi_n], [n], [k], [d])` | x: number; rsi_n: bars = 14; n: bars = 14; k: bars = 3; d: bars = 3 | record: k, d | rsi_n + n + k + d - 2 (3 rsi_n to settle) | Stochastic RSI: the stochastic of rsi(x, rsi_n) over n bars, smoothed by k, with a d-bar signal. | `stoch_rsi(bars.close).k` |
| `cci(series, [n])` | series: series; n: bars = 20 | number | n | Commodity channel index of the typical price over n bars. | `cci(bars, 20)` |
| `roc(x, n)` | x: number; n: bars | percent | n + 1 | Rate of change: x against x n bars ago, as a percent. | `roc(bars.close, 10)` |
| `mom(x, n)` | x: number; n: bars | same as the first argument | n + 1 | Momentum: x minus x n bars ago. | `mom(bars.close, 10)` |
| `willr(series, [n])` | series: series; n: bars = 14 | number | n | Williams %R from -100 to 0: where the close sits in the n-bar range. | `willr(bars, 14)` |
| `mfi(series, [n])` | series: series; n: bars = 14 | number | n + 1 | Money flow index from 0 to 100: a volume weighted RSI of the typical price. | `mfi(bars, 14)` |
| `adx(series, [n])` | series: series; n: bars = 14 | record: adx, plus_di, minus_di | 2n (3n to settle) | Average directional index with the +DI and -DI lines, Wilder smoothing. | `adx(bars, 14).adx` |
| `aroon(series, [n])` | series: series; n: bars = 25 | record: up, down, oscillator | n + 1 | Aroon up and down from 0 to 100 (bars since the n-bar high and low) and their difference. | `aroon(bars, 25).up` |

#### Volatility and bands

| Function | Parameters | Returns | Warm-up | Meaning | Example |
|---|---|---|---|---|---|
| `atr(series, [n])` | series: series; n: bars = 14 | number | n + 1 (3n to settle) | Average true range over n bars, Wilder smoothing. | `atr(bars, 14)` |
| `tr(series)` | series: series | number | 2 | True range: the largest of high - low, \|high - previous close\| and \|low - previous close\|. | `tr(bars)` |
| `natr(series, [n])` | series: series; n: bars = 14 | percent | n + 1 (3n to settle) | Normalized ATR: atr(series, n) as a percent of the close. | `natr(bars, 14)` |
| `stdev(x, n)` | x: number; n: bars | same as the first argument | n | Population standard deviation of x over n bars. | `stdev(bars.close, 20)` |
| `variance(x, n)` | x: number; n: bars | number | n | Population variance of x over n bars. | `variance(bars.close, 20)` |
| `bbands(x, [n], [mult])` | x: number; n: bars = 20; mult: constant = 2 | record: upper, middle, lower, width, percent_b | n | Bollinger bands: middle = sma(x, n), upper and lower = middle +- mult * stdev; width = (upper - lower) / middle; percent_b = (x - lower) / (upper - lower). | `bbands(bars.close, 20, 2).upper` |
| `keltner(series, [n], [mult], [atr_n])` | series: series; n: bars = 20; mult: constant = 2; atr_n: bars = 10 | record: upper, middle, lower | max(n, atr_n + 1) | Keltner channels: middle = ema(close, n), upper and lower = middle +- mult * atr(series, atr_n). | `keltner(bars).lower` |
| `donchian(series, [n])` | series: series; n: bars = 20 | record: upper, middle, lower | n | Donchian channels: highest high and lowest low of n bars (this bar included) and their midpoint. | `donchian(bars, 20).upper` |

#### Trend

| Function | Parameters | Returns | Warm-up | Meaning | Example |
|---|---|---|---|---|---|
| `supertrend(series, [n], [mult])` | series: series; n: bars = 10; mult: constant = 3 | record: line, direction | n + 1 | SuperTrend: line is the trailing band, direction is 1 in an uptrend and -1 in a downtrend. | `supertrend(bars, 10, 3).direction` |
| `psar(series, [start], [step], [max])` | series: series; start: constant = 0.02; step: constant = 0.02; max: constant = 0.2 | number | 2 | Parabolic SAR stop and reverse level. | `psar(bars)` |
| `ichimoku(series, [tenkan], [kijun], [senkou])` | series: series; tenkan: bars = 9; kijun: bars = 26; senkou: bars = 52 | record: tenkan, kijun, span_a, span_b | senkou + kijun | Ichimoku lines; span_a and span_b are the cloud at this bar (computed kijun bars ago), so nothing reads ahead. The lagging span is close[kijun]. | `ichimoku(bars).tenkan` |
| `linreg(x, n)` | x: number; n: bars | same as the first argument | n | Least squares line of x over n bars, read at this bar. | `linreg(bars.close, 20)` |
| `linreg_slope(x, n)` | x: number; n: bars | number | n | Slope per bar of the least squares line of x over n bars. | `linreg_slope(bars.close, 20)` |

#### Volume

| Function | Parameters | Returns | Warm-up | Meaning | Example |
|---|---|---|---|---|---|
| `vwap(series)` | series: series | number | today's session from its open | Volume weighted average of the typical price since the session open; restarts each session. | `vwap(bars)` |
| `obv(series)` | series: series | number | 2 | On balance volume since the first bar loaded. | `obv(bars)` |
| `ad(series)` | series: series | number | 1 | Accumulation and distribution line since the first bar loaded. | `ad(bars)` |
| `cmf(series, [n])` | series: series; n: bars = 20 | number | n | Chaikin money flow over n bars, from -1 to 1. | `cmf(bars, 20)` |

#### Session levels and pivots

| Function | Parameters | Returns | Warm-up | Meaning | Example |
|---|---|---|---|---|---|
| `pivots(series, [method])` | series: series; method: choice = "classic" (classic, fibonacci, camarilla, woodie) | record: p, r1, r2, r3, s1, s2, s3 | one full session | Pivot points from the previous session's high, low and close of the series. | `pivots(bars, "camarilla").r3` |
| `session_open(series)` | series: series | number | today's session from its open | Open of the first bar of the current session. | `session_open(bars)` |
| `session_high(series)` | series: series | number | today's session from its open | Highest high of the current session's closed bars. | `session_high(bars)` |
| `session_low(series)` | series: series | number | today's session from its open | Lowest low of the current session's closed bars. | `session_low(bars)` |
| `prev_session_open(series)` | series: series | number | one full session | Open of the previous session. | `prev_session_open(bars)` |
| `prev_session_high(series)` | series: series | number | one full session | High of the previous session. | `prev_session_high(bars)` |
| `prev_session_low(series)` | series: series | number | one full session | Low of the previous session. | `prev_session_low(bars)` |
| `prev_session_close(series)` | series: series | number | one full session | Close of the previous session. | `prev_session_close(bars)` |
| `range_high(series, first)` | series: series; first: duration | number | today's session from its open | Opening range high: the highest high of the bars in the first part of the session; na until that part is over. | `range_high(bars, 15m)` |
| `range_low(series, first)` | series: series; first: duration | number | today's session from its open | Opening range low: the lowest low of the bars in the first part of the session; na until that part is over. | `range_low(bars, 15m)` |
| `gap_pct(series)` | series: series | percent | one full session | Gap of today's open from the previous session's close, as a percent. | `gap_pct(bars)` |

#### Candles

| Function | Parameters | Returns | Warm-up | Meaning | Example |
|---|---|---|---|---|---|
| `ha(series)` | series: series | record: open, high, low, close | 1 | Heikin-Ashi candle of the bar. | `ha(bars).close` |
| `doji(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 1 | The body is at most a tenth of the range. | `doji(bars)` |
| `hammer(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 1 | Small body in the upper third with a lower shadow at least twice the body. | `hammer(bars)` |
| `inverted_hammer(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 1 | Small body in the lower third with an upper shadow at least twice the body. | `inverted_hammer(bars)` |
| `shooting_star(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 2 | An inverted hammer after a rising close. | `shooting_star(bars)` |
| `hanging_man(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 2 | A hammer after a rising close. | `hanging_man(bars)` |
| `bullish_engulfing(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 2 | A rising bar whose body covers the previous falling bar's body. | `bullish_engulfing(bars)` |
| `bearish_engulfing(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 2 | A falling bar whose body covers the previous rising bar's body. | `bearish_engulfing(bars)` |
| `bullish_harami(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 2 | A rising bar whose body sits inside the previous falling bar's body. | `bullish_harami(bars)` |
| `bearish_harami(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 2 | A falling bar whose body sits inside the previous rising bar's body. | `bearish_harami(bars)` |
| `inside_bar(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 2 | High below and low above the previous bar's. | `inside_bar(bars)` |
| `outside_bar(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 2 | High above and low below the previous bar's. | `outside_bar(bars)` |
| `marubozu(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 1 | The body is at least 95 percent of the range. | `marubozu(bars)` |
| `morning_star(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 3 | A long falling bar, a small body, then a rising bar closing above the first bar's midpoint. | `morning_star(bars)` |
| `evening_star(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 3 | A long rising bar, a small body, then a falling bar closing below the first bar's midpoint. | `evening_star(bars)` |
| `three_white_soldiers(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 3 | Three rising bars, each opening inside the previous body and closing higher. | `three_white_soldiers(bars)` |
| `three_black_crows(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 3 | Three falling bars, each opening inside the previous body and closing lower. | `three_black_crows(bars)` |
| `dragonfly_doji(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 11 | A doji with no upper shadow and a long lower shadow (TA-Lib CDLDRAGONFLYDOJI). | `dragonfly_doji(bars, profile: "adaptive")` |
| `gravestone_doji(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 11 | A doji with no lower shadow and a long upper shadow (TA-Lib CDLGRAVESTONEDOJI). | `gravestone_doji(bars)` |
| `spinning_top(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 11 | A short body with both shadows longer than the body (TA-Lib CDLSPINNINGTOP). | `spinning_top(bars)` |
| `piercing_line(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 12 | A long falling bar, then a long rising bar opening below its low and closing above its body's midpoint (TA-Lib CDLPIERCING). | `piercing_line(bars, trend: "sma50")` |
| `dark_cloud_cover(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 12 | A long rising bar, then a falling bar opening above its high and closing below its body's midpoint (TA-Lib CDLDARKCLOUDCOVER). | `dark_cloud_cover(bars)` |
| `tweezer_top(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 12 | A rising bar, then a falling bar with an equal high (within 5 percent of the 5-bar average range). | `tweezer_top(bars)` |
| `tweezer_bottom(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 12 | A falling bar, then a rising bar with an equal low (within 5 percent of the 5-bar average range). | `tweezer_bottom(bars)` |
| `bullish_kicker(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 12 | A falling marubozu, then a rising marubozu gapping above its high (TA-Lib CDLKICKING). | `bullish_kicker(bars)` |
| `bearish_kicker(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 12 | A rising marubozu, then a falling marubozu gapping below its low (TA-Lib CDLKICKING). | `bearish_kicker(bars)` |
| `three_inside_up(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 13 | A bullish harami confirmed by a rising bar closing above the first bar's open (TA-Lib CDL3INSIDE). | `three_inside_up(bars)` |
| `three_inside_down(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 13 | A bearish harami confirmed by a falling bar closing below the first bar's open (TA-Lib CDL3INSIDE). | `three_inside_down(bars)` |
| `three_outside_up(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 13 | A bullish engulfing followed by a higher close (TA-Lib CDL3OUTSIDE). | `three_outside_up(bars)` |
| `three_outside_down(series, [trend], [profile], [within], [source])` | series: series; trend: choice = "none" (none, sma50, sma50_200); profile: choice = "classic" (classic, adaptive); within: choice = "any" (any, session); source: choice = "candles" (candles, heikin_ashi) | bool | 13 | A bearish engulfing followed by a lower close (TA-Lib CDL3OUTSIDE). | `three_outside_down(bars)` |
| `chart_pattern(series, [kind], [scale], [breakout_on], [volume], [min_quality], [id], [kinds])` | series: series; kind: choice = "double_top" (double_top, double_bottom, triple_top, triple_bottom, head_and_shoulders, inverse_head_and_shoulders, rectangle, ascending_triangle, descending_triangle, symmetric_triangle, broadening_triangle, rising_wedge, falling_wedge, ascending_channel, descending_channel, bull_flag, bear_flag, bull_pennant, bear_pennant, all); scale: choice = "medium" (small, medium, large); breakout_on: choice = "close" (close, touch); volume: choice = "any" (any, confirmed); min_quality: constant = 1; id: constant = 0; kinds: constant = 0 | record: event, stage, direction, expected, breakout, target, invalidation, quality, id, kind | 15 (500 to find the largest patterns) | A chart pattern on zigzag pivots of the given scale (small 1.5 ATR, medium 3, large 6). event is the stage reached on this bar (0 none, 1 forming, 2 breakout, 3 failed, 4 target, 5 invalidated, 6 expired); the other fields describe that pattern, or the best one still live: stage, direction (the breakout way once broken, else the expected one: 1 up, -1 down, 0 either), expected (the way the pattern points), breakout level, measured target, invalidation level, quality (1 to 10), id and kind (1 for double_top on, in the order of the kind list). kind "all" reports every pattern; kinds, when above 0, reports the patterns whose bits it sets (bit 0 double_top, in list order). The detector always looks for every pattern, so overlapping shapes resolve as on the chart. | `chart_pattern(bars, "double_top", scale: "large").event == 2` |

#### Series operations

| Function | Parameters | Returns | Warm-up | Meaning | Example |
|---|---|---|---|---|---|
| `crosses_above(a, b)` | a: number; b: number | bool | 2 | a was at or below b on the previous update and is above it now. | `crosses_above(ema(bars.close, 9), ema(bars.close, 21))` |
| `crosses_below(a, b)` | a: number; b: number | bool | 2 | a was at or above b on the previous update and is below it now. | `crosses_below(bars.close, vwap(bars))` |
| `crosses(a, b)` | a: number; b: number | bool | 2 | a crossed b in either direction on this update. | `crosses(rsi(bars.close), 50)` |
| `rising(x, [n])` | x: number; n: bars = 1 | bool | n + 1 | x rose on each of the last n updates. | `rising(bars.close, 3)` |
| `falling(x, [n])` | x: number; n: bars = 1 | bool | n + 1 | x fell on each of the last n updates. | `falling(bars.close, 3)` |
| `highest(x, n)` | x: number; n: bars | same as the first argument | n | Highest x of the last n updates, this one included. | `highest(bars.high, 20)` |
| `lowest(x, n)` | x: number; n: bars | same as the first argument | n | Lowest x of the last n updates, this one included. | `lowest(bars.low, 20)` |
| `bars_since(condition)` | condition: bool | number | until it first holds | Updates since the condition last held (0 when it holds now); na before it ever held. | `bars_since(crosses_above(bars.close, vwap(bars)))` |
| `count(condition, n)` | condition: bool; n: bars | number | n | How many of the last n updates the condition held. | `count(bars.close > bars.open, 5)` |
| `sum(x, n)` | x: number; n: bars | same as the first argument | n | Sum of x over the last n updates. | `sum(bars.volume, 10)` |
| `change(x, [n])` | x: number; n: bars = 1 | same as the first argument | n + 1 | x minus x n updates ago. | `change(bars.close)` |
| `change_pct(x, [n])` | x: number; n: bars = 1 | percent | n + 1 | Change of x over n updates as a percent of the older value. | `change_pct(daily.close, 20)` |
| `value_when(condition, x, [k])` | condition: bool; x: number; k: bars = 0 | number | until it holds | x at the kth most recent update where the condition held (0 is the latest). | `value_when(crosses_above(bars.close, vwap(bars)), bars.low)` |
| `cum(x)` | x: number | same as the first argument | 1 | Running sum of x since the first bar loaded. | `cum(bars.volume)` |
| `correlation(a, b, n)` | a: number; b: number; n: bars | number | n | Pearson correlation of a and b over n updates, from -1 to 1. | `correlation(a_bars.close, b_bars.close, 50)` |
| `zscore(x, n)` | x: number; n: bars | number | n | How many standard deviations x is from its n-bar average. | `zscore(bars.close, 20)` |

#### Math

| Function | Parameters | Returns | Warm-up | Meaning | Example |
|---|---|---|---|---|---|
| `abs(x)` | x: number | same as the first argument | - | Absolute value. | `abs(change(bars.close))` |
| `min(a, b, ...)` | a: number; b: number | same as the first argument | - | Smallest of the values; na when any is na. | `min(bars.low, ema(bars.close, 20))` |
| `max(a, b, ...)` | a: number; b: number | same as the first argument | - | Largest of the values; na when any is na. | `max(peak, bars.high)` |
| `round(x, [digits])` | x: number; digits: constant = 0 | same as the first argument | - | Rounds half away from zero to the given decimal digits. | `round(bars.close, 1)` |
| `floor(x)` | x: number | same as the first argument | - | Largest whole number at or below x. | `floor(x / 50)` |
| `ceil(x)` | x: number | same as the first argument | - | Smallest whole number at or above x. | `ceil(x / 50)` |
| `sqrt(x)` | x: number | number | - | Square root; na below zero. | `sqrt(n)` |
| `log(x)` | x: number | number | - | Natural logarithm; na at or below zero. | `log(bars.close)` |
| `log10(x)` | x: number | number | - | Base 10 logarithm; na at or below zero. | `log10(x)` |
| `exp(x)` | x: number | number | - | e to the power x. | `exp(x)` |
| `pow(x, power)` | x: number; power: number | number | - | x to the power given. | `pow(x, 2)` |
| `clamp(x, low, high)` | x: number; low: number; high: number | same as the first argument | - | x limited to the range from low to high. | `clamp(x, 1, 10)` |
| `sign(x)` | x: number | number | - | 1, 0 or -1 by the sign of x. | `sign(change(bars.close))` |
| `is_na(value)` | value: any | bool | - | Whether the value is missing. | `is_na(ema(bars.close, 200))` |

#### Time and calendar

| Function | Parameters | Returns | Warm-up | Meaning | Example |
|---|---|---|---|---|---|
| `now()` | none | time | - | Exchange time of day now. | `now()` |
| `today()` | none | date | - | Exchange date today. | `today()` |
| `day_of_week()` | none | number | - | Weekday today, Monday 1 to Sunday 7; compare with mon to sun. | `day_of_week()` |
| `day_of_month()` | none | number | - | Day of the month, from 1. | `day_of_month()` |
| `month()` | none | number | - | Month, January 1 to December 12. | `month()` |
| `minutes_since_open()` | none | number | - | Minutes since today's session open. | `minutes_since_open()` |
| `minutes_to_close()` | none | number | - | Minutes until today's session close. | `minutes_to_close()` |
| `open()` | none | time | - | Today's session open time; special sessions included. | `open()` |
| `close()` | none | time | - | Today's session close time. | `close()` |

### Diagnostics

| Code | Severity | Meaning |
|---|---|---|
| `chained_comparison` | error | Comparisons are chained, such as `a < b < c`; join them with `and`. |
| `cyclic_definition` | error | A let is defined in terms of itself. |
| `duplicate_argument` | error | A named argument is given twice. |
| `duplicate_first_line` | error | A second `indicator` or `strategy` line. |
| `duplicate_name` | error | A name is declared twice. |
| `duplicate_option` | error | An option is given twice. |
| `duplicate_setting` | error | A setting is given twice. |
| `duplicate_title` | error | Two plots or lines of an indicator share a title. |
| `input_bound` | error | An input's min, max or step is not a literal of its type. |
| `input_not_a_choice` | error | A run gives an input a value outside its choices. |
| `input_out_of_range` | error | A run gives an input a value outside its min and max. |
| `input_type` | error | A run gives an input a value of another type. |
| `invalid_color` | error | A color that is not #rrggbb or a palette name. |
| `invalid_date` | error | A date that is not YYYY-MM-DD or does not exist. |
| `invalid_duration` | error | A duration that is zero or not a whole number of units. |
| `invalid_escape` | error | An unknown escape in a string. |
| `invalid_name` | error | A name that is not lowercase letters, digits and underscores starting with a letter. |
| `invalid_number` | error | A number that cannot be read. |
| `invalid_time` | error | A time of day that is not HH:MM or HH:MM:SS within the day. |
| `invalid_timeframe` | error | A timeframe whose number is 0 or whose bars are longer than a hundred years. |
| `loop_bound_unknown` | error | A counted loop end or a history offset in a loop that is not a whole constant or input. |
| `loop_too_long` | error | A counted loop runs more times than the limit allows. |
| `missing_argument` | error | A required argument is missing. |
| `needs_field` | error | A series or record is used where a value is expected; read a field. |
| `needs_intraday_series` | error | A session function on a day, week or month series. |
| `needs_series` | error | History or an indicator on a value that does not come from a series. |
| `needs_series_name` | error | A series name is expected here. |
| `no_plots` | warning | An indicator that draws nothing. |
| `not_a_function` | error | A name that is not a function is called. |
| `not_a_source` | error | A series is built from something that is not a source of bars. |
| `not_a_value` | error | A function is used as a value. |
| `not_a_var` | error | `set` names something that is not a var. |
| `not_constant` | error | A value that must be fixed for the run (a length, a choice) depends on the market. |
| `out_of_range` | error | A value outside what the setting accepts. |
| `percent_vs_number` | error | A percent and a number are mixed where the unit matters. |
| `positional_after_named` | error | A positional argument after a named one. |
| `recursive_define` | error | A function calls itself. |
| `reserved_word` | error | A keyword is used as a name. |
| `shadows_builtin` | error | A name hides a built-in function. |
| `timeframe_below_chart` | error | A series of the chart with a timeframe shorter than the chart's. |
| `timeframe_not_multiple` | error | A series of the chart whose timeframe is not a whole multiple of the chart's. |
| `too_complex` | error | Nested lets and functions expand to more expressions than allowed. |
| `too_deep` | error | Expressions or blocks are nested deeper than allowed. |
| `too_large` | error | A history length or count above the limit. |
| `too_long` | error | The text is longer than allowed. |
| `too_many` | error | More rules, series, inputs, vars or drawings than allowed. |
| `too_many_arguments` | error | More arguments than the function takes. |
| `type_mismatch` | error | A value of the wrong type. |
| `unclosed_block` | error | A block without its `end`. |
| `unclosed_string` | error | A string without its closing quote. |
| `uneven_clocks` | warning | A rule compares series of different timeframes; the slower one is read at its last close. |
| `unexpected_character` | error | A character the language does not use. |
| `unexpected_token` | error | Something unexpected at this place. |
| `unknown_argument` | error | A named argument the function does not take. |
| `unknown_choice` | error | A text argument outside the function's choices. |
| `unknown_event` | error | A word after `on` that is not an event. |
| `unknown_field` | error | A field a series or record does not have. |
| `unknown_function` | error | A call to a function that does not exist. |
| `unknown_input` | error | A run gives a value for an input the script does not declare. |
| `unknown_name` | error | A name that is not declared. |
| `unknown_option` | error | An option word a drawing item does not take. |
| `unknown_plot` | error | A plot or line title that nothing draws. |
| `unknown_series` | error | A series name that is not declared. |
| `unknown_statement` | error | A line that does not start a statement. |
| `unknown_type` | error | A var type that does not exist. |
| `unused_name` | warning | A declaration nothing uses. |
| `var_needs_type` | error | A var starting at na without a type. |
| `warmup_too_long` | error | A series needs more history than the host keeps. |
| `wrong_argument_count` | error | A call with the wrong number of arguments. |

### Limits

| Limit | Value |
|---|---|
| Source text | 65536 bytes |
| Rules | 100 |
| Series | 20 |
| Bars of history one expression reads | 5000 |
| Values in the stored tree | 5000 |
| Inputs | 50 |
| Vars | 100 |
| Plots, lines, fills, markers and backgrounds | 32 |
| Passes of one loop | 500 |

<!-- reference:end -->
