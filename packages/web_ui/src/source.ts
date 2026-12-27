import type { Bars } from 'nalgo-charts'

/** What a chart shows: a symbol as the app knows it. */
export interface ChartSymbol {
  /** The app's id of it; what is drawn on it is saved under this id. */
  id: string
  /** What the chart calls it, such as `ACME`. */
  label: string
  /** Its longer name, for the search. */
  name?: string
  /** The smallest step of its price, `0.01` without one. */
  tickSize?: string
  /** The highest price it can trade at. */
  upperLimit?: string | null
  /** The lowest price it can trade at. */
  lowerLimit?: string | null
  /** IANA name of the zone times are shown in, UTC without one. */
  zone?: string | null
  /** IANA name of the exchange's zone, for the dates of long bars. */
  exchangeZone?: string | null
}

/** Bars an app loaded, oldest first, with the sessions around them. */
export interface ChartHistory {
  /** None when there is nothing older, or nothing at all. */
  bars: Bars
  /** Whether the newest bar is still open; it is unless told otherwise. */
  lastForming?: boolean
  /** Trading sessions as opens and closes in milliseconds. */
  sessions?: readonly (readonly [open: number, close: number])[]
  /** When the running session opened, in milliseconds. */
  sessionOpen?: number | null
  /** Time ranges to shade, such as an auction. */
  bands?: readonly { from: number; to: number; label: string }[]
}

/** A trade of a symbol, its time in milliseconds. */
export interface ChartTrade {
  time: number
  price: number
  volume?: number
}

/** Where a chart gets its data. The package itself never talks to a network. */
export interface ChartSource {
  /** Loads the newest bars of a symbol, or those before a time in milliseconds. */
  bars(symbol: ChartSymbol, timeframe: string, before?: number): Promise<ChartHistory>
  /** Finds symbols by a text. Without it nothing offers another symbol or a comparison. */
  search?(text: string): Promise<readonly ChartSymbol[]>
  /** Hands on the trades of a symbol from now on; returns what stops that. */
  trades?(symbol: ChartSymbol, listener: (trade: ChartTrade) => void): () => void
}

/** Buy or sell. */
export type Side = 'buy' | 'sell'

/** An order a reader asked for. Sending it is up to the app. */
export interface ChartOrder {
  symbol: ChartSymbol
  side: Side
  /** Now at the best price, at a price or better, or at a price or worse once it is reached. */
  kind: 'market' | 'limit' | 'stop-limit'
  /** How much, as the reader typed it: a decimal text above 0. */
  quantity: string
  /** The price as a decimal text; null at market. */
  price: string | null
}
