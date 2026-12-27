// Fills the triangles of a scene into pixels of the page's memory, by the rules a graphics card
// follows: a pixel belongs to a shape when its center does, and nothing is smoothed. So a chart
// looks the same with and without one.

import { ATLAS_WIDTH } from './context.js'
import type { Engine } from './engine.js'

const BATCH_WORDS = 8
/** Where the atlas is solid; shapes without letters have it at every corner. */
const SOLID = 1
/** Rows that share what of them was touched. */
const BAND = 16
// A graphics card keeps places to this part of a pixel
const FINE = 256

/** The parts of a picture that were drawn on: columns from and to, by band of rows. */
export class Touched {
  readonly from: Int32Array
  readonly to: Int32Array

  constructor(
    readonly width: number,
    readonly height: number,
  ) {
    const bands = Math.ceil(height / BAND)
    this.from = new Int32Array(bands).fill(width)
    this.to = new Int32Array(bands)
  }

  add(x0: number, y0: number, x1: number, y1: number): void {
    const { from, to } = this
    for (let band = (y0 / BAND) | 0; band * BAND < y1; band++) {
      if (x0 < (from[band] ?? 0)) from[band] = x0
      if (x1 > (to[band] ?? 0)) to[band] = x1
    }
  }

  join(other: Touched): void {
    other.each((x, y, width, height) => this.add(x, y, x + width, y + height))
  }

  each(run: (x: number, y: number, width: number, height: number) => void): void {
    this.from.forEach((from, band) => {
      const width = (this.to[band] ?? 0) - from
      const top = band * BAND
      if (width > 0) run(from, top, width, Math.min(BAND, this.height - top))
    })
  }

  clear(): void {
    this.from.fill(this.width)
    this.to.fill(0)
  }
}

/** Pixels as `r g b a` bytes, the colors already multiplied by the alpha. */
export interface Pixels {
  words: Uint32Array
  width: number
  touched: Touched
}

// `under` with a color over it whose share is `alpha`, two channels at a time
const over = (under: number, evens: number, odds: number, alpha: number): number => {
  const rest = 255 - alpha
  let a = (Math.imul(evens, alpha) + Math.imul(under & 0xff00ff, rest) + 0x800080) >>> 0
  let b = (Math.imul(odds, alpha) + Math.imul((under >>> 8) & 0xff00ff, rest) + 0x800080) >>> 0
  a = ((a + ((a >>> 8) & 0xff00ff)) >>> 8) & 0xff00ff
  b = (b + ((b >>> 8) & 0xff00ff)) & 0xff00ff00
  return (a | b) >>> 0
}

