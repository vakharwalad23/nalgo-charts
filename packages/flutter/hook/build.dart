import 'package:code_assets/code_assets.dart';
import 'package:hooks/hooks.dart';
import 'package:nalgo_charts/src/native/build.dart';

// The web build loads the WebAssembly files instead
void main(List<String> args) => build(args, (input, output) async {
  if (!input.config.buildCodeAssets) {
    return;
  }
  final library = await engineLibrary(input);
  output.dependencies.addAll(library.sources);
  output.assets.code.add(
    CodeAsset(
      package: input.packageName,
      name: 'src/engine_ffi.dart',
      linkMode: DynamicLoadingBundled(),
      file: library.file,
    ),
  );
});
