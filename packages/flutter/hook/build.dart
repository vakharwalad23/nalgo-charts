import 'package:code_assets/code_assets.dart';
import 'package:hooks/hooks.dart';
import 'package:nalgo_charts/src/native/cargo.dart';

// The web build loads the WebAssembly file instead
void main(List<String> args) => build(args, (input, output) async {
  if (!input.config.buildCodeAssets) {
    return;
  }
  final code = input.config.code;
  final target = rustTarget(code);
  if (target == null) {
    throw UnsupportedError('no chart for ${code.targetOS} on ${code.targetArchitecture}');
  }
  final built = await buildWithCargo(
    crate: input.packageRoot.resolve('../../crates/nalgo-charts-ffi/'),
    target: target,
    code: code,
    output: input.outputDirectoryShared.resolve('cargo/'),
  );
  output.dependencies.addAll(built.sources);
  output.assets.code.add(
    CodeAsset(
      package: input.packageName,
      name: 'src/engine_ffi.dart',
      linkMode: DynamicLoadingBundled(),
      file: built.file,
    ),
  );
});
