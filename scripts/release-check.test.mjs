import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { libraryProblems, openChecks, reactNativeProblems } from './release-check.mjs'

const done = `# Release

## Tried by hand for 1.0.0

- [x] Windows library: 2026-01-02, Windows 11
- [x] iPhone simulator: 2026-01-02, iOS 26
- [x] Android emulator: 2026-01-02, Android 16

## More
`

test('a release waits for every system, by version and with the day', () => {
  assert.deepEqual(openChecks(done, '1.0.0'), [])
  assert.equal(openChecks(done, '1.0.1').length, 1)
  for (const name of ['Windows library', 'iPhone simulator', 'Android emulator']) {
    const open = [`not tried by hand for 1.0.0: ${name}`]
    assert.deepEqual(openChecks(done.replace(`[x] ${name}`, `[ ] ${name}`), '1.0.0'), open)
    assert.deepEqual(openChecks(done.replace(`- [x] ${name}`, `- [x] Other`), '1.0.0'), open)
    const undated = done.replace(`${name}: 2026-01-02`, `${name}: never tried`)
    assert.deepEqual(openChecks(undated, '1.0.0'), open)
  }
  const below = done.replace('- [x] iPhone simulator', '## Older\n\n- [x] iPhone simulator')
  assert.equal(openChecks(below, '1.0.0').length, 2)
})

test('docs/release.md names every device', () => {
  const text = readFileSync(new URL('../docs/release.md', import.meta.url), 'utf8')
  const { version } = JSON.parse(
    readFileSync(new URL('../packages/web/package.json', import.meta.url), 'utf8'),
  )
  assert.deepEqual(
    openChecks(text.replace(/^- \[.\] ([^:]+): .*/gm, '- [x] $1: 2026-01-02'), version),
    [],
  )
})

test('a release holds the libraries its package has the hashes of', (t) => {
  const path = mkdtempSync(join(tmpdir(), 'nalgo-charts-'))
  t.after(() => rmSync(path, { recursive: true }))
  writeFileSync(join(path, 'one'), 'a library')
  const hash = createHash('sha256').update('a library').digest('hex')
  assert.deepEqual(libraryProblems(path, { version: '1.0.0', sha256: { one: hash } }, '1.0.0'), [])
  const wrong = { version: '0.9.0', sha256: { one: '0', two: hash } }
  assert.equal(libraryProblems(path, wrong, '1.0.0').length, 3)
})

test('the React Native package holds the libraries of the release', (t) => {
  const path = mkdtempSync(join(tmpdir(), 'nalgo-charts-'))
  t.after(() => rmSync(path, { recursive: true }))
  assert.match(reactNativeProblems(path, path)[0], /libraries.json is missing/)
  const sha256 = {}
  const kinds = { 'arm64-v8a': 'aarch64-linux-android', x86_64: 'x86_64-linux-android' }
  for (const [kind, target] of Object.entries(kinds)) {
    const folder = `android/src/main/jniLibs/${kind}`
    mkdirSync(join(path, folder), { recursive: true })
    writeFileSync(join(path, folder, 'libnalgo_charts_ffi.so'), kind)
    writeFileSync(join(path, `nalgo_charts_ffi-${target}.so`), kind)
    sha256[`${folder}/libnalgo_charts_ffi.so`] = createHash('sha256').update(kind).digest('hex')
  }
  writeFileSync(join(path, 'libraries.json'), JSON.stringify({ sha256 }))
  assert.deepEqual(reactNativeProblems(path, path), [])
  writeFileSync(join(path, 'nalgo_charts_ffi-x86_64-linux-android.so'), 'newer')
  assert.match(reactNativeProblems(path, path)[0], /x86_64.*not of this release/)
})
