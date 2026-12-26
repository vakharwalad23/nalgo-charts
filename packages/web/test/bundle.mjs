// Bundles one small app per framework, with each framework's own compiler
import fs from 'node:fs/promises'
import path from 'node:path'

import linker from '@angular/compiler-cli/linker/babel'
import { transformAsync } from '@babel/core'
import { build } from 'esbuild'
import { compile } from 'svelte/compiler'

const svelte = {
  name: 'svelte',
  setup: ({ onLoad }) =>
    onLoad({ filter: /\.svelte$/ }, async ({ path: filename }) => {
      const { js } = compile(await fs.readFile(filename, 'utf8'), { filename })
      return { contents: js.code }
    }),
}

// Angular packages are compiled halfway; an app's build does the rest
const angular = {
  name: 'angular',
  setup: ({ onLoad }) =>
    onLoad({ filter: /(@angular|dist).*\.m?js$/ }, async ({ path: filename }) => {
      const code = await fs.readFile(filename, 'utf8')
      if (!code.includes('ngDeclare')) return null
      const linked = await transformAsync(code, { filename, plugins: [linker], compact: false })
      return { contents: linked.code }
    }),
}

const here = import.meta.dirname
await build({
  entryPoints: ['react', 'vue', 'svelte', 'element', 'angular'].map((name) =>
    path.join(here, 'apps', `${name}.js`),
  ),
  outdir: path.join(here, '../build/apps'),
  bundle: true,
  format: 'esm',
  target: 'es2022',
  conditions: ['browser'],
  define: {
    'process.env.NODE_ENV': '"development"',
    __VUE_OPTIONS_API__: 'false',
    __VUE_PROD_DEVTOOLS__: 'false',
    __VUE_PROD_HYDRATION_MISMATCH_DETAILS__: 'false',
  },
  plugins: [svelte, angular],
  logLevel: 'warning',
})
