import { createComponent, provideZonelessChangeDetection } from '@angular/core'
import { createApplication } from '@angular/platform-browser'
import { NalgoChart } from '../../dist/angular.js'

const application = createApplication({ providers: [provideZonelessChangeDetection()] })
let shown = null
window.app = {
  show: async (props) => {
    const { injector } = await application
    if (!shown) {
      const hostElement = document.createElement('nalgo-chart')
      document.querySelector('#chart').append(hostElement)
      shown = createComponent(NalgoChart, { environmentInjector: injector, hostElement })
      ;(await application).attachView(shown.hostView)
    }
    shown.setInput('options', props)
  },
  hide: () => {
    shown.destroy()
    shown = null
  },
}
