# React Native package

- The TypeScript rules of the [web packages](web.md) hold here too.
- What a chart does lives in `packages/web/src/base.ts` and the files it uses. `make` copies them here;
  they know no browser and no phone. Only what differs is written in this package.
- Frames, painting and touches are worklets on the UI thread. They call the engine directly and never wait
  for JavaScript.
- Every call into the engine takes the chart's lock, since both threads call it. No value of one
  JavaScript runtime is kept for the other.
- Skia is called through the objects it gives to JavaScript. Its Android library hides its own functions;
  the few this package needs come from the static library inside every app that has Skia.
- The engine is prebuilt, inside the package, and checked by hash in `pod install` and Gradle.
- 64-bit Android libraries have pages of 16 KB.
- Expo needs a development build. The guide says so first.
