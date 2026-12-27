import 'dart:typed_data';

import 'events.dart';

/// The version of the engine's functions this package calls.
const int chartAbi = 1;

/// Numbers [ChartEngine.view] answers.
const int viewFields = 8;

/// Fields of one bar in a load: time in ms, open, high, low, close, volume.
const int barFields = 6;

/// What an input did, as bits.
extension type const ChartFlags(int bits) {
  /// The chart needs drawing again.
  bool get redraw => bits & 1 != 0;

  /// The view nears the oldest bar; load older bars and prepend them.
  bool get needHistory => bits & 2 != 0;

  /// Drawings changed.
  bool get drawingsChanged => bits & 4 != 0;

  /// A divider drag changed pane heights.
  bool get panesChanged => bits & 8 != 0;

  /// Replay started from a press in pick mode.
  bool get replayChanged => bits & 32 != 0;

  /// Events with data are queued; read them with [ChartEngine.takeEvents].
  bool get event => bits & 64 != 0;

  /// A tick opened a bar, so the one before it closed.
  bool get barOpened => bits & 128 != 0;
}

/// A pointer event kind, numbered as the engine reads it.
enum ChartPointerKind {
  /// Pressed.
  down(0),

  /// Moved.
  move(1),

  /// Released.
  up(2),

  /// Taken away by the system.
  cancel(3),

  /// Left the chart.
  leave(4);

  const ChartPointerKind(this.code);

  /// The engine's number.
  final int code;
}

/// A pointing device, numbered as the engine reads it.
enum ChartDevice {
  /// Mouse or trackpad.
  mouse(0),

  /// Finger.
  touch(1),

  /// Stylus.
  pen(2);

  const ChartDevice(this.code);

  /// The engine's number.
  final int code;
}

/// The pointer cursor the engine asks for, numbered as it answers it.
enum ChartCursor {
  /// The crosshair marks the spot.
  cross(0),

  /// A row moves up and down: a pane divider, a trade line, an alert or the price axis.
  rows(1),

  /// A drawing under the pointer can be moved.
  move(2),

  /// The chart is being dragged.
  grabbing(3),

  /// A button.
  press(4);

  const ChartCursor(this.code);

  /// The engine's number.
  final int code;

  /// The cursor of a number; the crosshair for one this version does not know.
  static ChartCursor of(int code) => values.firstWhere((c) => c.code == code, orElse: () => cross);
}

/// How the price axis maps and labels prices, numbered as the engine reads it.
enum ChartScaleMode {
  /// Equal price steps are equal distances.
  linear(0),

  /// Equal ratios are equal distances.
  log(1),

  /// Labelled as the change from the first visible close.
  percent(2),

  /// Labelled with the first visible close as 100.
  indexed(3);

  const ChartScaleMode(this.code);

  /// The engine's number.
  final int code;
}

/// Whether drawing points and the crosshair snap to the bar under the pointer, numbered as the
/// engine reads it.
enum ChartMagnet {
  /// Prices follow the pointer.
  off(0),

  /// Snaps when a price of the bar is near the pointer.
  weak(1),

  /// Always snaps to the nearest price of the bar.
  strong(2);

  const ChartMagnet(this.code);

  /// The engine's number.
  final int code;
}

/// How the price series is drawn, numbered as the engine reads it.
enum ChartType {
  /// Filled candles.
  candles(0),

  /// Rising candles outlined, falling ones filled.
  hollowCandles(1),

  /// Open, high, low and close bars.
  bars(2),

  /// Heikin Ashi candles; the last price stays the real close.
  heikinAshi(3),

  /// A line through the closes.
  line(4),

  /// A line through the closes with the area under it filled.
  area(5),

  /// A line split and filled above and below the first visible close.
  baseline(6),

  /// A line that holds each close until the next bar.
  stepLine(7),

  /// Bricks of one size, drawn when the price moves by it; time has no even step.
  renko(8);

  const ChartType(this.code);

  /// The engine's number.
  final int code;
}

