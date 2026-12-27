/** The colors of a chart, as any CSS color. */
export interface Theme {
  /** Behind the chart. */
  background: string
  /** Grid lines and pane borders. */
  grid: string
  /** Main text. */
  text: string
  /** Secondary text. */
  muted: string
  /** Rising bars. */
  up: string
  /** Falling bars. */
  down: string
  /** Selections and session bands. */
  accent: string
  /** The crosshair. */
  line: string
}

/** The dark theme, which a chart starts with. */
export const darkTheme: Readonly<Theme> = {
  background: '#12151a',
  grid: '#262c35',
  text: '#e6e9ee',
  muted: '#a0a9b4',
  up: '#2fbf71',
  down: '#f0565a',
  accent: '#5b8def',
  line: '#5c6573',
}

/** The light theme. */
export const lightTheme: Readonly<Theme> = {
  background: '#ffffff',
  grid: '#e8eaee',
  text: '#1a1d23',
  muted: '#5b6470',
  up: '#12813f',
  down: '#cf2e38',
  accent: '#2a62d8',
  line: '#8a93a0',
}

let probe: CanvasRenderingContext2D | null = null

/**
 * A CSS color as `0xrrggbbaa`, read by the browser itself.
 * @throws RangeError when it is no color
 */
export const colorWord = (color: string): number => {
  const hex = /^#([\da-f]{6})([\da-f]{2})?$/i.exec(color)
  if (hex) return parseInt((hex[1] ?? '') + (hex[2] ?? 'ff'), 16)
  probe ??= document.createElement('canvas').getContext('2d', { willReadFrequently: true })
  if (!probe || !CSS.supports('color', color)) throw new RangeError(`unknown color: ${color}`)
  probe.canvas.width = 1
  probe.fillStyle = color
  probe.fillRect(0, 0, 1, 1)
  const [r = 0, g = 0, b = 0, a = 0] = probe.getImageData(0, 0, 1, 1).data
  return ((r << 24) | (g << 16) | (b << 8) | a) >>> 0
}
