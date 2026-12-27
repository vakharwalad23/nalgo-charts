// How a language and region writes numbers and times, as the document `nalgo_chart_locale` takes. The
// web package asks for the parts of a formatted text. The JavaScript engine of React Native has none
// for numbers and names those of dates wrongly on iOS, so here everything is read from whole texts. A
// text that cannot be read is left out, and the chart then writes it its own way.

const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec']
const DAYS = ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun']
// 5 January 2026 is a Monday, and no two of its numbers are the same
const MONDAY = Date.UTC(2026, 0, 5, 22, 34, 56, 789)
const DAY_MS = 86_400_000

const isLetter = (text) => text.toLowerCase() !== text.toUpperCase()

/**
 * The numbers and words of a language, such as `de-DE`, merged with the app's own `words`.
 * @param {string | string[] | undefined} language the phone's when left out
 * @param {Record<string, string>} words texts by key, over what the phone knows
 */
export function chartLocale(language, words = {}) {
  const digits = Array.from({ length: 10 }, (_, i) => new Intl.NumberFormat(language).format(i))
  const plain = (text) =>
    digits
      .reduce((all, digit, i) => all.split(digit).join(`${i}`), text)
      .replace(/[\u00a0\u202f]/g, ' ')
  const number = (value, options) => plain(new Intl.NumberFormat(language, options).format(value))
  const dates = (options) => {
    const format = new Intl.DateTimeFormat(language, { timeZone: 'UTC', ...options })
    return (at) => plain(format.format(at))
  }
  // A formatted date with a name in braces for each part the chart fills in
  const template = (options, parts) => {
    let text = dates(options)(MONDAY)
    for (const [name, value] of Object.entries(parts)) {
      const at = value ? text.indexOf(value) : -1
      // A name that goes on has another ending in a date than alone
      if (at < 0 || isLetter(text.charAt(at + value.length))) return undefined
      text = `${text.slice(0, at)}{${name}}${text.slice(at + value.length)}`
    }
    return text
  }

  const months = dates({ month: 'short' })
  const days = dates({ weekday: 'short' })
  const [year, day, month, weekday] = ['2026', '05', months(MONDAY), days(MONDAY)]
  const date = { weekday: 'short', day: '2-digit', month: 'short' }
  const dayAlone = template(date, { day, month, weekday })

  const clock = dates({ hour: 'numeric', minute: '2-digit' })
  const halfOf = (hour) =>
    clock(Date.UTC(2026, 0, 5, hour))
      .replace(/\d+\D\d+/, '')
      .trim()
  const half = !clock(MONDAY).includes('22')
  // Some languages name the parts of a day, such as noon and night, and a chart knows only two halves.
  // It writes the 24 hours then
  const halves = half && halfOf(1) === halfOf(11) && halfOf(13) === halfOf(23)
  const time = half ? { half: halfOf(22), hour12: '10' } : { hour: '22' }
  const timed = (options, parts) =>
    half && !halves
      ? undefined
      : template(
          { hour: 'numeric', minute: '2-digit', ...options },
          { ...time, minute: '34', ...parts },
        )
  const short = (value) => /^1(\D+)$/.exec(number(value, { notation: 'compact' }))?.[1]

  const sample = number(12_345_678.5, { useGrouping: true, minimumFractionDigits: 1 })
  const runs = sample.match(/\d+/g) ?? []
  const marks = sample.match(/\D+/g) ?? []
  const grouped = runs.length > 2
  const texts = {
    day_month: template({ day: '2-digit', month: 'short' }, { day, month }),
    month_year: template({ month: 'short', year: 'numeric' }, { year, month }),
    date: template({ ...date, year: 'numeric' }, { year, day, month, weekday }),
    date_time: dayAlone && `${dayAlone} {time}`,
    clock: timed({}, {}),
    clock_seconds: timed({ second: '2-digit' }, { second: '56' }),
    clock_ms: timed({ second: '2-digit', fractionalSecondDigits: 3 }, { second: '56', ms: '789' }),
    percent: number(0.01, { style: 'percent' }).replace('1', '{n}'),
    thousand: short(1e3),
    million: short(1e6),
    billion: short(1e9),
    am: halves ? halfOf(9) : undefined,
    pm: halves ? halfOf(21) : undefined,
  }
  MONTHS.forEach((key, i) => (texts[key] = months(Date.UTC(2026, i, 15))))
  DAYS.forEach((key, i) => (texts[key] = days(MONDAY + i * DAY_MS)))
  const known = Object.entries(texts).filter(([, text]) => text !== undefined)
  return {
    numbers: {
      grouping: !grouped ? 'none' : runs.at(-3).length === 2 ? 'indian' : 'thousands',
      group: grouped ? marks[0] : ',',
      decimal: marks.at(-1) ?? '.',
    },
    words: { ...Object.fromEntries(known), ...words },
  }
}
