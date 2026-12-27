import 'dart:io';

File _file(String folder, String key) => File('$folder/${Uri.encodeComponent(key)}.json');

/// The text of a key's file.
Future<String?> read(String folder, String key) async {
  final file = _file(folder, key);
  return file.existsSync() ? file.readAsString() : null;
}

/// Writes a key's file whole, so one cut short never takes the place of the last one.
Future<void> write(String folder, String key, String text) async {
  final file = _file(folder, key);
  await file.parent.create(recursive: true);
  final next = File('${file.path}.next');
  await next.writeAsString(text, flush: true);
  await next.rename(file.path);
}
