// Bundles the page of the tests and the example as an app would
import fs from 'node:fs/promises'
import path from 'node:path'

import { build } from 'esbuild'

const root = path.resolve(import.meta.dirname, '..')
const out = path.join(root, 'build')
await build({
  entryPoints: {
    page: path.join(root, 'test/page.js'),
    example: path.join(root, 'example/app.js'),
  },
  outdir: out,
  bundle: true,
  minify: true,
  format: 'esm',
  target: 'es2022',
  alias: { 'nalgo-charts-ui': path.join(root, 'dist/index.js') },
  logLevel: 'warning',
})
for (const name of ['nalgo_chart.wasm', 'nalgo_chart_core.wasm', 'nalgo_indicators.wasm']) {
  await fs.copyFile(path.join(root, '../web/wasm', name), path.join(out, name))
}
