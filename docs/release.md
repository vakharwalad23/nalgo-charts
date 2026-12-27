# Releasing

Try everything first. This packs every package, installs each into an empty project, draws a chart with it
and then runs `make release-check`. The projects for React Native and Expo are drawn in an iOS simulator it
makes and removes again:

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

iPhone simulators and Android emulators are enough for a release. No real phone was tested yet, and every
README says so. A simulator has no release mode: run it without `--release`. A real iPhone needs a team
picked in the Xcode project first.

## Tried by hand for 0.1.0

- [x] Windows library: 2026-12-27, Windows Server 2025 on x86-64, a virtual machine of GitHub. `windows.yml`
  loaded it, ran the tests and took the example app through the same list, and its pictures were looked at.
- [x] iPhone simulator: 2026-12-27, iPhone 18 Pro with iOS 27.2 and iPhone 17 with iOS 26.0. The whole list
  of `make test-devices` passed, with touches from outside the app, and its pictures were looked at.
- [x] Android emulator: 2026-12-27, Android 7.0, 17, and 17 with pages of 16 KB. The same list passed on
  each, and its pictures were looked at.
- [ ] A real phone: not tried yet, neither an Android phone nor an iPhone. `make release-check` does not wait
  for it. Tick it and change every README when someone tried one.

## Publishing

Every step ends with a way to see that it worked. Go on only then. A published version cannot be replaced:
crates.io and pub.dev only let one be marked as not to use, and npm lets one be removed for a short time.

1. **Merge** the open pull requests, and publish from a clean `main` with fresh packages. Docker or OrbStack
   must run for the libraries of Linux and Windows, and `ANDROID_HOME` must name an Android SDK with an NDK:

   ```bash
   git switch main && git pull
   make setup
   make libraries
   make release-dry-run
   ```

   Worked when every package is said to be drawn and nothing is reported as open. Look at the pictures in
   `build/dry-run`.

2. **Make the repository public.** An app in Flutter downloads its library from the release on GitHub, and
   the pages of the registries show links and pictures from here:

   ```bash
   gh repo edit vakharwalad23/nalgo-charts --visibility public --accept-visibility-change-consequences
   ```

   Worked when https://github.com/vakharwalad23/nalgo-charts opens in a private window. Then add the
   triggers named at the top of `.github/workflows/ci.yml`.

3. **Check Windows**, unless its line above is ticked for the library of this release. It
   builds the library, loads it, runs the tests and takes the example app through the list of steps:

   ```bash
   gh workflow run windows.yml
   gh run watch
   gh run download --name pictures --dir build/windows
   ```

   Worked when the run is green, the pictures show charts, and the hash its first job prints is the one in
   `packages/flutter/libraries.json`: then it tried the file of the release. Then tick the Windows line above,
   name what was tried in the readmes, and merge that. The packages carry these readmes, so get them before
   going on. The check must end without a word:

   ```bash
   git pull
   make release-check
   ```

4. **The release on GitHub** with the files of `dist/libraries`:

   ```bash
   gh release create v0.1.0 dist/libraries/* --target main --title v0.1.0 --notes-file CHANGELOG.md
   ```

   Worked when the files come back as they were, with no difference shown:

   ```bash
   gh release download v0.1.0 --dir build/release
   diff -r build/release dist/libraries
   ```

5. **The crates.** crates.io takes five new names at once and then one every ten minutes, so the first
   release takes about two and a half hours. The command shows what it will do and asks before it starts. It
   waits by itself, and run again after a failure it goes on with what is missing:

   ```bash
   cargo login
   make publish-crates
   ```

   Worked when the same command says that 0 are left, and a new project builds with
   `cargo add nalgo-charts`. The pages on https://docs.rs/nalgo-charts follow within the hour.

6. **The npm packages**, the chart before its controls:

   ```bash
   npm login
   npm publish ./packages/web
   npm publish ./packages/web_ui
   npm publish ./packages/react_native
   ```

   Worked when each answers with 0.1.0:

   ```bash
   npm view nalgo-charts version
   npm view nalgo-charts-ui version
   npm view nalgo-charts-react-native version
   ```

7. **The pub.dev packages**, in this order, and after the crates, which an app without a ready library builds
   from:

   ```bash
   dart pub publish -C packages/flutter
   dart pub publish -C packages/flutter_ui
   ```

   Worked when a new app gets them and builds with the library from the release:

   ```bash
   flutter create build/fresh
   cd build/fresh
   flutter pub add nalgo_charts nalgo_charts_ui
   flutter build macos
   ```

8. **The demo**, once GitHub Pages is set to deploy from GitHub Actions in the settings of the repository:

   ```bash
   gh workflow run demo.yml
   gh run watch
   ```

   Worked when https://vakharwalad23.github.io/nalgo-charts/ shows a chart.
