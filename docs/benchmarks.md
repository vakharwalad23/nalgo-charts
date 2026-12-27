# Benchmarks

Every number here comes from a saved result in `bench/results` and can be taken again with one
command. Numbers from two machines are never compared.

```bash
make bench        # everything, about 25 minutes, with windows for most of it
make bench-check  # the engine alone against its saved results, about 2 minutes
make bench-page   # the page where you run the suite in your own browser
```

## Where others are ahead

On the machine below:

- **Download.** Compressed with Brotli, the core alone is 114 KB, more than twice either of the
  others (46 and 54 KB). With indicators and drawings it is 371 KB beside 54 KB for KLineChart.
- **First chart on a slow line.** On 10 Mbit/s the core shows it after 291 ms and the full build after
  379 ms, the other two after 177 and 179 ms.
- **Work of the graphics process.** nalgo-charts gives it more to do than both others on trades, drags,
  zooms and four charts: 3.0 ms a frame of a drag beside 1.9 and 1.8. In a flick, with nine charts and
  with indicators one of the two needs less. On 50,000 bars both need less in every row.
- **No graphics card.** Without one, trades take the page 4.7 ms a frame beside 3.4 and 3.1, and with
  indicators 4.7 beside 4.7 and 3.9. KLineChart is ahead on the crosshair too, and by a little on a drag.
- **Processor time of the page while dragging.** All three are level.

With one chart of 2,000 bars no library lost a frame on this machine, so there the difference is room to
spare, not something you see.

## Beside other libraries

<!-- web -->

Taken on 2026-12-27 at commit `7701c8c` on an Apple M3 Pro with macOS 27.0.1, Chromium 161.0.8219.4, Lightweight Charts 5.4.0 and KLineChart 10.1.1: 5 rounds, 2 seconds a run. The screen showed 120 / 120 / 120 frames a second (median, lowest, highest). Power: AC Power, battery at 100 percent, low power mode off.

### Time the page is taken in each frame, mean in milliseconds

The median of the rounds, with the lowest and highest in brackets.

|  | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| 60 trades a second | 0.64 (0.60 to 0.68) | 0.62 (0.60 to 0.67) | 1.17 (1.15 to 1.20) | 1.17 (1.13 to 1.22) |
| Drag with the mouse | 0.89 (0.83 to 0.91) | 0.86 (0.81 to 0.89) | 1.12 (1.09 to 1.16) | 1.17 (1.11 to 1.21) |
| Flick with a finger | 0.70 (0.65 to 0.74) | 0.67 (0.65 to 0.70) | 0.98 (0.95 to 1.05) | 1.14 (1.11 to 1.18) |
| Zoom with the wheel | 0.82 (0.78 to 0.86) | 0.80 (0.74 to 0.88) | 1.10 (1.08 to 1.13) | 1.29 (1.27 to 1.31) |
| Move the crosshair | 0.54 (0.47 to 0.59) | 0.50 (0.46 to 0.53) | 1.08 (1.07 to 1.12) | 0.97 (0.96 to 1.01) |
| Trades and crosshair with 3 indicators and 10 drawings | 0.98 (0.94 to 1.04) | - | 2.33 (2.27 to 2.35) | 1.57 (1.50 to 1.59) |
| 60 trades a second on 50,000 bars | 0.64 (0.62 to 0.69) | 0.59 (0.59 to 0.62) | 6.01 (5.74 to 6.88) | 2.02 (1.95 to 2.11) |
| Drag on 50,000 bars | 0.88 (0.87 to 0.96) | 0.87 (0.80 to 0.88) | 1.19 (1.13 to 1.19) | 1.19 (1.11 to 1.21) |
| Trades with 3 indicators and 10 drawings on 50,000 bars | 0.76 (0.73 to 0.77) | - | 32.1 (31.4 to 32.8) | 4.95 (4.72 to 5.03) |
| 4 charts, 60 trades a second each | 0.66 (0.63 to 0.69) | 0.65 (0.61 to 0.68) | 1.90 (1.74 to 1.92) | 1.42 (1.41 to 1.44) |
| 9 charts, 60 trades a second each | 0.43 (0.39 to 0.45) | 0.42 (0.33 to 0.49) | 2.56 (2.31 to 2.74) | 1.72 (1.64 to 1.77) |

