# Example for React Native and Expo

One app with a button for everything the chart does, over made-up prices. `plain` and `expo` hold what
the two kinds of project need beside it.

In a clone where `make libraries` ran:

```bash
make react-native-apps
```

That makes `build/react-native/plain` and `build/react-native/expo` with the packed package installed, as
npm would install it. Then, in one of them:

```bash
npx react-native run-ios
npx expo run:ios
```

The first is for `plain`, the second for `expo`; both take `android` as well.

No real phone was tested yet, only simulators and emulators.
