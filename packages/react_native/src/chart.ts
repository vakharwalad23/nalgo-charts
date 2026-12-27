import { Skia } from '@shopify/react-native-skia'
import { scheduleOnUI } from 'react-native-worklets'

import { BaseChart } from './base.js'
import { Engine } from './engine.js'
import type { ChartOptions } from './options.js'
import { build, draw, setStage, type Stage, type StageSettings } from './stage.js'

/** A chart on the screen. The `NalgoChart` component makes one and hands it to `onReady`. */
export class Chart extends BaseChart {
  readonly #stage: Stage
  readonly #said: (text: string) => void
  #width = 0
  #height = 0
  #scale = 1
  #asked = false

  /** @internal */
  constructor(stage: Stage, options: ChartOptions, said: (text: string) => void) {
    super(new Engine(), options)
    this.#stage = stage
    this.#said = said
    try {
      this.start()
      this.load(this.options.bars)
    } catch (error) {
      super.destroy()
      throw error
    }
    this.#set({
      chart: this.engine.native,
      respond: (flags) => this.respond(flags),
      drawn: () => {
        this.#set({ told: false }, false)
        if (!this.gone) this.drawn()
      },
    })
  }

  /** @internal */
  resize(width: number, height: number, scale: number): void {
    if (this.gone) return
    this.#width = width
    this.#height = height
    this.#scale = scale
    this.engine.x.nalgo_chart_resize(this.engine.h, width, height)
    this.#set({ width, height, scale })
  }

  redraw(): void {
    // All that one turn of this thread changes makes one trip to the other
    if (this.gone || this.#asked) return
    this.#asked = true
    queueMicrotask(() => {
      this.#asked = false
      if (this.gone) return
      const { smoothing, font } = this.options
      this.#set({ smooth: smoothing > 0, font })
    })
  }

  /** The chart as the bytes of a PNG file. */
  async image(): Promise<Uint8Array> {
    if (this.gone) throw new Error('the chart is gone')
    const [width, height] = [this.#width, this.#height].map((side) =>
      Math.round(side * this.#scale),
    )
    const surface = width && height ? Skia.Surface.Make(width, height) : null
    if (!surface || !build(this.engine.native, this.#scale, this.options.font)) {
      throw new Error('the chart has no picture yet')
    }
    const canvas = surface.getCanvas()
    canvas.scale(this.#scale, this.#scale)
    draw(this.engine.native, canvas, null)
    surface.flush()
    return surface.makeImageSnapshot().encodeToBytes()
  }

  /** Lets go of everything the chart holds. The component does it when it goes. */
  override destroy(): void {
    if (this.gone) return
    this.#set({ chart: null, ink: null, respond: null, drawn: null }, false)
    super.destroy()
  }

  /** @internal */
  protected override say(text: string): void {
    this.#said(text)
  }

  #set(settings: StageSettings, redraw = true): void {
    scheduleOnUI(setStage, this.#stage, settings, redraw)
  }
}