### The slowest frame of a hundred, milliseconds

|  | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| 60 trades a second | 1.08 | 1.08 | 3.13 | 3.52 |
| Drag with the mouse | 1.36 | 1.33 | 2.71 | 3.15 |
| Flick with a finger | 1.11 | 1.13 | 2.23 | 3.25 |
| Zoom with the wheel | 1.28 | 1.33 | 2.90 | 2.98 |
| Move the crosshair | 1.07 | 0.99 | 3.31 | 2.25 |
| Trades and crosshair with 3 indicators and 10 drawings | 1.70 | - | 4.83 | 3.02 |
| 60 trades a second on 50,000 bars | 1.11 | 1.04 | 32.7 | 3.71 |
| Drag on 50,000 bars | 1.36 | 1.33 | 2.98 | 3.21 |
| Trades with 3 indicators and 10 drawings on 50,000 bars | 1.28 | - | 93.8 | 11.4 |
| 4 charts, 60 trades a second each | 1.28 | 1.23 | 4.33 | 2.79 |
| 9 charts, 60 trades a second each | 0.82 | 0.72 | 5.94 | 3.58 |

### Frames lost, percent

|  | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| 60 trades a second | 0.0 | 0.0 | 0.0 | 0.0 |
| Drag with the mouse | 0.0 | 0.0 | 0.0 | 0.0 |
| Flick with a finger | 0.0 | 0.0 | 0.0 | 0.0 |
| Zoom with the wheel | 0.0 | 0.0 | 0.0 | 0.0 |
| Move the crosshair | 0.0 | 0.0 | 0.0 | 0.0 |
| Trades and crosshair with 3 indicators and 10 drawings | 0.0 | - | 0.0 | 0.0 |
| 60 trades a second on 50,000 bars | 0.0 | 0.0 | 7.5 | 5.0 |
| Drag on 50,000 bars | 0.0 | 0.0 | 0.0 | 0.0 |
| Trades with 3 indicators and 10 drawings on 50,000 bars | 0.0 | - | 75.5 | 6.6 |
| 4 charts, 60 trades a second each | 0.0 | 0.0 | 0.0 | 0.4 |
| 9 charts, 60 trades a second each | 0.0 | 0.0 | 0.0 | 1.2 |

### Processor time of the page, milliseconds a frame

Every thread of the process of the page, its share of the browser included.

|  | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| 60 trades a second | 1.68 | 1.63 | 1.89 | 1.91 |
| Drag with the mouse | 1.86 | 1.84 | 1.85 | 1.84 |
| Flick with a finger | 1.74 | 1.67 | 1.79 | 1.78 |
| Zoom with the wheel | 1.80 | 1.80 | 1.83 | 1.98 |
| Move the crosshair | 1.39 | 1.31 | 1.86 | 1.64 |
| Trades and crosshair with 3 indicators and 10 drawings | 2.08 | - | 3.51 | 2.51 |
| 60 trades a second on 50,000 bars | 1.69 | 1.56 | 14.3 | 3.98 |
| Drag on 50,000 bars | 1.83 | 1.83 | 1.89 | 1.77 |
| Trades with 3 indicators and 10 drawings on 50,000 bars | 1.90 | - | 65.9 | 15.1 |
| 4 charts, 60 trades a second each | 1.64 | 1.60 | 2.92 | 2.38 |
| 9 charts, 60 trades a second each | 1.05 | 0.94 | 4.44 | 2.61 |

### Processor time of the graphics process, milliseconds a frame

The browser draws canvases in a process of its own, which the page does not wait for.

