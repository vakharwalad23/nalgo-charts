# Importer

The importer turns an indicator written in Pine Script version 5 or 6 into the indicator language of
nalgo-charts. It reads the text and writes a new one. It never runs Pine Script, and it needs no
network and no account.

Import only scripts you have the right to use. Many published scripts carry a license or belong to
their author, and a translation is still their work.

Pine Script and TradingView are trademarks of TradingView, Inc. This project is not affiliated with or
endorsed by them.

## Use

The importer is the `import` feature of the Rust crate:

```rust
use nalgo_charts::import::translate;

let script = r#"//@version=5
indicator("Fast and slow", overlay=true)
fast = ta.ema(close, input.int(10, "Fast", minval=1))
slow = ta.ema(close, 30)
plot(fast, "Fast", color=color.orange)
plot(slow, "Slow")
label.new(bar_index, high, "Here")
"#;

let done = translate(script);
assert!(done.text.starts_with("indicator \"Fast and slow\"\noverlay\n"));
assert_eq!(done.dropped[0].what, "label.new");
assert_eq!(done.dropped[0].line, 7);
```

`text` is an indicator that always parses. `dropped` lists what was left out, with its line, its column
and the reason; the same places hold a comment in `text`. What depends on something left out is left
out too, so no plot stands on a missing part.

## What it reads

| Part | Read |
|---|---|
| Inputs | `input`, `input.int`, `input.float`, `input.bool`, `input.string`, `input.source`, `input.color`, with bounds, steps and options |
| State | `var`, `:=`, `+=` and the like, `x[n]`, tuples |
| Control | `if`, `switch`, the ternary, `for` with fixed bounds, functions of your own |
| Averages | `ta.sma`, `ta.ema`, `ta.rma`, `ta.wma`, `ta.hma`, `ta.vwma`, `ta.vwap`, `ta.linreg` |
| Oscillators | `ta.rsi`, `ta.macd`, `ta.stoch`, `ta.cci`, `ta.mfi`, `ta.wpr`, `ta.mom`, `ta.roc`, `ta.dmi`, `ta.obv`, `ta.accdist` |
| Ranges | `ta.tr`, `ta.atr`, `ta.bb`, `ta.kc`, `ta.supertrend`, `ta.sar`, `ta.stdev`, `ta.variance`, `ta.range` |
| Windows | `ta.highest`, `ta.lowest`, `ta.highestbars`, `ta.lowestbars`, `ta.pivothigh`, `ta.pivotlow`, `ta.change`, `ta.cum`, `ta.correlation`, `ta.rising`, `ta.falling`, `math.sum` |
| Events | `ta.crossover`, `ta.crossunder`, `ta.cross`, `ta.barssince`, `ta.valuewhen` |
| Numbers | `math.abs`, `max`, `min`, `avg`, `sign`, `round`, `floor`, `ceil`, `sqrt`, `pow`, `exp`, `log`, `log10`, `pi`, `e`; `nz`, `na`, `fixnan`, `int`, `float`, `bool` |
| Longer bars | `request.security` on the chart's own symbol |
| Drawing | `plot`, `hline`, `fill`, `plotshape`, `plotchar`, `bgcolor`, colors |

Left out are lines, labels, boxes and tables, arrays, maps and matrices, text functions, `while` loops,
`varip`, other symbols, alerts, and everything about orders. A `strategy()` script is read as an
indicator without its orders.

## Where the rules differ

- `ta.cci` and `ta.mfi` read only `hlc3`, and `ta.dmi` needs both lengths to be the same.
- `ta.vwap` starts again with each session. Its anchor and bands are left out.
- `ta.highestbars` and `ta.lowestbars` read only `high` and `low`. When some bars share the extreme, the
  newest one counts.
- A pivot is at least as far out as the bars before it, and further out than the bars after it.
- `ta.atr`, `ta.supertrend`, `ta.sar` and other values that build on their last one can differ over
  the first bars, until their start no longer matters.
- `request.security` with `lookahead_on` is read only one or more bars back, such as `high[1]`, since
  the running bar would show the future.
- A timeframe chosen in an input is fixed to its default.
- Plots stay on their own bar, without an `offset`.

[provenance.md](provenance.md) says how this is tested.
