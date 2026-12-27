import assert from 'node:assert/strict'
import test from 'node:test'

import { filesOf, sample } from './release-dry-run.mjs'

// The signs pub draws its tree with, by their code points
const [down, fork, last] = ['\u2502   ', '\u251c\u2500\u2500 ', '\u2514\u2500\u2500 ']

test('the files are read from the tree pub prints', () => {
  const printed = [
    'Publishing one 0.1.0:',
    `${fork}lib`,
    `${down}${fork}one.dart (<1 KB)`,
    `${down}${last}src`,
    `${down}    ${last}two words.dart (12 KB)`,
    `${last}wasm`,
    `    ${last}a.wasm (1 MB)`,
    'Total compressed archive size: 1 KB.',
  ].join('\n')
  const files = ['lib/one.dart', 'lib/src/two words.dart', 'wasm/a.wasm']
  assert.deepEqual(filesOf(printed), files)
})

test('a sample is the first block of its language', () => {
  const page = 'a\n```bash\nx\n```\n```rust,no_run\nfn main() {}\n```\n```rust\nno\n```\n'
  assert.equal(sample(page, 'rust'), 'fn main() {}\n')
  assert.throws(() => sample(page, 'dart'))
})
