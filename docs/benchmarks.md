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
- **First chart on a slow line.** On 10 Mbit/s the core shows it after 280 ms and the full build after
  378 ms, the other two after 179 and 183 ms.
- **Graphics process while dragging.** 3.02 ms a frame beside 2.87 for Lightweight Charts and 2.49 for
  KLineChart. Page and graphics process together, KLineChart needs least on a drag, and on 50,000 bars both
  need less than nalgo-charts.
- **Processor time with trades alone.** On one chart of 2,000 bars both others need less in all, 3.56 and
  3.69 ms beside 3.99, as they draw half as many frames.
- **Graphics process with many charts or bars.** Lightweight Charts needs less with 4 and with 9 charts.
  With trades on 50,000 bars both need less, and KLineChart also with indicators there. They draw fewer
  frames in these rows.
- **No graphics card.** While dragging, the graphics process needs 2.04 ms a frame beside 1.75 for
  Lightweight Charts, and on a crosshair move the page is taken 1.24 ms beside 0.95 for KLineChart.

With one chart of 2,000 bars no library lost a frame on this machine, so there the difference is room to
spare, not something you see.

An earlier version of the suite sent input in the middle of a frame, so on drag, zoom and crosshair some
libraries drew only every second move. Input now comes before the frame, and drawn frames are counted.

## Beside other libraries

<!-- web -->

Taken on 2026-12-27 at commit `7a6a83c` on an Apple M3 Pro with macOS 27.0.1, Chromium 161.0.8219.4, Lightweight Charts 5.4.0 and KLineChart 10.1.1: 5 rounds, 2 seconds a run. The screen showed 120 / 120 / 120 frames a second (median, lowest, highest). Power: AC Power, battery at 100 percent, low power mode off.

### Time the page is taken in each frame, mean in milliseconds

The median of the rounds, with the lowest and highest in brackets.

|  | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| 60 trades a second | 0.66 (0.64 to 0.70) | 0.66 (0.59 to 0.71) | 1.25 (1.22 to 1.26) (draws 50% of frames) | 1.20 (1.18 to 1.26) (draws 50% of frames) |
| Drag with the mouse | 0.89 (0.87 to 0.92) | 0.87 (0.84 to 1.04) | 1.24 (1.05 to 1.30) | 1.44 (1.38 to 1.67) |
| Flick with a finger | 0.74 (0.72 to 0.86) | 0.70 (0.62 to 0.70) | 0.96 (0.95 to 1.00) | 1.36 (1.33 to 1.39) |
| Zoom with the wheel | 0.84 (0.82 to 0.91) | 0.79 (0.75 to 0.82) | 1.27 (1.25 to 1.29) | 1.82 (1.77 to 1.85) |
| Move the crosshair | 0.77 (0.74 to 0.79) | 0.74 (0.72 to 0.75) | 1.54 (1.49 to 1.59) | 1.44 (1.33 to 1.47) |
| Trades and crosshair with 3 indicators and 10 drawings | 1.02 (0.91 to 1.07) | - | 2.33 (2.29 to 2.39) | 1.72 (1.62 to 1.72) |
| 60 trades a second on 50,000 bars | 0.65 (0.64 to 0.69) | 0.64 (0.58 to 0.68) | 14.2 (12.6 to 15.4) (draws 84% of frames) | 2.09 (2.01 to 2.13) (draws 51% of frames) |
| Drag on 50,000 bars | 0.90 (0.86 to 0.92) | 0.88 (0.86 to 0.88) | 1.14 (1.09 to 1.31) | 1.44 (1.38 to 1.67) |
| Trades with 3 indicators and 10 drawings on 50,000 bars | 0.79 (0.77 to 0.82) | - | 63.4 (63.1 to 63.9) | 4.99 (4.79 to 5.08) (draws 52% of frames) |
| 4 charts, 60 trades a second each | 0.66 (0.63 to 0.68) | 0.65 (0.62 to 0.66) | 1.92 (1.87 to 1.98) (draws 50% of frames) | 1.46 (1.42 to 1.56) (draws 50% of frames) |
| 9 charts, 60 trades a second each | 0.47 (0.35 to 0.52) | 0.39 (0.32 to 0.44) | 2.65 (2.64 to 2.68) (draws 50% of frames) | 1.81 (1.78 to 1.82) (draws 51% of frames) |

