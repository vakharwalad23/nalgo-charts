import assert from 'node:assert/strict'
import { test } from 'node:test'
import { PORT } from './serve.mjs'

test('the page is served on a port that browsers open', async () => {
  const answer = await fetch(`http://127.0.0.1:${PORT}`).catch((error) => error)
  assert.notEqual(answer.cause?.message, 'bad port')
})
