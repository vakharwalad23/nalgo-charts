# Benchmarks

Every number here can be repeated with one command. Numbers from two machines are never compared.

```bash
make bench
```

It runs three programs, one after another, and takes about a minute after the build:

- `frame_bench`: the engine alone, native. 2,000 bars, 3,300 frames per line, medians.
- `feel_bench`: how evenly bars move while a chart is dragged, flicked and zoomed.
- `bench/wasm.mjs`: the web modules in Node, called as a page calls them, and their sizes. The first
  frames are not counted, as Node swaps in optimized code while they run.

## Results

Taken on 2026-12-27 on an Apple M3 Pro with macOS 27.0.1, Rust 1.100.1 and Node 24.24.0. The start is
the engine as it was moved here, before it had plugins (commit `e7e6f83`). Both were measured on this
machine in turns, three runs each; the tables show the best median. No frame time may get more than 5
percent worse than the start with every plugin on.

### Native, median microseconds, 1600 x 900

| | plain, start | plain, now | EMA ribbon and RSI, start | now |
|---|---|---|---|---|
| tick in the forming bar | under 0.05 | under 0.05 | 1.21 | 1.12 |
| crosshair move | 0.08 | 0.12 | 0.21 | 0.25 |
| hover frame | 0.67 | 0.67 | 1.33 | 1.25 |
| tick frame, live layer only | 1.38 | 1.42 | 3.58 | 3.46 |
| whole frame | 6.67 | 6.75 | 19.12 | 19.58 |
| whole frame as triangles | 9.79 | 10.04 | 26.12 | 26.62 |

The clock of this machine steps by 0.04, so the change of a crosshair move is one step of it. Loading
2,000 bars and running both indicators takes 0.65 ms, and 50,000 bars take 16 ms. The kept base layer
is drawn again on 14 of 3,300 frames of a ticking chart.

### WebAssembly in Node, 1600 x 900, median microseconds

| | tick | hover | whole frame, paint calls | whole frame, triangles |
|---|---|---|---|---|
| both indicators, start | 22.3 | 17.5 | 32.3 | 100.6 |
| both indicators, now | 22.4 | 18.0 | 32.5 | 99.2 |
| plain chart, start | 14.1 | 14.4 | 14.5 | 43.0 |
| plain chart, every plugin | 14.6 | 14.8 | 15.0 | 42.6 |
| plain chart, core alone | 14.4 | 14.6 | 15.0 | 45.0 |

Runs of the same build differ by up to 4 percent. A plugin with nothing to show costs no time, so the
core alone is smaller to download but not faster.

### Module sizes, bytes

| | raw | gzip -9 | brotli 11 |
|---|---|---|---|
| chart, start | 588,906 | 234,044 | 187,985 |
| chart, core alone | 314,181 | 126,552 | 103,305 |
| chart, every plugin | 663,958 | 262,483 | 207,151 |
| indicator language, loaded on demand | 640,410 | 224,369 | 185,537 |

### Feel

- Dragged at 1x, 2x and 2.625x pixel density, bars move unevenly on 0 of 180 frames.
- The price scale jumps by at most 9.2, 18.5 and 24.3 device pixels in one frame.
- A touch flick at 960 px/s carries on for 70 frames; a mouse drag stops at once.
- One wheel notch grows bars by 15.4 percent over 25 frames, at most 3.8 percent in one.