/// One frame of encoded paint calls, owned by Dart.
final class ChartFrame {
  /// A frame; `vertices` (`x y` pairs), `colors` (ARGB per vertex) and `indices` (corners
  /// counted from each run's first vertex) hold the triangles that vertices ops (op 7) draw.
  ChartFrame(this.words, this.text, {Float32List? vertices, Int32List? colors, Uint16List? indices})
    : floats = words.buffer.asFloat32List(words.offsetInBytes, words.length),
      vertices = vertices ?? Float32List(0),
      colors = colors ?? Int32List(0),
      indices = indices ?? Uint16List(0);

  /// An empty frame.
  ChartFrame.empty() : this(Uint32List(0), Uint8List(0));

  /// Opcode and field words.
  final Uint32List words;

  /// The same words read as floats.
  final Float32List floats;

  /// UTF-8 bytes the text ops point into.
  final Uint8List text;

  /// Triangle vertices as `x y` pairs.
  final Float32List vertices;

  /// One ARGB color per vertex.
  final Int32List colors;

  /// Triangle corners, three per triangle, counted from the first vertex of their run.
  final Uint16List indices;
}

/// The layered frames of one render. A host keeps the base and the overlay and draws base,
/// live, overlay, then top over each other, which stacks every mark as a single frame does.
final class ChartLayers {
  /// Layers; `base` holds the base then the overlay from word `baseSplit`, and `live` the live
  /// part then the top and the pointer from word `liveSplit`.
  const ChartLayers({
    required this.fresh,
    required this.base,
    required this.baseSplit,
    required this.live,
    required this.liveSplit,
  });

  /// Nothing drawn yet.
  ChartLayers.empty()
    : this(
        fresh: false,
        base: ChartFrame.empty(),
        baseSplit: 0,
        live: ChartFrame.empty(),
        liveSplit: 0,
      );

  /// Whether the base and overlay were drawn again. An engine leaves `base` empty when they were
  /// not; the controller then carries the kept one forward, so hosts always see the base to draw.
  final bool fresh;

  /// The base, then the overlay.
  final ChartFrame base;

  /// The word where the overlay starts in `base`.
  final int baseSplit;

  /// The live part, then the top and the pointer.
  final ChartFrame live;

  /// The word where the top starts in `live`.
  final int liveSplit;
}

/// One scene frame: triangles over the glyph atlas, drawn as one vertex list per batch.
final class ChartScene {
  /// A scene; `batches` holds [sceneBatchWords] words per batch.
  const ChartScene({
    required this.positions,
    required this.uvs,
    required this.colors,
    required this.indices,
    required this.batches,
    required this.split,
  });

  /// Nothing to draw.
  ChartScene.empty()
    : this(
        positions: Float32List(0),
        uvs: Float32List(0),
        colors: Int32List(0),
        indices: Uint16List(0),
        batches: Uint32List(0),
        split: 0,
      );

  /// `x y` pairs in logical pixels.
  final Float32List positions;

  /// `u v` pairs in atlas pixels.
  final Float32List uvs;

  /// `0xAARRGGBB` per vertex.
  final Int32List colors;

  /// Indices counted from each batch's first vertex.
  final Uint16List indices;

  /// First index, index count, first vertex, vertex count, then the clip in device pixels.
  final Uint32List batches;

  /// The batch where the second part starts.
  final int split;

  /// Number of batches.
  int get batchCount => batches.length ~/ sceneBatchWords;
}

/// Words per batch in [ChartScene.batches].
const int sceneBatchWords = 8;

/// Side of the glyph atlas in texels.
const int sceneAtlasSize = 1024;

/// A word drawn by the app's text engine for an engine that has no letters for it.
final class ChartWord {
  /// A word; `left` and `top` lead from its start on the baseline to its picture.
  const ChartWord({
    required this.width,
    required this.height,
    required this.left,
    required this.top,
    required this.advance,
    required this.coverage,
  });

  /// Pixels across the picture.
  final int width;

  /// Pixels down the picture.
  final int height;

  /// Pixels from the start of the word to the picture's left edge.
  final int left;

  /// Pixels from the baseline to the picture's top edge, below zero above it.
  final int top;