### What was sent and what was drawn

Input events + trades sent in one run: frames with drawing of all frames.

|  | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| 60 trades a second | 0 + 121: 241 of 241 | 0 + 120: 241 of 241 | 0 + 121: 121 of 242 | 0 + 120: 121 of 242 |
| Drag with the mouse | 241 + 0: 241 of 241 | 242 + 0: 242 of 242 | 242 + 0: 242 of 242 | 242 + 0: 242 of 242 |
| Flick with a finger | 33 + 0: 242 of 242 | 33 + 0: 242 of 242 | 33 + 0: 239 of 242 | 33 + 0: 239 of 242 |
| Zoom with the wheel | 242 + 0: 242 of 242 | 242 + 0: 242 of 242 | 242 + 0: 242 of 242 | 242 + 0: 242 of 242 |
| Move the crosshair | 242 + 0: 242 of 242 | 242 + 0: 242 of 242 | 242 + 0: 242 of 242 | 241 + 0: 241 of 241 |
| Trades and crosshair with 3 indicators and 10 drawings | 241 + 120: 241 of 241 | - | 242 + 121: 239 of 242 | 242 + 121: 241 of 242 |
| 60 trades a second on 50,000 bars | 0 + 121: 242 of 242 | 0 + 121: 242 of 242 | 0 + 117: 117 of 140 | 0 + 116: 116 of 229 |
| Drag on 50,000 bars | 242 + 0: 242 of 242 | 242 + 0: 242 of 242 | 241 + 0: 241 of 241 | 241 + 0: 241 of 241 |
| Trades with 3 indicators and 10 drawings on 50,000 bars | 0 + 121: 242 of 242 | - | 0 + 33: 33 of 33 | 0 + 117: 117 of 227 |
| 4 charts, 60 trades a second each | 0 + 484: 241 of 241 | 0 + 480: 241 of 241 | 0 + 484: 121 of 242 | 0 + 484: 121 of 241 |
| 9 charts, 60 trades a second each | 0 + 1089: 242 of 242 | 0 + 1089: 242 of 242 | 0 + 1089: 121 of 242 | 0 + 1080: 121 of 239 |

### The slowest frame of a hundred, milliseconds

|  | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| 60 trades a second | 1.04 | 1.15 | 3.14 (draws 50% of frames) | 3.75 (draws 50% of frames) |
| Drag with the mouse | 1.36 | 1.36 | 2.65 | 1.83 |
| Flick with a finger | 1.19 | 1.13 | 2.19 | 1.81 |
| Zoom with the wheel | 1.23 | 1.24 | 2.58 | 2.43 |
| Move the crosshair | 1.16 | 1.09 | 2.96 | 2.03 |
| Trades and crosshair with 3 indicators and 10 drawings | 1.70 | - | 4.72 | 2.92 |
| 60 trades a second on 50,000 bars | 1.11 | 1.04 | 33.5 (draws 84% of frames) | 3.33 (draws 51% of frames) |
| Drag on 50,000 bars | 1.39 | 1.37 | 2.54 | 1.81 |
| Trades with 3 indicators and 10 drawings on 50,000 bars | 1.28 | - | 78.6 | 11.3 (draws 52% of frames) |
| 4 charts, 60 trades a second each | 1.24 | 1.27 | 4.25 (draws 50% of frames) | 2.81 (draws 50% of frames) |
| 9 charts, 60 trades a second each | 0.81 | 0.77 | 5.52 (draws 50% of frames) | 3.44 (draws 51% of frames) |

