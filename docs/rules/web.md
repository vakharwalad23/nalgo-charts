# Web packages

- TypeScript with `strict`, `noUncheckedIndexedAccess` and `exactOptionalPropertyTypes`. No `any`, no
  non-null `!`, no `@ts-ignore`.
- The engine package has no runtime dependency. The framework wrappers are entries of the same package,
  such as `nalgo-charts/react`, with their framework as an optional peer dependency.
- A wrapper only passes options on: what more than one needs lives in `mount.ts`.
- The host is thin: it loads the module, passes input, paints and hands out events.
- Import without a side effect. The package loads in a server render and touches `window` only once a
  chart is attached.
- It works under a content security policy without `unsafe-eval` or inline script and style. Compiling
  WebAssembly needs `wasm-unsafe-eval`, which the docs say.
- Frames are requested only while something moves or changed.
- Memory views over WebAssembly are made again after any call that can grow the memory.
- Everything attached (listeners, observers, GPU objects) is let go when the chart is removed.
- Tests run in a real browser with generated bars, no network and no sleeps.
