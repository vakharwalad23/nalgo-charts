/** How a line is dashed. */
export type Dash = 'solid' | 'dashed' | 'dotted'

/** Everything about how a chart looks but its theme. What is left out keeps its default. */
export interface Look {
  /** Colors over the theme's, as `#rrggbb` or `#rrggbbaa`. */
  colors?: {
    up_border?: string
    down_border?: string
    up_wick?: string
    down_wick?: string
    up_volume?: string
    down_volume?: string
    /** The price line of the line types. */
    line?: string
    crosshair?: string
    tag?: string
    tag_text?: string
    axis?: string
    /** Lines where sessions begin. */
    session?: string
  }
  /** Candles have an outline in its own color. */
  borders?: boolean
  wicks?: boolean
  crosshair?: Dash
  grid?: { horizontal?: boolean; vertical?: boolean; sessions?: boolean; style?: Dash }
  axis?: {
    /** The price axis stands on the left. */
    left?: boolean
    inverted?: boolean
    /** The price range keeps its proportion to the bar width while zooming. */
    locked_ratio?: boolean
    /** The fit follows the price series alone. */
    price_only?: boolean
  }
  /** The unit prices read in, such as a currency; as quoted without one. */
  unit?: {
    kind?: 'price' | 'change' | 'relative'
    /** What a quoted price is multiplied with. */
    rate?: number
    decimals?: number
    prefix?: string
    suffix?: string
  }
  labels?: {
    last_price?: boolean
    last_price_line?: boolean
    high_low?: boolean
    previous_close?: boolean
    bid_ask?: boolean
    bid_ask_lines?: boolean
    indicator_values?: boolean
    indicator_names?: boolean
    avoid_overlap?: boolean
  }
  legend?: { prices?: boolean; change?: boolean; volume?: boolean; indicators?: boolean }
  /** Text size in pixels. */
  text?: number
  /** Faint text behind the bars. */
  watermark?: string
}
