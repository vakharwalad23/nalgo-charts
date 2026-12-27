# Theming

A theme holds the eight colors everything is drawn in. A look holds the rest: single colors over the theme,
grid, axis, labels, legend, text size. Both can change at any time, and what is left out keeps its default.

## The theme

| Color | Used for |
|---|---|
| background | behind the chart |
| grid | grid lines and pane borders |
| text, muted | main and secondary text |
| up, down | rising and falling bars |
| accent | selections, session bands |
| line | the crosshair |

On the web a color is any CSS color, and `'dark'` or `'light'` names a whole theme:

```js
chart.apply({ theme: 'light' })
chart.apply({ theme: { background: 'white', up: '#0072b2', down: '#d55e00' } }) // over the dark one
```

In Flutter:

```dart
chart.theme(ChartTheme.light);
chart.theme(const ChartTheme(up: Color(0xff0072b2), down: Color(0xffd55e00)));
```

In Rust:

```rust
use nalgo_charts::Chart;
use nalgo_charts::paint::Rgba;

let mut chart = Chart::new("5m", 300_000);
chart.theme.up = Rgba::rgb(0x00, 0x72, 0xb2);
chart.touch();
```

To follow the setting of the system, apply a theme when it changes:

```js
const dark = matchMedia('(prefers-color-scheme: dark)')
const follow = () => chart.apply({ theme: dark.matches ? 'dark' : 'light' })
dark.addEventListener('change', follow)
follow()
```

## The look

The same document works on every platform: `look` in the options of the web chart, `chart.look({...})` in
Flutter, and `Look::from_json` with `Chart::set_look` in Rust.

```json
{
  "colors": { "up_border": "#0b5d2c", "crosshair": "#8a93a0", "line": "#2a62d8" },
  "borders": true,
  "crosshair": "dotted",
  "grid": { "horizontal": true, "vertical": false, "style": "dashed" },
  "axis": { "left": true },
  "labels": { "high_low": true, "bid_ask": true },
  "legend": { "volume": false },
  "unit": { "prefix": "EUR ", "decimals": 2 },
  "text": 12,
  "watermark": "ACME"
}
```

| Part | Fields |
|---|---|
| `colors`, as `#rrggbb` or `#rrggbbaa` | `up_border`, `down_border`, `up_wick`, `down_wick`, `up_volume`, `down_volume`, `line`, `crosshair`, `tag`, `tag_text`, `axis`, `session` |
| `grid` | `horizontal`, `vertical`, `sessions`, `style` |
| `axis` | `left`, `inverted`, `locked_ratio`, `price_only` |
| `labels` | `last_price`, `last_price_line`, `high_low`, `previous_close`, `bid_ask`, `bid_ask_lines`, `indicator_values`, `indicator_names`, `avoid_overlap` |
| `legend` | `prices`, `change`, `volume`, `indicators` |
| `unit` | `kind`, `rate`, `decimals`, `prefix`, `suffix`, see [prices](markets.md#prices) |
| the rest | `borders`, `wicks`, `crosshair` as `solid`, `dashed` or `dotted`, `text` in pixels, `watermark` |

```rust
use nalgo_charts::Chart;
use nalgo_charts::chart::Look;
use nalgo_charts::json::Json;

let mut chart = Chart::new("5m", 300_000);
let look = Json::parse(r#"{"grid":{"vertical":false},"text":12}"#).and_then(|doc| Look::from_json(&doc));
assert!(look.is_some_and(|look| chart.set_look(look)));
```

## Color blindness

Up and down differ in color alone by default. Blue and vermilion, as above, stay apart for most readers, and
`type: 'hollow'` tells the two apart by shape as well.

## The controls

The ready-made controls have colors of their own, see [words and colors](ui.md#words-and-colors). A chart in
them follows those until the reader picks a palette.
