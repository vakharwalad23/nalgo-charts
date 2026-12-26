# Plugins

The core draws bars, volume, axes, the crosshair and the legend, and handles panning and zooming.
Everything else is a plugin in a crate of its own. A chart without a plugin has none of its code and
spends no time on it.

| Feature | Plugin | What it adds |
|---|---|---|
| `renko` | `Renko` | bricks of one size in place of bars |
| `sessions` | `Sessions` | shaded and labelled time ranges |
| `volume-profile` | `VolumeProfile` | the volume by price of the bars on screen |
| `compare` | `Compares` | other symbols as lines |
| `indicators` | `Indicators` | indicators over the bars and in panes |
| `patterns` | `Patterns` | chart patterns |
| `shapes` | `Shapes` | shapes an app places itself |
| `drawings` | `Drawings` | drawing tools |
| `replay` | `Replay` | past bars shown one by one |
| `alerts` | `Alerts` | price alert lines |
| `trading` | `Trading` | order lines, click trading and trade marks |

```rust
use nalgo_charts::Chart;
use nalgo_charts::alerts::Alerts;
use nalgo_charts::volume_profile::{VolumeProfile, VolumeProfileChart};

let mut chart = Chart::new("5m", 300_000)
    .with(VolumeProfile::default())
    .with(Alerts::default());
chart.set_volume_profile(24);
```

The methods of a plugin come from a trait beside it, such as `VolumeProfileChart`. Without the plugin
they do nothing. `nalgo_charts::with_plugins(chart)` adds every plugin of the build.

## Order

Plugins stand in the order of the table, whatever order they were added in; a plugin of yours stands
after them unless its `rank` says otherwise.

- Paint: a later plugin paints over an earlier one at the same place. The places are listed below.
- A press, a hover and a key go to the last plugin first. The first that takes it keeps it from the
  others, and what no plugin takes pans the chart.
- A click that no press took goes to the first plugin first.
- A second finger, or Escape, makes a plugin let go of what it holds and take back a move half done.
  Escape ends a replay only when no plugin has a tool or a selection in hand.
- Bars go through `Renko`, then `Replay`. Alerts follow the trades themselves, so they fire on the
  market price whatever the chart shows.

## Write a plugin

A plugin implements `Plugin`. Only `id` and `hooks` are needed, and the chart calls only the methods
its hooks name. This one draws a line at the highest price on screen, which the H key turns on and
off:

```rust
use nalgo_charts::Chart;
use nalgo_charts::chart::{Frame, Key, Response};
use nalgo_charts::json::Json;
use nalgo_charts::paint::{Painter, Point, Stroke};
use nalgo_charts::plugin::{Hooks, Place, Plugin};

#[derive(Default)]
struct HighLine {
    on: bool,
}

impl Plugin for HighLine {
    fn id(&self) -> &'static str {
        "my-app.high-line"
    }

    fn hooks(&self) -> Hooks {
        Hooks::KEYS | Hooks::paint(Place::Lines)
    }

    fn key(&mut self, chart: &mut Chart, key: &Key) -> Option<Response> {
        if key.code != "KeyH" {
            return None;
        }
        self.on = !self.on;
        chart.touch_top();
        Some(Response { redraw: true, ..Response::default() })
    }

    fn paint(&self, chart: &Chart, frame: &Frame, _: Place, p: &mut dyn Painter) {
        let Some((from, to)) = frame.visible.filter(|_| self.on) else {
            return;
        };
        let bars = chart.bars().as_slice().get(from..=to).unwrap_or_default();
        let high = bars.iter().fold(f64::NEG_INFINITY, |most, bar| most.max(bar.high));
        let (y, plot) = (frame.price.y_of(high), frame.layout.plot);
        let ends = [Point::new(plot.x, y), Point::new(plot.right(), y)];
        p.stroke_path(&ends, Stroke::solid(chart.theme.accent, 1.0));
    }

    fn save(&self) -> Json {
        Json::Bool(self.on)
    }

    fn restore(&mut self, chart: &mut Chart, state: &Json) {
        self.on = state.bool().unwrap_or(false);
        chart.touch_top();
    }
}

let mut chart = Chart::new("5m", 300_000).with(HighLine::default());
let key = Key { code: "KeyH".into(), ..Key::default() };
assert!(chart.key(&key).redraw);
assert!(chart.plugin::<HighLine>().is_some_and(|line| line.on));
```

An app reads a plugin with `chart.plugin::<P>()` and changes it with
`chart.with_plugin(|plugin: &mut P, chart| ...)`.

### Places and layers

A host may keep two layers as images and draw only the rest on a tick. So a plugin says where it
paints, and tells the chart what changed.

