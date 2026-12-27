import 'dart:js_interop';

@JS('localStorage')
external _Storage get _storage;

extension type _Storage(JSObject _) implements JSObject {
  external String? getItem(String key);
  external void setItem(String key, String text);
}

/// The text the browser keeps under a key.
Future<String?> read(String folder, String key) async => _storage.getItem(key);

/// Has the browser keep a text under a key.
Future<void> write(String folder, String key, String text) async => _storage.setItem(key, text);
