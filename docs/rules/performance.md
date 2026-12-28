# Performance

Speed is the product. These rules are why it is fast.

## Work per frame
- A tick on a plain chart allocates nothing. A crosshair move makes 2 small allocations, and a drawn
  frame about 20 to 50, more with indicators. Most are the texts of labels. Their number does not grow
  with the bars, and `make bench-check` fails when it grows at all.
- A tick, a hover or a pan touches only visible bars.
- A frame is drawn in layers. A tick redraws only the live and top layers. The base is rebuilt only
  when its key changes, so scales move in steps while a bar forms.
- Nothing is drawn while nothing moves.
- Smooth motion only glides what is drawn. Values, alerts and legends are always the real ones.

## Size of the web module
- Value labels avoid the standard float code. Float `format!`, float `parse` and `f64::clamp` with
  bounds known only at run time each add about 10 KB. Use the number module.
- A std sort of a new type adds about 8 KB of WebAssembly: use `order::sort_by_key` of the core. `Vec::splice`
  added 4.8 KB and `str::contains` with a text 1.5 KB.
- `Plugin` has no `Debug` bound, as that puts every formatter into the module, and what `with` and
  `with_plugin` do beyond the cast is not generic. Together this was 7 KB.
- Modules that draw every frame build at `opt-level = 3`. A module that runs once per load and once per
  tick is built for size.

## Changing a hot path
- Measure before and after, on the same machine, and put both in the commit body.
- More than 5 percent slower or 2 KB (gzip) larger needs a reason the maintainer accepts.
- Check the feel in a real browser and on a device. Tests have passed while smoothing was silently
  off.
- No speed claim in docs, a commit or a package page without a number and the way to repeat it.

## Reading a measurement
- Native times differ by up to 5 percent between builds of the same source, from where the code lands. Count
  instructions before you believe a small change: `/usr/bin/time -l` on a Mac.
- A loop inlined into the one large draw function gets slower with every plugin. `draw_candles` and
  `draw_volume` are `#[inline(never)]` for that reason.
- The browser or Node optimizes the module while it runs. In the first few hundred frames the same code took
  between 38 and 49 microseconds, so a benchmark first draws some thousand that do not count.
- Playwright's default Chromium without a window draws in software. With `channel: 'chromium'` it uses the
  graphics card, at 60 frames a second, which is enough to compare two builds without windows.
- A mouse that rests on a chart keeps its crosshair on: one library then took 20 instead of 337 trades a frame.

## Tried and dropped
Ask for a new number before trying one of these again.

- **The chart module built for size.** The core went from 146 to 134 KB gzip with `opt-level = "s"` and to 127
  with `"z"`, but frames of the full module took 1.5 to 1.9 times as long with `"s"`.
- **Only the plugins built for size.** At most 4 KB less, as their generic parts are compiled elsewhere.
- **SIMD** in the module: no gain.
- **`failIfMajorPerformanceCaveat`** to notice a missing graphics card: Chromium does not refuse its software
  renderer. The name of the renderer tells.
- **WebGL in software** where there is no graphics card: page and graphics process took about 31 ms a frame of a
  drag, painting the pixels ourselves 4 to 5.
- **The first Canvas 2D painter** in its place: other fonts and half a pixel off, 720,000 different pixels. The
  one of today differs in at most 6 of 3.6 million.
- **A faster allocator** for the labels of a frame: 0.3 microseconds on a plain native chart, at most 2 percent
  in WebAssembly.

Dropped by design, with no number kept: wgpu on the web, glyphs as distance fields, the engine in a worker,
memory shared between the modules, easing the crosshair, momentum for a mouse drag, resampled touches, and
prices drawn ahead of the trades.
