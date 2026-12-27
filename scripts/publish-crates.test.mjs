import assert from 'node:assert/strict'
import { test } from 'node:test'
import { inOrder, planOf, publish } from './publish-crates.mjs'

const needs = (name, ...names) => ({
  name,
  dependencies: names.map((one) => ({ name: one, path: `/${one}`, req: '^1.0.0' })),
})

test('a crate comes after what it needs', () => {
  const app = needs('app', 'core', 'plugin')
  app.dependencies.push({ name: 'nalgo-charts-lang-wasm', path: '/x', req: '*' })
  const all = [app, needs('nalgo-charts-lang-wasm', 'app'), needs('plugin', 'core'), needs('core')]
  assert.deepEqual(inOrder(all), ['core', 'plugin', 'app'])
  assert.throws(() => inOrder([needs('a', 'b'), needs('b', 'a')]), /circle/)
})

test('five new names go at once, the rest wait, and what is there is left out', async () => {
  const there = { a: ['1.0.0'], b: ['0.9.0'] }
  const plan = await planOf([...'abcdefgh'], '1.0.0', async (name) => there[name] ?? null)
  assert.deepEqual(plan[0], { name: 'a', done: true })
  assert.deepEqual(plan[1], { name: 'b', fresh: false, wait: 0 })
  assert.deepEqual(
    plan.slice(2).map(({ wait }) => wait),
    [0, 0, 0, 0, 0, 10],
  )
})

test('it waits, tries again when told to, and stops at a real failure', async () => {
  const did = []
  const answers = { b: ['status 429 Too Many Requests', null], c: ['no network'] }
  const doing = {
    send: (name) => {
      did.push(name)
      return answers[name]?.shift() ?? null
    },
    pause: async (minutes) => did.push(minutes),
    say: () => {},
  }
  const plan = [
    { name: 'z', done: true },
    { name: 'a', wait: 0 },
    { name: 'b', wait: 10 },
    { name: 'c', wait: 0 },
    { name: 'd', wait: 0 },
  ]
  await assert.rejects(publish(plan, doing), /c was not published. Run this again/)
  assert.deepEqual(did, ['a', 10, 'b', 10, 'b', 'c'])
})
