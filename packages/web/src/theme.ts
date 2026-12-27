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
