part of 'controller.dart';

/// The scene path of a controller: builds scene frames, keeps the base across frames and turns
/// each new atlas into an image, rendering layers instead until that image is ready.
mixin _ControllerScenes on ChangeNotifier {
  ChartEngine get engine;
  bool get _sceneMode;
  void invalidate();

  ChartScenes _scenes = ChartScenes.unavailable();
  ui.Image? _atlasImage;
  bool _atlasCurrent = false;
  int _atlasJob = 0;
  double _ratio = 1;

  /// The last scenes, base carried forward; not ready when the last frame was layered.
  ChartScenes get scenes => _scenes;

  /// The atlas image the current scenes point into, or null while it is being made.
  ui.Image? get atlasImage => _atlasCurrent ? _atlasImage : null;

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
    final s = engine.renderScenes(_ratio);
    if (!s.ready) {
      _scenes = s;
      return false;
    }
    _scenes = s.fresh || !_scenes.ready
        ? s
        : ChartScenes(ready: true, fresh: false, base: _scenes.base, live: s.live);
    final atlas = s.atlas;
    if (atlas != null) {
      _atlasCurrent = false;
      _makeAtlas(atlas, s.atlasRows);
    }
    return _atlasCurrent;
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
