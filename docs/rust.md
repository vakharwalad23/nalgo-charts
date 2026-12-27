# The chart in a Rust program

The engine does no I/O and opens no window. A host passes bars, trades, presses and frame times in, and
draws what comes out through a `Painter`.

```toml
[dependencies]
nalgo-charts = { version = "0.1", features = ["scene", "drawings"] }
```

Each plugin is a [feature](builds.md#rust), and so are `svg`, `scene`, `lang`, `import` and `zones`. Without
features it is the core.

Two examples run from a clone:

```bash
cargo run -p nalgo-charts --features svg --example first_chart
cargo run -p nalgo-charts --features full --example plugins
```

## A picture

`to_svg(&chart)` returns the chart as an SVG document at the size of its last `resize`, for a report, a mail
or a server.

## A window

```rust
use nalgo_charts::Chart;
use nalgo_charts::bars::Bar;
use nalgo_charts::chart::{ChartEvent, Layer, Pointer, PointerKind, PointerType};
use nalgo_charts::paint::{Point, Recorder};

let mut chart = Chart::new("1m", 60_000);
chart.resize(800.0, 500.0);
chart.set_device_scale(2.0);
let bar = Bar { time: 0, open: 10.0, high: 11.0, low: 9.0, close: 10.5, volume: 7.0 };
chart.load(vec![bar], true);

// Input, in pixels of the chart
let at = Point::new(300.0, 200.0);
let answer = chart.pointer(Pointer { kind: PointerKind::Move, id: 1, device: PointerType::Mouse, at });
let mut draw = answer.redraw;

// What the chart wants from the app
for event in answer.events.into_iter().chain(chart.take_events()) {
    if matches!(event, ChartEvent::NeedHistory) {
        // load older bars and hand them to `chart.prepend`
    }
}

// Once per display frame, with its time in milliseconds
let motion = chart.advance(16.7);
draw |= motion.redraw;
if draw {
    let mut painter = Recorder::default();
    chart.render_layer(&mut painter, Layer::Full);
    assert!(!painter.ops.is_empty());
}
let another_frame = motion.moving;
# let _ = another_frame;
```

Ask the display for a frame only when something asked for a redraw or `moving` is true.

## Drawing

There are two ways to draw.

- Write a `Painter`: rectangles, lines, polygons, circles, texts and clips. A canvas, Skia or Cairo has a
  call for each. `Recorder` keeps the calls for a test.
- With the `scene` feature, `scene::Scene` is a painter that turns a frame into triangles, clips and glyph
  quads over one texture, `scene::Atlas`. A GPU draws each batch as it is. The
  [WebGL painter](../packages/web/src/gl.ts) is a whole host of it in one file, and
  [pixels.ts](../packages/web/src/pixels.ts) fills the same triangles without a graphics card.

A host that keeps images draws faster by layers: `Base` and `Overlay` change only when
`chart.base_key(&frame)` does, and a trade redraws `Live`, `Top` and `Pointer` above them.
[Plugins](plugins.md#places-and-layers) tells what is in each.

## Another language

`nalgo-charts-ffi` is the same engine behind a C ABI, as a dynamic or static library. Every export says in its
documentation what it reads, what it returns and how long that stays valid. Check
`nalgo_chart_abi()` first.
