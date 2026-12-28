# Running the tests on each platform

What a test should be like is in [rules/testing.md](rules/testing.md). This page is about running them: what
each platform needs, what opens a window, what a person has to do, and what goes wrong on the way.

| Platform | Command | Needs | Opens a window |
|---|---|---|---|
| The crates, both packages for the web, Flutter without a device | `make check`, `make test` | `make setup` | no |
| The oldest Rust that is promised | `make check-oldest` | nothing, it installs that Rust | no |
| Chrome and Firefox, the whole list of steps | `make test-browsers` | Chrome | no |
| Safari, the same list | `make test-browsers BROWSERS=safari` | `safaridriver --enable` once | one |
| iOS simulators, the same list | `make device-apps`, `make test-devices` | Xcode, CocoaPods, `make libraries` | no |
| Android emulators, the same list | the same two | an Android SDK in `build/android-sdk`, see below | no |
| macOS, the same list | `make test-desktop` | Xcode, `make libraries` | one |
| Windows | the workflow `windows.yml` on GitHub | a start by hand | no |
| Linux | `make libraries` draws a chart with each library; the list never ran there | Docker | no |
| Speed of the engine | `make bench-check` | a machine that does nothing else | no |
| Speed beside other libraries | `make bench-web` | a machine left alone, on mains power | many |

[test/devices/README.md](../test/devices/README.md) tells what the list of steps does and how to name a
device.

## What needs a person

- Look at the pictures of a run, in `build/shots`. The steps know that something moved, not that it looks
  right.
- Try a real phone and a Windows computer that is not a virtual machine. An iPhone wants a team picked in the
  Xcode project first.
- Allow Safari to be driven, once.
- Leave the mouse and the machine alone during `make bench-web`. It fills the screen with windows.
- Start `windows.yml` and `demo.yml`.
- Publish. [release.md](release.md) has the steps.

## Android emulators

`test/devices/emulator.sh` works with a copy of the SDK, so that no test writes into your own. `ANDROID_HOME`
names yours here. `cp -c` makes copies that take no room on a Mac:

```bash
sdk=$PWD/build/android-sdk
mkdir -p "$sdk/ndk" "$sdk/cmake"
cp -Rc "$ANDROID_HOME/cmdline-tools" "$sdk/"
cp -Rc "$ANDROID_HOME/ndk/28.2.13676358" "$sdk/ndk/"
cp -Rc "$ANDROID_HOME/cmake/3.22.1" "$sdk/cmake/"
yes | "$sdk/cmdline-tools/latest/bin/sdkmanager" --sdk_root="$sdk" platform-tools emulator \
  "build-tools;37.0.0" "platforms;android-37.0" \
  "system-images;android-24;default;arm64-v8a" \
  "system-images;android-37.2;default;arm64-v8a" \
  "system-images;android-37.2;google_apis_ps16k;arm64-v8a"
```

- The images are the oldest system the React Native package runs on, a new one, and the new one with pages of
  16 KB. Gradle loads what else it wants, among it a second NDK for React Native.
- A link to the folder `cmdline-tools` is not enough: `avdmanager` then looks for images where the link leads.
- An image whose folder holds only `.installer` was not loaded to the end. Load it again.
- Before Android 9 Flutter gives fields no names. Android 7 has no dark mode, so its pictures stay light.

## iOS simulators

- `xcodebuild -downloadPlatform iOS -buildVersion 26.0` is the oldest one Apple still gives without a developer
  login. It loads 8 GB, and Xcode then makes a set of simulators for it.
- `xcrun simctl runtime delete` can remove the runtime from the list and leave its 7.5 GB on the disk ("did not
  reclaim its MobileAsset"). `xcrun simctl runtime scan-and-mount` brings it back to the list, sometimes only
  later, and then it can be deleted again.
- An iPad simulator tells apps of light and dark some seconds late. The driver waits for it.
- Two simulators that just started and an emulator are too much for 18 GB of memory: steps then run out of
  time. Run one after the other.

## The Windows library on a Mac

Wine refuses a library for the same reasons as Windows, as long as a function is looked for in the wrong DLL or a
DLL is missing. A container of `debian:trixie-slim` for `linux/amd64` with `wine`, `wine64` and
`gcc-mingw-w64-x86-64` is enough: compile `scripts/libraries/smoke.c` against the library and run it. That is a
quick look before `windows.yml`, not instead of it.

PowerShell hides why a DLL cannot be loaded behind `Value cannot be null. (Parameter 'path1')`.
`test/desktop/load.ps1` asks Windows itself.

## Traps

- `make libraries` empties `dist/libraries` first and needs Docker for Linux and Windows later. Start Docker
  before. The libraries of a release come back without a build with
  `gh release download v0.1.0 --dir dist/libraries`.
- `make libraries` writes the hashes too. When only the Windows or Linux one changed, name its target:
  `scripts/libraries.sh x86_64-pc-windows-gnu`.
- The hash of the engine inside an apk is another one than in `libraries.json`, as Gradle strips it. Run
  `llvm-strip --strip-unneeded` of the NDK on the released file to get the same.
- Builds use `--locked`. An edit of a `Cargo.toml` while one runs breaks it.
- Do not share a `CARGO_TARGET_DIR` between two checkouts while tests or benchmarks run.
- Install the packed React Native package into an app, as the scripts do. A link brings a second copy of React.
- Metro runs without watchman, which macOS keeps out of the Desktop folder.
- A terminal may not write where Firefox keeps its profiles on macOS 27. `MOZ_APP_DATA` names another folder.
- Node's `fetch` refuses port 4190 and WebKit does not open it, so the tests start at 4191. `make bench-page`
  serves on 4190: name another with `PORT` for Safari.
- A spoken text of the chart changes at most once a second. A step that compares two of them can also find
  them equal by chance: bars of one second repeat every 144 seconds in the example, so the flick uses bars of
  an hour.
