/** An indicator that comes with the chart, as a text to show or to start from. */
export interface BuiltIn {
  /** Stable, such as `ema-ribbon`. */
  id: string
  name: string
  /** One sentence on what it draws. */
  description: string
  /** What `chart.indicators.set` takes. */
  source: string
}

/** Every indicator that comes with the chart. */
export const builtIns: readonly BuiltIn[]
