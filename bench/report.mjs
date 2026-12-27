// Writes the tables of docs/benchmarks.md and the README from the saved results: `node bench/report.mjs [--check]`
import fs from 'node:fs'
import path from 'node:path'

import { ENGINES } from './web/engines.js'
import { SCENARIOS } from './web/scenarios.js'

const root = path.join(import.meta.dirname, '..')
const MACHINE = 'apple-m3-pro'
const read = (kind) =>
  JSON.parse(fs.readFileSync(path.join(root, `bench/results/${MACHINE}-${kind}.json`), 'utf8'))

const table = (head, rows) =>
  [head, head.map((_, i) => (i === 0 ? '---' : '--:')), ...rows]
    .map((cells) => `| ${cells.join(' | ')} |`)
    .join('\n')
const kb = (bytes) => (bytes / 1000).toFixed(1)
const digits = (value) => value.toFixed(value < 10 ? 2 : value < 100 ? 1 : 0)
const percent = (share) => `${Math.round(share * 100)}%`
const middle = (figure) => (figure ? digits(figure[0]) : '-')

const bothOf = ({ page_cpu: [page], gpu_process: [graphics] }) => {
  const [a, b] = [page, graphics].map((ms) => Number(digits(ms)))
  return `${digits(a)} + ${digits(b)} = **${digits(a + b)}**`
}

const engines = Object.keys(ENGINES)
const titles = engines.map((id) => ENGINES[id].title)

// A library that draws in fewer frames than another has less to do, so its figures say so
const FEWER = 0.9
const shareOf = ({ pictures, frames }) => pictures[0] / frames[0]

const web = (data) => {
  const { results } = data
  const row = (title, get) => [title, ...engines.map((id) => get(results[id]) ?? '-')]
  const scenarios = (get, plain = false) =>
    Object.entries(SCENARIOS)
      .filter(([name]) => name !== 'burst' && engines.some((id) => results[id].scenarios[name]))
      .map(([name, { title }]) => {
        const most = Math.max(
          ...engines
            .map((id) => results[id].scenarios[name])
            .map((one) => (one ? shareOf(one) : 0)),
        )
        return row(title, ({ scenarios }) => {
          const one = scenarios[name]
          if (!one) return undefined
          const share = shareOf(one)
          const less = plain || share >= FEWER * most ? '' : ` (draws ${percent(share)} of frames)`
          return get(one) + less
        })
      })
  return { row, scenarios }
}

const sizeTables = (sizes) => {
  const row = (title, ...names) => [
    title,
    ...['raw', 'gzip_9', 'brotli_11'].map((key) =>
      kb(names.reduce((all, name) => all + sizes[name][key], 0)),
    ),
  ]
  const head = (title) => [title, 'uncompressed', 'gzip 9', 'Brotli 11']
  return [
    table(head('Candles only'), [
      row('nalgo-charts core: JavaScript', 'nalgo_js'),
      row('nalgo-charts core: chart module', 'nalgo_core_module'),
      row('**nalgo-charts core, both**', 'nalgo_js', 'nalgo_core_module'),
      row('**Lightweight Charts**, candle series', 'lightweight_candles'),
      row('**KLineChart**, which comes in one piece', 'klinecharts'),
    ]),
    table(head('With indicators and drawings'), [
      row('nalgo-charts full build: JavaScript', 'nalgo_js'),
      row('nalgo-charts full build: chart module', 'nalgo_full_module'),
      row('**nalgo-charts full build, both**', 'nalgo_js', 'nalgo_full_module'),
      row('nalgo-charts language module, loaded with the first indicator', 'nalgo_language_module'),
      row(
        '**nalgo-charts full build with the language module**',
        'nalgo_js',
        'nalgo_full_module',
        'nalgo_language_module',
      ),
      row('**KLineChart**, both built in', 'klinecharts'),
      row(
        '**Lightweight Charts**, line and histogram series; it has neither built in',
        'lightweight_series',
      ),
    ]),
  ]
}

const powerOf = ({ start, end }) => {
  const one = ({ source, battery_percent, low_power_mode }) =>
    `${source}, battery at ${battery_percent} percent, low power mode ${low_power_mode ? 'on' : 'off'}`
  if (!start || !end) return ''
  return one(start) === one(end) ? one(start) : `${one(start)} at the start, ${one(end)} at the end`
}

