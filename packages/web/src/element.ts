import type { Chart } from './chart.js'
import { EVENT_NAMES } from './events.js'
import type { MountedChart } from './follow.js'
import { mountChart, type ChartProps } from './mount.js'
import type { ChartType, ScaleMode } from './options.js'

export type { Chart } from './chart.js'
export type { ChartProps } from './mount.js'

/** The `<nalgo-chart>` element, a chart as large as the element. */
export interface ChartElement extends HTMLElement {
  /** The options the attributes have no room for, such as `bars` and `theme`; they win over them. */
  options: ChartProps
  /** The chart, null until its `ready` event. */
  readonly chart: Chart | null
}

// The attributes and the options they are
const ATTRIBUTES = {
  timeframe: (value: string) => ({ timeframe: value }),
  type: (value: string) => ({ type: value as ChartType }),
  scale: (value: string) => ({ scale: value as ScaleMode }),
  theme: (value: string) => ({ theme: value === 'light' ? ('light' as const) : ('dark' as const) }),
  zone: (value: string) => ({ zone: value }),
  locale: (value: string) => ({ locale: value }),
  label: (value: string) => ({ label: value }),
} satisfies Record<string, (value: string) => ChartProps>

// The view changes on every frame of a drag, and reading it costs a call; an app that needs it
// listens on the chart itself
const FORWARDED = EVENT_NAMES.filter((name) => name !== 'view')

/**
 * Defines the `<nalgo-chart>` element, which works in every framework and in none. It fires
 * `ready` once `chart` is there, `error` when it cannot be made, and the chart's own events with
 * their data in `detail`.
 */
export const defineChart = (name = 'nalgo-chart'): void => {
  if (customElements.get(name)) return
  customElements.define(name, elementClass())
}

// Made on the first call, since a server has no HTMLElement to extend
const elementClass = (): CustomElementConstructor =>
  class extends HTMLElement implements ChartElement {
    static readonly observedAttributes = Object.keys(ATTRIBUTES)

    #options: ChartProps = {}
    #mounted: MountedChart<ChartProps> | null = null
    #chart: Chart | null = null

    get options(): ChartProps {
      return this.#options
    }

    set options(options: ChartProps) {
      this.#options = options
      this.#mounted?.update(this.#props())
    }

    get chart(): Chart | null {
      return this.#chart
    }

    connectedCallback(): void {
      // Options a page set before the element was defined hide the ones of this class
      if (Object.hasOwn(this, 'options')) {
        const { options } = this
        delete (this as { options?: ChartProps }).options
        this.options = options
      }
      // Elements are inline until a page says otherwise, and an inline one has no size
      if (getComputedStyle(this).display === 'inline') this.style.display = 'block'
      this.#mounted = mountChart(this, this.#props())
    }

    disconnectedCallback(): void {
      this.#mounted?.destroy()
      this.#mounted = null
      this.#chart = null
    }

    attributeChangedCallback(): void {
      this.#mounted?.update(this.#props())
    }

    #props(): ChartProps {
      const props: ChartProps = {}
      for (const [name, read] of Object.entries(ATTRIBUTES)) {
        const value = this.getAttribute(name)
        if (value !== null) Object.assign(props, read(value))
      }
      Object.assign(props, this.#options)
      const { onReady, onError } = this.#options
      props.onReady = (chart) => {
        this.#chart = chart
        for (const event of FORWARDED) {
          chart.on(event, (detail) => this.dispatchEvent(new CustomEvent(event, { detail })))
        }
        onReady?.(chart)
        this.dispatchEvent(new CustomEvent('ready', { detail: chart }))
      }
      props.onError = (error) => {
        onError?.(error)
        this.dispatchEvent(new CustomEvent('error', { detail: error }))
      }
      return props
    }
  }

declare global {
  interface HTMLElementTagNameMap {
    'nalgo-chart': ChartElement
  }
}
