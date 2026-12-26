# Benchmarks

Every number here can be repeated with one command. Numbers from two machines are never compared.

```bash
make bench
```

It runs three programs, one after another, and takes about a minute after the build:

- `frame_bench`: the engine alone, native. 2,000 bars, 3,300 frames per line, medians.
- `feel_bench`: how evenly bars move while a chart is dragged, flicked and zoomed.
- `bench/wasm.mjs`: the web modules in Node, called as a page calls them, and their sizes.

## The starting point

Taken on 2026-12-26 on an Apple M3 Pro with macOS 27.0.1, Rust 1.100.1 and Node 24.24.0. Every later
change is held against these numbers on the same machine: no frame time gets worse with every plugin
on.

### Native, median microseconds

| 1600 x 900 | plain chart | with an EMA ribbon and RSI |
|---|---|---|
| tick in the forming bar | under 0.05 | 1.25 |
| crosshair move | 0.08 | 0.21 |
| hover frame | 0.67 | 1.33 |
| tick frame, live layer only | 1.38 | 3.67 |
| whole frame | 6.71 | 19.25 |
| whole frame as triangles | 9.92 | 26.42 |

Loading 2,000 bars and running both indicators takes 0.8 ms, and 50,000 bars take 20 ms. The kept base
layer is drawn again on 14 of 3,300 frames of a ticking chart.

### WebAssembly in Node, 1600 x 900 with both indicators, microseconds

| | p50 | p95 |
|---|---|---|
| tick | 22.9 to 24.0 | 26 to 30 |
| hover | 18.3 to 19.0 | 21 to 23 |
| whole frame, paint calls | 40.8 to 41.6 | 56 |
| whole frame, triangles | 105 to 113 | 112 to 127 |

The ranges are three runs of the same build.

### Module sizes, bytes

| | raw | gzip -9 | brotli 11 |
|---|---|---|---|
| chart | 588,906 | 234,044 | 187,985 |
| indicator language, loaded on demand | 670,745 | 233,644 | 192,895 |

### Feel

- Dragged at 1x, 2x and 2.625x pixel density, bars move unevenly on 0 of 180 frames.
- The price scale jumps by at most 9.2, 18.5 and 24.3 device pixels in one frame.
- A touch flick at 960 px/s carries on for 70 frames; a mouse drag stops at once.
- One wheel notch grows bars by 15.4 percent over 25 frames, at most 3.8 percent in one.
