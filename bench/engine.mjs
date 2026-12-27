// The engine alone, native and as WebAssembly in Node: saves the best of a few rounds as the result of
// this kind of machine, or compares with it. `node bench/engine.mjs [--check]` after `make wasm`
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'

import { best, worse } from './compare.mjs'
import { machine, power, slug, stayAwake } from './machine.mjs'

const ROUNDS = 3
const MORE_ROUNDS = 3
const root = path.join(import.meta.dirname, '..')
const check = process.argv.includes('--check')
const call = (command, args) =>
  execFileSync(command, args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 26 })
const cargo = (...args) =>
  call('cargo', [
    ...args,
    '-q',
    '--release',
    '--locked',
    '-p',
    'nalgo-charts-ffi',
    '--example',
    'frame_bench',
  ])

cargo('build')
const native = path.join(
  root,
  process.env.CARGO_TARGET_DIR ?? 'target',
  'release/examples/frame_bench',
)
const MODULES = {
  full: ['nalgo_chart.wasm', '--indicators=dist/wasm/nalgo_indicators.wasm'],
  core: ['nalgo_chart_core.wasm', '--no-indicators'],
}

const round = () => {
  const out = { times: {}, allocations: {}, sizes: {} }
  for (const line of call(native, ['--json']).trim().split('\n')) {
    const { name, bars, set, allocations, ...times } = JSON.parse(line)
    const key = `native ${set} ${bars} ${name}`
    out.times[key] = times
    out.allocations[key] = { count: allocations }
  }
  for (const [name, [file, ...rest]] of Object.entries(MODULES)) {
    const found = JSON.parse(call('node', ['bench/modules.mjs', `dist/wasm/${file}`, ...rest]))
    const size = ({ raw, gzip9, brotli11 }) => ({ raw, gzip: gzip9, brotli: brotli11 })
    out.sizes[name] = size(found)
    if (found.indicators) out.sizes.indicators = size(found.indicators)
    for (const key of ['tick', 'hover', 'full_ops', 'full_scene']) {
      if (found[key]) out.times[`web ${name} ${key}`] = found[key]
    }
  }
  return out
}

const file = path.join(root, 'bench/results', `${slug()}-engine.json`)
if (check && !fs.existsSync(file)) {
  console.error(`no saved results of this kind of machine: ${path.relative(root, file)}`)
  console.error('run `make bench-engine` on the commit to compare with first')
  process.exit(1)
}
const rest = stayAwake()
const before = power()
let now = round()
for (let i = 1; i < ROUNDS; i++) now = best(now, round())

if (!check) {
  rest()
  const saved = {
    day: new Date().toISOString().slice(0, 10),
    commit: call('git', ['rev-parse', '--short', 'HEAD']).trim(),
    machine: machine(),
    power: { start: before, end: power() },
    rust: call('rustc', ['--version']).split(' ')[1],
    ...now,
  }
  fs.mkdirSync(path.dirname(file), { recursive: true })
  fs.writeFileSync(file, JSON.stringify(saved, null, 2) + '\n')
  console.log(`saved ${path.relative(root, file)}`)
  process.exit(0)
}

const saved = JSON.parse(fs.readFileSync(file, 'utf8'))
let found = worse(saved, now)
// Something else on the machine makes a round slow; a real loss stays
for (let i = 0; i < MORE_ROUNDS && found.some((name) => name.startsWith('times')); i++) {
  now = best(now, round())
  found = worse(saved, now)
}
if (found.length === 0) {
  console.log(`no result is clearly worse than on ${saved.day} (${saved.commit})`)
  process.exit(0)
}
console.error(`clearly worse than on ${saved.day} (${saved.commit}):`)
for (const name of found) {
  const [kind, ...rest] = name.split(' ')
  const key = rest.join(' ')
  console.error(
    `  ${name}: ${JSON.stringify(saved[kind][key])} -> ${JSON.stringify(now[kind][key])}`,
  )
}
process.exit(1)
