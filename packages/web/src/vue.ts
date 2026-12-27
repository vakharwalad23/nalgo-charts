import { defineComponent, h, onBeforeUnmount, onMounted, shallowRef, toRaw, watch } from 'vue'
import type { PropType } from 'vue'

import type { Chart } from './chart.js'
import type { MountedChart } from './follow.js'
import { mountChart, type ChartProps } from './mount.js'

// Without Vue's proxies around them: reading ten thousand bars through one is slow
const plain = (options: ChartProps): ChartProps =>
  Object.fromEntries(Object.entries(options).map(([name, value]) => [name, toRaw(value)]))

/**
 * A chart as a Vue component: `options` holds every option, and `ready` hands over the chart, which
 * a template ref also has as `chart`. Replace a list of bars instead of changing it in place.
 */
export const NalgoChart = defineComponent({
  name: 'NalgoChart',
  props: { options: { type: Object as PropType<ChartProps>, default: () => ({}) } },
  emits: {
    ready: (_chart: Chart) => true,
    error: (_error: unknown) => true,
  },
  setup(props, { emit, expose }) {
    const box = shallowRef<HTMLElement | null>(null)
    const chart = shallowRef<Chart | null>(null)
    let mounted: MountedChart<ChartProps> | null = null
    const all = (): ChartProps => {
      const options = plain(props.options)
      return {
        ...options,
        onReady: (made) => {
          chart.value = made
          options.onReady?.(made)
          emit('ready', made)
        },
        onError: (error) => {
          options.onError?.(error)
          emit('error', error)
        },
      }
    }
    onMounted(() => {
      if (box.value) mounted = mountChart(box.value, all())
    })
    watch(all, (options) => mounted?.update(options))
    onBeforeUnmount(() => {
      mounted?.destroy()
      chart.value = null
    })
    expose({ chart })
    return () => h('div', { ref: box, style: { width: '100%', height: '100%' } })
  },
})
