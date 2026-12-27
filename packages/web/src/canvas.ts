// The Canvas 2D painter, for a browser without WebGL2 and while a context is lost. It replays the
// paint calls of the layered frames and keeps the base and its overlay as pictures.

import type { Engine } from './engine.js'

const OP = { rect: 0, stroke: 1, fill: 2, circle: 3, text: 4, clip: 5, unclip: 6 } as const
const DASHES: readonly (readonly number[])[] = [[], [6, 4], [2, 3]]
const ALIGNS = ['left', 'center', 'right'] as const
const BASELINES = ['top', 'middle', 'bottom'] as const
const BASE = 0
const LIVE = 1

const css = (color: number): string => `#${color.toString(16).padStart(8, '0')}`

/** Draws the layered frames of one chart. */
export class CanvasPainter {
  #base: CanvasRenderingContext2D | null = null
  #overlay: CanvasRenderingContext2D | null = null
  #hasOverlay = false
  #scale = 0

  paint(engine: Engine, target: CanvasRenderingContext2D, scale: number, font: string): void {
    const { width, height } = target.canvas
    const fresh = engine.x.nalgo_chart_render_layers(engine.h) === 1
    const base = (this.#base ??= picture())
    const overlay = (this.#overlay ??= picture())
    if (!base || !overlay) return
    const sized = base.canvas.width === width && base.canvas.height === height
    if (fresh || !sized || this.#scale !== scale) {
      this.#scale = scale
      const split = engine.x.nalgo_chart_layer_split(engine.h, BASE)
      const end = engine.x.nalgo_chart_layer_word_count(engine.h, BASE)
      clear(base, width, height)
      replay(engine, BASE, 0, split, base, scale, font)
      this.#hasOverlay = end > split
      if (this.#hasOverlay) {
        clear(overlay, width, height)
        replay(engine, BASE, split, end, overlay, scale, font)
      }
    }
    const split = engine.x.nalgo_chart_layer_split(engine.h, LIVE)
    const end = engine.x.nalgo_chart_layer_word_count(engine.h, LIVE)
    target.globalCompositeOperation = 'copy'
    target.drawImage(base.canvas, 0, 0)
    target.globalCompositeOperation = 'source-over'
    replay(engine, LIVE, 0, split, target, scale, font)
    if (this.#hasOverlay) target.drawImage(overlay.canvas, 0, 0)
    replay(engine, LIVE, split, end, target, scale, font)
  }
}

const picture = (): CanvasRenderingContext2D | null =>
  document.createElement('canvas').getContext('2d')

const clear = (to: CanvasRenderingContext2D, width: number, height: number): void => {
  // Setting a size clears the canvas, the same size included
  to.canvas.width = width
  to.canvas.height = height
}

// Draws the words `from` to `end` of a layer
const replay = (
  { x, h }: Engine,
  layer: number,
  from: number,
  end: number,
  to: CanvasRenderingContext2D,
  scale: number,
  font: string,
): void => {
  const memory = x.memory.buffer
  const start = x.nalgo_chart_layer_words(h, layer)
  const count = x.nalgo_chart_layer_word_count(h, layer)
  const texts = x.nalgo_chart_layer_text(h, layer)
  const words = new Uint32Array(memory, start, count)
  const floats = new Float32Array(memory, start, count)
  let at = from
  const word = (): number => words[at++] ?? 0
  const float = (): number => floats[at++] ?? 0
  const path = (points: number): void => {
    to.beginPath()
    for (let i = 0; i < points; i++) to.lineTo(float(), float())
  }
  const decoder = new TextDecoder()

  to.save()
  to.scale(scale, scale)
  let clips = 0
  while (at < end) {
    const op = word()
    switch (op) {
      case OP.rect: {
        const [left, top, width, height] = [float(), float(), float(), float()]
        to.fillStyle = css(word())
        to.fillRect(left, top, width, height)
        break
      }
      case OP.stroke: {
        to.strokeStyle = css(word())
        to.lineWidth = float()
        to.setLineDash([...(DASHES[word()] ?? [])])
        path(word())
        to.stroke()
        break
      }
      case OP.fill: {
        to.fillStyle = css(word())
        path(word())
        to.fill()
        break
      }
      case OP.circle: {
        const [left, top, radius] = [float(), float(), float()]
        to.fillStyle = css(word())
        to.beginPath()
        to.arc(left, top, radius, 0, 2 * Math.PI)
        to.fill()
        break
      }
      case OP.text: {
        const [left, top] = [float(), float()]
        to.fillStyle = css(word())
        to.font = `${float()}px ${font}`
        to.textAlign = ALIGNS[word()] ?? 'left'
        to.textBaseline = BASELINES[word()] ?? 'top'
        const [offset, length] = [word(), word()]
        to.fillText(decoder.decode(new Uint8Array(memory, texts + offset, length)), left, top)
        break
      }
      case OP.clip: {
        to.save()
        clips++
        to.beginPath()
        to.rect(float(), float(), float(), float())
        to.clip()
        break
      }
      case OP.unclip: {
        if (clips > 0) {
          to.restore()
          clips--
        }
        break
      }
      default:
        // A word that is no call: nothing after it can be read
        at = end
    }
  }
  while (clips-- > 0) to.restore()
  to.restore()
}