|  | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| 60 trades a second | 2.16 | 2.19 | 1.79 | 1.68 |
| Drag with the mouse | 3.02 | 3.06 | 1.94 | 1.83 |
| Flick with a finger | 2.50 | 2.40 | 2.73 | 1.81 |
| Zoom with the wheel | 2.52 | 2.56 | 1.92 | 1.80 |
| Move the crosshair | 1.46 | 1.41 | 1.99 | 2.20 |
| Trades and crosshair with 3 indicators and 10 drawings | 2.17 | - | 2.09 | 2.20 |
| 60 trades a second on 50,000 bars | 2.17 | 2.11 | 0.72 | 1.50 |
| Drag on 50,000 bars | 3.09 | 3.12 | 1.84 | 1.81 |
| Trades with 3 indicators and 10 drawings on 50,000 bars | 2.13 | - | 1.77 | 1.28 |
| 4 charts, 60 trades a second each | 3.21 | 3.28 | 2.56 | 3.07 |
| 9 charts, 60 trades a second each | 4.06 | 4.04 | 3.42 | 4.12 |

### Everything else

|  | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| Trades taken a second, thousands | 1,784 | 7,671 | 63 | 99 |
| Load 2,000 bars, ms | 0.83 | 0.84 | 4.67 | 7.70 |
| Load 50,000 bars, ms | 5.25 | 5.12 | 46.6 | 92.4 |
| Load 200,000 bars, ms | 6.12 | 6.54 | 179 | 357 |
| Memory with 50,000 bars, MB | 51.8 | 51.6 | 109 | 68.4 |
| First chart, candles only, server on the same machine, ms | 67.5 | 64.5 | 77.5 | 72.6 |
| First chart, candles only, 10 Mbit/s and 40 ms, ms | 379 | 291 | 177 | 179 |

### Download size, KB

Each row is the library alone, bundled and minified the same way. Every size is given with the same two compressions, gzip at level 9 and Brotli at level 11. 1 KB is 1,000 bytes.

| Candles only | uncompressed | gzip 9 | Brotli 11 |
| --- | --: | --: | --: |
| nalgo-charts core: JavaScript | 38.8 | 14.4 | 13.0 |
| nalgo-charts core: chart module | 282.1 | 122.8 | 100.7 |
| **nalgo-charts core, both** | 320.9 | 137.2 | 113.7 |
| **Lightweight Charts**, candle series | 164.6 | 53.3 | 46.3 |
| **KLineChart**, which comes in one piece | 242.6 | 63.7 | 54.0 |

| With indicators and drawings | uncompressed | gzip 9 | Brotli 11 |
| --- | --: | --: | --: |
| nalgo-charts full build: JavaScript | 38.8 | 14.4 | 13.0 |
| nalgo-charts full build: chart module | 586.7 | 252.0 | 202.0 |
| **nalgo-charts full build, both** | 625.4 | 266.4 | 215.0 |
| nalgo-charts language module, loaded with the first indicator | 518.0 | 188.2 | 156.4 |
| **nalgo-charts full build with the language module** | 1143.4 | 454.7 | 371.4 |
| **KLineChart**, both built in | 242.6 | 63.7 | 54.0 |
| **Lightweight Charts**, line and histogram series; it has neither built in | 172.1 | 55.9 | 48.5 |

<!-- end of web -->

### Without a graphics card

Some remote desktops and virtual machines have none, and the browser then does the work of one on the
processor.

<!-- software -->

Taken on 2026-12-27 at commit `7701c8c` on an Apple M3 Pro with macOS 27.0.1, Chromium 161.0.8219.4, Lightweight Charts 5.4.0 and KLineChart 10.1.1: 3 rounds, 1 seconds a run. The screen showed 60 / 60 / 60 frames a second (median, lowest, highest). Power: AC Power, battery at 100 percent, low power mode off.

| mean milliseconds a frame | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| 60 trades a second | 4.70 | 4.69 | 3.42 | 3.12 |
| Drag with the mouse | 3.31 | 3.28 | 3.46 | 3.22 |
| Move the crosshair | 2.35 | 2.37 | 2.55 | 1.62 |
| Trades and crosshair with 3 indicators and 10 drawings | 4.74 | - | 4.70 | 3.92 |

