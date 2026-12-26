// How a language and region writes numbers and times, read from the browser's own tables, as the
// document `nalgo_chart_locale` takes. The words only a trader uses stay the app's to translate.

const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec']
const DAYS = ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun']
// 5 January 2026 is a Monday
const MONDAY = Date.UTC(2026, 0, 5, 22, 30)
const DAY_MS = 86_400_000

// The parts of a date as a template, with `names` for the parts the chart fills in
const template = (format, names) =>
  format
    .formatToParts(MONDAY)
    .map(({ type, value }) => (type === 'literal' ? value : `{${names[type] ?? type}}`))
    .join('')

const shortForm = (language, value) => {
  const parts = new Intl.NumberFormat(language, { notation: 'compact' }).formatToParts(value)
  const at = parts.findIndex((part) => part.type === 'integer')
  // Chinese and Japanese step by ten thousands, which the chart's short forms do not
  if (parts[at]?.value !== '1' || !parts.some((part) => part.type === 'compact')) return undefined
  return parts
    .slice(at + 1)
    .map((part) => part.value)
    .join('')
}

/**
 * The numbers and words of a language, such as `de-DE`, merged with the app's own `words`.
 * @param {string | string[] | undefined} language the browser's when left out
 * @param {Record<string, string>} words texts by key, over what the browser knows
 */
export function chartLocale(language, words = {}) {
  const numbers = new Intl.NumberFormat(language, { useGrouping: true, minimumFractionDigits: 1 })
  const parts = numbers.formatToParts(12_345_678.5)
  const find = (type) => parts.find((part) => part.type === type)?.value
  const groups = parts.filter((part) => part.type === 'integer').map((part) => part.value.length)
  const dates = (options) => new Intl.DateTimeFormat(language, { timeZone: 'UTC', ...options })
  const name = (options, at) =>
    dates(options)
      .formatToParts(at)
      .find((part) => part.type in options).value
  const clock = dates({ hour: 'numeric', minute: '2-digit' })
  const half = clock.resolvedOptions().hour12
  const names = { hour: half ? 'hour12' : 'hour', dayPeriod: 'half' }
  const timed = (options) => template(dates({ hour: 'numeric', minute: '2-digit', ...options }), names)
  const date = { weekday: 'short', day: '2-digit', month: 'short' }
  const texts = {
    day_month: template(dates({ day: '2-digit', month: 'short' }), {}),
    month_year: template(dates({ month: 'short', year: 'numeric' }), {}),
    date: template(dates({ ...date, year: 'numeric' }), {}),
    date_time: `${template(dates(date), {})} {time}`,
    clock: timed({}),
    clock_seconds: timed({ second: '2-digit' }),
    clock_ms: timed({ second: '2-digit', fractionalSecondDigits: 3 }).replace(
      '{fractionalSecond}',
      '{ms}',
    ),
    percent: new Intl.NumberFormat(language, { style: 'percent' })
      .formatToParts(0.01)
      .map((part) => (part.type === 'integer' ? '{n}' : part.value))
      .join(''),
    thousand: shortForm(language, 1e3),
    million: shortForm(language, 1e6),
    billion: shortForm(language, 1e9),
  }
  MONTHS.forEach((key, i) => (texts[key] = name({ month: 'short' }, Date.UTC(2026, i, 15))))
  DAYS.forEach((key, i) => (texts[key] = name({ weekday: 'short' }, MONDAY + i * DAY_MS)))
  if (half) {
    const at = (hour) =>
      clock.formatToParts(Date.UTC(2026, 0, 5, hour)).find((part) => part.type === 'dayPeriod')
    texts.am = at(9)?.value
    texts.pm = at(21)?.value
  }
  const known = Object.entries(texts).filter(([, text]) => text !== undefined)
  return {
    numbers: {
      grouping: groups.length < 2 ? 'none' : groups.at(-2) === 2 ? 'indian' : 'thousands',
      group: find('group') ?? ',',
      decimal: find('decimal') ?? '.',
    },
    words: { ...Object.fromEntries(known), ...words },
  }
}