const about = ({ day, commit, machine, browser, versions, settings, display, power }) =>
  [
    `Taken on ${day} at commit \`${commit}\` on an ${machine.chip} with ${machine.system}, `,
    `${browser.name} ${browser.version}, Lightweight Charts ${versions['lightweight-charts']} and `,
    `KLineChart ${versions.klinecharts}: ${settings.rounds} rounds, ${settings.ms / 1000} seconds a run. `,
    `The screen showed ${display.measured_hz.map((hz) => hz.toFixed(0)).join(' / ')} frames a second (median, lowest, highest).`,
    ` Power: ${powerOf(power)}.`,
  ].join('')

// A size is the same on every screen, so it comes from whichever browser run was the last one
const newest = () => read('software')

const PAGES = {
  'README.md': ['summary'],
  'docs/benchmarks.md': ['web', 'software', 'engine'],
}

const parts = {
  // The few rows a reader of the README looks for, losses among them
  summary() {
    const data = read('web')
    const { row, scenarios } = web(data)
    const pick = (rows, ...names) =>
      names.map((name) => rows.find(([title]) => title === SCENARIOS[name].title))
    const times = scenarios(({ work_mean }) => middle(work_mean))
    const [[, ...drag]] = pick(scenarios(bothOf), 'drag')
    const size = (...names) =>
      kb(names.reduce((all, one) => all + newest().sizes[one].brotli_11, 0))
    return [
      about(data),
      table(
        ['', ...titles],
        [
          ...pick(times, 'ticks', 'drag', 'crosshair', 'studies', 'long_ticks').map(
            ([title, ...cells]) => [`${title}, ms a frame`, ...cells],
          ),
          ['Drag, processor time of the page + the graphics process, ms a frame', ...drag],
          row('Load 200,000 bars, ms', ({ loads }) => middle(loads[200_000].busy)),
          row('First chart on a line of 10 Mbit/s, ms', ({ first }) => middle(first.mobile.ms)),
          [
            'Download, KB with Brotli',
            size('nalgo_js', 'nalgo_full_module', 'nalgo_language_module'),
            size('nalgo_js', 'nalgo_core_module'),
            size('lightweight_candles'),
            size('klinecharts'),
          ],
        ],
      ),
      'The first five rows are the mean time the page is taken in a frame. Lightweight Charts and the core ' +
        'have no indicators or drawing tools built in; KLineChart and the full build do.',
    ].join('\n\n')
  },

  web() {
    const data = read('web')
    const { row, scenarios } = web(data)
    const range = (figure) => `${digits(figure[0])} (${digits(figure[1])} to ${digits(figure[2])})`
    return [
      about(data),
      '### Time the page is taken in each frame, mean in milliseconds',
      'The median of the rounds, with the lowest and highest in brackets.',
      table(
        ['', ...titles],
        scenarios(({ work_mean }) => range(work_mean)),
      ),
      '### What was sent and what was drawn',
      'Input events + trades sent in one run: frames with drawing of all frames.',
      table(
        ['', ...titles],
        scenarios(({ inputs, trades, pictures, frames }) => {
          const [a, b, c, d] = [inputs, trades, pictures, frames].map(([value]) =>
            Math.round(value),
          )
          return `${a} + ${b}: ${c} of ${d}`
        }, true),
      ),
      '### The slowest frame of a hundred, milliseconds',
      table(
        ['', ...titles],
        scenarios(({ work_p99 }) => middle(work_p99)),
      ),
      '### Frames lost, percent',
      table(
        ['', ...titles],
        scenarios(({ dropped }) => (dropped[0] * 100).toFixed(1)),
      ),
      '### Processor time of the page and of the graphics process, milliseconds a frame',
      'Page + graphics process = both. The page is every thread of its process, its share of the ' +
        'browser included. The graphics process is where the browser draws canvases; the page does not ' +
        'wait for it. This is work of the processor, not of the graphics card.',
      table(['', ...titles], scenarios(bothOf)),
      '### Everything else',
      table(
        ['', ...titles],
        [
          row('Trades taken a second, thousands', ({ scenarios }) =>
            Math.round(scenarios.burst.trades_per_s[0] / 1000).toLocaleString('en'),
          ),
          ...[2_000, 50_000, 200_000].map((count) =>
            row(`Load ${count.toLocaleString('en')} bars, ms`, ({ loads }) =>
              middle(loads[count].busy),
            ),
          ),
          row('Memory with 50,000 bars, MB', ({ memory }) => middle(memory[50_000].mb)),
          row('First chart, candles only, server on the same machine, ms', ({ first }) =>
            middle(first.local.ms),
          ),
          row('First chart, candles only, 10 Mbit/s and 40 ms, ms', ({ first }) =>
            middle(first.mobile.ms),
          ),
        ],
      ),
      '### Download size, KB',
      'Each row is the library alone, bundled and minified the same way. Every size is given with the ' +
        'same two compressions, gzip at level 9 and Brotli at level 11. 1 KB is 1,000 bytes. ' +
        `Sizes are those of commit \`${newest().commit}\`.`,
      ...sizeTables(newest().sizes),
    ].join('\n\n')
  },

  software() {
    const data = read('software')
    const { scenarios } = web(data)
    return [
      about(data),
      table(
        ['time the page is taken, mean milliseconds a frame', ...titles],
        scenarios(({ work_mean }) => middle(work_mean)),
      ),
      table(
        ['processor time, page + graphics process = both, milliseconds a frame', ...titles],
        scenarios(bothOf),
      ),
      table(
        ['frames lost, percent', ...titles],
        scenarios(({ dropped }) => (dropped[0] * 100).toFixed(1)),
      ),
    ].join('\n\n')
  },

  engine() {
    const { day, commit, machine, rust, power, times, allocations, sizes } = read('engine')
    const NAMES = {
      tick: 'trade in the newest bar',
      crosshair: 'crosshair move',
      hover_frame: 'frame after a crosshair move',
      tick_frame: 'frame after a trade, live layers only',
      pan_frame: 'frame of a pan',
      full_frame: 'whole frame, paint calls',
      scene_frame: 'frame after a trade, as triangles',
      full_scene: 'whole frame as triangles',
      load: 'load',
      indicators: 'run both indicators',
    }
    const BARS = [2_000, 50_000, 500_000]
    const heads = BARS.map((count) => `${count.toLocaleString('en')} bars`)
    const one = (set) =>
      Object.entries(NAMES)
        .filter(([name]) => times[`native ${set} 2000 ${name}`])
        .map(([name, title]) => [
          title,
          ...BARS.map((count) => {
            const { p50, p95, p99 } = times[`native ${set} ${count} ${name}`]
            return [p50, p95, p99].map(digits).join(' / ')
          }),
          allocations[`native ${set} 2000 ${name}`].count.toFixed(0),
        ])
    const WEB = [
      ['tick', 'frame after a trade'],
      ['hover', 'frame after a crosshair move'],
      ['full_ops', 'whole frame, paint calls'],
      ['full_scene', 'whole frame as triangles'],
    ]
    const cell = (name, key) =>
      ['p50', 'p95', 'p99'].map((q) => digits(times[`web ${name} ${key}`][q])).join(' / ')
    const size = (title, { raw, gzip, brotli }) => [
      title,
      ...[raw, gzip, brotli].map((bytes) => bytes.toLocaleString('en')),
    ]
    return [
      `Taken on ${day} at commit \`${commit}\` on an ${machine.chip} with ${machine.system}, Rust ${rust} ` +
        `and Node ${machine.node}. Times are microseconds: the median, the 95th and the 99th of a hundred. Power: ${powerOf(power)}.`,
      '### Native, plain chart',
      table(['1600 x 900', ...heads, 'allocations'], one('plain')),
      '### Native, with an EMA ribbon and RSI',
      table(['1600 x 900', ...heads, 'allocations'], one('studies')),
      '### WebAssembly in Node, 2,000 bars',
      table(
        ['1600 x 900', 'every plugin, both indicators', 'core alone, plain chart'],
        WEB.map(([key, title]) => [title, cell('full', key), cell('core', key)]),
      ),
      '### Module sizes, bytes',
      table(
        ['', 'raw', 'gzip -9', 'brotli 11'],
        [
          size('chart, core alone', sizes.core),
          size('chart, every plugin', sizes.full),
          size('indicator language, loaded on demand', sizes.indicators),
        ],
      ),
    ].join('\n\n')
  },
}

const stale = Object.entries(PAGES).filter(([name, places]) => {
  const page = path.join(root, name)
  const before = fs.readFileSync(page, 'utf8')
  const after = places.reduce((text, place) => {
    const [start, end] = [`<!-- ${place} -->`, `<!-- end of ${place} -->`]
    const [from, to] = [text.indexOf(start), text.indexOf(end)]
    if (from < 0 || to < from) throw new Error(`${name} has no place for ${place}`)
    return `${text.slice(0, from + start.length)}\n\n${parts[place]()}\n\n${text.slice(to)}`
  }, before)
  if (after === before) return false
  if (!process.argv.includes('--check')) fs.writeFileSync(page, after)
  return true
})
if (process.argv.includes('--check') && stale.length > 0) {
  const names = stale.map(([name]) => name).join(' and ')
  console.error(`${names} differ from the saved results: run \`node bench/report.mjs\``)
  process.exit(1)
}
