/**
 * Where the smaller module is that holds the chart without its plugins: pass it as the `wasm`
 * option of every chart on a page that needs none of them.
 */
export const coreWasm = (): URL => new URL('../wasm/nalgo_chart_core.wasm', import.meta.url)
