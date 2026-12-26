import { defineChart } from '../../dist/element.js'

// Set before the element is defined, as a framework may do
let chart = null
window.app = {
  show: (props) => {
    if (!chart) {
      chart = document.createElement('nalgo-chart')
      chart.addEventListener('ready', (event) => (window.ready = event.detail))
      document.querySelector('#chart').append(chart)
    }
    chart.options = props
    defineChart()
  },
  hide: () => {
    chart.remove()
    chart = null
  },
}
