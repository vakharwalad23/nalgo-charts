# Trying the chart on phones

The example apps on iOS simulators and Android devices, with real touches: load, live ticks, drag, flick,
pinch, crosshair, double tap, every chart type, timeframes, time zones, indicators, scripts, drawings,
alerts, orders, replay, light and dark, rotation, background, a restart with saved state, 50,000 bars and
four charts.

```bash
export ANDROID_HOME=/path/to/android-sdk
make device-apps
make test-devices DEVICES="<simulator id> emulator-5554"
```

`make device-apps` builds the Flutter, React Native and Expo examples. `make test-devices` runs them on
every device named and says what passed. `APPS="flutter expo"` picks some of them. Name a simulator by its
id (`xcrun simctl list devices`) and an Android device by its serial (`adb devices`). An app on it that
has the same id is removed first, with what it saved.

`emulator.sh` makes an Android emulator without a window inside `build/`, from the SDK that
[docs/testing.md](../../docs/testing.md#android-emulators) puts there:

```bash
test/devices/emulator.sh oldest 5582 "system-images;android-24;default;arm64-v8a" pixel
```

## What a machine checks, and what a person looks at

The steps are in `flutter.json` and `react-native.json`. A step fails when what it names does not show
within ten seconds, when the app ends, or when a value that should change does not. The value is mostly
what the chart tells a screen reader: the last price, and the prices or times on screen. So a machine
knows that a drag, a flick, a pinch and a double tap moved the chart, that prices tick, that an indicator
or a drawing was added, changed and deleted, and that a restart kept them.

It does not know whether the picture is right. Each run leaves about fifty pictures in
`build/shots/<device>/<app>`; look at them. A simulator says nothing about speed. No real phone was
tested yet, only simulators and emulators.

## Steps

| Step | What it does |
|---|---|
| `tap` | Presses an element once it stands still |
| `touch`, `double`, `hold` | Press at `at`, in parts of the element's width and height |
| `drag`, `flick` | Move from `from` to `to`; a drag rests at the end, and `held` takes a picture then |
| `pinch` | Two fingers, by `scale` |
| `type`, `replace` | Writes `text`, or writes it in place of what a field holds |
| `see`, `gone` | Waits for an element to show or to go |
| `keep`, `same`, `other` | Remembers a text `as` a name, then waits for it to be the same or another; `part` is a pattern whose group is compared |
| `rotate`, `look` | Turns the device, or changes it to light or dark |
| `background`, `reopen` | Leaves the app for `s` seconds, or ends it and starts it again |
| `wait`, `picture` | Waits `s` seconds, or saves the screen under `name` |

`on` is the exact name of an element, `has` a part of it. A step with `unless` is left out when an element
of that name is there, as phones and tablets differ; `|` stands between several names. `nth` says which
field is meant on Android before 9, where Flutter gives fields no names.

## Browsers

The same list runs on the web example with its ready-made controls, and `test/browsers/demo.json` on the
demo, which uses the chart alone. Both run in Chrome, in the Firefox of Playwright and in Safari:

```bash
make test-browsers BROWSERS="chrome firefox safari"
```

Chrome and Firefox open no window. Safari opens one, and first wants `safaridriver --enable` once. The
differences to a phone: a mouse drags and draws, a pinch is the wheel events of a trackpad, and turning the
device is a window of another shape. Safari takes no finger from a test, so there the button for the newest
bar stands in for the double tap, and the theme is set on the controls instead of on the Mac.

## Desktop

The same list runs in the example as a macOS or Windows app, with the library of `dist/libraries`:

```bash
make test-desktop SYSTEM=macos
```

It opens one window and leaves your mouse alone: Flutter's own test tools make the clicks, drags and
pinches inside the app, so this does not try how the system delivers them. The pictures are drawn from what
the window shows. There is a button for the double tap, and nothing to rotate.
