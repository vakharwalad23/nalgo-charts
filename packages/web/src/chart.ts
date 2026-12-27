import { BaseChart } from './base.js'
import { chartModule, Engine } from './engine.js'
import { listen } from './input.js'
import type { ChartOptions } from './options.js'
import { Surface } from './surface.js'
import type { ChartModule, WasmSource } from '../wasm/nalgo_chart.mjs'

/** What is chosen once, when a chart is made. */
export interface CreateOptions extends ChartOptions {
  /** The chart module, when it is not beside the package: `nalgo-charts/core` has a smaller one. */
  wasm?: WasmSource
  /** The indicator module, when it is not beside the package. */
  indicatorsWasm?: WasmSource
  /**
   * `auto` draws with the graphics card, and with the processor where there is none. `webgl2` and
   * `canvas` choose one; without WebGL2 a chart uses `canvas` whatever is chosen.
   */
  renderer?: 'auto' | 'webgl2' | 'canvas'
}

const CURSORS = ['crosshair', 'ns-resize', 'move', 'grabbing', 'pointer'] as const
const MOVING = 2
const WANTS_HISTORY = 4

/** A chart in an element of the page. `createChart` makes one. */
export class Chart extends BaseChart {
  readonly #surface: Surface
  readonly #stopInput: () => void
  #frame = 0
  #stale = false

  /** @internal */
  constructor(container: Element, module: ChartModule, options: CreateOptions) {
    const { wasm: _, indicatorsWasm, renderer, ...rest } = options
    super(new Engine(module, indicatorsWasm), rest)
    this.#surface = new Surface(container, renderer ?? 'auto', {
      resized: () => {
        this.#resize()
        this.#paint()
      },
      shown: (on) => {
        this.shown = on
        if (on && this.#stale) this.redraw()
        this.tellTime()
      },
      redraw: () => this.redraw(),
    })
    this.#stopInput = listen(this.#surface.root, {
      pointer: (kind, id, device, x, y, at) => {
        this.respond(this.engine.x.nalgo_chart_pointer(this.engine.h, kind, id, device, x, y, at))
        if (device === 0) this.#point()
      },
      wheel: (dx, dy, x, y, at) =>
        this.respond(this.engine.x.nalgo_chart_wheel(this.engine.h, dx, dy, x, y, at)),
      pinch: (factor, x, y) =>
        this.respond(this.engine.x.nalgo_chart_pinch(this.engine.h, factor, x, y)),
      key: (code, modifiers, repeat) => this.pressKey(code, modifiers, repeat),
      holding: () => this.engine.x.nalgo_chart_holding(this.engine.h) !== 0,
      resetView: () => this.resetView(),
    })
    try {
      this.start()
      this.#resize()
      this.load(this.options.bars)
      this.#paint()
    } catch (error) {
      this.destroy()
      throw error
    }
  }

  /** The element that holds the picture and takes the keys. */
  get element(): HTMLElement {
    return this.#surface.root
  }

  /** What draws the chart now. */
  get renderer(): 'webgl2' | 'canvas' {
    return this.#surface.renderer
  }

  /** @internal */
  get keepsBase(): boolean {
    return this.#surface.keepsBase
  }

  /** The chart as an image file. */
  async image(type = 'image/png', quality?: number): Promise<Blob> {
    if (this.gone) throw new Error('the chart is gone')
    this.#paint()
    return this.#surface.image(type, quality)
  }

  /** Asks for a frame; many calls before the next one draw once. */
  redraw(): void {
    if (this.gone) return
    if (!this.shown) {
      this.#stale = true
      return
    }
    this.#frame ||= requestAnimationFrame(this.#step)
  }

  /** Takes the chart off the page and lets go of everything it holds. */
  override destroy(): void {
    if (this.gone) return
    cancelAnimationFrame(this.#frame)
    this.#stopInput()
    this.#surface.free()
    super.destroy()
  }

  /** @internal */
  protected override say(text: string): void {
    this.#surface.root.setAttribute('aria-label', text)
  }

  readonly #step = (now: number): void => {
    this.#frame = 0
    const { x, h } = this.engine
    // The time the frame is shown for, not the clock, so every step is one frame long
    const motion = this.options.smoothing > 0 ? x.nalgo_chart_advance(h, now) : 0
    this.#paint()
    if (motion & WANTS_HISTORY) this.events.emit('needHistory', undefined)
    if (motion & MOVING) this.redraw()
  }

  #paint(): void {
    this.#stale = false
    if (this.#surface.paint(this.engine, this.options.font)) this.drawn()
  }

  #resize(): void {
    const { width, height } = this.#surface
    this.engine.x.nalgo_chart_resize(this.engine.h, width, height)
  }

  #point(): void {
    const cursor = CURSORS[this.engine.x.nalgo_chart_cursor(this.engine.h)] ?? 'crosshair'
    const { style } = this.#surface.root
    if (style.cursor !== cursor) style.cursor = cursor
  }
}

/**
 * Makes a chart that fills `container`, which needs a height of its own. The module loads once for
 * all charts of the page.
 */
export const createChart = async (
  container: Element,
  options: CreateOptions = {},
): Promise<Chart> => new Chart(container, await chartModule(options.wasm), options)
