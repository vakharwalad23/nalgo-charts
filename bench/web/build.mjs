// Puts the pages of the suite in dist/bench, every file also packed as a server would send it
import fs from 'node:fs'
import path from 'node:path'
import zlib from 'node:zlib'

import { build } from 'esbuild'

const here = import.meta.dirname
const root = path.join(here, '../..')
const out = path.join(root, 'dist/bench')

const FIRST = {
  nalgo: ['nalgo.js', 'full'],
  nalgo_core: ['nalgo.js', 'core'],
  lightweight: ['lightweight_candles.js', 'candles'],
  klinecharts: ['klinecharts.js', 'klinecharts'],
}

// What a page takes from each library and nothing else: bundled and minified in the same way
const PARTS = {
  nalgo_js: "export { createChart } from '../../packages/web/dist/index.js'",
  lightweight_candles: "export { createChart, CandlestickSeries } from 'lightweight-charts'",
  lightweight_series:
    "export { createChart, CandlestickSeries, HistogramSeries, LineSeries } from 'lightweight-charts'",
  klinecharts: "export { init, dispose } from 'klinecharts'",
}
const MODULES = {
  nalgo_core_module: 'wasm/nalgo_chart_core.wasm',
  nalgo_full_module: 'wasm/nalgo_chart.wasm',
  nalgo_language_module: 'wasm/nalgo_indicators.wasm',
}

fs.rmSync(out, { recursive: true, force: true })
const settings = {
  bundle: true,
  format: 'esm',
  minify: true,
  target: 'es2022',
  absWorkingDir: here,
  legalComments: 'eof',
  logLevel: 'warning',
}
await build({
  ...settings,
  entryPoints: ['pages/run.js', 'pages/index.js'],
  outdir: out,
  splitting: true,
  chunkNames: 'chunks/[name]-[hash]',
})
for (const name of ['run.html', 'run.css', 'index.html', 'index.css']) {
  fs.copyFileSync(path.join(here, 'pages', name), path.join(out, name))
}
fs.cpSync(path.join(root, 'packages/web/wasm'), path.join(out, 'wasm'), {
  recursive: true,
  filter: (file) => !path.extname(file) || file.endsWith('.wasm'),
})
const page = fs.readFileSync(path.join(here, 'pages/run.html'), 'utf8')

for (const [name, [file, chosen]] of Object.entries(FIRST)) {
  const engine = {
    name: 'engine',
    setup(at) {
      at.onResolve({ filter: /^engine$/ }, () => ({ path: 'engine', namespace: 'engine' }))
      at.onLoad({ filter: /.*/, namespace: 'engine' }, () => ({
        contents: `export { ${chosen} as default } from './adapters/${file}'`,
        resolveDir: here,
      }))
    },
  }
  const entryPoints = [{ in: 'pages/first.js', out: `first-${name}` }]
  await build({ ...settings, entryPoints, outdir: out, plugins: [engine] })
  fs.writeFileSync(path.join(out, `first-${name}.html`), page.replace('run.js', `first-${name}.js`))
}

const brotli = (data) =>
  zlib.brotliCompressSync(data, { params: { [zlib.constants.BROTLI_PARAM_QUALITY]: 11 } })
// The same two compressions for every library, each at its highest level
const size = (data) => ({
  raw: data.length,
  gzip_9: zlib.gzipSync(data, { level: 9 }).length,
  brotli_11: brotli(data).length,
})
const sizes = {}
for (const [name, contents] of Object.entries(PARTS)) {
  const { outputFiles } = await build({
    ...settings,
    legalComments: 'none',
    stdin: { contents, resolveDir: here },
    write: false,
  })
  sizes[name] = size(outputFiles[0].contents)
}
for (const [name, file] of Object.entries(MODULES)) {
  sizes[name] = size(fs.readFileSync(path.join(out, file)))
}
fs.writeFileSync(path.join(out, 'sizes.json'), JSON.stringify(sizes, null, 2) + '\n')
for (const file of fs.readdirSync(out, { recursive: true })) {
  const full = path.join(out, file)
  if (/\.(js|css|html|wasm)$/.test(file))
    fs.writeFileSync(`${full}.br`, brotli(fs.readFileSync(full)))
}
console.table(sizes)
