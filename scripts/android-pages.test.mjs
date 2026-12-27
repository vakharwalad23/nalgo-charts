import assert from 'node:assert/strict'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { pageProblems, pageSize } from './android-pages.mjs'

/** A 64-bit ELF header with one program header per `[type, alignment]`. */
function library(...parts) {
  const view = new DataView(new ArrayBuffer(64 + 56 * parts.length))
  view.setUint32(0, 0x7f454c46)
  view.setUint8(4, 2)
  view.setUint8(5, 1)
  view.setBigUint64(0x20, 64n, true)
  view.setUint16(0x36, 56, true)
  view.setUint16(0x38, parts.length, true)
  parts.forEach(([type, aligned], i) => {
    view.setUint32(64 + 56 * i, type, true)
    view.setBigUint64(64 + 56 * i + 48, BigInt(aligned), true)
  })
  return new Uint8Array(view.buffer)
}

test('the least aligned loaded part decides the page size of a library', () => {
  assert.equal(pageSize(library([1, 16384], [1, 4096], [1, 16384])), 4096)
  assert.equal(pageSize(library([1, 16384], [2, 8])), 16384)
  assert.throws(() => pageSize(library([2, 8])), /nothing/)
  assert.throws(() => pageSize(new Uint8Array(100)), /not a 64-bit/)
})

test('both 64-bit Android libraries must be there and fit 16 KB pages', (t) => {
  const path = mkdtempSync(join(tmpdir(), 'nalgo-charts-'))
  t.after(() => rmSync(path, { recursive: true }))
  writeFileSync(join(path, 'a-aarch64-linux-android.so'), library([1, 16384]))
  assert.deepEqual(pageProblems(path), [`${path} has no library for x86_64-linux-android`])
  writeFileSync(join(path, 'a-x86_64-linux-android.so'), library([1, 4096]))
  assert.match(pageProblems(path).join(), /^a-x86_64.*4096 bytes/)
  writeFileSync(join(path, 'a-x86_64-linux-android.so'), library([1, 65536]))
  assert.deepEqual(pageProblems(path), [])
})
