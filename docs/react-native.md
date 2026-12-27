# The chart in a React Native app

**Expo Go cannot show this chart.** It holds only the native code Expo put into it, and the engine is
native code. With Expo, make a [development build](#expo); it opens your project just like Expo Go does.

The chart is drawn with [React Native Skia](https://shopify.github.io/react-native-skia/). Frames and
touches run on the UI thread and call the engine from there, so the chart keeps moving while JavaScript
is busy.

## Install

```bash
npm install nalgo-charts-react-native @shopify/react-native-skia react-native-gesture-handler react-native-reanimated react-native-worklets
cd ios && pod install
```

`babel.config.js` needs the plugin of the worklets, as the last one:

```js
module.exports = {
  presets: ['module:@react-native/babel-preset'],
  plugins: ['react-native-worklets/plugin'],
}
```

React Native 0.88 or newer, iOS 15.1 and Android 7 or newer. The engine is in the package for iOS
devices, both kinds of iOS simulator, and Android on `arm64-v8a`, `armeabi-v7a` and `x86_64`. Nothing is
downloaded and no Rust is needed. `pod install` and Gradle compare each library with its hash and stop
when one differs.

There is no engine for 32-bit x86, so name the others in `android/gradle.properties`:

```properties
reactNativeArchitectures=arm64-v8a,armeabi-v7a,x86_64
```

### Expo

```bash
npx expo install nalgo-charts-react-native @shopify/react-native-skia react-native-gesture-handler react-native-reanimated react-native-worklets expo-dev-client
```

Add the plugin, which sets the line of `gradle.properties` above, to `app.json`:

```json
{ "expo": { "plugins": ["nalgo-charts-react-native"] } }
```

Then build the app once and open it. After that, changes to JavaScript load as usual:

```bash
npx expo run:ios
npx expo run:android
```

A build with EAS needs nothing more. Expo sets the worklets plugin of Babel itself.

## The first chart

```tsx
import { useRef } from 'react'
import { NalgoChart, type Chart } from 'nalgo-charts-react-native'

const bars = [{ time: 1767225600000, open: 100, high: 104, low: 99, close: 103, volume: 1200 }]

export default function App() {
  const chart = useRef<Chart | null>(null)
  return (
    <NalgoChart
      style={{ flex: 1 }}
      timeframe="5m"
      bars={bars}
      label="ACME, 5 minutes"
      onReady={(made) => {
        chart.current = made
        made.tick(Date.now(), 103.5, 10)
      }}
      onError={console.error}
    />
  )
}
```

The component takes every option of a chart as a property and follows it when it changes. They are the
options of the [web package](web.md), and so are the calls of the chart `onReady` hands over: both
packages share that code. What differs:

- `image()` answers with the bytes of a PNG file.
- `destroy()` is the component's job.
- There is no `wasm` option and nothing to load for indicators.

Give `bars` a new array only when there are new bars: the component compares the array, not what is in it.
Declare it outside of the component or in `useMemo`.

## Live data

Call `tick`, `update` or `prepend` on the chart instead of changing `bars`. No component renders again for
a trade. [Live data](live-data.md) has the rest.

```tsx
useEffect(() => socket.onTrade(({ time, price, size }) => chart.current?.tick(time, price, size)), [])
```

## Events

```tsx
<NalgoChart
  bars={bars}
  events={{
    needHistory: () => loadOlder().then((older) => chart.current?.prepend(older)),
    lineDropped: ({ id, to }) => moveOrder(id, to),
    stateChanged: () => save(chart.current?.saveState()),
  }}
/>
```

[Saved state](saved-state.md) and [plugins](plugins.md) hold for React Native as well.

```tsx
import { builtIns } from 'nalgo-charts-react-native/indicators'

const macd = builtIns.find(({ id }) => id === 'macd')
await chart.current?.indicators.set('macd', macd.source)
```

## Touches

One finger moves the chart and a flick lets it glide. Two fingers zoom. A finger that rests for a moment
moves the crosshair until it lifts. Two taps show the newest bars again. The chart takes a touch as soon as
it begins, so a list around it scrolls beside the chart, not on it.

## Controls

The ready-made toolbar, menus and dialogs exist for the [web and Flutter](ui.md), not yet for React Native.
An app draws its own buttons and calls the chart, as the examples do.

## Languages

Numbers, dates and names of months come from the phone. The JavaScript engine of React Native knows less of
them on iOS than on Android, such as short forms of large numbers. What it lacks is written in English;
`words` sets it.

## Examples

`packages/react_native/example` is one app for plain React Native and for Expo. In a clone with the
[native libraries](release.md) built:

```bash
make react-native-apps
```
