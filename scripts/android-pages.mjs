// Newer Android phones map memory in pages of 16 KB and refuse a 64-bit library aligned for less.
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'

const PAGE = 16384
const LOAD = 1
const TARGETS = ['aarch64-linux-android', 'x86_64-linux-android']

/** The smallest alignment of the loaded parts of a 64-bit ELF library. */
export function pageSize(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  const elf64 = view.byteLength >= 64 && view.getUint32(0) === 0x7f454c46 && view.getUint8(4) === 2
  if (!elf64 || view.getUint8(5) !== 1) {
    throw new Error('not a 64-bit ELF library')
  }
  const first = Number(view.getBigUint64(0x20, true))
  const size = view.getUint16(0x36, true)
  const aligned = []
  for (let i = 0; i < view.getUint16(0x38, true); i++) {
    const part = first + i * size
    if (view.getUint32(part, true) === LOAD) {
      aligned.push(Number(view.getBigUint64(part + 48, true)))
    }
  }
  if (aligned.length === 0) {
    throw new Error('nothing in the library is loaded')
  }
  return Math.min(...aligned)
}

/** What is wrong with the 64-bit Android libraries in `folder`, one line each. */
export function pageProblems(folder) {
  const files = readdirSync(folder)
  return TARGETS.flatMap((target) => {
    const file = files.find((name) => name.endsWith(`-${target}.so`))
    if (!file) {
      return [`${folder} has no library for ${target}`]
    }
    const found = pageSize(readFileSync(join(folder, file)))
    return found < PAGE ? [`${file} is aligned for pages of ${found} bytes, not ${PAGE}`] : []
  })
}

if (import.meta.main) {
  const problems = pageProblems(process.argv[2])
  problems.forEach((problem) => console.error(problem))
  process.exitCode = problems.length ? 1 : 0
}