| Place | Layer | Drawn again |
|---|---|---|
| `UnderVolume`, `UnderBars`, `Bricks`, `OverBars` | `Base` and `Live` | see below |
| `Overlay` | `Overlay` | after `chart.touch()` or a change of the view |
| `BelowLines`, `Lines`, `LowTags`, `Tags` | `Top` | every frame |
| `Pointer` | `Pointer` | every frame |

The first four places are asked twice, once for closed bars and once for the forming one.
`frame.layer.base()` is true for the first. What does not follow the newest bar returns early when it
is false. `chart.live_split(frame.visible)` gives the bars of each.

- Call `chart.touch()` after a change that shows in `Base` or `Overlay`, and `chart.touch_top()`
  after one that shows only above them.
- `paint` runs on every frame. Look only at the bars on screen, and keep buffers instead of making
  new ones.
- `bars` with `Change::Updated` comes with every trade and must not allocate.

### Presses

`press` returns `Some` to take a press. Call `chart.hold(id, cursor, takes)` in it to get the moves
and the release too; with `takes` false a finger that starts moving there pans the chart. Use the `frame`
that comes with a call: while a method that changes the plugin runs, the plugin is outside the chart,
so `chart.frame()` leaves out its price range and its panes.

### Events

`chart.raise(event)` and the events of a `Response` reach the app as `ChartEvent::Plugin`. Implement
`Event` for a type of yours, and the app reads it back with `event.of::<MyEvent>()`. Over the C ABI it
arrives with code 10 as an object with `plugin`, `name` and `data`.

## Undo

The chart keeps the order of changes, up to 50, and each plugin keeps its own. A plugin that can take
a change back calls `chart.note_change(id)` when it makes one, and implements `undo` and `redo`. Ctrl+Z
or Cmd+Z then takes back the last change, whichever plugin made it.

## Saved state

`chart.save_state()` returns what the reader changed as JSON, and `chart.restore_state(&state)` puts
it back. The state of a plugin this chart does not have is kept and written out again.

- Saved: pane heights, drawings, indicators, alerts, volume profile rows, session shading and pattern
  settings.
- Load the indicator language first. An indicator that does not compile is kept in the state, but it
  is not on the chart.

The rest is left out, and an app that wants it back stores it itself and sets it again:

| Left out | Why |
|---|---|
| orders, trade marks | the app's own data, which may have changed since |
| shapes | the app places them |
| compared symbols | their bars come from the app |
| the chart type, Renko among them, and the other settings | they are the app's preferences, often one set for all charts |
| the theme and the look | the same |
| a replay | it ends with the visit |
| the bars and the part of them on screen | the app loads them |

## Shapes from JavaScript and Dart

An app that cannot write Rust hands over shapes as JSON. The chart keeps them, draws them while the
reader pans, and reports what the reader does with them, so no app code runs per frame.

```json
{
  "id": "zone",
  "kind": "rect",
  "fill": "#2d7ff933",
  "drag": "price",
  "points": [
    { "time": 1760000000000, "price": 104.5 },
    { "time": 1760003600000, "price": 102 }
  ]
}
```

| Field | Values |
|---|---|
| `id` | the app's name for it, up to 64 bytes |
| `kind` | `line`, `area`, `rect`, `circle` or `label` |
| `points` | two or more for a line, three or more for an area, two corners, one center, one place |
| `color`, `width`, `dash` | the line |
| `fill`, `radius` | the inside; the radius of a circle or of a box's corners |
| `text`, `text_color`, `text_size`, `align` | the text of a label, a box or a circle |
| `below` | `true` puts it under the bars |
| `drag` | `none`, `both`, `time` or `price` |
| `hit` | `false` lets the pointer look through it |

A point has a `time` in milliseconds or a share `x` of the pane's width, and a `price` or a share `y`
of its height. `dx` and `dy` move it by pixels, whatever the zoom.

| Call | What it does |
|---|---|
| `nalgo_chart_set_shapes` | shows an array of shapes in place of the earlier ones |
| `nalgo_chart_put_shape` | adds one, or changes the one of the same id |
| `nalgo_chart_remove_shape` | removes one by id |

The events are `hover` (`id`, or null when the pointer left), `press` and `click` (`id`, `time`,
`price`), and `drag` and `drop` (`id`, `points`). A drag moves times by whole bars. The app rounds a
price to its own tick and puts the shape back with `nalgo_chart_put_shape`.

A picture that shapes cannot make goes over the chart. `nalgo_chart_view` gives the times and prices
at the edges of the price pane and its rectangle; compare them after each frame and draw again when
they change.
