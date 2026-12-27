import { createChart, type Chart, type CreateOptions } from './chart.js'
import { follow, type ChartHooks, type MountedChart } from './follow.js'

/** What a wrapper takes: every option, and what to call once the chart is there. */
export interface ChartProps extends CreateOptions, ChartHooks<Chart> {}

/** Puts a chart in an element and keeps it at its properties, also while its module loads. */
export const mountChart = (container: Element, first: ChartProps): MountedChart<ChartProps> => {
  const { onReady: _ready, onError: _error, events: _events, ...options } = first
  return follow(createChart(container, options), first)
}
