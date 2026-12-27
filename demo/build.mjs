// Puts the demo in dist/demo as files any web server can send
import fs from 'node:fs'
import { createRequire } from 'node:module'
import path from 'node:path'

const here = import.meta.dirname
const root = path.join(here, '..')
const ui = path.join(root, 'packages/web_ui')
const out = path.join(root, 'dist/demo')
const { build } = createRequire(path.join(ui, 'package.json'))('esbuild')

fs.rmSync(out, { recursive: true, force: true })
await build({
  entryPoints: {
    main: path.join(here, 'main.js'),
    controls: path.join(ui, 'example/app.js'),
  },
  // The code and the modules share a folder of this name, where the package looks for them
  outdir: path.join(out, 'wasm'),
  bundle: true,
  splitting: true,
  chunkNames: '[name]-[hash]',
  minify: true,
  format: 'esm',
  target: 'es2022',
  alias: { 'nalgo-charts-ui': path.join(ui, 'dist/index.js') },
  nodePaths: [path.join(ui, 'node_modules')],
  legalComments: 'eof',
  logLevel: 'warning',
})
for (const name of ['index.html', 'controls.html', 'style.css']) {
  fs.copyFileSync(path.join(here, name), path.join(out, name))
}
fs.copyFileSync(path.join(ui, 'example/style.css'), path.join(out, 'controls.css'))
for (const name of ['LICENSE', 'THIRD_PARTY.md']) {
  fs.copyFileSync(path.join(root, 'packages/web', name), path.join(out, name))
}
fs.cpSync(path.join(root, 'packages/web/wasm'), path.join(out, 'wasm'), {
  recursive: true,
  filter: (file) => !path.extname(file) || file.endsWith('.wasm'),
})
