import assert from 'node:assert/strict'
import test from 'node:test'

import { licenseFile, linked } from './notices.mjs'

test('the MIT text is taken where there is a choice', () => {
  assert.equal(licenseFile(['Cargo.toml', 'LICENSE-APACHE', 'LICENSE-MIT', 'src']), 'LICENSE-MIT')
  assert.equal(licenseFile(['LICENSE', 'README.md']), 'LICENSE')
  assert.equal(licenseFile(['README.md']), undefined)
})

test('a crate is listed once and the crates of the project are not', () => {
  const tree = 'nalgo-charts-ffi v0.1.0 (/x)\nserde v1.0.1\njiff v0.2.0\nserde v1.0.1 (*)\n\n'
  assert.deepEqual(linked(tree), ['jiff v0.2.0', 'serde v1.0.1'])
})