### Frames lost, percent

|  | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| 60 trades a second | 0.0 | 0.0 | 0.0 (draws 50% of frames) | 0.0 (draws 50% of frames) |
| Drag with the mouse | 0.0 | 0.0 | 0.0 | 0.0 |
| Flick with a finger | 0.0 | 0.0 | 0.0 | 0.0 |
| Zoom with the wheel | 0.0 | 0.0 | 0.0 | 0.0 |
| Move the crosshair | 0.0 | 0.0 | 0.0 | 0.0 |
| Trades and crosshair with 3 indicators and 10 drawings | 0.0 | - | 0.0 | 0.0 |
| 60 trades a second on 50,000 bars | 0.0 | 0.0 | 42.3 (draws 84% of frames) | 5.0 (draws 51% of frames) |
| Drag on 50,000 bars | 0.0 | 0.0 | 0.0 | 0.0 |
| Trades with 3 indicators and 10 drawings on 50,000 bars | 0.0 | - | 86.8 | 6.2 (draws 52% of frames) |
| 4 charts, 60 trades a second each | 0.0 | 0.0 | 0.0 (draws 50% of frames) | 0.4 (draws 50% of frames) |
| 9 charts, 60 trades a second each | 0.0 | 0.0 | 0.0 (draws 50% of frames) | 1.2 (draws 51% of frames) |

### Processor time of the page and of the graphics process, milliseconds a frame

Page + graphics process = both. The page is every thread of its process, its share of the browser included. The graphics process is where the browser draws canvases; the page does not wait for it. This is work of the processor, not of the graphics card.

|  | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| 60 trades a second | 1.76 + 2.23 = **3.99** | 1.68 + 2.25 = **3.93** | 1.88 + 1.68 = **3.56** (draws 50% of frames) | 1.91 + 1.78 = **3.69** (draws 50% of frames) |
| Drag with the mouse | 1.83 + 3.02 = **4.85** | 1.82 + 3.04 = **4.86** | 2.12 + 2.87 = **4.99** | 2.21 + 2.49 = **4.70** |
| Flick with a finger | 1.77 + 2.45 = **4.22** | 1.74 + 2.50 = **4.24** | 1.81 + 2.76 = **4.57** | 2.13 + 2.44 = **4.57** |
| Zoom with the wheel | 1.91 + 2.65 = **4.56** | 1.82 + 2.60 = **4.42** | 2.13 + 2.95 = **5.08** | 2.74 + 2.74 = **5.48** |
| Move the crosshair | 1.75 + 2.14 = **3.89** | 1.70 + 2.13 = **3.83** | 2.37 + 2.33 = **4.70** | 2.22 + 2.82 = **5.04** |
| Trades and crosshair with 3 indicators and 10 drawings | 2.05 + 2.12 = **4.17** | - | 3.61 + 2.61 = **6.22** | 2.76 + 2.79 = **5.55** |
| 60 trades a second on 50,000 bars | 1.70 + 2.15 = **3.85** | 1.68 + 2.26 = **3.94** | 31.1 + 1.53 = **32.6** (draws 84% of frames) | 4.01 + 1.65 = **5.66** (draws 51% of frames) |
| Drag on 50,000 bars | 1.84 + 3.17 = **5.01** | 1.83 + 3.10 = **4.93** | 2.04 + 2.68 = **4.72** | 2.01 + 2.46 = **4.47** |
| Trades with 3 indicators and 10 drawings on 50,000 bars | 1.91 + 2.16 = **4.07** | - | 133 + 3.49 = **136** | 15.0 + 1.50 = **16.5** (draws 52% of frames) |
| 4 charts, 60 trades a second each | 1.66 + 3.20 = **4.86** | 1.57 + 3.17 = **4.74** | 2.99 + 2.74 = **5.73** (draws 50% of frames) | 2.43 + 3.21 = **5.64** (draws 50% of frames) |
| 9 charts, 60 trades a second each | 1.10 + 4.24 = **5.34** | 0.87 + 3.95 = **4.82** | 4.51 + 3.55 = **8.06** (draws 50% of frames) | 2.75 + 4.53 = **7.28** (draws 51% of frames) |

