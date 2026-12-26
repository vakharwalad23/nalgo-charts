import { createApp, h, shallowRef } from 'vue'
import { NalgoChart } from '../../dist/vue.js'

const options = shallowRef(null)
createApp({ render: () => options.value && h(NalgoChart, { options: options.value }) }).mount(
  '#chart',
)
window.app = {
  show: (props) => (options.value = props),
  hide: () => (options.value = null),
}
