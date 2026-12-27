import assert from 'node:assert/strict'
import test from 'node:test'
import { chartLocale } from './locale.mjs'

test('numbers take the separators and groups of the region', () => {
  assert.deepEqual(chartLocale('en-US').numbers, { grouping: 'thousands', group: ',', decimal: '.' })
  assert.deepEqual(chartLocale('de-DE').numbers, { grouping: 'thousands', group: '.', decimal: ',' })
  assert.equal(chartLocale('en-IN').numbers.grouping, 'indian')
})

test('times take the names, order and clock of the region', () => {
  const us = chartLocale('en-US').words
  assert.equal(us.day_month, '{month} {day}')
  assert.match(us.clock, /^\{hour12\}:\{minute\}\s\{half\}$/)
  assert.deepEqual([us.am, us.pm, us.jan, us.sun], ['AM', 'PM', 'Jan', 'Sun'])
  const german = chartLocale('de-DE').words
  assert.equal(german.clock, '{hour}:{minute}')
  assert.equal(german.clock_ms, '{hour}:{minute}:{second},{ms}')
  assert.equal(german.mon, 'Mo')
  assert.match(german.percent, /^\{n\}\s%$/)
  assert.match(german.million, /Mio/)
  const japanese = chartLocale('ja-JP').words
  assert.equal(japanese.million, undefined)
  assert.equal(japanese.mon, '\u6708')
})

test('the words of the app win', () => {
  const { words } = chartLocale('en-US', { open: 'Open', jan: 'January' })
  assert.deepEqual([words.open, words.jan], ['Open', 'January'])
})

test('no template keeps a name the chart does not fill', () => {
  const known = /^(weekday|day|month|year|time|hour|hour12|half|minute|second|ms|n)$/
  for (const language of ['en-US', 'en-IN', 'de-DE', 'fr-FR', 'ja-JP', 'ar-EG', 'hi-IN', 'zh-CN', 'ko-KR']) {
    const { words } = chartLocale(language)
    for (const [key, text] of Object.entries(words)) {
      for (const [, name] of text.matchAll(/\{(\w+)\}/g)) assert.match(name, known, `${language} ${key} ${text}`)
    }
  }
})
