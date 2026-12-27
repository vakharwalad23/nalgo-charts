part of 'controller.dart';

// Passes over the scenes in one frame: each may ask for the words the one before made room for
const int _scenePasses = 3;

/// The scene path of a controller: builds scene frames, keeps the base across frames and turns
/// each new atlas into an image, rendering layers instead until that image and every word in it is
/// ready.
mixin _ControllerScenes on ChangeNotifier {
  ChartEngine get engine;
  bool get _sceneMode;
  void invalidate();

  ChartScenes _scenes = ChartScenes.unavailable();
  ui.Image? _atlasImage;
  bool _atlasCurrent = false;
  int _atlasJob = 0;
  double _ratio = 1;
  bool _wordsMissing = false;
  bool _drawingWords = false;
  final Map<WordKey, ChartWord> _words = {};

  /// The face of words the engine's own letters cannot write; the system's when null. The view sets
  /// it.
  String? fontFamily;

  /// The last scenes, base carried forward; not ready when the last frame was layered.
  ChartScenes get scenes => _scenes;

  /// The atlas image the current scenes point into, or null while it is being made.
  ui.Image? get atlasImage => _atlasCurrent && !_wordsMissing ? _atlasImage : null;

  /// Atlas images made so far, for tests and the frame time overlay.
  int atlasImages = 0;

  /// Device pixels per logical pixel the scenes are built for; the view sets it.
  double get devicePixelRatio => _ratio;
  set devicePixelRatio(double value) {
    if (value > 0 && value != _ratio) {
      _ratio = value;
      invalidate();
    }
  }

  // True when the frame is drawn from scenes; false asks the caller to render layers
  bool _renderScenes() {
    if (!_sceneMode) {
      return false;
    }
    _wordsMissing = false;
    var fresh = false;
    ChartScenes? atlas;
    for (var pass = 0; pass < _scenePasses; pass++) {
      final s = engine.renderScenes(_ratio);
      if (!s.ready) {
        _scenes = s;
        return false;
      }
      fresh = fresh || s.fresh;
      _scenes = ChartScenes(
        ready: true,
        fresh: fresh,
        base: s.fresh || !_scenes.ready ? s.base : _scenes.base,
        live: s.live,
      );
      atlas = s.atlas == null ? atlas : s;
      _wordsMissing = s.wordsWanted;
      if (!s.wordsWanted || !_supplyWords()) {
        break;
      }
    }
    if (atlas case ChartScenes(atlas: final rgba?, :final atlasRows)) {
      _atlasCurrent = false;
      _makeAtlas(rgba, atlasRows);
    }
    return atlasImage != null;
  }

  // Hands over the words the scenes wait for; false while they are still being drawn
  bool _supplyWords() {
    final wanted = <WordKey>[
      for (final w in jsonDecode(engine.wantedTexts()) as List<Object?>)
        if (w case {'text': final String text, 'px': final num px}) (text, px.toDouble()),
    ];
    final missing = [
      for (final w in wanted)
        if (!_words.containsKey(w)) w,
    ];
    if (missing.isEmpty) {
      for (final word in wanted.map((w) => _words[w]).nonNulls) {
        // A word that is not taken would be asked for again on every frame
        if (!engine.supplyText(word)) {
          engine.supplyText(blankWord());
        }
      }
      _words.clear();
      return wanted.isNotEmpty;
    }
    if (!_drawingWords) {
      _drawingWords = true;
      unawaited(_drawWords(missing));
    }
    return false;
  }

  Future<void> _drawWords(List<WordKey> missing) async {
    Map<WordKey, ChartWord> drawn;
    try {
      drawn = await drawWords(missing, fontFamily);
    } finally {
      _drawingWords = false;
    }
    // One that could not be drawn stays blank, or the chart would wait for it for ever
    _words.addAll({for (final w in missing) w: drawn[w] ?? blankWord()});
    if (!_disposedScenes) {
      invalidate();
    }
  }

  void _makeAtlas(Uint8List rgba, int rows) {
    final job = ++_atlasJob;
    ui.decodeImageFromPixels(rgba, sceneAtlasSize, rows, ui.PixelFormat.rgba8888, (image) {
      if (job != _atlasJob || _disposedScenes) {
        image.dispose();
        return;
      }
      _atlasImage?.dispose();
      _atlasImage = image;
      _atlasCurrent = true;
      atlasImages++;
      invalidate();
    });
  }

  bool _disposedScenes = false;

  void _disposeScenes() {
    _disposedScenes = true;
    _atlasImage?.dispose();
    _atlasImage = null;
  }
}
