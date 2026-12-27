# Releasing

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
