import { createElement, StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { NalgoChart } from '../../dist/react.js'

const root = createRoot(document.querySelector('#chart'))
window.app = {
  // Strict mode mounts every component twice, which a chart must survive
  show: (props) => root.render(createElement(StrictMode, null, createElement(NalgoChart, props))),
  hide: () => root.render(null),
}
