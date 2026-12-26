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
Future<BuiltLibrary> buildWithCargo({
  required Uri crate,
  required String target,
  required CodeConfig code,
  required Uri output,
}) async {
  final cargo = _cargo();
  final run = await Process.run(
    cargo,
    [
      'rustc',
      '--release',
      '--locked',
      '--lib',
      '--crate-type=cdylib',
      '--target=$target',
      '--target-dir=${output.toFilePath()}',
      '--',
      // Flutter writes its own install name into the library, which may be longer
      if (code.targetOS == OS.macOS || code.targetOS == OS.iOS)
        '-Clink-arg=-Wl,-headerpad_max_install_names',
    ],
    workingDirectory: crate.toFilePath(),
    environment: _environment(code, target),
  );
  if (run.exitCode != 0) {
    throw ProcessException(
      cargo,
      ['rustc', '--target=$target'],
      '${run.stderr}\nIf the target is missing: rustup target add $target',
      run.exitCode,
    );
  }
  final folder = output.resolve('$target/release/');
  final file = folder.resolve(code.targetOS.dylibFileName('nalgo_charts_ffi'));
  final list = File.fromUri(
    folder.resolve(code.targetOS == OS.windows ? 'nalgo_charts_ffi.d' : 'libnalgo_charts_ffi.d'),
  );
  final sources = list.existsSync() ? sourcesOf(await list.readAsString()) : <Uri>[];
  return (file: file, sources: sources);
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
