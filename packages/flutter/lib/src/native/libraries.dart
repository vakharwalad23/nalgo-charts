import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';

/// The libraries a release of this package comes with: their files and the hashes of those.
final class LibraryList {
  /// A list.
  const LibraryList(this.version, this.hashes);

  /// Reads `libraries.json`; null when a checkout has none.
  static LibraryList? read(File file) {
    if (!file.existsSync()) {
      return null;
    }
    if (jsonDecode(file.readAsStringSync()) case {
      'version': final String version,
      'sha256': final Map<String, Object?> hashes,
    }) {
      return LibraryList(version, hashes.cast());
    }
    throw FormatException('not a list of libraries', file.path);
  }

  /// The release they belong to.
  final String version;

  /// SHA-256 by file name.
  final Map<String, String> hashes;

  /// Where a release keeps them.
  Uri get home =>
      Uri.parse('https://github.com/vakharwalad23/nalgo-charts/releases/download/v$version/');

  /// The file for a Rust target, null when the release has none.
  String? fileFor(String target) {
    // The ones for Windows are made with the GNU tools and load like any other
    final name = 'nalgo_charts_ffi-${target.replaceFirst('-msvc', '-gnu')}.';
    return hashes.keys.where((file) => file.startsWith(name)).firstOrNull;
  }

  /// A checked copy of `file` in `folder`, taken from `from`, a folder or an address that ends in a
  /// slash. Throws an [IOException] when it cannot be had and a [WrongLibrary] when it is not the
  /// one of the release.
  Future<File> fetch(String file, {required Uri from, required Directory folder}) async {
    final kept = File('${folder.path}/$file');
    final hash = hashes[file];
    if (kept.existsSync() && _hash(kept.readAsBytesSync()) == hash) {
      return kept;
    }
    final source = from.resolve(file);
    final bytes = source.isScheme('file')
        ? await File.fromUri(source).readAsBytes()
        : await _download(source);
    if (_hash(bytes) != hash) {
      throw WrongLibrary(source);
    }
    folder.createSync(recursive: true);
    // Whole or not at all, for a build that is stopped halfway
    return (File('${kept.path}.part')..writeAsBytesSync(bytes, flush: true)).renameSync(kept.path);
  }
}

/// A library whose hash is not the one its release names.
final class WrongLibrary implements Exception {
  /// The one at `source`.
  const WrongLibrary(this.source);

  /// Where it came from.
  final Uri source;

  @override
  String toString() => 'the library at $source is not the one this version was released with';
}

String _hash(List<int> bytes) => sha256.convert(bytes).toString();

Future<List<int>> _download(Uri from) async {
  final client = HttpClient()..connectionTimeout = const Duration(seconds: 20);
  try {
    final answer = await (await client.getUrl(from)).close();
    if (answer.statusCode != HttpStatus.ok) {
      throw HttpException('status ${answer.statusCode}', uri: from);
    }
    final bytes = BytesBuilder(copy: false);
    await answer.timeout(const Duration(seconds: 30)).forEach(bytes.add);
    return bytes.takeBytes();
  } on TimeoutException {
    throw HttpException('no answer', uri: from);
  } finally {
    client.close(force: true);
  }
}
