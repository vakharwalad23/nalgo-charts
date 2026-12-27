// The UTC offsets of a named time zone, read from the browser's own zone data: the chart carries
// none and takes them as numbers.

const DAY = 86_400_000
// Shorter than the time between two clock changes, Ramadan's in Morocco included
const STEP = 14 * DAY

const offsetReader = (zone) => {
  const format = new Intl.DateTimeFormat('en-US', {
    timeZone: zone,
    calendar: 'gregory',
    numberingSystem: 'latn',
    hourCycle: 'h23',
    era: 'short',
    year: 'numeric',
    month: 'numeric',
    day: 'numeric',
    hour: 'numeric',
    minute: 'numeric',
    second: 'numeric',
  })
  return (ms) => {
    const at = Math.floor(ms / 1000) * 1000
    const [month, day, year, hour, minute, second] = format.format(at).match(/\d+/g).map(Number)
    return (Date.UTC(year, month - 1, day, hour, minute, second) - at) / 1000
  }
}

/**
 * The offsets of `zone`, an IANA name, between two moments, as `nalgo_chart_set_zones` reads them:
 * pairs of a moment in milliseconds and the offset in seconds from it on. The first offset also
 * holds for all time before, so `from` lies before the first bar. Throws a RangeError for a name
 * the browser does not know.
 */
export const zoneOffsets = (
  zone,
  from = Date.UTC(1970, 0, 1),
  to = Date.now() + 3 * 365 * DAY,
) => {
  const offsetAt = offsetReader(zone)
  let offset = offsetAt(from)
  const pairs = [from, offset]
  for (let before = from; before < to; before += STEP) {
    const end = Math.min(before + STEP, to)
    const next = offsetAt(end)
    if (next === offset) continue
    let [low, high] = [before, end]
    while (high - low > 1000) {
      const middle = low + Math.floor((high - low) / 2000) * 1000
      if (offsetAt(middle) === offset) low = middle
      else high = middle
    }
    pairs.push(high, next)
    offset = next
  }
  return Float64Array.from(pairs)
}