### Everything else

|  | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| Trades taken a second, thousands | 1,783 | 7,774 | 52 | 97 |
| Load 2,000 bars, ms | 0.70 | 0.75 | 4.91 | 8.56 |
| Load 50,000 bars, ms | 4.44 | 4.88 | 46.2 | 94.3 |
| Load 200,000 bars, ms | 6.47 | 7.29 | 178 | 358 |
| Memory with 50,000 bars, MB | 54.0 | 52.2 | 99.5 | 68.0 |
| First chart, candles only, server on the same machine, ms | 68.0 | 65.7 | 76.5 | 73.0 |
| First chart, candles only, 10 Mbit/s and 40 ms, ms | 378 | 280 | 179 | 183 |

### Download size, KB

Each row is the library alone, bundled and minified the same way. Every size is given with the same two compressions, gzip at level 9 and Brotli at level 11. 1 KB is 1,000 bytes. Sizes are those of commit `322bc3e`.

| Candles only | uncompressed | gzip 9 | Brotli 11 |
| --- | --: | --: | --: |
| nalgo-charts core: JavaScript | 41.6 | 15.9 | 14.3 |
| nalgo-charts core: chart module | 282.1 | 122.8 | 100.7 |
| **nalgo-charts core, both** | 323.7 | 138.7 | 115.0 |
| **Lightweight Charts**, candle series | 164.6 | 53.3 | 46.3 |
| **KLineChart**, which comes in one piece | 242.6 | 63.7 | 54.0 |

| With indicators and drawings | uncompressed | gzip 9 | Brotli 11 |
| --- | --: | --: | --: |
| nalgo-charts full build: JavaScript | 41.6 | 15.9 | 14.3 |
| nalgo-charts full build: chart module | 586.7 | 252.0 | 202.0 |
| **nalgo-charts full build, both** | 628.3 | 267.9 | 216.3 |
| nalgo-charts language module, loaded with the first indicator | 518.0 | 188.2 | 156.4 |
| **nalgo-charts full build with the language module** | 1146.3 | 456.1 | 372.8 |
| **KLineChart**, both built in | 242.6 | 63.7 | 54.0 |
| **Lightweight Charts**, line and histogram series; it has neither built in | 172.1 | 55.9 | 48.5 |

<!-- end of web -->

### Without a graphics card

Some remote desktops and virtual machines have none. nalgo-charts then fills its pixels with the processor
instead of using WebGL, and gives the browser only the parts that changed.

<!-- software -->

Taken on 2026-12-27 at commit `322bc3e` on an Apple M3 Pro with macOS 27.0.1, Chromium 161.0.8219.4, Lightweight Charts 5.4.0 and KLineChart 10.1.1: 3 rounds, 1 seconds a run. The screen showed 60 / 60 / 60 frames a second (median, lowest, highest). Power: AC Power, battery at 100 percent, low power mode off.

| time the page is taken, mean milliseconds a frame | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| 60 trades a second | 0.90 | 0.77 | 3.23 | 4.07 |
| Drag with the mouse | 2.25 | 2.03 | 2.77 | 3.90 |
| Move the crosshair | 1.24 | 1.25 | 1.97 | 0.95 |
| Trades and crosshair with 3 indicators and 10 drawings | 1.46 | - | 5.18 | 4.95 |