| frames lost, percent | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| 60 trades a second | 0.0 | 0.0 | 0.0 | 0.0 |
| Drag with the mouse | 0.0 | 0.0 | 0.0 | 0.0 |
| Move the crosshair | 0.0 | 0.0 | 0.0 | 0.0 |
| Trades and crosshair with 3 indicators and 10 drawings | 0.0 | - | 0.0 | 0.0 |

<!-- end of software -->

### How it is measured

- `bench/web/run.mjs` opens Chromium in a window on the real graphics card and refuses to run on
  anything else, except with `--software`. Each round starts a new browser for each library, in
  random order, and every scenario is a new page, in random order too.
- Every chart is 1200 x 720, shows the same made-up bars at 6 pixels each, candles, volume, a grid and
  axes. Everything else is as each library comes: `nalgo-charts` glides prices for 40 ms after a trade,
  nalgo-charts and KLineChart write the prices of a bar over the chart, and KLineChart has volume in a
  pane of its own.
- Mouse, wheel and touch are the events a browser sends, made in the page, one a frame.
- The page is taken from the start of a frame until the browser has the picture. That includes waiting
  for the browser, as the page can do nothing else meanwhile.
- Compare the libraries within a row, not one row with another. A processor slows down when it has little
  to do: here the same fixed sum took 1.9 to 2.4 ms in the frames of one chart and 1.2 ms in those of nine.
  That is why nine charts can show less time than one. It can also make the lighter library of a row look
  slower than it is.
- The indicators are three EMAs, RSI and MACD, and the drawings ten trend lines. Lightweight Charts has
  neither built in, so the suite works the values out for it, only for the newest bar on a trade, and
  draws the lines as a series primitive. That code is in its figures and in no download size.
- Loading is the time the page is busy from the call until the bars show. The objects a library takes
  are made before.
- Memory is what the page and the graphics process hold more after 50,000 bars than before, once the
  suite has let go of its own copies.
- The size is that of each library alone, bundled and minified with esbuild, and compressed by the same two
  programs for all.
- The charts of each library live in `bench/web/adapters`. A better way to use one of them is welcome.

## The engine alone

`bench/engine.mjs` takes the best of three rounds. An allocation is one request for memory.
Most are the texts of labels. With an allocator that costs almost nothing, a frame after a trade gets
0.3 microseconds faster on a plain native chart and 1.3 with an EMA ribbon and RSI. In WebAssembly, frames
get at most 2 percent faster, which is within what two runs differ by.

<!-- engine -->

Taken on 2026-12-27 at commit `d70f59e` on an Apple M3 Pro with macOS 27.0.1, Rust 1.100.1 and Node 24.24.0. Times are microseconds: the median, the 95th and the 99th of a hundred. Power: AC Power, battery at 100 percent, low power mode off.

### Native, plain chart

| 1600 x 900 | 2,000 bars | 50,000 bars | 500,000 bars | allocations |
| --- | --: | --: | --: | --: |
| trade in the newest bar | 0.04 / 0.04 / 0.04 | 0.04 / 0.04 / 0.04 | 0.04 / 0.04 / 0.04 | 0 |
| crosshair move | 0.08 / 0.13 / 0.13 | 0.13 / 0.13 / 0.13 | 0.13 / 0.13 / 0.13 | 2 |
| frame after a crosshair move | 1.38 / 1.54 / 1.88 | 1.38 / 1.46 / 1.50 | 1.38 / 1.42 / 1.79 | 19 |
| frame after a trade, live layers only | 1.46 / 1.54 / 1.96 | 1.42 / 1.50 / 1.63 | 1.38 / 1.50 / 1.54 | 18 |
| frame of a pan | 7.58 / 7.83 / 7.96 | 7.50 / 7.75 / 9.33 | 7.46 / 7.71 / 7.92 | 51 |
| whole frame, paint calls | 7.04 / 7.21 / 7.71 | 6.96 / 7.08 / 7.33 | 6.92 / 7.04 / 7.38 | 48 |
| frame after a trade, as triangles | 6.21 / 6.38 / 6.83 | 6.21 / 6.33 / 8.04 | 6.21 / 6.38 / 6.63 | 31 |
| whole frame as triangles | 21.4 / 21.5 / 22.6 | 21.0 / 21.4 / 23.8 | 20.5 / 20.8 / 24.2 | 93 |
| load | 20.0 / 21.3 / 21.5 | 579 / 619 / 649 | 6176 / 6287 / 6287 | 3 |

