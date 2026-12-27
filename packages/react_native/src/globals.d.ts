// What React Native has on every thread this package uses, and its types do not name

declare const performance: { now(): number }
declare function queueMicrotask(run: () => void): void
