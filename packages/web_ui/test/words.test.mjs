// The words of the controls against what the sources ask for
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import test from 'node:test'

import { defineChartUi, englishWords } from '../dist/index.js'

test('the package loads where there is no page', () => {
  assert.equal(typeof defineChartUi, 'function')
  assert.ok(Object.keys(englishWords).length > 100)
})

test('every word is used', () => {
  const folder = path.join(import.meta.dirname, '../src')
  const source = fs
    .readdirSync(folder)
    .filter((name) => name !== 'data.ts')
    .map((name) => fs.readFileSync(path.join(folder, name), 'utf8'))
    .join('\n')
  const keys = new Set(Array.from(source.matchAll(/'([a-z][\w.-]*)'/g), ([, key]) => key))
  // One put together from a name, as `tool.${name}`, stands for all with its start and end
  const made = Array.from(source.matchAll(/`([a-z][\w.]*\.)\$\{[^`]*?\}([\w.-]*)`/g))
  const used = (key) =>
    keys.has(key) || made.some(([, start, end]) => key.startsWith(start) && key.endsWith(end))
  assert.deepEqual(
    Object.keys(englishWords).filter((key) => !used(key)),
    [],
  )
})