  /// How far the text after the word moves.
  final double advance;

  /// A byte per pixel, row by row.
  final Uint8List coverage;
}

/// The scene frames of one render: like [ChartLayers], as triangles.
final class ChartScenes {
  /// Scenes; `atlas` is set when the atlas image changed.
  const ChartScenes({
    required this.ready,
    required this.fresh,
    required this.base,
    required this.live,
    this.atlas,
    this.atlasRows = 0,
    this.wordsWanted = false,
  });

  /// The engine cannot build scenes; draw layers instead.
  ChartScenes.unavailable()
    : this(ready: false, fresh: false, base: ChartScene.empty(), live: ChartScene.empty());

  /// Whether the scenes were built.
  final bool ready;

  /// Whether the base and overlay were built again; when not, `base` is empty and the kept
  /// one still holds.
  final bool fresh;

  /// The base, then the overlay.
  final ChartScene base;

  /// The live part, then the top and the pointer.
  final ChartScene live;

  /// Premultiplied `r g b a` atlas texels, [sceneAtlasSize] wide, when the atlas changed.
  final Uint8List? atlas;

  /// Rows in [atlas].
  final int atlasRows;

  /// Whether a word waits for [ChartEngine.supplyText] because the atlas has no letters for it.
  final bool wordsWanted;
}

/// One chart inside the engine: native through FFI or WebAssembly on the web.
abstract interface class ChartEngine {
  /// Starts over with `timeframe` (such as `5m`) of `periodMs`; false when unreadable.
  bool configure(String timeframe, int periodMs);

  /// Sets the eight theme colors, each `0xrrggbbaa`: bg, grid, text, muted, up, down, accent,
  /// line.
  void theme(List<int> colors);

  /// Sets the size in logical pixels.
  void resize(double width, double height);

  /// Replaces the bars; `bars` holds `barFields` values per bar, oldest first.
  void load(Float64List bars, {required bool lastForming});

  /// Replaces the newest stretch of bars with a fresh copy, keeping the older bars and the view;
  /// false when the copy does not reach back to the bars held.
  bool catchUp(Float64List bars, {required bool lastForming});

  /// Adds older bars; returns how many were new.
  int prepend(Float64List bars);

  /// A trade; true when the chart needs drawing again.
  ChartFlags tick(int atMs, double price, double volume);

  /// Adds or replaces a compare series drawn over the main one, colour `0xrrggbbaa`, bars in
  /// the `load` layout; false when refused (empty or long id, four series already, no close).
  bool setCompare(String id, String label, int color, Float64List bars);

  /// Removes a compare series; false when there was none.
  bool removeCompare(String id);

  /// A trade on a compare series; true when the chart needs drawing again.
  bool compareTick(String id, int atMs, double price);

  /// A pointer event at `atMs`, milliseconds of any monotonic clock, which gives a flick its
  /// speed; without a time there is no flick.
  ChartFlags pointer(
    ChartPointerKind kind,
    int id,
    ChartDevice device,
    double x,
    double y, {
    double atMs = double.nan,
  });

  /// A wheel or trackpad scroll at `atMs`; scrolls close in time keep one direction.
  ChartFlags wheel(double dx, double dy, double x, double y, {double atMs = double.nan});

  /// A trackpad pinch that scales by `factor` about a point.
  ChartFlags pinch(double factor, double x, double y);

  /// The cursor after the last pointer event.
  ChartCursor cursor();

  /// Whether the press in progress holds something to move or place.
  bool holding();

  /// A key press by physical code (`KeyR`); `mods` bits are 1 alt, 2 ctrl, 4 meta, 8 shift.
  ChartFlags key(String code, int mods, {bool repeat = false});

  /// Fits the latest bars again.
  void resetView();

  /// Sets how the price axis maps and labels prices.
  void scaleMode(ChartScaleMode mode);

  /// The lowest and highest price on screen; null before bars load.
  (double, double)? screenPrices();

  /// Sets how the price series is drawn.
  void chartType(ChartType type);

