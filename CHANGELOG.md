# Changelog

All crates and packages share one version. Versions follow semantic versioning.

## 0.1.0

The first release:

- The engine as crates, for any host that can draw: `nalgo-charts` and one crate per plugin.
- `nalgo-charts` for web pages, with wrappers for React, Vue, Svelte and Angular and a custom element.
- `nalgo_charts` for Flutter on iOS, Android, macOS, Windows, Linux and the web.
- `nalgo-charts-react-native` for React Native and Expo, drawn with Skia, on iOS and Android.
- `nalgo-charts-ui` and `nalgo_charts_ui`, ready-made controls for the web and Flutter.
- An indicator language with 31 indicators, and an importer for Pine Script indicators.

Known issues:

- On a narrow chart the label of the highest price can cover a value in the legend.
