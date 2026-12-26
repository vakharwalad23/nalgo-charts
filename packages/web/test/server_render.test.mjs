// Every entry loads where there is no page, and the wrappers write their element there
import assert from 'node:assert/strict'
import test from 'node:test'

// Angular asks for it wherever an app is not built with its own compiler, as here
import '@angular/compiler'
import { createElement } from 'react'
import { renderToString } from 'react-dom/server'
import { createSSRApp, h } from 'vue'
import { renderToString as renderVue } from 'vue/server-renderer'

test('no entry touches the page on import', async () => {
  assert.equal(globalThis.document, undefined)
  const { exports } = (await import('nalgo-charts/package.json', { with: { type: 'json' } }))
    .default
  for (const entry of Object.keys(exports)) {
    if (entry.includes('*') || entry.endsWith('.json')) continue
    await import(entry.replace('.', 'nalgo-charts'))
  }
})

test('React and Vue render a chart on a server', async () => {
  const react = await import('nalgo-charts/react')
  const html = renderToString(createElement(react.NalgoChart, { className: 'price' }))
  assert.equal(html, '<div class="price" style="width:100%;height:100%"></div>')
  const vue = await import('nalgo-charts/vue')
  const page = await renderVue(createSSRApp({ render: () => h(vue.NalgoChart) }))
  assert.equal(page, '<div style="width:100%;height:100%;"></div>')
})
