const UNITS: Readonly<Record<string, number>> = {
  ms: 1,
  s: 1_000,
  m: 60_000,
  h: 3_600_000,
  d: 86_400_000,
  w: 7 * 86_400_000,
  mo: 30 * 86_400_000,
  y: 365 * 86_400_000,
}

// A bar of trades has no length of its own; this one spaces the times beyond the newest bar
const TRADE_BAR = 1_000

/**
 * About how long a bar of a timeframe lasts, in milliseconds. A timeframe is a whole number and a
 * unit: `250ms`, `30s`, `5m`, `4h`, `1d`, `1w`, `3mo`, `1y`, or trades as `100t` and `tick`.
 * @throws RangeError for any other text
 */
export const timeframeMs = (timeframe: string): number => {
  if (timeframe === 'tick') return TRADE_BAR
  const [, count = '', unit = ''] = /^([1-9]\d*)(ms|s|m|h|d|w|mo|y|t)$/.exec(timeframe) ?? []
  const each = unit === 't' ? TRADE_BAR : UNITS[unit]
  if (each === undefined) throw new RangeError(`unknown timeframe: ${timeframe}`)
  return unit === 't' ? each : Number(count) * each
}
