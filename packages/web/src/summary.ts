/** What a screen reader is told about a chart. Prices and times are null before bars load. */
export interface ChartSummary {
  /** The `label` option. */
  label: string
  timeframe: string
  /** The newest price. */
  price: number | null
  /** The highest and lowest price on screen. */
  high: number | null
  low: number | null
  /** The times at the edges of the screen, in milliseconds. */
  from: number | null
  to: number | null
  /** The zone and language the chart shows, to write the values in. */
  zone: string
  locale: string | undefined
}

/** The summary in English. */
export const describeChart = (summary: ChartSummary): string => {
  const { label, timeframe, price, high, low, from, to, zone, locale } = summary
  const start = `${label}, ${timeframe}.`
  if (price === null || high === null || low === null || from === null || to === null) {
    return `${start} No bars.`
  }
  const number = new Intl.NumberFormat(locale, { maximumSignificantDigits: 8 })
  const time = new Intl.DateTimeFormat(locale, {
    dateStyle: 'medium',
    timeStyle: 'short',
    timeZone: zone,
  })
  const [now, lowest, highest] = [price, low, high].map((value) => number.format(value))
  const [first, last] = [from, to].map((value) => time.format(value))
  return `${start} Last price ${now}. On screen: ${first} to ${last}, low ${lowest}, high ${highest}.`
}
