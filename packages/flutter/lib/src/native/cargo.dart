import 'dart:convert';
import 'dart:io';

import 'package:code_assets/code_assets.dart';

/// The Rust target the engine is built for, or null for a system it does not run on.
String? rustTarget(CodeConfig code) => switch ((code.targetOS, code.targetArchitecture)) {
  (OS.android, Architecture.arm64) => 'aarch64-linux-android',
  (OS.android, Architecture.arm) => 'armv7-linux-androideabi',
  (OS.android, Architecture.x64) => 'x86_64-linux-android',
  (OS.iOS, Architecture.arm64) =>
    code.iOS.targetSdk == IOSSdk.iPhoneSimulator ? 'aarch64-apple-ios-sim' : 'aarch64-apple-ios',
  (OS.iOS, Architecture.x64) => 'x86_64-apple-ios',
  (OS.macOS, Architecture.arm64) => 'aarch64-apple-darwin',
  (OS.macOS, Architecture.x64) => 'x86_64-apple-darwin',
  (OS.linux, Architecture.arm64) => 'aarch64-unknown-linux-gnu',
  (OS.linux, Architecture.x64) => 'x86_64-unknown-linux-gnu',
  (OS.windows, Architecture.arm64) => 'aarch64-pc-windows-msvc',
  (OS.windows, Architecture.x64) => 'x86_64-pc-windows-msvc',
  _ => null,
};

/// The library cargo made and the source files it is made of.
typedef BuiltLibrary = ({Uri file, List<Uri> sources});

/// Builds the engine in the crate at `crate` for `target`, with its output kept under `output`.
/// `locked` holds cargo to the lockfile beside the crate.
Future<BuiltLibrary> buildWithCargo({
  required Uri crate,
  required String target,
  required CodeConfig code,
  required Uri output,
  bool locked = false,
}) async {
  final cargo = _cargo();
  final arguments = [
    'rustc',
    '--release',
    if (locked) '--locked',
    '--lib',
    '--crate-type=cdylib',
    '--target=$target',
    '--target-dir=${output.toFilePath()}',
    '--message-format=json-render-diagnostics',
    '--',
    ...linkArguments(code.targetOS),
  ];
  final ProcessResult run;
  try {
    run = await Process.run(
      cargo,
      arguments,
      workingDirectory: crate.toFilePath(),
      environment: _environment(code, target),
    );
  } on ProcessException {
    throw UnsupportedError('building the chart from source needs Rust, see https://rustup.rs');
  }
  final made = libraryOf('${run.stdout}', code.targetOS.dylibFileName(''));
  if (run.exitCode != 0 || made == null) {
    throw ProcessException(
      cargo,
      arguments,
      '${run.stderr}\nIf the target is missing: rustup target add $target',
      run.exitCode,
    );
  }
  final list = File(made.replaceFirst(RegExp(r'\.\w+$'), '.d'));
  return (
    file: Uri.file(made),
    sources: list.existsSync() ? sourcesOf(await list.readAsString()) : const <Uri>[],
  );
}

/// What the linker of `system` is told.
List<String> linkArguments(OS system) => [
  // Flutter writes its own install name into the library, which may be longer
  if (system == OS.macOS || system == OS.iOS) '-Clink-arg=-Wl,-headerpad_max_install_names',
  // Newer Android phones map memory in pages of 16 KB
  if (system == OS.android) '-Clink-arg=-Wl,-z,max-page-size=16384',
];

/// The library in cargo's messages, one JSON object a line; the last one is the crate's own.
/// `ending` is the file ending of the system, after an empty name.
String? libraryOf(String messages, String ending) {
  final suffix = ending.substring(ending.lastIndexOf('.'));
  String? out;
  for (final line in messages.split('\n').where((line) => line.startsWith('{'))) {
    if (jsonDecode(line) case {
      'reason': 'compiler-artifact',
      'filenames': final List<Object?> files,
    }) {
      out = files.whereType<String>().where((file) => file.endsWith(suffix)).firstOrNull ?? out;
    }
  }
  return out;
}

/// Writes a crate that is nothing but the engine as published on crates.io.
Uri publishedCrate(Uri folder, String version) {
  final crate = Directory.fromUri(folder)..createSync(recursive: true);
  void write(String name, String text) {
    final file = File.fromUri(crate.uri.resolve(name));
    // An unchanged file keeps its time, so cargo builds nothing again
    if (!file.existsSync() || file.readAsStringSync() != text) {
      file
        ..createSync(recursive: true)
        ..writeAsStringSync(text);
    }
  }

  write('Cargo.toml', '''
[package]
name = "nalgo-charts-library"
version = "$version"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
nalgo-charts-ffi = "=$version"

[profile.release]
lto = "thin"
codegen-units = 1
strip = true

[workspace]
''');
  write('src/lib.rs', 'pub use nalgo_charts_ffi::*;\n');
  return crate.uri;
}

/// The files a dependency list of cargo names: `library: source source`, spaces escaped.
List<Uri> sourcesOf(String list) {
  final line = list.split('\n').first;
  final from = line.indexOf(': ');
  return from < 0
      ? const []
      : [
          for (final m in RegExp(r'(?:\\ |[^ ])+').allMatches(line.substring(from + 2)))
            Uri.file(m[0]!.replaceAll(r'\ ', ' ')),
        ];
}

// An app started from Xcode or Android Studio has no shell path, so the usual place is tried too
String _cargo() {
  final windows = Platform.isWindows;
  final home = Platform.environment[windows ? 'USERPROFILE' : 'HOME'];
  final installed = File('$home/.cargo/bin/${windows ? 'cargo.exe' : 'cargo'}');
  return installed.existsSync() ? installed.path : 'cargo';
}

String _version(AppleVersion version) => '${version.major}.${version.minor}';

Map<String, String> _environment(CodeConfig code, String target) {
  switch (code.targetOS) {
    case OS.android:
      final compiler = code.cCompiler?.compiler;
      if (compiler == null) {
        return const {};
      }
      final clang = target.replaceFirst('armv7-', 'armv7a-');
      final linker = compiler.resolve(
        '$clang${code.android.targetNdkApi}-clang${Platform.isWindows ? '.cmd' : ''}',
      );
      final name = target.toUpperCase().replaceAll('-', '_');
      return {'CARGO_TARGET_${name}_LINKER': linker.toFilePath()};
    case OS.iOS:
      return {'IPHONEOS_DEPLOYMENT_TARGET': _version(code.iOS.deploymentVersion)};
    case OS.macOS:
      return {'MACOSX_DEPLOYMENT_TARGET': _version(code.macOS.deploymentVersion)};
    default:
      return const {};
  }
}
