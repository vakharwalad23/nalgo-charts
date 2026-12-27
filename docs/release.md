# Releasing

Try everything first. This packs every package, installs each into an empty project, draws a chart with it
and then runs `make release-check`:

```bash
make release-dry-run
```

`make libraries` comes before it when the engine changed since the libraries in `dist/libraries` were built.

`make release-check` stops a release while anything on this page is open, and `npm publish` runs it
first. It wants every line below ticked for the version about to be published, with the day it was
tried, and the libraries of `make libraries` in `dist/libraries` with the hashes in
`packages/flutter/libraries.json`. The 64-bit Android ones must be aligned for pages of 16 KB.

No test here can stand in for these devices. Run an app on each with the libraries of the release: the
chart draws, moves with a finger or the mouse, and ticks. Then replace the text after the colon by the
day, the device and its system, and tick the line. Only the person who tried it ticks it. Libraries that
were built again are tried again.

`make phone-app` makes such an app for a phone in `build/phone`, with every control on made-up prices.
Connect the phone, or start a simulator, and run it there:

```bash
make phone-app
cd build/phone
flutter run --release
```

An iPhone simulator is enough, as there is no real iPhone to try it on; the README says so. A simulator
has no release mode: run it without `--release`. A real iPhone needs a team picked in the Xcode project
first.

## Tried by hand for 0.1.0

- [ ] Windows library: never run. It was built and inspected on another system.
- [x] iPhone simulator: 2026-12-27, iPhone 18 Pro with iOS 27.0. Ticks, a drag, a flick and a pinch; the
  touches came from a test inside the app, not from a finger.
- [ ] Android phone: no real phone tested, only built.

## Publishing

The repository is public first: an app in Flutter downloads its library from the release on GitHub, and the
pages of the registries show links and pictures from here. Publish from a clean `main` after
`make release-dry-run` ended without an error, as that also builds what the npm and pub.dev packages hold.

1. The release on GitHub with the files of `dist/libraries`:

   ```bash
   gh release create v0.1.0 dist/libraries/* --target main --title v0.1.0 --notes-file CHANGELOG.md
   ```

2. The crates, each after the ones it needs. crates.io takes five new crates at once and then one every ten
   minutes, so the first release takes about two and a half hours. Later ones may go at once, with
   `cargo publish --workspace --exclude nalgo-charts-lang-wasm`. Start with these five:

   ```bash
   cargo publish -p nalgo-charts-detect -p nalgo-charts-time -p nalgo-charts-core -p nalgo-charts-lang -p nalgo-charts-indicators
   ```

   Then one at a time with ten minutes between them, in this order: `alerts`, `compare`, `drawings`, `import`,
   `patterns`, `renko`, `replay`, `scene`, `sessions`, `shapes`, `trading`, `volume-profile`, all with
   `nalgo-charts-` before the name, then `nalgo-charts` and last `nalgo-charts-ffi`.

3. The npm packages, the chart before its controls:

   ```bash
   npm publish ./packages/web
   npm publish ./packages/web_ui
   ```

4. The pub.dev packages, in the same order, and after the crates, which an app without a ready library builds
   from:

   ```bash
   dart pub publish -C packages/flutter
   dart pub publish -C packages/flutter_ui
   ```

5. The demo, once GitHub Pages is set to deploy from GitHub Actions:

   ```bash
   gh workflow run demo.yml
   ```

A published version cannot be replaced. crates.io and pub.dev only let one be marked as not to use, and npm
lets one be removed for a short time.