/** Draws the first or the second part of a scene frame. */
export const drawScene = (
  { x, h }: Engine,
  which: number,
  second: boolean,
  scale: number,
  { words, width, touched }: Pixels,
): void => {
  const memory = x.memory.buffer
  const corners = x.nalgo_chart_scene_vertex_count(h, which)
  const places = new Float32Array(memory, x.nalgo_chart_scene_positions(h, which), corners * 2)
  const texels = new Float32Array(memory, x.nalgo_chart_scene_uvs(h, which), corners * 2)
  const colors = new Uint32Array(memory, x.nalgo_chart_scene_colors(h, which), corners)
  const indices = new Uint16Array(
    memory,
    x.nalgo_chart_scene_indices(h, which),
    x.nalgo_chart_scene_index_count(h, which),
  )
  const count = x.nalgo_chart_scene_batch_count(h, which)
  const batches = new Uint32Array(
    memory,
    x.nalgo_chart_scene_batches(h, which),
    count * BATCH_WORDS,
  )
  const atlas = new Uint8Array(
    memory,
    x.nalgo_chart_atlas_rgba(h),
    ATLAS_WIDTH * x.nalgo_chart_atlas_rows(h) * 4,
  )
  const split = x.nalgo_chart_scene_split(h, which)
  // The clip and the first corner of the batch at hand
  let [left, top, right, bottom, base] = [0, 0, 0, 0, 0]
  const corner = (at: number): number => base + (indices[at] ?? 0)
  const placeX = (i: number): number => Math.round((places[i * 2] ?? 0) * scale * FINE) / FINE
  const placeY = (i: number): number => Math.round((places[i * 2 + 1] ?? 0) * scale * FINE) / FINE
  // The first column whose center is at or past a place, and the first row whose center is past one:
  // WebGL counts rows from below, so a center right on an edge belongs to the row above it
  const pixel = (place: number, low: number, high: number): number =>
    Math.min(Math.max(Math.ceil(place - 0.5), low), high)
  const line = (place: number): number => Math.min(Math.max(Math.floor(place + 0.5), top), bottom)

  const rect = (a: number, c: number): void => {
    const [ax, ay, cx, cy] = [placeX(a), placeY(a), placeX(c), placeY(c)]
    const [x0, x1] = [pixel(Math.min(ax, cx), left, right), pixel(Math.max(ax, cx), left, right)]
    const [y0, y1] = [line(Math.min(ay, cy)), line(Math.max(ay, cy))]
    if (x0 >= x1 || y0 >= y1) return
    touched.add(x0, y0, x1, y1)
    const color = colors[a] ?? 0
    const alpha = color >>> 24
    const evens = ((color >>> 16) & 0xff) | ((color & 0xff) << 16)
    const odds = ((color >>> 8) & 0xff) | 0xff0000
    const [u0, v0] = [texels[a * 2] ?? 0, texels[a * 2 + 1] ?? 0]
    if (u0 === SOLID && v0 === SOLID) {
      if (alpha === 255) {
        const word = (evens | (odds << 8)) >>> 0
        for (let y = y0; y < y1; y++) words.fill(word, y * width + x0, y * width + x1)
        return
      }
      for (let y = y0; y < y1; y++) {
        for (let at = y * width + x0, end = y * width + x1; at < end; at++) {
          words[at] = over(words[at] ?? 0, evens, odds, alpha)
        }
      }
      return
    }
    const across = ((texels[c * 2] ?? 0) - u0) / (cx - ax)
    const down = ((texels[c * 2 + 1] ?? 0) - v0) / (cy - ay)
    for (let y = y0; y < y1; y++) {
      const row = Math.floor(v0 + (y + 0.5 - ay) * down) * ATLAS_WIDTH
      for (let x = x0; x < x1; x++) {
        const cover = atlas[(row + Math.floor(u0 + (x + 0.5 - ax) * across)) * 4 + 3] ?? 0
        if (cover === 0) continue
        const at = y * width + x
        words[at] = over(words[at] ?? 0, evens, odds, Math.round((alpha * cover) / 255))
      }
    }
  }

  // Where an edge is at a height. Two triangles that share an edge ask with the same ends in the
  // same order, so no pixel between them is drawn twice or left out
  const cross = (ax: number, ay: number, bx: number, by: number, y: number): number =>
    ax + ((bx - ax) * (y - ay)) / (by - ay)

  const triangle = (first: number, second: number, third: number): void => {
    let [a, b, c] = [first, second, third]
    if (placeY(b) < placeY(a)) [a, b] = [b, a]
    if (placeY(c) < placeY(b)) [b, c] = [c, b]
    if (placeY(b) < placeY(a)) [a, b] = [b, a]
    const [ax, ay, bx, by] = [placeX(a), placeY(a), placeX(b), placeY(b)]
    const [cx, cy] = [placeX(c), placeY(c)]
    const [y0, y1] = [line(ay), line(cy)]
    const x0 = pixel(Math.min(ax, bx, cx), left, right)
    const x1 = pixel(Math.max(ax, bx, cx), left, right)
    if (x0 >= x1 || y0 >= y1) return
    touched.add(x0, y0, x1, y1)
    const color = colors[a] ?? 0
    const evens = ((color >>> 16) & 0xff) | ((color & 0xff) << 16)
    const odds = ((color >>> 8) & 0xff) | 0xff0000
    // Only the alpha differs between the corners of a shape, as under an area
    const alpha = color >>> 24
    const [toB, toC] = [((colors[b] ?? 0) >>> 24) - alpha, ((colors[c] ?? 0) >>> 24) - alpha]
    const area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay)
    if (area === 0) return
    const across = (toB * (cy - ay) - toC * (by - ay)) / area
    const down = (toC * (bx - ax) - toB * (cx - ax)) / area
    for (let y = y0; y < y1; y++) {
      const middle = y + 0.5
      const long = cross(ax, ay, cx, cy, middle)
      const short = middle < by ? cross(ax, ay, bx, by, middle) : cross(bx, by, cx, cy, middle)
      const from = pixel(Math.min(long, short), left, right)
      const to = pixel(Math.max(long, short), left, right)
      let share = alpha + (from + 0.5 - ax) * across + (middle - ay) * down
      for (let at = y * width + from, end = y * width + to; at < end; at++) {
        words[at] = over(words[at] ?? 0, evens, odds, Math.min(255, Math.max(0, share + 0.5)) | 0)
        share += across
      }
    }
  }

  for (let batch = second ? split : 0; batch < (second ? count : split); batch++) {
    const word = (offset: number): number => batches[batch * BATCH_WORDS + offset] ?? 0
    base = word(2)
    left = word(4)
    top = word(5)
    right = left + word(6)
    bottom = top + word(7)
    const end = word(0) + word(1)
    for (let at = word(0); at < end; at += 3) {
      const [a, b, c] = [corner(at), corner(at + 1), corner(at + 2)]
      // Two triangles that make an upright rectangle in one color, as most of a chart is
      if (at + 5 < end && corner(at + 3) === a && corner(at + 4) === c) {
        const d = corner(at + 5)
        if (
          places[a * 2 + 1] === places[b * 2 + 1] &&
          places[b * 2] === places[c * 2] &&
          places[c * 2 + 1] === places[d * 2 + 1] &&
          places[d * 2] === places[a * 2] &&
          colors[a] === colors[c]
        ) {
          rect(a, c)
          at += 3
          continue
        }
      }
      triangle(a, b, c)
    }
  }
}
