// The painter for a browser without a graphics card or WebGL2, and while a context is lost. It
// draws the same scenes as the WebGL painter with the processor and gives the browser only the
// parts that changed.

import type { Engine } from './engine.js'
import { drawScene, Touched, type Pixels } from './pixels.js'

const BASE = 0
const LIVE = 1
const FRESH_BASE = 2

/** Draws the scene frames of one chart. */
export class CanvasPainter {
  // What holds still, and the picture with what moves drawn over a copy of it
  #base: Pixels | null = null
  #shown: Pixels | null = null
  #image: ImageData | null = null
  // Whether the chart has a see-through background, whose pixels a canvas takes in another form
  #clear = false

  /** Draws the scenes built last, `flags` their answer, on a canvas of their size. */
  paint(engine: Engine, flags: number, target: CanvasRenderingContext2D, scale: number): void {
    const { width, height } = target.canvas
    let [base, shown, image] = [this.#base, this.#shown, this.#image]
    const sized = image?.width === width && image.height === height
    if (!base || !shown || !image || !sized) {
      image = new ImageData(width, height)
      const pixels = (words: Uint32Array): Pixels => ({
        words,
        width,
        touched: new Touched(width, height),
      })
      shown = pixels(new Uint32Array(image.data.buffer))
      base = pixels(new Uint32Array(width * height))
      ;[this.#base, this.#shown, this.#image] = [base, shown, image]
      flags |= FRESH_BASE
    }
    const { words, touched } = shown
    const changed = new Touched(width, height)
    if (flags & FRESH_BASE) {
      base.words.fill(0)
      drawScene(engine, BASE, false, scale, base)
      this.#clear = (base.words[0] ?? 0) >>> 24 < 255
      words.set(base.words)
      changed.add(0, 0, width, height)
    } else {
      changed.join(touched)
      const from = base.words
      touched.each((x, y, wide, tall) => {
        for (let row = y; row < y + tall; row++) {
          const at = row * width + x
          words.set(from.subarray(at, at + wide), at)
        }
      })
    }
    touched.clear()
    drawScene(engine, LIVE, false, scale, shown)
    drawScene(engine, BASE, true, scale, shown)
    drawScene(engine, LIVE, true, scale, shown)
    changed.join(touched)
    const out = this.#clear ? divided(image) : image
    changed.each((x, y, wide, tall) => target.putImageData(out, 0, 0, x, y, wide, tall))
  }

  /** Lets go of the pictures, which take many megabytes for a large chart. */
  free(): void {
    this.#base = this.#shown = this.#image = null
  }
}

// A copy with the colors as they were before the alpha was multiplied in
const divided = ({ data, width, height }: ImageData): ImageData => {
  const out = new ImageData(width, height)
  for (let at = 0; at < data.length; at += 4) {
    const alpha = data[at + 3] ?? 0
    if (alpha === 0) continue
    for (let c = at; c < at + 3; c++) out.data[c] = ((data[c] ?? 0) * 255) / alpha
    out.data[at + 3] = alpha
  }
  return out
}
