// Runs the suite in a real window on the real graphics card and saves the results. Leave the machine
// alone while it runs: `node bench/web/run.mjs [--reps=5] [--ms=2000] [--engines=a,b] [--only=ticks,zoom]
// [--out=file.json]`. `--software` draws without the graphics card and without a window, as
// some remote desktops and virtual machines do
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'

import { chromium } from '@playwright/test'

import { ENGINES } from './engines.js'
import { highestRefresh, machine, power, slug, stayAwake } from '../machine.mjs'
import { SCENARIOS } from './scenarios.js'
import { serve } from './serve.mjs'

const options = Object.fromEntries(
  process.argv.slice(2).map((arg) => {
    const [name, value = ''] = arg.replace(/^--/, '').split('=')
    return [name, value]
  }),
)
const REPS = Number(options.reps ?? 5)
const MS = Number(options.ms ?? 2000)
const WARM = 700
const SOFTWARE = 'software' in options
// A usual mobile line: 10 Mbit/s and 40 ms there and back
const LINE = {
  offline: false,
  latency: 40,
  downloadThroughput: 1_250_000,
  uploadThroughput: 625_000,
}
const MEMORY_BARS = 50_000
const QUIET_MS = 90_000
const FLAGS = [
  '--window-size=1280,900',
  '--window-position=40,40',
  '--disable-backgrounding-occluded-windows',
  '--disable-renderer-backgrounding',
  '--disable-background-timer-throttling',
]

const pick = (all, chosen) => (chosen ? chosen.split(',') : all)
const engines = pick(Object.keys(ENGINES), options.engines)
const names = pick(Object.keys(SCENARIOS), options.only)
const root = path.join(import.meta.dirname, '../..')
const sleep = (ms) => new Promise((done) => setTimeout(done, ms))

let seed = Number(options.seed ?? Date.now() % 1_000_000)
const first = seed
const random = () => (seed = (seed * 48271) % 2147483647) / 2147483647
const shuffled = (list) => {
  const out = [...list]
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(random() * (i + 1))
    ;[out[i], out[j]] = [out[j], out[i]]
  }
  return out
}

const results = {}
const add = (engine, group, name, figures) => {
  const at = (((results[engine] ??= {})[group] ??= {})[name] ??= {})
  for (const [key, value] of Object.entries(figures)) (at[key] ??= []).push(value)
}

// What a process holds: macOS counts what the graphics card uses for it too
const held = (pid) => {
  if (process.platform === 'darwin') {
    const text = execFileSync('/usr/bin/footprint', ['-f', 'bytes', String(pid)], {
      encoding: 'utf8',
    })
    return Number(/Footprint: (\d+)/i.exec(text)?.[1])
  }
  return Number(execFileSync('ps', ['-o', 'rss=', '-p', String(pid)], { encoding: 'utf8' })) * 1024
}

const oneRound = async (engine, address, note) => {
  const browser = await chromium.launch({ headless: SOFTWARE, args: FLAGS })
  const system = await browser.newBrowserCDPSession()
  const processes = async () => (await system.send('SystemInfo.getProcessInfo')).processInfo
  // Seconds of processor time by kind of process since `before`
  const spent = async (before) => {
    const total = { renderer: 0, GPU: 0 }
    for (const { id, type, cpuTime } of await processes()) {
      const old = before.find((one) => one.id === id)
      if (type in total) total[type] += cpuTime - (old?.cpuTime ?? 0)
    }
    return total
  }
  const fresh = async () => {
    const context = await browser.newContext({ viewport: null })
    const page = await context.newPage()
    const wrong = []
    page.on('pageerror', (error) => wrong.push(error.message))
    page.done = async () => {
      if (wrong.length > 0) throw new Error(`${engine}: ${wrong.join('\n')}`)
      await context.close()
    }
    return page
  }

  // The first page of a browser pays for the browser's own start
  const start = await fresh()
  await start.goto(`${address}/run.html`)
  const about = await start.evaluate(() => {
    const gl = document.createElement('canvas').getContext('webgl2')
    const info = gl?.getExtension('WEBGL_debug_renderer_info')
    return {
      agent: navigator.userAgent,
      graphics: gl && info ? gl.getParameter(info.UNMASKED_RENDERER_WEBGL) : 'none',
      scale: devicePixelRatio,
    }
  })
  const software = /swiftshader|llvmpipe|none/i.test(about.graphics)
  if (software !== SOFTWARE) throw new Error(`not the graphics asked for: ${about.graphics}`)
  await start.done()

  for (const line of shuffled(['local', 'local', 'local', 'mobile', 'mobile', 'mobile'])) {
    const page = await fresh()
    if (line === 'mobile') {
      const network = await page.context().newCDPSession(page)
      await network.send('Network.enable')
      await network.send('Network.emulateNetworkConditions', LINE)
    }
    await page.goto(`${address}/first-${engine}.html`)
    add(engine, 'first', line, { ms: await page.evaluate(() => window.first) })
    await page.done()
  }

  const loading = await fresh()
  await loading.goto(`${address}/run.html`)
  await loading.waitForFunction(() => window.bench)
  for (const [count, times] of Object.entries(
    await loading.evaluate((engine) => window.bench.loads(engine), engine),
  )) {
    add(engine, 'loads', count, times)
  }
  await loading.done()

  const holding = await fresh()
  await holding.goto(`${address}/run.html`)
  await holding.waitForFunction(() => window.bench)
  const tools = await holding.context().newCDPSession(holding)
  // Twice, as what the first round frees can free more
  const settle = async () => {
    await tools.send('HeapProfiler.collectGarbage')
    await tools.send('HeapProfiler.collectGarbage')
    await sleep(700)
  }
  await settle()
  const own = (await processes()).filter(({ type }) => type === 'renderer' || type === 'GPU')
  const before = own.map(({ id }) => [id, held(id)])
  await holding.evaluate(
    ([engine, count]) => window.bench.hold(engine, count),
    [engine, MEMORY_BARS],
  )
  await settle()
  const more = before.reduce((all, [id, bytes]) => all + held(id) - bytes, 0)
  add(engine, 'memory', String(MEMORY_BARS), { mb: more / 1e6 })
  await holding.done()

  for (const name of shuffled(names)) {
    if (SCENARIOS[name].plugins && ENGINES[engine].plugins === false) continue
    const page = await fresh()
    await page.goto(`${address}/run.html`)
    await page.waitForFunction(() => window.bench)
    const period = await page.evaluate(
      ([engine, name, warm]) => window.bench.prepare(engine, name, warm),
      [engine, name, WARM],
    )
    const from = await processes()
    const figures = await page.evaluate((ms) => window.bench.go(ms), MS)
    const { renderer, GPU } = await spent(from)
    figures.page_cpu = (renderer * 1000) / figures.frames
    figures.gpu_process = (GPU * 1000) / figures.frames
    refreshes.push(1000 / period)
    add(engine, 'scenarios', name, figures)
    await page.done()
    note(`${engine} ${name}`)
  }
  const version = browser.version()
  await browser.close()
  return { ...about, version }
}

