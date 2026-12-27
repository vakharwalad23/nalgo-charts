// Films the demo for the README: a moving crosshair, a drag and live trades. Needs `img2webp` of the
// WebP tools and a built demo: `node demo/film.mjs`
import { execFileSync, spawn } from 'node:child_process'
import fs from 'node:fs'
import { createRequire } from 'node:module'
import os from 'node:os'
import path from 'node:path'

const root = path.join(import.meta.dirname, '..')
const { chromium } = createRequire(path.join(root, 'packages/web/package.json'))('@playwright/test')
const PORT = 4181
const [WIDTH, HEIGHT] = [960, 540]
const FRAMES = 64

const server = spawn(process.execPath, [path.join(root, 'packages/web/test/server.mjs')], {
  env: { ...process.env, ROOT: path.join(root, 'dist'), PORT: String(PORT) },
})
const frames = fs.mkdtempSync(path.join(os.tmpdir(), 'nalgo-charts-film-'))
const browser = await chromium.launch({ channel: 'chromium' })
try {
  // The page puts its switches beside the chart; a wide one leaves the chart this size
  const page = await browser.newPage({ viewport: { width: WIDTH + 320, height: HEIGHT + 96 } })
  const address = `http://127.0.0.1:${PORT}/demo/index.html`
  for (let left = 50; ; left--) {
    try {
      await page.goto(address)
      break
    } catch (error) {
      if (left === 0) throw error
      await page.waitForTimeout(100)
    }
  }
  await page.getByLabel('Dark').check()
  await page.waitForSelector('body[data-ready=full]')
  const box = await page.locator('#chart').boundingBox()
  const move = (x, y) => page.mouse.move(box.x + box.width * x, box.y + box.height * y)
  const clip = { ...box, width: Math.min(box.width, WIDTH), height: Math.min(box.height, HEIGHT) }

  const files = []
  for (let i = 0; i < FRAMES; i++) {
    const at = i / FRAMES
    const wave = Math.sin(at * 2 * Math.PI)
    // There and back, so the end of the film meets its start
    if (i === 16) await page.mouse.down()
    if (i === 48) await page.mouse.up()
    await move(0.45 + 0.2 * wave, 0.35 + 0.1 * Math.sin(at * 4 * Math.PI))
    const file = path.join(frames, `${String(i).padStart(3, '0')}.png`)
    await page.screenshot({ path: file, clip })
    files.push(file)
  }
  const out = path.join(root, 'docs/chart.webp')
  execFileSync('img2webp', [
    '-loop',
    '0',
    '-lossy',
    '-q',
    '60',
    '-m',
    '6',
    '-d',
    '70',
    ...files,
    '-o',
    out,
  ])
  console.log(`${out}: ${fs.statSync(out).size} bytes`)
} finally {
  await browser.close()
  server.kill()
  fs.rmSync(frames, { recursive: true })
}
