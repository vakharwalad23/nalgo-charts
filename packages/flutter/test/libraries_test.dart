@TestOn('vm')
library;

import 'dart:convert';
import 'dart:io';

import 'package:code_assets/code_assets.dart';
import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:nalgo_charts/src/native/cargo.dart';
import 'package:nalgo_charts/src/native/libraries.dart';

const String _name = 'nalgo_charts_ffi-aarch64-apple-ios.dylib';

void main() {
  final bytes = utf8.encode('a library');
  final list = LibraryList('1.2.3', {
    _name: '${sha256.convert(bytes)}',
    'nalgo_charts_ffi-aarch64-apple-ios-sim.dylib': '0',
    'nalgo_charts_ffi-x86_64-pc-windows-gnu.dll': '0',
  });
  late Directory folder;
  setUp(() => folder = Directory.systemTemp.createTempSync('nalgo_charts'));
  tearDown(() => folder.deleteSync(recursive: true));

  test('a release names one file per target', () {
    expect(list.fileFor('aarch64-apple-ios'), _name);
    expect(list.fileFor('aarch64-apple-ios-sim'), 'nalgo_charts_ffi-aarch64-apple-ios-sim.dylib');
    expect(list.fileFor('x86_64-pc-windows-msvc'), endsWith('windows-gnu.dll'));
    expect(list.fileFor('aarch64-pc-windows-msvc'), isNull);
    expect('${list.home}', endsWith('/releases/download/v1.2.3/'));
  });

  test('a library built from source fits the 16 KB pages of Android', () {
    expect(linkArguments(OS.android), ['-Clink-arg=-Wl,-z,max-page-size=16384']);
    expect(linkArguments(OS.linux), isEmpty);
  });

  test('a library is taken once, checked, and kept', () async {
    var asked = 0;
    final server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    addTearDown(() => server.close(force: true));
    server.listen((request) {
      asked++;
      request.response
        ..statusCode = request.uri.path == '/v1/$_name' ? 200 : 404
        ..add(bytes)
        ..close();
    });
    final from = Uri.parse('http://127.0.0.1:${server.port}/v1/');
    final got = await list.fetch(_name, from: from, folder: folder);
    expect(got.readAsBytesSync(), bytes);
    await list.fetch(_name, from: from, folder: folder);
    expect(asked, 1);
    got.writeAsStringSync('changed on disk');
    await list.fetch(_name, from: from, folder: folder);
    expect(asked, 2);
    expect(got.readAsBytesSync(), bytes);
    got.deleteSync();
    await expectLater(
      list.fetch(_name, from: from.resolve('/v2/'), folder: folder),
      throwsA(isA<IOException>()),
    );
  });

  test('a library that is not the released one is refused and not kept', () async {
    final source = Directory('${folder.path}/source')..createSync();
    File('${source.path}/$_name').writeAsStringSync('another library');
    final kept = Directory('${folder.path}/kept');
    await expectLater(
      list.fetch(_name, from: source.uri, folder: kept),
      throwsA(isA<WrongLibrary>()),
    );
    expect(kept.existsSync(), isFalse);
  });

  test('a list reads from its file, and a checkout has none', () {
    final file = File('${folder.path}/libraries.json');
    expect(LibraryList.read(file), isNull);
    file.writeAsStringSync('{"version":"1.0.0","sha256":{"a.so":"00"}}');
    expect(LibraryList.read(file)?.hashes, {'a.so': '00'});
    file.writeAsStringSync('[]');
    expect(() => LibraryList.read(file), throwsFormatException);
  });

  test('cargo says which library it made', () {
    String made(List<String> files) =>
        jsonEncode({'reason': 'compiler-artifact', 'filenames': files});
    final messages = [
      made(['/t/libserde.rlib']),
      made(['/t/libother_macro.dylib']),
      made(['/t/libengine.dylib']),
      '{"reason":"build-finished","success":true}',
      'a line of a build script',
    ].join('\n');
    expect(libraryOf(messages, 'lib.dylib'), '/t/libengine.dylib');
    expect(libraryOf(messages, '.dll'), isNull);
    expect(sourcesOf(r'/t/lib.so: /src/a.rs /my\ code/b.rs'), [
      Uri.file('/src/a.rs'),
      Uri.file('/my code/b.rs'),
    ]);
  });

  test('the crate that stands for the published engine is written once', () {
    final crate = publishedCrate(folder.uri.resolve('crate/'), '1.2.3');
    final manifest = File.fromUri(crate.resolve('Cargo.toml'));
    expect(manifest.readAsStringSync(), contains('nalgo-charts-ffi = "=1.2.3"'));
    final before = manifest.statSync().modified;
    publishedCrate(folder.uri.resolve('crate/'), '1.2.3');
    expect(manifest.statSync().modified, before);
  });
}
