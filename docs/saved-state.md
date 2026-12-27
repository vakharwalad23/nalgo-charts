# Saved state

What a reader did to a chart is one JSON document. The app stores it where it likes.

```js
chart.on('stateChanged', () => {
  localStorage.setItem('chart', JSON.stringify(chart.saveState()))
})

// Later, once the bars are loaded
const saved = localStorage.getItem('chart')
if (saved) await chart.restoreState(JSON.parse(saved))
```

```dart
chart.events.listen((event) {
  if (event is ChartStateChanged) store(jsonEncode(chart.saveState()));
});

await chart.restoreState(jsonDecode(saved) as Map<String, Object?>);
```

```rust
use nalgo_charts::json::Json;
use nalgo_charts::{Chart, with_plugins};

let mut chart = with_plugins(Chart::new("5m", 300_000));
let text = chart.save_state().to_string();
let state = Json::parse(&text).unwrap_or(Json::Null);
assert!(chart.restore_state(&state));
```

The event can come often, as while a drawing is dragged. Write at most once a second or so.

## What is in it

Drawings, indicators with their inputs, alerts, pane heights, and the settings of the volume profile, the
patterns and the shaded sessions. The state of a plugin this build does not have is kept and saved again.

[Plugins](plugins.md#saved-state) lists what is left out, such as orders, compared symbols, the theme and the
bars, and why. The app sets those itself.

## One document per symbol

Drawings and alerts belong to a symbol, indicators often to the reader. The
[ready-made controls](ui.md#what-is-saved) keep the two apart and do all of this by themselves.

## Versions

An older document can always be read by a newer release. A part that cannot be read falls back to its default
and never takes the rest with it.
