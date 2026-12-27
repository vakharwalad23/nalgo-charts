// The element a chart lives in: its canvas, its size in device pixels, and the painter in use.

import { CanvasPainter } from './canvas.js'
import type { Engine } from './engine.js'
import { GlPainter } from './gl.js'
import type { CreateOptions } from './options.js'
import { supplyWords } from './words.js'

const READY = 1
const WANTED = 8
// A new base and new letters
const FRESH = 2 | 4
// Words come in one round; a second one covers words that only show once the first are measured
const WORD_ROUNDS = 3

/** What the surface tells the chart. */
export interface SurfaceEvents {
  /** The size changed: draw at once, or the browser shows the old picture stretched. */
  resized(): void
  /** The chart came on screen or left it. */
  shown(on: boolean): void
  /** The picture has to be drawn again though nothing on the chart changed. */
  redraw(): void
}

type Painter = NonNullable<CreateOptions['renderer']>

export class Surface {
  readonly root: HTMLDivElement
  // The canvas drawn on without WebGL or copied to from the shared context; a chart with a
  // context of its own has one only once that was lost
  #pen: CanvasRenderingContext2D | null = null
  readonly #gl: GlPainter | null
  readonly #fallback = new CanvasPainter()
  readonly #sizes: ResizeObserver
  readonly #sight: IntersectionObserver
  readonly #stops: (() => void)[] = []
  readonly #events: SurfaceEvents
  #ratioStop: (() => void) | null = null
  #width = 0
  #height = 0
  #scale = 1
  #was = false