  /// Sets colors past the theme's eight, lines, labels, legend and the scale's unit from a JSON
  /// document; what it leaves out takes its default. False when unreadable.
  bool look(String lookJson);

  /// Sets the best bid, the best ask and the previous close, null for one without a value; true
  /// when a frame is due.
  bool quote({double? bid, double? ask, double? previousClose});

  /// The size of a Renko brick, null for any other type.
  double? brickSize();

  /// Changes drawings from a JSON object: `next` is the look of new ones, `hidden` hides them
  /// all, and with an `id` its `style`, `text`, `locked` or `do` (`delete`, `duplicate`, `front`,
  /// `back`); without one `locked` and `delete` reach every drawing.
  ChartFlags editDrawings(String changeJson);

  /// Sets the magnet for drawing points and the crosshair.
  void magnet(ChartMagnet magnet);

  /// Adds or replaces an alert line at `price`, a decimal string; false when refused.
  bool setAlert(String id, String label, String price, {bool triggered = false});

  /// Removes an alert line; false when there is none.
  bool removeAlert(String id);

  /// Shows the chart patterns of the scales whose bits are set (1 small, 2 medium, 4 large) with
  /// at least `minQuality` (1 to 10); no bit hides them.
  void showPatterns(int scaleBits, int minQuality);

  /// Selects a pattern by id and brings it on screen, queueing its event; false when it is not
  /// on the loaded bars at the scales shown.
  bool focusPattern(int id);

  /// Lets go of the selected pattern; false when none was.
  bool clearPattern();

  /// Adds the selected pattern's lines as trend lines; true when the drawings changed.
  bool copyPattern();

  /// The events queued since the last call, oldest first.
  List<ChartEvent> takeEvents();

  /// Null when indicators can compile now. Otherwise loads the part of the engine that runs
  /// them and completes when they can; a failed load throws and the next call tries again.
  Future<void>? prepareIndicators();

  /// Adds or replaces an indicator from its script; the error when it does not compile, with the
  /// code `unavailable` before [prepareIndicators] is done.
  ChartIndicatorError? setIndicator(String id, String source, {Map<String, Object?> inputs});

  /// Removes an indicator; false when there is none.
  bool removeIndicator(String id);

  /// Shows or hides an indicator; false when there is none.
  bool indicatorVisible(String id, bool visible);

  /// Sets the user's plot colors of an indicator, one `#rrggbb` per plot or null for the plot's
  /// own; an empty list gives every plot its own color back. False when there is none.
  bool indicatorColors(String id, List<String?> colors);

  /// Sets the trading sessions as open and close times in ms.
  void setSessions(List<(int, int)> sessions);

  /// Sets the running session's open time, null for none.
  void sessionOpen(int? openMs);

  /// Sets the session bands; false when one is unreadable.
  bool setBands(List<ChartBand> bands);

  /// Sets the tick size and price limits as decimal strings; false when unreadable.
  bool setTerms(String tickSize, {String? upperLimit, String? lowerLimit});

  /// Sets the trade lines from the client JSON array; false when unreadable.
  bool setLines(String linesJson);

  /// Whether the stop loss and target of a group follow their entry.
  void followExits(bool on);

  /// Arms click trading on a side, null for off.
  void clickTrade(ChartSide? side);

  /// Shows or hides the volume bars.
  void showVolume(bool on);

  /// Shows or hides the session bands.
  void showBands(bool on);

  /// Sets the drawings from their stored JSON array; returns how many were kept.
  int setDrawings(String drawingsJson);

  /// Sets the trade marks from a JSON array of `{time, price, side, label}`, the time in UTC
  /// milliseconds and the side `buy` or `sell`; returns how many were kept.
  int setTradeMarks(String marksJson);

  /// The drawings as their stored JSON array.
  String drawings();

  /// Takes back the last drawing change; true when the drawings changed and need saving.
  bool undo();

  /// Makes the last undone drawing change again; true when the drawings changed.
  bool redo();

  /// Keeps a copy of the selected drawing; false when none is selected.
  bool copyDrawing();

  /// Pastes the copied drawing 5 bars later and selects it; true when the drawings changed.
  bool pasteDrawing();

