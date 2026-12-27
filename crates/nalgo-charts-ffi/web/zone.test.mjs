import assert from 'node:assert/strict'
import { test } from 'node:test'

import { zoneOffsets } from './zone.mjs'

const HOUR = 3_600
const pairs = (zone, from, to) => {
  const flat = [...zoneOffsets(zone, Date.parse(from), Date.parse(to))]
  return flat.flatMap((at, i) => (i % 2 ? [] : [[new Date(at).toISOString(), flat[i + 1]]]))
}

test('clock changes are found to the second', () => {
  assert.deepEqual(pairs('America/New_York', '2026-01-01T00:00Z', '2027-01-01T00:00Z'), [
    ['2026-01-01T00:00:00.000Z', -5 * HOUR],
    ['2026-03-08T07:00:00.000Z', -4 * HOUR],
    ['2026-11-01T06:00:00.000Z', -5 * HOUR],
  ])
  // A half hour change, in the south
  assert.deepEqual(pairs('Australia/Lord_Howe', '2026-01-01T00:00Z', '2027-01-01T00:00Z'), [
    ['2026-01-01T00:00:00.000Z', 11 * HOUR],
    ['2026-04-04T15:00:00.000Z', 10.5 * HOUR],
    ['2026-10-03T15:30:00.000Z', 11 * HOUR],
  ])
})

test('a zone that never changes is one pair', () => {
  assert.deepEqual(pairs('Asia/Tokyo', '1970-01-01T00:00Z', '2027-01-01T00:00Z'), [
    ['1970-01-01T00:00:00.000Z', 9 * HOUR],
  ])
  assert.equal(zoneOffsets('UTC').length, 2)
})

test('the table agrees with the browser every six hours of ten years', () => {
  const [from, to] = [Date.UTC(2016, 0, 1), Date.UTC(2026, 0, 1)]
  for (const zone of ['Europe/London', 'Africa/Casablanca', 'America/Sao_Paulo', 'Asia/Kolkata']) {
    const table = zoneOffsets(zone, from, to)
    const clock = new Intl.DateTimeFormat('sv-SE', {
      timeZone: zone,
      dateStyle: 'short',
      timeStyle: 'medium',
    })
    let row = 0
    for (let at = from; at < to; at += 6 * HOUR * 1000) {
      while (table[row + 2] <= at) row += 2
      const shifted = new Date(at + table[row + 1] * 1000).toISOString()
      assert.equal(clock.format(at), shifted.slice(0, 19).replace('T', ' '), `${zone} ${at}`)
    }
  }
})

test('an unknown zone is refused', () => {
  assert.throws(() => zoneOffsets('Mars/Olympus'), RangeError)
})
