import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'

const require = createRequire(import.meta.url)
const { wrongLibraries } = require('../check-libraries.cjs')
const { withAbis } = require('../app.plugin.cjs')

test('a library that is missing or changed is named', (t) => {
  const folder = mkdtempSync(join(tmpdir(), 'libraries-'))
  t.after(() => rmSync(folder, { recursive: true }))
  assert.deepEqual(wrongLibraries(folder), ['libraries.json is missing'])
  const hash = createHash('sha256').update('engine').digest('hex')
  const sha256 = { 'a.so': hash, 'b.so': hash, 'c.so': hash }
  writeFileSync(join(folder, 'libraries.json'), JSON.stringify({ sha256 }))
  writeFileSync(join(folder, 'a.so'), 'engine')
  writeFileSync(join(folder, 'b.so'), 'another')
  assert.deepEqual(wrongLibraries(folder), [
    'b.so has another hash than this release',
    'c.so is missing',
  ])
  assert.deepEqual(wrongLibraries(folder, 'a'), [])
  assert.deepEqual(wrongLibraries(folder, 'ios/'), ['no library for ios/'])
})

test('the Expo plugin leaves out what there is no engine for', () => {
  const key = 'reactNativeArchitectures'
  const other = { type: 'property', key: 'newArchEnabled', value: 'true' }
  const all = { type: 'property', key, value: 'arm64-v8a,armeabi-v7a,x86_64' }
  assert.deepEqual(withAbis([other]), [other, all])
  assert.deepEqual(withAbis([{ type: 'property', key, value: 'x86,arm64-v8a' }, other]), [
    other,
    { type: 'property', key, value: 'arm64-v8a' },
  ])
})