  constructor(container: Element, painter: Painter, events: SurfaceEvents) {
    this.#events = events
    const root = document.createElement('div')
    // Set one by one, which a content security policy allows where a style attribute is not
    Object.assign(root.style, {
      position: 'relative',
      width: '100%',
      height: '100%',
      overflow: 'hidden',
      touchAction: 'none',
      userSelect: 'none',
      webkitUserSelect: 'none',
      webkitTouchCallout: 'none',
      webkitTapHighlightColor: 'transparent',
    })
    root.tabIndex = 0
    root.setAttribute('role', 'application')
    root.setAttribute('aria-roledescription', 'chart')
    container.append(root)
    this.root = root
    this.#gl = painter === 'canvas' ? null : GlPainter.create(painter === 'webgl2')
    if (this.#gl) this.#stops.push(this.#gl.onRestored(events.redraw))
    if (this.#gl?.canvas) this.#place(this.#gl.canvas)

    this.#measure(root.clientWidth, root.clientHeight)
    this.#sizes = new ResizeObserver(([entry]) => {
      if (!entry) return
      const exact = entry.devicePixelContentBoxSize?.[0]
      const { width, height } = entry.contentRect
      if (this.#measure(width, height, exact)) events.resized()
    })
    try {
      this.#sizes.observe(root, { box: 'device-pixel-content-box' })
    } catch {
      // Safari has no such box; the size is rounded from CSS pixels there
      this.#sizes.observe(root)
    }
    this.#sight = new IntersectionObserver((entries) => {
      const last = entries.at(-1)
      if (last) events.shown(last.isIntersecting)
    })
    this.#sight.observe(root)
    this.#watchRatio()
  }

  /** The size in CSS pixels, a whole number of device pixels. */
  get width(): number {
    return this.#width / this.#scale
  }

  get height(): number {
    return this.#height / this.#scale
  }

  /** `webgl2`, or `canvas` without a graphics card or while the context is lost. */
  get renderer(): 'webgl2' | 'canvas' {
    return this.#gl?.ready ? 'webgl2' : 'canvas'
  }

  /** Whether the still part of the chart is a kept picture on the GPU right now. */
  get keepsBase(): boolean {
    return this.#gl?.keepsBase ?? false
  }

  // A move to another screen or a zoom of the page changes the pixels under the same size
  #watchRatio(): void {
    const query = matchMedia(`(resolution: ${devicePixelRatio}dppx)`)
    const changed = (): void => {
      this.#ratioStop?.()
      this.#watchRatio()
      if (this.#measure(this.root.clientWidth, this.root.clientHeight)) this.#events.resized()
    }
    query.addEventListener('change', changed)
    this.#ratioStop = () => query.removeEventListener('change', changed)
  }

  #measure(width: number, height: number, exact?: ResizeObserverSize): boolean {
    const scale = devicePixelRatio || 1
    // A browser that only pretends to a pixel ratio, as for a phone, leaves it out of its exact size
    const whole = (size: number, exactly?: number): number =>
      exactly !== undefined && Math.abs(exactly - size * scale) <= 1
        ? exactly
        : Math.round(size * scale)
    const w = whole(width, exact?.inlineSize)
    const h = whole(height, exact?.blockSize)
    if (w === this.#width && h === this.#height && scale === this.#scale) return false
    this.#width = w
    this.#height = h
    this.#scale = scale
    return true
  }

  // Out of the flow, so the picture never holds the container at its size
  #place(canvas: HTMLCanvasElement): void {
    Object.assign(canvas.style, {
      position: 'absolute',
      left: '0',
      top: '0',
      width: '100%',
      height: '100%',
    })
    canvas.setAttribute('aria-hidden', 'true')
    this.root.append(canvas)
  }

  // The canvas for flat pictures, at the size of the chart and over any other
  #flat(): CanvasRenderingContext2D | null {
    if (!this.#pen) {
      const pen = document.createElement('canvas').getContext('2d')
      if (!pen) return null
      this.#place(pen.canvas)
      this.#pen = pen
    }
    const { canvas } = this.#pen
    if (canvas.width !== this.#width) canvas.width = this.#width
    if (canvas.height !== this.#height) canvas.height = this.#height
    return this.#pen
  }

  /** Draws what the engine shows now; false when there is no room to draw in. */
  paint(engine: Engine, font: string): boolean {
    if (this.#width === 0 || this.#height === 0) return false
    let flags = this.#scenes(engine, font)
    if (!(flags & READY)) return false
    // What the other painter keeps is older than what this one was told
    const ready = this.#gl?.ready ?? false
    if (ready !== this.#was) flags |= FRESH
    this.#was = ready
    if (this.#gl && ready) {
      const size = { width: this.#width, height: this.#height, scale: this.#scale }
      const own = this.#gl.canvas !== null
      this.#gl.paint(engine, flags, size, own ? null : this.#flat())
      this.#fallback.free()
      if (own && this.#pen) {
        this.#pen.canvas.remove()
        this.#pen = null
      }
      return true
    }
    const pen = this.#flat()
    if (pen) this.#fallback.paint(engine, flags, pen, this.#scale)
    return pen !== null
  }

  #scenes(engine: Engine, font: string): number {
    let flags = engine.x.nalgo_chart_render_scenes(engine.h, this.#scale)
    for (let round = 0; (flags & WANTED) !== 0 && round < WORD_ROUNDS; round++) {
      supplyWords(engine, font)
      // What one build says changed must reach the GPU even when the next says nothing
      flags = (flags & ~WANTED) | engine.x.nalgo_chart_render_scenes(engine.h, this.#scale)
    }
    return flags
  }

  /** The picture as an image file; it is there only right after `paint`. */
  image(type: string, quality?: number): Promise<Blob> {
    const canvas = this.#pen?.canvas ?? this.#gl?.canvas
    return new Promise((resolve, reject) => {
      if (!canvas) return reject(new Error('the chart has no picture yet'))
      canvas.toBlob(
        (blob) => (blob ? resolve(blob) : reject(new Error('the browser made no image'))),
        type,
        quality,
      )
    })
  }

  free(): void {
    this.#sizes.disconnect()
    this.#sight.disconnect()
    this.#ratioStop?.()
    for (const stop of this.#stops) stop()
    this.#gl?.free()
    this.#fallback.free()
    this.root.remove()
  }
}
