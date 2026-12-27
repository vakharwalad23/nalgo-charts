// Draws the words the chart's own face has no letters for, such as Hindi or Japanese, with the
// browser's text engine, and hands their coverage to the chart.

import type { Engine } from './engine.js'

/** The font words are drawn in when the app names none. */
export const FONT = 'system-ui, sans-serif'

let pen: CanvasRenderingContext2D | null = null

/** Draws every word the scenes wait for; the scenes are built again after it. */
export const supplyWords = (engine: Engine, font: string): void => {
  engine.x.nalgo_chart_wanted_texts(engine.h)
  const words = JSON.parse(engine.out()) as { text: string; px: number }[]
  pen ??= document.createElement('canvas').getContext('2d', { willReadFrequently: true })
  for (const { text, px } of words) {
    const word = pen && draw(pen, text, `${px}px ${font}`)
    const { alpha, width, height, left, top, advance } = word ?? BLANK
    engine.bytes(alpha)
    // A word that is not taken would be asked for again on every frame
    const { x, h } = engine
    if (!x.nalgo_chart_supply_text(h, width, height, left, top, advance)) {
      engine.bytes(BLANK.alpha)
      x.nalgo_chart_supply_text(h, 0, 0, 0, 0, advance)
    }
  }
}

const BLANK = { alpha: new Uint8Array(0), width: 0, height: 0, left: 0, top: 0, advance: 0 }

const draw = (pen: CanvasRenderingContext2D, text: string, font: string): typeof BLANK => {
  pen.font = font
  const m = pen.measureText(text)
  const left = Math.floor(-m.actualBoundingBoxLeft)
  const top = Math.floor(-m.actualBoundingBoxAscent)
  const width = Math.ceil(m.actualBoundingBoxRight) - left
  const height = Math.ceil(m.actualBoundingBoxDescent) - top
  if (width <= 0 || height <= 0) return { ...BLANK, advance: m.width }
  // A new size clears the canvas and its settings
  pen.canvas.width = width
  pen.canvas.height = height
  pen.font = font
  pen.fillText(text, -left, -top)
  const pixels = pen.getImageData(0, 0, width, height).data
  const alpha = new Uint8Array(width * height)
  for (let i = 0; i < alpha.length; i++) alpha[i] = pixels[i * 4 + 3] ?? 0
  return { alpha, width, height, left, top, advance: m.width }
}
