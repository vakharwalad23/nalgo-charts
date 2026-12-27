import { createChart } from 'nalgo-charts'
import { coreWasm } from 'nalgo-charts/core'

import { madeUp, symbols } from '../packages/web_ui/example/made_up.js'
import { plugins } from './plugins.js'

const symbol = symbols[0]
const box = document.querySelector('#chart')
const said = document.querySelector('output')
const say = (text) => (said.textContent = text)
const preferred = matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark'
const chosen = (name) => new FormData(document.querySelector(`#${name}`)).get(name)

let chart = null
let stopTrades = null
let bars = []
// What each plugin that is on needs stopped before it goes
const running = new Map()

const at = (back) => bars[bars.length - 1 - back]

const turn = async (plugin, on) => {
  running.get(plugin.id)?.()
  running.delete(plugin.id)
  const host = { chart, at, say }
  if (!on) {
    plugin.off(host)
    return
  }
  const stop = await plugin.on(host)
  // The chart may have been built anew while an indicator loaded
  if (host.chart !== chart) stop?.()
  else if (typeof stop === 'function') running.set(plugin.id, stop)
}

const list = document.querySelector('#plugins')
for (const plugin of plugins) {
  const label = document.createElement('label')
  const input = Object.assign(document.createElement('input'), {
    type: 'checkbox',
    name: plugin.id,
    defaultChecked: plugin.start ?? false,
  })
  const about = Object.assign(document.createElement('small'), { textContent: plugin.about })
  label.append(input, plugin.name, about)
  input.addEventListener('change', () => turn(plugin, input.checked))
  list.append(label)
}

const show = async () => {
  stopTrades?.()
  for (const stop of running.values()) stop()
  running.clear()
  chart?.destroy()
  chart = null

  const core = chosen('build') === 'core'
  const loaded = await madeUp.bars(symbol, '5m')
  bars = loaded.bars
  const fresh = await createChart(box, {
    timeframe: '5m',
    bars,
    lastForming: loaded.lastForming,
    theme: chosen('theme'),
    countdown: true,
    label: `${symbol.label}, 5 minutes`,
    ...(core ? { wasm: coreWasm() } : {}),
  })
  chart = fresh
  let oldest = bars[0].time
  chart.on('needHistory', async () => {
    const older = await madeUp.bars(symbol, '5m', oldest)
    if (fresh !== chart) return
    fresh.prepend(older.bars)
    oldest = older.bars[0].time
  })
  chart.on('replayChanged', () => {
    if (fresh.replay.shown === 0) list.elements.replay.checked = false
  })
  stopTrades = madeUp.trades(symbol, ({ time, price, volume }) => chart.tick(time, price, volume))

  for (const plugin of plugins) {
    const input = list.elements[plugin.id]
    input.disabled = !chart.has(plugin.id)
    if (!input.disabled && input.checked) await turn(plugin, true)
  }
  say(core ? 'The core has no plugin and is about half the download.' : '')
  document.body.dataset.ready = chosen('build')
}

const theme = document.querySelector('#theme')
theme.elements.theme.value = preferred
const paint = () => {
  document.documentElement.dataset.theme = chosen('theme')
  chart?.apply({ theme: chosen('theme') })
}
theme.addEventListener('change', paint)
document.querySelector('#build').addEventListener('change', () => {
  delete document.body.dataset.ready
  show()
})
paint()
await show()