| processor time, page + graphics process = both, milliseconds a frame | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| 60 trades a second | 2.21 + 1.39 = **3.60** | 2.21 + 1.25 = **3.46** | 4.11 + 1.76 = **5.87** | 5.47 + 2.75 = **8.22** |
| Drag with the mouse | 3.21 + 2.04 = **5.25** | 2.90 + 1.89 = **4.79** | 3.86 + 1.75 = **5.61** | 5.08 + 2.44 = **7.52** |
| Move the crosshair | 2.30 + 1.21 = **3.51** | 2.46 + 1.25 = **3.71** | 2.91 + 1.84 = **4.75** | 1.44 + 2.82 = **4.26** |
| Trades and crosshair with 3 indicators and 10 drawings | 2.72 + 1.13 = **3.85** | - | 7.69 + 2.20 = **9.89** | 6.23 + 2.55 = **8.78** |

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
- The real mouse is kept away from the charts, as one that rests over the window would turn a crosshair on.
- Mouse, wheel and touch are the events a browser sends, made in the page, one a frame. They come before
  anything a chart does in that frame, as in a browser, so every library draws every move.
- A drag or a crosshair move changes the picture in every frame for all of them. With 60 trades a second on
  a screen of 120 frames, the other two draw 60 pictures and nalgo-charts 120, as it glides to the new price.
- The page is taken from the start of a frame until the browser has the picture. That includes waiting
  for the browser, as the page can do nothing else meanwhile.
- Compare the libraries within a row, not one row with another. A processor slows down when it has little
  to do: here the same fixed sum took 1.9 to 2.4 ms in the frames of one chart and 1.2 ms in those of nine.
  That is why nine charts can show less time than one. It can also make the lighter library of a row look
  slower than it is.
- A trade goes to each library through the call its docs name for live data, and never loads the bars
  again: `chart.tick` here, [`series.update`](https://tradingview.github.io/lightweight-charts/docs) for each
  series of Lightweight Charts, and the callback of
  [`subscribeBar`](https://klinecharts.com/en-US/guide/data-integration) in KLineChart.
- Loading is the time the page is busy from the call until the bars show. The objects a library takes
  are made before.
- Memory is what the page and the graphics process hold more after 50,000 bars than before, once the
  suite has let go of its own copies.
- The size is that of each library alone, bundled and minified with esbuild, and compressed by the same two
  programs for all.
- The charts of each library live in `bench/web/adapters`, in the build its package
  gives by default. A better way to use one of them is welcome.

### How indicators and drawings are made

Every chart gets EMA 9, 21 and 50, RSI 14, MACD 12, 26, 9 and ten trend lines at the same places.

| | nalgo-charts | Lightweight Charts | KLineChart |
| --- | --- | --- | --- |
| Indicators | three scripts in its indicator language, run by its language module | it has none: the suite works the values out, as an app would, and gives them to 6 line and 1 histogram series | its built-in `EMA`, `RSI` and `MACD` |
| On a trade | works out the newest bar | the suite works out the newest bar and calls `update` on all 9 series | works them out itself |
| Trend lines | its `segment` drawing | it has none: a series primitive for each line, which its docs name for drawing tools | its built-in `segment` overlay |

The code the suite adds for Lightweight Charts is in its times and in no download size.

### Long histories

Lightweight Charts slows down with 50,000 bars although a trade only updates the newest one. The call
itself is quick, 0.7 ms for candles and volume; the picture after it goes through every bar of each series
again. A page with only its own standalone build, set up as its docs show, takes 14 ms a frame for the same
trades. `enableConflation`, its option for long histories, changes nothing here, as it joins bars only once
they are less than half a pixel wide. An app that keeps fewer bars loaded does not have this cost.

### What the graphics process does

Most of that time is the browser taking over one canvas and showing it, not the chart. In a test at 60
frames a second without a window, 2.3 of 2.7 ms of a drag stayed with all triangles and uploads of
nalgo-charts left out and only an empty picture handed over.
The first four charts of a page draw straight on their own canvas, so nothing is copied from a shared one,
and there is no antialiasing by the graphics card.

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