  /// Starts replay, or moves its point, at the last bar opened at or before `atMs`.
  bool startReplay(int atMs);

  /// Shows the next replay bar; stepping onto the last bar ends replay.
  bool replayStep();

  /// Hides the newest replay bar.
  bool replayBack();

  /// Ends replay and shows every bar again.
  bool stopReplay();

  /// Turns pick mode on or off: the next press on the price pane starts replay at its bar.
  void replayPick(bool on);

  /// Bars shown while replaying, 0 when not replaying.
  int replayShown();

  /// Shows the visible range volume profile in `rows` rows (clamped to 4 to 200); 0 hides it.
  void volumeProfile(int rows);

  /// Picks the drawing tool by its stored name (`segment`, `longPosition`), or null to
  /// stop drawing; false when the name is unknown and drawing stopped.
  bool setTool(String? name);

  /// Sets the time, in UTC milliseconds, the bar-close countdown reads, or null to hide it;
  /// true when its text changed and a frame is due.
  bool setNow(int? nowMs);

  /// Turns smoothing on with a glide time constant of `ms` milliseconds, or off with zero: the
  /// forming bar, the fitted price scale and the slide after a new bar glide between frames.
  void setSmoothing(double ms);

  /// Steps the glides to the frame time `nowMs`, a monotonic clock in milliseconds (the
  /// display's frame time, so steps follow vsync).
  ChartMotion advance(double nowMs);

  /// The stored height share of the pane of indicator `id`, or null for the default.
  double? paneShare(String id);

  /// Stores the height share of the pane of indicator `id`, or null for the default.
  void setPaneShare(String id, double? share);

  /// Draws a frame and copies it into Dart memory.
  ChartFrame render();

  /// Draws the layered frames and copies what changed into Dart memory: the base and overlay
  /// only when the base was drawn again.
  ChartLayers renderLayers();

  /// The plugins in this build, the bits of `ChartPlugin`.
  int plugins();

  /// Sets the zones by IANA name: the one times are shown in and the exchange's, null for the same
  /// one. False, with nothing changed, when one is unknown.
  bool setZones(String shown, String? exchange);

  /// Sets how numbers and words are written from a JSON document; false when unreadable.
  bool locale(String localeJson);

  /// Sets how many trades the forming bar holds, on a chart whose bars count them.
  void setTrades(int trades);

  /// Times at the left and right edge of the price pane, prices at its top and bottom, NaN before
  /// bars load, then its `x`, `y`, width and height.
  Float64List? view();

  /// The words the scenes wait for, a JSON array of `{text, px}`.
  String wantedTexts();

  /// Hands over the first of [wantedTexts]; false when none is wanted or it does not fit.
  bool supplyText(ChartWord word);

  /// What compiling an indicator for this chart finds, without showing it: a JSON object of
  /// `diagnostics` and `summary`. Null when the inputs do not read. Needs [prepareIndicators].
  String? checkIndicator(String timeframe, String source, String inputsJson);

  /// Shows the shapes of a JSON array in place of the present ones; returns how many were kept.
  int setShapes(String shapesJson);

  /// Adds a shape or changes the one of its id; false when it does not read.
  bool putShape(String shapeJson);

  /// Removes a shape; false when there is none.
  bool removeShape(String id);

  /// What the reader changed, as a JSON object.
  String saveState();

  /// Puts back what [saveState] returned; false when it does not read.
  bool restoreState(String stateJson);

  /// Builds the scene frames for `scale` device pixels per logical pixel and copies what
  /// changed into Dart memory: the base only when it was built again, the atlas when it grew.
  ChartScenes renderScenes(double scale);

  /// Frees the chart.
  void dispose();
}

/// What a frame step of the glides did.
extension type const ChartMotion(int bits) {
  /// Something moved: draw again.
  bool get redraw => bits & 1 != 0;

  /// Something still glides: step again on the next frame.
  bool get moving => bits & 2 != 0;

  /// The view glided near the oldest bar; load older bars and prepend them.
  bool get needHistory => bits & 4 != 0;
}
