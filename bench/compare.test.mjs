import assert from 'node:assert/strict'
import test from 'node:test'

import { best, worse } from './compare.mjs'

const run = (p50, count = 0, gzip = 1000) => ({
  times: { tick: { p50, p95: p50 * 2 } },
  allocations: { tick: { count } },
  sizes: { core: { gzip } },
})

test('noise is not worse, and better is not either', () => {
  assert.deepEqual(worse(run(10), run(10.9)), [])
  assert.deepEqual(worse(run(0.04), run(0.08)), [])
  assert.deepEqual(worse(run(10, 3, 9000), run(5, 1, 4000)), [])
})

test('slower, larger, more allocations and a lost result are named', () => {
  assert.deepEqual(worse(run(10), run(11.2)), ['times tick'])
  assert.deepEqual(worse(run(10), run(10, 1)), ['allocations tick'])
  assert.deepEqual(worse(run(10), run(10, 0, 3100)), ['sizes core'])
  assert.deepEqual(worse(run(10), { ...run(10), times: {} }), ['times tick'])
})

test('the best of two runs is taken as a whole', () => {
  assert.deepEqual(best(run(10), run(9)).times.tick, { p50: 9, p95: 18 })
  assert.deepEqual(best(run(9), run(10)).times.tick, { p50: 9, p95: 18 })
})

test('only a large load may vary more', () => {
  const load = (name, p50) => ({ times: { [name]: { p50 } }, allocations: {}, sizes: {} })
  const check = (name, p50) => worse(load(name, 100), load(name, p50))
  assert.deepEqual(check('native plain 50000 load', 119), [])
  assert.deepEqual(check('native plain 50000 load', 121), ['times native plain 50000 load'])
  assert.deepEqual(check('native plain 2000 load', 112), ['times native plain 2000 load'])
  assert.deepEqual(check('native plain 50000 tick_frame', 112), [
    'times native plain 50000 tick_frame',
  ])
})
