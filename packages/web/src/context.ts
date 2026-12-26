// The WebGL2 contexts of the page. Drawing straight to the screen takes half the GPU time of a copy,
// but a browser allows only 8 to 16 contexts at once and takes the oldest away past that. So the
// first charts have a context of their own and all others share one, from which their pictures are
// copied.

const VERTEX = `#version 300 es
layout(location = 0) in vec2 position;
layout(location = 1) in vec2 texel;
layout(location = 2) in vec4 bgra;
uniform vec4 view;
uniform vec2 atlas;
out vec2 uv;
out vec4 color;
void main() {
  gl_Position = vec4(position * view.xy + view.zw, 0.0, 1.0);
  uv = texel * atlas;
  color = vec4(bgra.zyx * bgra.w, bgra.w);
}`

const FRAGMENT = `#version 300 es
precision mediump float;
uniform sampler2D glyphs;
in vec2 uv;
in vec4 color;
out vec4 pixel;
void main() {
  pixel = texture(glyphs, uv) * color;
}`

/** Texels of the glyph atlas in a row. */
export const ATLAS_WIDTH = 1024
// Leaves room for other parts of a page, such as maps, on phones too
const MOST_OWN = 4

let owned = 0
let shared: GlContext | null = null
// A browser counts a context until it collects it, long after its chart is gone, so contexts are
// kept for the next charts
const idle: GlContext[] = []

/** A context for a chart, its own or the shared one; null when the browser gives none. */
export const takeContext = (): GlContext | null => {
  if (owned >= MOST_OWN) return (shared ??= GlContext.create(false))
  let context = idle.pop()
  // A browser may have taken one away while it waited
  while (context?.lost) context = idle.pop()
  context ??= GlContext.create(true) ?? undefined
  if (context) owned++
  return context ?? null
}

/** Gives a context back after its chart. */
export const leaveContext = (context: GlContext): void => {
  if (!context.own) return
  owned--
  context.canvas.remove()
  if (context.lost) return
  // The picture of a large chart takes many megabytes
  context.fit(1, 1)
  idle.push(context)
}

/** A context with the one program that draws scenes. */
export class GlContext {
  static create(own: boolean): GlContext | null {
    const canvas = document.createElement('canvas')
    const gl = canvas.getContext('webgl2', {
      antialias: false,
      depth: false,
      powerPreference: 'high-performance',
    })
    return gl && new GlContext(canvas, gl, own)
  }

  /** The longest side kept as a texture. */
  readonly maxSide: number
  /** Goes up when the context comes back after a loss, so nothing made before it is used. */
  generation = 0
  #lost = false
  #view: WebGLUniformLocation | null = null
  #atlas: WebGLUniformLocation | null = null
  #corners: WebGLVertexArrayObject | null = null

  private constructor(
    readonly canvas: HTMLCanvasElement,
    readonly gl: WebGL2RenderingContext,
    /** Whether the canvas is on the page and shows one chart. */
    readonly own: boolean,
  ) {
    // Larger sides are not drawn on every GPU
    this.maxSide = Math.min(4096, Number(gl.getParameter(gl.MAX_TEXTURE_SIZE)))
    canvas.addEventListener('webglcontextlost', (event) => {
      // Without this the browser never gives the context back
      event.preventDefault()
      this.#lost = true
    })
    canvas.addEventListener('webglcontextrestored', () => {
      this.generation++
      this.#lost = false
      this.#start()
    })
    this.#start()
  }

  /** Whether the context is gone for now; its event comes only a moment after the loss. */
  get lost(): boolean {
    return (this.#lost ||= this.gl.isContextLost())
  }

  #start(): void {
    const { gl } = this
    const program = gl.createProgram()
    for (const [type, source] of [
      [gl.VERTEX_SHADER, VERTEX],
      [gl.FRAGMENT_SHADER, FRAGMENT],
    ] as const) {
      const shader = gl.createShader(type)
      if (!shader) return
      gl.shaderSource(shader, source)
      gl.compileShader(shader)
      gl.attachShader(program, shader)
      gl.deleteShader(shader)
    }
    gl.linkProgram(program)
    gl.useProgram(program)
    this.#view = gl.getUniformLocation(program, 'view')
    this.#atlas = gl.getUniformLocation(program, 'atlas')
    gl.enable(gl.BLEND)
    gl.disable(gl.DITHER)
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
    gl.enable(gl.SCISSOR_TEST)
    gl.clearColor(0, 0, 0, 0)
    this.#corners = gl.createVertexArray()
    gl.bindVertexArray(this.#corners)
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer())
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW)
    for (const at of [0, 1]) {
      gl.enableVertexAttribArray(at)
      gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0)
    }
    // Without a list of colors every corner is white
    gl.vertexAttrib4f(2, 1, 1, 1, 1)
  }

  /** Makes the canvas the size of a chart, or keeps the shared one as large as the largest. */
  fit(width: number, height: number): void {
    const { canvas, own } = this
    const [w, h] = own
      ? [width, height]
      : [Math.max(canvas.width, width), Math.max(canvas.height, height)]
    // Setting a size clears the canvas, the same size included
    if (canvas.width !== w) canvas.width = w
    if (canvas.height !== h) canvas.height = h
  }

  /**
   * Fills the chart with a kept picture of its size. A blit would do the same, but Chrome leaves one
   * out when it takes an image of the canvas.
   */
  drawPicture(texture: WebGLTexture | null): void {
    const { gl } = this
    gl.uniform4f(this.#view, 2, 2, -1, -1)
    gl.uniform2f(this.#atlas, 1, 1)
    gl.activeTexture(gl.TEXTURE0)
    gl.bindTexture(gl.TEXTURE_2D, texture)
    gl.bindVertexArray(this.#corners)
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4)
  }

  /** Maps logical pixels of a chart to the target's `width` by `height` device pixels. */
  project(width: number, height: number, scale: number, atlasRows: number): void {
    this.gl.uniform4f(this.#view, (2 * scale) / width, (-2 * scale) / height, -1, 1)
    this.gl.uniform2f(this.#atlas, 1 / ATLAS_WIDTH, 1 / atlasRows)
  }
}

/** Draws the texture bound now pixel by pixel, without blending neighbors. */
export const exactTexels = (gl: WebGL2RenderingContext): void => {
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
}
