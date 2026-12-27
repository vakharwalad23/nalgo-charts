# nalgo-charts for React Native

A candle chart for React Native and Expo, drawn with Skia by an engine written in Rust.

**Expo Go cannot show it**, since the engine is native code. Use a development build.

```bash
npm install nalgo-charts-react-native @shopify/react-native-skia react-native-gesture-handler react-native-reanimated react-native-worklets
```

```jsx
import { NalgoChart } from 'nalgo-charts-react-native'

const bars = [{ time: 1767225600000, open: 100, high: 104, low: 99, close: 103, volume: 1200 }]

export default () => (
  <NalgoChart
    style={{ flex: 1 }}
    timeframe="5m"
    bars={bars}
    onReady={(chart) => chart.tick(Date.now(), 103.5, 10)}
  />
)
```

Frames and touches run on the UI thread, so the chart keeps moving while JavaScript is busy. The compiled
engine is in the package; no Rust is needed.

The [guide](https://github.com/vakharwalad23/nalgo-charts/blob/main/docs/react-native.md) covers Expo, live
data, plugins, saving state and touches.

## Tested on

One [list of steps](https://github.com/vakharwalad23/nalgo-charts/blob/main/test/devices/README.md) ran
on each for 0.1.0:

| Where                                      | Versions                                       |
| ------------------------------------------ | ---------------------------------------------- |
| iPhone and iPad simulators, plain and Expo | iOS 26.0 and 27.2                              |
| Android emulators, plain and Expo          | Android 7.0 and 17, and 17 with pages of 16 KB |

No real phone was tested yet, neither an Android phone nor an iPhone, and no real tablet. Also not tested:
iOS before 26.

License: Apache-2.0. Copyright 2026 Dhruv Vakharwala.
