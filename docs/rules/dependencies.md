# Dependencies and provenance

## Licenses
- Only permissive licenses that work with Apache-2.0: MIT, BSD, ISC, Zlib, Apache-2.0 and the like.
  `deny.toml` holds the list, with no exceptions and no ignored advisories. npm and pub.dev packages
  follow the same list.
- Fonts are under the SIL Open Font License, with its text beside the font.
- No code, test data or output from GPL, AGPL or unlicensed work, not even as a reference while
  writing.
- Never use a product, in a benchmark or otherwise, whose license bars benchmarking it or building a
  similar product.

## Adding one
- First ask whether the standard library or a few lines do the job.
- Check its license, its upkeep, what it pulls in, and what it adds to the web module.
- Versions are named once, in the workspace manifest.
- The web engine package has no runtime dependency. The controls have one each: `lit` (BSD-3) on the web
  and `material_ui` (BSD-3) in Flutter. The React Native package asks the app for Skia, Reanimated,
  Worklets and Gesture Handler (all MIT) and brings none itself.

## Provenance
- Work by others that ships with the project has an entry in `THIRD_PARTY.md`: what, from where, which
  license, what was changed.
- A formula taken from a book, a paper or a library's documentation names that source where the
  formula is written.
- Something without a clear origin does not go in.
