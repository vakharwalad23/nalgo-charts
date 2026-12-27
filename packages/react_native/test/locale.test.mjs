import assert from 'node:assert/strict'
import { before, test } from 'node:test'

import { chartLocale as fromParts } from '../../../crates/nalgo-charts-ffi/web/locale.mjs'
import { chartLocale } from '../locale.mjs'

const plain = (document) => JSON.parse(JSON.stringify(document).replace(/[\u00a0\u202f]/g, ' '))
const languages = ['en-US', 'en-GB', 'en-IN', 'fr-FR', 'es-ES', 'it-IT', 'pt-BR', 'nl-NL', 'sv-SE']
languages.push(
  'da-DK',
  'pl-PL',
  'hu-HU',
  'ro-RO',
  'tr-TR',
  'ru-RU',
  'uk-UA',
  'he-IL',
  'hi-IN',
  'ko-KR',
)
const web = new Map(languages.map((language) => [language, plain(fromParts(language))]))

before(() => {
  delete Intl.NumberFormat.prototype.formatToParts
  delete Intl.DateTimeFormat.prototype.formatToParts
})

test('languages read as they do on the web', () => {
  for (const language of languages) {
    assert.deepEqual(chartLocale(language), web.get(language), language)
  }
})

test('names are left out of a date where they change', () => {
  const { words } = chartLocale('fi-FI')
  assert.equal(words.date, undefined)
  assert.equal(words.jan, 'tammi')
})

test("a language's own digits are read", () => {
  const { numbers, words } = chartLocale('ar-EG')
  assert.deepEqual(numbers, { grouping: 'thousands', group: '\u066c', decimal: '\u066b' })
  assert.match(words.clock, /\{hour12\}:\{minute\}/)
})

test('parts of a day are not taken for halves', (t) => {
  const real = Intl.DateTimeFormat
  t.after(() => (Intl.DateTimeFormat = real))
  // As iOS writes Hindi: morning until noon, then afternoon, evening and night
  Intl.DateTimeFormat = function (language, options) {
    const part = (at) =>
      ['night', 'morning', 'noon', 'evening'][Math.floor(new Date(at).getUTCHours() / 6)]
    const format = real(language, options)
    return { format: (at) => format.format(at).replace(/am|pm/i, part(at)) }
  }
  const { words } = chartLocale('hi-IN')
  assert.equal(words.clock, undefined)
  assert.equal(words.am, undefined)
})

test("the app's own words win", () => {
  assert.equal(chartLocale('de-DE', { jan: 'JAN' }).words.jan, 'JAN')
})
