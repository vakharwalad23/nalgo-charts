import { report } from './report.js'

/** Where a point of a shape is: a time or a share of the width, a price or a share of the height. */
export interface Anchor {
  /** Milliseconds since 1970. */
  time?: number
  price?: number
  /** Share of the price pane's width, 0 at its left edge and 1 at its right. */
  x?: number
  /** Share of the price pane's height, 0 at its top and 1 at its bottom. */
  y?: number
  /** Pixels to move the point by, whatever the zoom. */
  dx?: number
  dy?: number
}

/** What the price pane shows and where it is on the chart. */
export interface ChartView {
  /** Times at its left and right edge, in milliseconds; NaN before bars load. */
  from: number
  to: number
  /** Prices at its top and bottom; NaN before bars load. */
  top: number
  bottom: number
  /** Its rectangle inside the chart, in CSS pixels. */
  x: number
  y: number
  width: number
  height: number
}

/** The selected chart pattern. Prices are decimal texts, null when there is none yet. */
export interface SelectedPattern {
  /** Null when no pattern is selected; then nothing else is there. */
  id: number | null
  kind?: string
  label?: string
  scale?: 'small' | 'medium' | 'large'
  stage?: string
  expected?: 'up' | 'down' | 'either'
  direction?: 'up' | 'down' | null
  /** 1 to 10. */
  quality?: number
  breakout?: string | null
  target?: string | null
  invalidation?: string | null
}

/** Something a reader did with a shape. */
export type ShapeEvent =
  | { type: 'hover'; id: string | null }
  | { type: 'press' | 'click'; id: string; time: number | null; price: number }
  | { type: 'drag' | 'drop'; id: string; points: Anchor[] }

/** Every event of a chart with what it carries. Prices are decimal texts on the tick grid. */
export interface ChartEvents {
  /** The view nears the oldest bar: load older ones and hand them to `prepend`. */
  needHistory: undefined
  /** What the price pane shows changed. */
  view: ChartView
  /** A trade opened a bar, so the one before it closed. */
  barOpened: undefined
  /** What `saveState` returns changed. */
  stateChanged: undefined
  /** A press in pick mode started a replay, or a replay reached the newest bar. */
  replayChanged: undefined
  /** An alert line was dragged to a new price. */
  alertMoved: { id: string; price: string }
  /** The reader asked for an alert at the crosshair, with Alt+A. */
  alertRequested: { price: string }
  /** A trade crossed an alert. */
  alertFired: { id: string; price: string }
  /** An order line was dropped at a new price; `problem` says why the price is refused. */
  lineDropped: {
    id: string
    from: string
    to: string
    followers: { id: string; price: string }[]
    problem: 'above_upper_limit' | 'below_lower_limit' | 'unreadable' | null
  }
  /** A button on an order line was pressed. */
  lineButton: { id: string; button: string }
  /** A line that cannot move was pressed. */
  lineLocked: { id: string; reason: string | null }
  /** A click while click trading is armed. */
  tradeAt: { side: 'buy' | 'sell'; price: string; order_type: 'limit' | 'stop-limit' }
  /** The selected drawing changed; null for none. */
  drawingSelected: { id: string | null }
  /** The selected chart pattern changed or moved on. */
  patternSelected: SelectedPattern
  /** A reader pointed at, pressed or moved a shape. */
  shape: ShapeEvent
  /** An event of a plugin that has none of the above. */
  plugin: { plugin: string; name: string; data: unknown }
}

/** The name of every event. */
export const EVENT_NAMES = [
  'needHistory',
  'view',
  'barOpened',
  'stateChanged',
  'replayChanged',
  'alertMoved',
  'alertRequested',
  'alertFired',
  'lineDropped',
  'lineButton',
  'lineLocked',
  'tradeAt',
  'drawingSelected',
  'patternSelected',
  'shape',
  'plugin',
] as const satisfies readonly (keyof ChartEvents)[]

/** The name of an event. */
export type ChartEventName = keyof ChartEvents

/** What listens to an event. */
export type ChartListener<K extends ChartEventName> = (event: ChartEvents[K]) => void

// The events by the numbers the module gives them
const NUMBERED = [
  'alertMoved',
  'alertRequested',
  'alertFired',
  'lineDropped',
  'lineButton',
  'lineLocked',
  'tradeAt',
  'drawingSelected',
  'patternSelected',
] as const satisfies readonly ChartEventName[]

const NAMED = NUMBERED.length + 1

/** The listeners of one chart. */
export class Emitter {
  readonly #listeners = new Map<ChartEventName, Set<(event: never) => void>>()

  on<K extends ChartEventName>(name: K, listener: ChartListener<K>): () => void {
    let set = this.#listeners.get(name)
    if (!set) this.#listeners.set(name, (set = new Set()))
    set.add(listener)
    return () => set.delete(listener)
  }

  has(name: ChartEventName): boolean {
    return (this.#listeners.get(name)?.size ?? 0) > 0
  }

  emit<K extends ChartEventName>(name: K, event: ChartEvents[K]): void {
    this.#listeners.get(name)?.forEach((listener) => {
      // One listener that throws must not keep the event from the others or stop the frame
      try {
        ;(listener as ChartListener<K>)(event)
      } catch (error) {
        report(error)
      }
    })
  }

  /** Hands out an event as the module wrote it. */
  emitRaw(kind: number, fields: string): void {
    const data: unknown = JSON.parse(fields)
    const name = NUMBERED[kind - 1]
    if (name) {
      this.emit(name, data as never)
    } else if (kind === NAMED) {
      const named = data as ChartEvents['plugin']
      if (named.plugin === 'shapes' && named.data !== null) {
        this.emit('shape', { type: named.name, ...named.data } as ShapeEvent)
      } else {
        this.emit('plugin', named)
      }
    }
  }

  clear(): void {
    this.#listeners.clear()
  }
}
