import 'local_storage_io.dart' if (dart.library.js_interop) 'local_storage_web.dart' as local;

/// Where a chart keeps what its reader set up. An app can put its own server behind it.
abstract interface class ChartStorage {
  /// The text kept under a key; null when there is none.
  Future<String?> read(String key);

  /// Keeps a text under a key.
  Future<void> write(String key, String text);
}

/// Forgets everything when the app closes.
final class MemoryChartStorage implements ChartStorage {
  final Map<String, String> _kept = {};

  @override
  Future<String?> read(String key) async => _kept[key];

  @override
  Future<void> write(String key, String text) async => _kept[key] = text;
}

/// Keeps everything on this device: in the local storage of the browser, and elsewhere as one file
/// per key in a folder.
final class LocalChartStorage implements ChartStorage {
  /// Storage in `folder`, which is made when it is not there; the web needs none.
  const LocalChartStorage(this.folder);

  /// The folder of the files, such as the app's support folder.
  final String folder;

  @override
  Future<String?> read(String key) => local.read(folder, key);

  @override
  Future<void> write(String key, String text) => local.write(folder, key, text);
}
