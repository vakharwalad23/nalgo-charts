// The WebGL2 painter of one chart. A base that holds still is kept as a texture, so a trade or a
// hover draws only the few triangles above it.

import { ATLAS_WIDTH, exactTexels, leaveContext, takeContext, type GlContext } from './context.js'
import type { Engine } from './engine.js'
import { Mesh } from './mesh.js'

/** Scene frames of the module, and the bits that say what of them is new. */
const BASE = 0
const LIVE = 1
const FRESH_BASE = 2
const FRESH_ATLAS = 4

/** What one chart keeps on the GPU. */
interface Kept {
  generation: number
  base: Mesh
  live: Mesh
  atlas: WebGLTexture | null
  rows: number
  /** The base as a picture, once it held still for a frame. */
  still: { texture: WebGLTexture | null; frame: WebGLFramebuffer | null } | null
  width: number
  height: number
}

/** Draws the scene frames of one chart. */
export class GlPainter {
  readonly #context: GlContext
  #kept: Kept | null = null

  /** A painter, or null without WebGL2 or, unless `forced`, a graphics card. */
  static create(forced: boolean): GlPainter | null {
    const context = takeContext(forced)
    return context && new GlPainter(context)
  }

  private constructor(context: GlContext) {
    this.#context = context
  }

  /** The canvas this painter draws on when it has one of its own, to put on the page. */
  get canvas(): HTMLCanvasElement | null {
    return this.#context.own ? this.#context.canvas : null
  }

  /** False while the context is lost; the caller then draws without it. */
  get ready(): boolean {
    return !this.#context.lost
  }

  /** Whether the base is a kept picture right now. */
  get keepsBase(): boolean {
    return Boolean(this.#kept?.still)
  }

  /** Calls back once the context is there again; returns what stops it. */
  onRestored(run: () => void): () => void {
    const { canvas } = this.#context
    canvas.addEventListener('webglcontextrestored', run)
    return () => canvas.removeEventListener('webglcontextrestored', run)
  }

  /**
   * Draws the scenes built last, `flags` their answer, at a size in device pixels. A painter on the
   * shared context copies the picture to `target`.
   */
  paint(
    engine: Engine,
    flags: number,
    { width, height, scale }: { width: number; height: number; scale: number },
    target: CanvasRenderingContext2D | null,
  ): void {
    const { gl, canvas } = this.#context
    this.#context.fit(width, height)
    const kept = this.#keep(engine, flags)
    if (kept.width !== width || kept.height !== height) this.#drop(kept)
    kept.width = width
    kept.height = height
    const { still } = kept

    gl.viewport(0, canvas.height - height, width, height)
    // The projection flips the picture, so the chart's top left corner is the canvas's
    const top = canvas.height
    gl.scissor(0, top - height, width, height)
    gl.clear(gl.COLOR_BUFFER_BIT)
    if (still) this.#context.drawPicture(still.texture)
    this.#context.project(width, height, scale, kept.rows)
    gl.activeTexture(gl.TEXTURE0)
    gl.bindTexture(gl.TEXTURE_2D, kept.atlas)
    if (!still) kept.base.draw(false, top)
    kept.live.draw(false, top)
    if (kept.base.hasSecond) kept.base.draw(true, top)
    kept.live.draw(true, top)

    if (target) {
      target.globalCompositeOperation = 'copy'
      target.drawImage(canvas, 0, 0, width, height, 0, 0, width, height)
    }
    // For the next frame, which spreads the work
    if (!still && (flags & FRESH_BASE) === 0) this.#settle(kept, scale)
  }

  // Brings what the GPU holds of this chart up to the scenes
  #keep(engine: Engine, flags: number): Kept {
    const { gl, generation } = this.#context
    let kept = this.#kept
    let changed = flags
    if (kept?.generation !== generation) {
      kept = {
        generation,
        base: new Mesh(gl),
        live: new Mesh(gl),
        atlas: gl.createTexture(),
        rows: 1,
        still: null,
        width: 0,
        height: 0,
      }
      this.#kept = kept
      changed |= FRESH_BASE | FRESH_ATLAS
    }
    if (changed & FRESH_ATLAS) uploadAtlas(gl, engine, kept)
    if (changed & FRESH_BASE) {
      kept.base.upload(engine, BASE)
      this.#drop(kept)
    }
    kept.live.upload(engine, LIVE)
    return kept
  }

  // Keeps a base that has held still for a frame as a picture
  #settle(kept: Kept, scale: number): void {
    const { width, height } = kept
    if (Math.max(width, height) > this.#context.maxSide) return
    const { gl } = this.#context
    const texture = gl.createTexture()
    const frame = gl.createFramebuffer()
    gl.bindTexture(gl.TEXTURE_2D, texture)
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, width, height)
    exactTexels(gl)
    gl.bindFramebuffer(gl.FRAMEBUFFER, frame)
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0)
    gl.viewport(0, 0, width, height)
    gl.scissor(0, 0, width, height)
    gl.clear(gl.COLOR_BUFFER_BIT)
    this.#context.project(width, height, scale, kept.rows)
    gl.activeTexture(gl.TEXTURE0)
    gl.bindTexture(gl.TEXTURE_2D, kept.atlas)
    kept.base.draw(false, height)
    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    kept.still = { texture, frame }
  }

  #drop(kept: Kept): void {
    if (!kept.still) return
    this.#context.gl.deleteFramebuffer(kept.still.frame)
    this.#context.gl.deleteTexture(kept.still.texture)
    kept.still = null
  }

  /** Lets go of everything on the GPU and gives the context back. */
  free(): void {
    const kept = this.#kept
    if (kept?.generation === this.#context.generation) {
      this.#drop(kept)
      kept.base.free()
      kept.live.free()
      this.#context.gl.deleteTexture(kept.atlas)
    }
    this.#kept = null
    leaveContext(this.#context)
  }
}

const uploadAtlas = (gl: WebGL2RenderingContext, { x, h }: Engine, kept: Kept): void => {
  const rows = x.nalgo_chart_atlas_rows(h)
  const at = x.nalgo_chart_atlas_rgba(h)
  const texels = new Uint8Array(x.memory.buffer, at, ATLAS_WIDTH * rows * 4)
  gl.activeTexture(gl.TEXTURE0)
  gl.bindTexture(gl.TEXTURE_2D, kept.atlas)
  const { TEXTURE_2D, RGBA, UNSIGNED_BYTE } = gl
  gl.texImage2D(TEXTURE_2D, 0, RGBA, ATLAS_WIDTH, rows, 0, RGBA, UNSIGNED_BYTE, texels)
  exactTexels(gl)
  kept.rows = rows
}
