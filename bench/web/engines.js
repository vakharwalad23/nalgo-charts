// The libraries of the suite, each loaded only when it is its turn
export const ENGINES = {
  nalgo: {
    title: 'nalgo-charts',
    load: async () => (await import('./adapters/nalgo.js')).full,
  },
  nalgo_core: {
    title: 'nalgo-charts core',
    plugins: false,
    load: async () => (await import('./adapters/nalgo.js')).core,
  },
  lightweight: {
    title: 'Lightweight Charts',
    load: async () => (await import('./adapters/lightweight.js')).lightweight,
  },
  klinecharts: {
    title: 'KLineChart',
    load: async () => (await import('./adapters/klinecharts.js')).klinecharts,
  },
}