const middle = (values) => {
  const sorted = [...values].sort((a, b) => a - b)
  const half = sorted.length >> 1
  const mid = sorted.length % 2 === 1 ? sorted[half] : (sorted[half - 1] + sorted[half]) / 2
  return [mid, sorted[0], sorted.at(-1)].map((value) => Number(value.toPrecision(4)))
}
const summed = (tree) =>
  Array.isArray(tree)
    ? middle(tree)
    : Object.fromEntries(Object.entries(tree).map(([key, value]) => [key, summed(value)]))

const lock = JSON.parse(fs.readFileSync(path.join(import.meta.dirname, 'package.json'), 'utf8'))
const own = JSON.parse(fs.readFileSync(path.join(root, 'packages/web/package.json'), 'utf8'))
const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8' }).trim()
const out =
  options.out ?? path.join(root, `bench/results/${slug()}-${SOFTWARE ? 'software' : 'web'}.json`)
const rest = stayAwake()
const before = power()
const { server, port } = await serve()
// After every round, so a run that stops keeps what it has
const save = (rounds) => {
  fs.mkdirSync(path.dirname(out), { recursive: true })
  fs.writeFileSync(
    out,
    JSON.stringify(
      {
        day: new Date().toISOString().slice(0, 10),
        commit: git('rev-parse', '--short', 'HEAD'),
        machine: machine(),
        power: { start: before, end: power() },
        // Measured before each run while nothing moved: the median, the lowest and the highest
        display: { highest_hz: SOFTWARE ? null : highestRefresh(), measured_hz: middle(refreshes) },
        browser: {
          name: 'Chromium',
          version: about.version,
          graphics: about.graphics,
          scale: about.scale,
        },
        versions: { 'nalgo-charts': own.version, ...lock.dependencies },
        settings: { rounds, ms: MS, seed: first },
        sizes: JSON.parse(fs.readFileSync(path.join(root, 'dist/bench/sizes.json'), 'utf8')),
        // Each figure as its median, lowest and highest over the rounds
        results: summed(results),
      },
      null,
      2,
    ) + '\n',
  )
}

// A locked screen shows no frames, and the page would wait for one forever
let moved = Date.now()
const watch = setInterval(() => {
  if (Date.now() - moved < QUIET_MS) return
  console.error('no frames for a while: is the screen on and unlocked?')
  process.exit(1)
}, 5000)
const began = Date.now()
let about = null
const refreshes = []
try {
  for (let rep = 0; rep < REPS; rep++) {
    for (const engine of shuffled(engines)) {
      about = await oneRound(engine, `http://127.0.0.1:${port}`, (text) => {
        moved = Date.now()
        if ('verbose' in options) console.log(text)
      })
      const minutes = ((Date.now() - began) / 60_000).toFixed(1)
      console.log(`round ${rep + 1} of ${REPS}, ${engine}, ${minutes} min`)
    }
    save(rep + 1)
  }
} finally {
  clearInterval(watch)
  server.close()
  rest()
}
console.log(`saved ${path.relative(process.cwd(), out)}`)
