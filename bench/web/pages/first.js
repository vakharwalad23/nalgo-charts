// A page with nothing but one chart of 2,000 bars, candles only. The build puts one library in the place of `engine`
import engine from 'engine'

import { shown } from '../measure.js'
import { barsOf, SPACING } from '../scenarios.js'
import { guard } from './guard.js'

window.first = (async () => {
  const box = document.querySelector('#box')
  guard(box)
  const cell = document.createElement('div')
  box.append(cell)
  await engine.create(cell, engine.prepare(barsOf(2_000)), { spacing: SPACING, volume: false })
  await shown()
  return performance.now()
})()
