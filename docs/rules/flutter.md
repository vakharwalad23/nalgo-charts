# Flutter packages

- `strict-casts`, `strict-inference` and `strict-raw-types`, with no warnings.
- The host is thin: the engine decides, Dart passes input, paints and hands out events.
- A tick repaints; it never rebuilds a widget. The painter is driven by a `Listenable`.
- The still part of a chart is kept as an image. Each batch is one `drawVertices` call.
- Ticks are drawn on display frames, with the frame's own time.
- Frame data is copied out of the engine once per frame into buffers that only grow. On the web it is
  never read one element at a time.
- Only `dart:ui` and the Flutter SDK draw. No second chart engine.
- Users need no Rust toolchain. The build hook takes a prebuilt library, checked by its hash, and
  builds from source only when there is none.
- Timing claims come from profile mode on a device.
- Tests pump until a condition holds. No sleeps. Goldens cover the painter.
