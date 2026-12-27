# Web packages

- TypeScript with `strict`, `noUncheckedIndexedAccess` and `exactOptionalPropertyTypes`. No `any`, no
  non-null `!`, no `@ts-ignore`.
- The engine package has no runtime dependency. Framework wrappers have only their framework, as a
  peer dependency.
- The host is thin: it loads the module, passes input, paints and hands out events.
- Import without a side effect. The package loads in a server render and touches `window` only once a
  chart is attached.
- It works under a content security policy without `unsafe-eval` or inline script and style. Compiling
  WebAssembly needs `wasm-unsafe-eval`, which the docs say.
- Frames are requested only while something moves or changed.
- Memory views over WebAssembly are made again after any call that can grow the memory.
- Everything attached (listeners, observers, GPU objects) is let go when the chart is removed.
- Tests run in a real browser with generated bars, no network and no sleeps.
