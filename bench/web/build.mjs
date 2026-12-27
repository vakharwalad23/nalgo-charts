// Puts the pages of the suite in dist/bench, every file also packed as a server would send it
import fs from 'node:fs'
import path from 'node:path'
import zlib from 'node:zlib'

import { build } from 'esbuild'

const here = import.meta.dirname
const root = path.join(here, '../..')
const out = path.join(root, 'dist/bench')

const FIRST = {
  nalgo: ['adapters/nalgo.js', 'full', ['wasm/nalgo_chart.wasm'], ['wasm/nalgo_indicators.wasm']],
  nalgo_core: ['adapters/nalgo.js', 'core', ['wasm/nalgo_chart_core.wasm'], []],
  lightweight: ['adapters/lightweight.js', 'lightweight', [], []],
  klinecharts: ['adapters/klinecharts.js', 'klinecharts', [], []],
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
        contents: `export { ${chosen} as default } from './${file}'`,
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
const sizes = {}
const add = (name, files) => {
  const total = { raw: 0, gzip: 0, brotli: 0 }
  for (const file of files) {
    const data = fs.readFileSync(path.join(out, file))
    total.raw += data.length
    total.gzip += zlib.gzipSync(data, { level: 9 }).length
    total.brotli += brotli(data).length
  }
  sizes[name] = total
}
for (const [name, [, , modules, more]] of Object.entries(FIRST)) {
  add(name, [`first-${name}.js`, ...modules])
  if (more.length > 0) add(`${name}_studies`, [`first-${name}.js`, ...modules, ...more])
}
fs.writeFileSync(path.join(out, 'sizes.json'), JSON.stringify(sizes, null, 2) + '\n')
for (const file of fs.readdirSync(out, { recursive: true })) {
  const full = path.join(out, file)
  if (/\.(js|css|html|wasm)$/.test(file))
    fs.writeFileSync(`${full}.br`, brotli(fs.readFileSync(full)))
}
console.log(sizes)
