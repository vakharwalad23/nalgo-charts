import type { Look, Theme } from 'nalgo-charts'

import { appPalette, defaultLook, lookColors, paletteColors, uiColors } from './data.js'

/** The colors of the controls around a chart, as `#rrggbb`. */
export type UiColors = Readonly<Record<keyof typeof uiColors.dark, string>>

/** The dark colors. */
export const darkColors: UiColors = uiColors.dark

/** The light colors. */
export const lightColors: UiColors = uiColors.light

/** A part of a chart a reader may color. */
export type LookColor = keyof typeof lookColors

type Widen<T> = T extends string
  ? string
  : T extends boolean
    ? boolean
    : T extends number
      ? number
      : { readonly [K in keyof T]: Widen<T[K]> }

/** How a chart looks, as it is saved. */
export type ChartLook = Omit<Widen<typeof defaultLook>, 'colors'> & {
  readonly colors: Readonly<Partial<Record<LookColor, string>>>
}

/** The colors of the chart itself. */
export type Palette = Readonly<Record<keyof typeof appPalette, string>>

type Fields = Readonly<Record<string, unknown>>

/** The fields of a value that is an object, else none. */
export const fields = (value: unknown): Fields =>
  typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Fields) : {}

/** Whether a value is a color as `#rrggbb` or `#rrggbbaa`. */
export const isHex = (value: unknown): value is string =>
  typeof value === 'string' && /^#([\da-f]{6}|[\da-f]{8})$/i.test(value)

const readPart = (base: Fields, stored: unknown): Fields =>
  Object.fromEntries(
    Object.entries(base).map(([key, value]) => {
      const own = fields(stored)[key]
      if (typeof value === 'object') return [key, readPart(fields(value), own)]
      return [key, typeof own === typeof value ? own : value]
    }),
  )

/**
 * A stored look with every field the default one has and none it lacks; a value of another kind
 * takes the default.
 */
export const readLook = (stored: unknown): ChartLook => {
  const colors = Object.entries(fields(fields(stored).colors)).filter(
    ([key, value]) => key in lookColors && isHex(value),
  )
  return { ...readPart(defaultLook, stored), colors: Object.fromEntries(colors) } as ChartLook
}

/** The value at a path such as `grid.style`. */
export const lookAt = (look: ChartLook, path: string): unknown =>
  path.split('.').reduce<unknown>((part, key) => fields(part)[key], look)

/** A look with the value at a path replaced; null takes a color of the reader's away. */
export const lookWith = (look: ChartLook, path: string, value: unknown): ChartLook => {
  const [part = '', field] = path.split('.')
  if (field === undefined) return { ...look, [part]: value } as ChartLook
  const next = { ...fields(fields(look)[part]), [field]: value }
  if (value === null) delete next[field]
  return { ...look, [part]: next } as ChartLook
}

/** The colors of a palette by its name; any other name follows the colors of the controls. */
export const paletteOf = (name: string, app: UiColors): Palette => {
  if (name in paletteColors) return paletteColors[name as keyof typeof paletteColors]
  const own = Object.entries(appPalette).map(([key, from]) => [key, app[from]])
  return Object.fromEntries(own) as Palette
}

/** How light a color is, 0 to 1, as WCAG measures it. */
export const lightness = (hex: string): number => {
  const [r = 0, g = 0, b = 0] = [1, 3, 5]
    .map((at) => parseInt(hex.slice(at, at + 2), 16) / 255)
    .map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

/** A color with an opacity from 0 to 1. */
export const withAlpha = (hex: string, alpha: number): string => {
  const byte = Math.round(alpha * 255)
  return hex.slice(0, 7) + (byte === 255 ? '' : byte.toString(16).padStart(2, '0'))
}

/** The color a look draws a part in: the reader's own, else what its palette gives. */
export const shownColor = (look: ChartLook, part: LookColor, palette: Palette): string => {
  const own = look.colors[part]
  if (own !== undefined) return own
  const from = lookColors[part]
  // The colors of the bars themselves come first, so a border follows a body the reader recolored
  const base =
    (from === 'up' || from === 'down') && from !== part
      ? shownColor(look, from, palette)
      : palette[from]
  if (!part.endsWith('_volume')) return base
  return withAlpha(base, lightness(palette.background) > 0.5 ? 0.26 : 0.32)
}

/** The colors a look gives a chart. */
export const lookTheme = (look: ChartLook, app: UiColors): Theme => {
  const palette = paletteOf(look.palette, app)
  const shown = (part: LookColor): string => shownColor(look, part, palette)
  return {
    background: shown('background'),
    grid: shown('grid'),
    text: shown('text'),
    muted: palette.muted,
    up: shown('up'),
    down: shown('down'),
    accent: palette.accent,
    line: palette.edge,
  }
}

/** The rest of a look as the chart takes it; `symbol` is what the watermark says. */
export const lookOptions = (look: ChartLook, app: UiColors, symbol: string): Look => {
  const palette = paletteOf(look.palette, app)
  const shown = (part: LookColor): string => shownColor(look, part, palette)
  const { borders, wicks, crosshair, grid, axis, labels, legend, text } = look
  const parts = { borders, wicks, crosshair, grid, axis, labels, legend, text }
  return {
    ...(parts as Look),
    watermark: look.watermark ? symbol : '',
    colors: {
      up_border: shown('up_border'),
      down_border: shown('down_border'),
      up_wick: shown('up_wick'),
      down_wick: shown('down_wick'),
      up_volume: shown('up_volume'),
      down_volume: shown('down_volume'),
      line: shown('line'),
      crosshair: shown('crosshair'),
      axis: shown('text'),
      tag: palette.tag,
      tag_text: palette.tagText,
      session: palette.session,
    },
  }
}