### Native, with an EMA ribbon and RSI

| 1600 x 900 | 2,000 bars | 50,000 bars | 500,000 bars | allocations |
| --- | --: | --: | --: | --: |
| trade in the newest bar | 1.08 / 1.17 / 1.25 | 1.17 / 1.25 / 1.29 | 1.17 / 1.29 / 1.54 | 41 |
| crosshair move | 0.25 / 0.29 / 0.29 | 0.25 / 0.25 / 0.29 | 0.25 / 0.25 / 0.25 | 10 |
| frame after a crosshair move | 2.42 / 2.50 / 2.58 | 2.38 / 2.42 / 2.54 | 2.38 / 2.42 / 2.58 | 56 |
| frame after a trade, live layers only | 3.50 / 3.58 / 3.67 | 3.50 / 3.58 / 3.79 | 3.50 / 3.58 / 3.75 | 96 |
| frame of a pan | 22.3 / 22.5 / 26.4 | 22.3 / 22.6 / 24.9 | 22.1 / 22.5 / 26.6 | 95 |
| whole frame, paint calls | 19.7 / 19.9 / 23.5 | 19.8 / 20.0 / 24.1 | 19.6 / 19.8 / 23.5 | 130 |
| frame after a trade, as triangles | 9.46 / 9.63 / 12.1 | 9.50 / 9.71 / 11.2 | 9.54 / 9.71 / 11.4 | 113 |
| whole frame as triangles | 61.0 / 61.5 / 68.5 | 62.6 / 63.1 / 70.2 | 60.6 / 61.1 / 67.0 | 150 |
| load | 639 / 648 / 663 | 15737 / 15891 / 15955 | 160696 / 162242 / 162242 | 16093 |
| run both indicators | 653 / 668 / 678 | 15120 / 15204 / 15531 | 154955 / 156393 / 156393 | 17307 |

### WebAssembly in Node, 2,000 bars

| 1600 x 900 | every plugin, both indicators | core alone, plain chart |
| --- | --: | --: |
| frame after a trade | 22.3 / 24.7 / 39.1 | 13.8 / 14.0 / 18.3 |
| frame after a crosshair move | 17.9 / 18.4 / 23.6 | 14.0 / 14.3 / 18.2 |
| whole frame, paint calls | 32.7 / 35.6 / 40.0 | 15.1 / 16.0 / 20.7 |
| whole frame as triangles | 99.9 / 104 / 112 | 44.1 / 44.9 / 49.4 |

### Module sizes, bytes

|  | raw | gzip -9 | brotli 11 |
| --- | --: | --: | --: |
| chart, core alone | 282,107 | 122,777 | 100,726 |
| chart, every plugin | 586,664 | 252,002 | 202,011 |
| indicator language, loaded on demand | 517,990 | 188,242 | 156,438 |

<!-- end of engine -->

### Feel

- Dragged at 1x, 2x and 2.625x pixel density, bars move unevenly on 0 of 180 frames.
- The price scale jumps by at most 9.2, 18.5 and 24.3 device pixels in one frame.
- A touch flick at 960 px/s carries on for 70 frames; a mouse drag stops at once.
- One wheel notch grows bars by 15.4 percent over 25 frames, at most 3.8 percent in one.

## Since the start

The start is the engine as it was moved here, before it had plugins (commit `e7e6f83`), measured on the
same machine in turns with commit `b18c10c` by the bench of that time. `git checkout` either and run
`make bench` there. No frame time may get more than 5 percent worse than the start with every plugin on.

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
