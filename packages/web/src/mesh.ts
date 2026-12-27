import type { Engine } from './engine.js'

const BATCH_WORDS = 8

/** The triangles of one scene frame on the GPU. */
export class Mesh {
  readonly #vao: WebGLVertexArrayObject | null
  readonly #positions: WebGLBuffer | null
  readonly #texels: WebGLBuffer | null
  readonly #colors: WebGLBuffer | null
  readonly #indices: WebGLBuffer | null
  #batches = new Uint32Array(0)
  #count = 0
  #split = 0
  // The vertex the attributes start at now; batches count their indices from their own first one
  #from = -1

  constructor(readonly gl: WebGL2RenderingContext) {
    this.#vao = gl.createVertexArray()
    this.#positions = gl.createBuffer()
    this.#texels = gl.createBuffer()
    this.#colors = gl.createBuffer()
    this.#indices = gl.createBuffer()
    gl.bindVertexArray(this.#vao)
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.#indices)
    for (const at of [0, 1, 2]) gl.enableVertexAttribArray(at)
  }

  /** Copies a scene frame out of the module. */
  upload({ x, h }: Engine, which: number): void {
    const { gl } = this
    const memory = x.memory.buffer
    const vertices = x.nalgo_chart_scene_vertex_count(h, which)
    const fill = (buffer: WebGLBuffer | null, data: ArrayBufferView): void => {
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer)
      gl.bufferData(gl.ARRAY_BUFFER, data, gl.DYNAMIC_DRAW)
    }
    const pairs = (at: number) => new Float32Array(memory, at, vertices * 2)
    fill(this.#positions, pairs(x.nalgo_chart_scene_positions(h, which)))
    fill(this.#texels, pairs(x.nalgo_chart_scene_uvs(h, which)))
    fill(this.#colors, new Uint32Array(memory, x.nalgo_chart_scene_colors(h, which), vertices))
    gl.bindVertexArray(this.#vao)
    const indices = x.nalgo_chart_scene_index_count(h, which)
    const at = x.nalgo_chart_scene_indices(h, which)
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(memory, at, indices), gl.DYNAMIC_DRAW)
    this.#count = x.nalgo_chart_scene_batch_count(h, which)
    const words = this.#count * BATCH_WORDS
    if (this.#batches.length < words) this.#batches = new Uint32Array(words * 2)
    this.#batches.set(new Uint32Array(memory, x.nalgo_chart_scene_batches(h, which), words))
    this.#split = x.nalgo_chart_scene_split(h, which)
    this.#from = -1
  }

  /** Whether the frame has a second part. */
  get hasSecond(): boolean {
    return this.#count > this.#split
  }

  /** Draws the first or the second part on a target `height` device pixels high. */
  draw(second: boolean, height: number): void {
    const { gl } = this
    gl.bindVertexArray(this.#vao)
    const end = second ? this.#count : this.#split
    for (let at = second ? this.#split : 0; at < end; at++) {
      const word = (offset: number) => this.#batches[at * BATCH_WORDS + offset] ?? 0
      const count = word(1)
      if (count === 0) continue
      this.#start(word(2))
      gl.scissor(word(4), height - word(5) - word(7), word(6), word(7))
      gl.drawElements(gl.TRIANGLES, count, gl.UNSIGNED_SHORT, word(0) * 2)
    }
  }

  #start(vertex: number): void {
    if (vertex === this.#from) return
    this.#from = vertex
    const { gl } = this
    gl.bindBuffer(gl.ARRAY_BUFFER, this.#positions)
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, vertex * 8)
    gl.bindBuffer(gl.ARRAY_BUFFER, this.#texels)
    gl.vertexAttribPointer(1, 2, gl.FLOAT, false, 0, vertex * 8)
    gl.bindBuffer(gl.ARRAY_BUFFER, this.#colors)
    gl.vertexAttribPointer(2, 4, gl.UNSIGNED_BYTE, true, 0, vertex * 4)
  }

  free(): void {
    const { gl } = this
    gl.deleteVertexArray(this.#vao)
    for (const buffer of [this.#positions, this.#texels, this.#colors, this.#indices]) {
      gl.deleteBuffer(buffer)
    }
  }
}
