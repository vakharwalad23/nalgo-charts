// What the tests use inside the page: the package and bars that are the same on every run
import * as nalgo from '../dist/index.js'
import { MINUTE, START, walk } from './walk.js'

// Resolves once the browser has shown `count` more frames
const frames = (count = 2) =>
  new Promise((done) => {
    const next = () => (count-- > 0 ? requestAnimationFrame(next) : done())
    next()
  })

const pixels = async (chart) => {
  const image = await createImageBitmap(await chart.image())
  const pen = new OffscreenCanvas(image.width, image.height).getContext('2d')
  pen.drawImage(image, 0, 0)
  return pen.getImageData(0, 0, image.width, image.height)
}

// Pixels within a few steps of a color
const near = ({ data }, color) => {
  const word = parseInt(color.slice(1), 16)
  const want = [word >> 16, (word >> 8) & 255, word & 255]
  let count = 0
  for (let i = 0; i < data.length; i += 4) {
    if (want.every((value, channel) => Math.abs(data[i + channel] - value) <= 4)) count++
  }
  return count
}

const hash = ({ data }) => {
  let h = 0x811c9dc5
  for (const word of new Uint32Array(data.buffer)) h = Math.imul(h ^ word, 0x01000193)
  return h >>> 0
}

// Every WebGL2 context the page made
const contexts = []
const getContext = HTMLCanvasElement.prototype.getContext
HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
  const context = getContext.call(this, kind, ...rest)
  if (kind === 'webgl2' && context) contexts.push(context)
  return context
}

const box = document.querySelector('#chart')
window.lab = { ...nalgo, MINUTE, START, box, contexts, frames, hash, near, pixels, walk }
