// Loads the chart engine and joins the indicator module to it. Each module keeps its own memory;
// the functions the chart imports copy texts, bars and rows between the two.

const CHART_ABI = 1
const INDICATOR_ABI = 2
const NOT_LOADED = 0xffffffff
const BAR_FIELDS = 6

// The addresses below are written out in full, which is how bundlers find the files

const instantiate = async (source, imports) => {
  if (source instanceof ArrayBuffer || ArrayBuffer.isView(source)) {
    return (await WebAssembly.instantiate(source, imports)).instance.exports
  }
  const response = await fetch(source)
  if (!response.ok) throw new Error(`${source}: HTTP ${response.status}`)
  // Compiling while it downloads works only under this type, which some servers do not know
  const typed = response.headers.get('content-type')?.startsWith('application/wasm')
  const result = typed
    ? WebAssembly.instantiateStreaming(response, imports)
    : WebAssembly.instantiate(await response.arrayBuffer(), imports)
  return (await result).instance.exports
}

/** One chart module for the page, with a slot for the indicator module. */
class ChartModule {
  /** The chart's exports. */
  exports
  #indicators = null
  #loading = null
  // One buffer in the indicator module, grown to the largest input so ticks allocate nothing
  #scratch = 0
  #room = 0

  static async load(source) {
    const module = new ChartModule()
    const exports = await instantiate(source, { nalgo_indicators: module.#imports() })
    if (exports.nalgo_chart_abi?.() !== CHART_ABI) throw new Error('chart module version mismatch')
    module.exports = exports
    return module
  }

  /** Whether indicators can compile. */
  get indicatorsReady() {
    return this.#indicators !== null
  }

  /**
   * Loads the indicator module once, from beside this file or a given URL or bytes; after a
   * failure the next call tries again.
   */
  loadIndicators(source = new URL('nalgo_indicators.wasm', import.meta.url)) {
    this.#loading ??= instantiate(source, {}).then(
      (e) => {
        if (e.nsl_abi?.() !== INDICATOR_ABI) throw new Error('indicator module version mismatch')
        this.#indicators = e
      },
    ).catch((error) => {
      this.#loading = null
      throw error
    })
    return this.#loading
  }

  /**
   * What compiling an indicator's text finds, once the indicator module is loaded: its errors and
   * warnings, and what it draws and its inputs when it has no error. `options` may hold `inputs`
   * and the chart's `timeframe`.
   */
  check(text, options = {}) {
    const e = this.#indicators
    if (e === null) throw new Error('the indicator module is not loaded')
    const parts = [text, JSON.stringify(options)].map((part) => new TextEncoder().encode(part))
    const starts = this.#roomFor(parts.map((part) => part.length))
    parts.forEach((part, i) => new Uint8Array(e.memory.buffer, starts[i], part.length).set(part))
    const handle = e.nsl_compile(starts[0], parts[0].length, starts[1], parts[1].length)
    const answer = new Uint8Array(e.memory.buffer, e.nsl_text_ptr(), e.nsl_text_len())
    const found = JSON.parse(new TextDecoder().decode(answer))
    if (handle !== 0) e.nsl_drop(handle)
    return found
  }

  // Room in the indicator module for parts of these lengths, one after another at 8-byte steps:
  // where each starts
  #roomFor(lengths) {
    const e = this.#indicators
    const total = lengths.reduce((sum, length) => sum + ((length + 7) & ~7), 0)
    if (total > this.#room) {
      if (this.#room > 0) e.nsl_dealloc(this.#scratch, this.#room)
      this.#room = Math.max(total, 1024)
      this.#scratch = e.nsl_alloc(this.#room)
    }
    let at = this.#scratch
    return lengths.map((length) => {
      const start = at
      at += (length + 7) & ~7
      return start
    })
  }

  // Copies bytes of the chart's memory into the indicator module and returns where each part starts
  #pass(...parts) {
    const starts = this.#roomFor(parts.map(([, length]) => length))
    const to = this.#indicators.memory.buffer
    parts.forEach(([from, length], i) =>
      new Uint8Array(to, starts[i], length).set(
        new Uint8Array(this.exports.memory.buffer, from, length),
      ),
    )
    return starts
  }

  #rows(written, to, length) {
    if (written !== length) return 0
    const e = this.#indicators
    new Float64Array(this.exports.memory.buffer, to, length).set(
      new Float64Array(e.memory.buffer, e.nsl_rows_ptr(), length),
    )
    return 1
  }

  #imports() {
    return {
      compile: (text, textLength, options, optionsLength) => {
        if (this.#indicators === null) return NOT_LOADED
        const [t, o] = this.#pass([text, textLength], [options, optionsLength])
        return this.#indicators.nsl_compile(t, textLength, o, optionsLength)
      },
      answer_len: () => this.#indicators.nsl_text_len(),
      answer: (to, length) => {
        const e = this.#indicators
        new Uint8Array(this.exports.memory.buffer, to, length).set(
          new Uint8Array(e.memory.buffer, e.nsl_text_ptr(), length),
        )
      },
      sessions: (handle, numbers, length, count) => {
        const [n] = this.#pass([numbers, length * 8])
        this.#indicators.nsl_sessions(handle, n, length, count)
      },
      run: (handle, bars, count, closed, rows, length) => {
        const [b] = this.#pass([bars, count * BAR_FIELDS * 8])
        return this.#rows(this.#indicators.nsl_run(handle, b, count, closed), rows, length)
      },
      push: (handle, bar, row, length) => {
        const [b] = this.#pass([bar, BAR_FIELDS * 8])
        return this.#rows(this.#indicators.nsl_push(handle, b), row, length)
      },
      forming: (handle, bar, row, length) => {
        const [b] = this.#pass([bar, BAR_FIELDS * 8])
        return this.#rows(this.#indicators.nsl_forming(handle, b), row, length)
      },
      again: (handle) => this.#indicators.nsl_again(handle),
      release: (handle) => this.#indicators.nsl_drop(handle),
    }
  }
}

/** Loads the chart module from beside this file, or from a given URL or bytes. */
export const loadChart = (source = new URL('nalgo_chart.wasm', import.meta.url)) =>
  ChartModule.load(source)
