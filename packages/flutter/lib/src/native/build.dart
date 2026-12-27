import 'dart:io';

import 'package:code_assets/code_assets.dart';
import 'package:hooks/hooks.dart';

import 'cargo.dart';
import 'libraries.dart';

/// Gets the engine for the system an app is built for. In this order: from the crate an app names
/// as `crate`, from the folder or address it names as `libraries`, from the sources around a
/// checkout, from the release on GitHub, and from the crate on crates.io.
Future<BuiltLibrary> engineLibrary(BuildInput input) async {
  final code = input.config.code;
  final target = rustTarget(code);
  if (target == null) {
    throw UnsupportedError('no chart for ${code.targetOS} on ${code.targetArchitecture}');
  }
  final output = input.outputDirectoryShared;
  Future<BuiltLibrary> cargo(Uri crate, {bool locked = false}) => buildWithCargo(
    crate: crate,
    target: target,
    code: code,
    output: output.resolve('cargo/'),
    locked: locked,
  );

  final own = input.userDefines.path('crate');
  if (own != null) {
    return cargo(_folder(own));
  }
  final root = input.packageRoot;
  final file = File.fromUri(root.resolve('libraries.json'));
  final list = LibraryList.read(file);
  final named = input.userDefines['libraries'];
  final checkout = root.resolve('../../crates/nalgo-charts-ffi/');
  if (named == null && Directory.fromUri(checkout).existsSync()) {
    return cargo(checkout, locked: true);
  }
  final name = list?.fileFor(target);
  if (list != null && name != null) {
    final address = '$named'.startsWith('https://') ? Uri.parse('$named') : null;
    final from = named == null ? list.home : address ?? input.userDefines.path('libraries')!;
    final folder = Directory.fromUri(output.resolve('libraries/'));
    try {
      final library = await list.fetch(name, from: _folder(from), folder: folder);
      return (file: library.uri, sources: [file.uri]);
    } on IOException catch (e) {
      if (named != null) {
        rethrow;
      }
      stderr.writeln('$e\nbuilding the chart from source instead');
    }
  }
  // Written during the build and changed by nothing else, so its files are no inputs of the build
  final built = await cargo(publishedCrate(output.resolve('crate/'), _version(root)));
  return (file: built.file, sources: const <Uri>[]);
}

Uri _folder(Uri uri) => uri.path.endsWith('/') ? uri : uri.replace(path: '${uri.path}/');

String _version(Uri root) {
  final text = File.fromUri(root.resolve('pubspec.yaml')).readAsStringSync();
  return RegExp(r'^version: (\S+)', multiLine: true).firstMatch(text)![1]!;
}
