// Does a list of steps in a real browser: run.mjs chrome|firefox|safari [controls|demo]. The web example with
// its controls takes the list of test/devices/flutter.json, as the names are the same on every platform.
import { spawn } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'

import { openPlaywright } from './playwright.mjs'
import { openSafari } from './safari.mjs'

const root = path.resolve(import.meta.dirname, '../..')
const [kind, what = 'controls'] = process.argv.slice(2)
const { list, folder, page } = {
  controls: { list: '../devices/flutter.json', folder: 'packages/web_ui', page: 'example' },
  demo: { list: 'demo.json', folder: 'dist', page: 'demo' },
}[what]
const open = { chrome: openPlaywright, firefox: openPlaywright, safari: openSafari }[kind]
if (!open) throw new Error('name a browser: chrome, firefox or safari')
const steps = JSON.parse(fs.readFileSync(path.join(import.meta.dirname, list), 'utf8'))
const out = path.join(root, 'build/shots', kind, what)
fs.rmSync(out, { recursive: true, force: true })
fs.mkdirSync(out, { recursive: true })

const WIDE = { width: 1280, height: 800 }
const TALL = { width: 820, height: 1180 }
const PORT = 4191 + ['chrome', 'firefox', 'safari'].indexOf(kind)
const sleep = (ms) => new Promise((done) => setTimeout(done, ms))

// Runs in the page: the place and the words of an element, looked for in the dialog on top if one is open
const look = ({ on, has }) => {
  const all = []
  const visit = (from) => {
    for (const element of from.querySelectorAll('*')) {
      all.push(element)
      if (element.shadowRoot) visit(element.shadowRoot)
    }
  }
  visit(document)
  const up = (element) => element.parentElement ?? element.getRootNode().host ?? null
  const top = all.findLast((one) => one.matches('dialog[open], .menu:popover-open'))
  const inside = (element) => {
    for (let at = element; at; at = up(at)) if (at === top) return true
    return !top
  }
  const plain = (text) => (text ?? '').replace(/\s+/g, ' ').trim()
  const names = (element) => {
    const label = element.getAttribute('aria-label')
    if (label !== null) return [plain(label)]
    if (element.labels?.length) return [...element.labels].map((one) => plain(one.textContent))
    const own = [...element.childNodes].some((one) => one.nodeType === 3 && one.data.trim())
    const spoken = element.matches('button, [role^=menuitem], output') || own
    if (!spoken) return []
    const words = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
    const parts = []
    while (words.nextNode()) if (words.currentNode.data.trim()) parts.push(words.currentNode.data)
    return [plain(element.textContent), plain(parts.join(', '))]
  }
  const found = all.findLast(
    (one) =>
      inside(one) &&
      one.checkVisibility() &&
      names(one).some((name) => (has === undefined ? name === on : name.includes(has))),
  )
  if (!found) return null
  found.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  const { x, y, width, height } = found.getBoundingClientRect()
  return { x, y, width, height, text: names(found)[0], held: found.value?.length ?? 0 }
}

const until = async (test, otherwise) => {
  for (const end = Date.now() + 10_000; ; await sleep(100)) {
    const value = await test()
    if (value) return value
    if (Date.now() > end) throw new Error(otherwise)
  }
}

const server = spawn(process.execPath, [path.join(root, 'packages/web/test/server.mjs')], {
  env: { ...process.env, ROOT: path.join(root, folder), PORT: String(PORT) },
  stdio: 'inherit',
})
process.on('exit', () => server.kill())
const url = `http://127.0.0.1:${PORT}/${page}/index.html`
await until(async () => (await fetch(url).catch(() => null))?.ok, 'the page is not served')

const browser = await open(kind, url, WIDE)
const kept = new Map()

const find = (step) => until(() => browser.run(look, step), `nothing on screen for ${say(step)}`)
const say = (step) => JSON.stringify(step)
const place = async (step, at = [0.5, 0.5]) => {
  const box = await find(step)
  return { x: box.x + box.width * at[0], y: box.y + box.height * at[1] }
}
const settled = async (step) => {
  let before = null
  return until(
    async () => {
      const box = await find(step)
      const still = before && box.x === before.x && box.y === before.y
      before = box
      return still && box
    },
    `never stands still: ${say(step)}`,
  )
}
const text = async (step) => {
  const all = (await find(step)).text
  if (!step.part) return all
  return new RegExp(step.part).exec(all)?.[1] ?? `nothing like ${step.part} in ${all}`
}
const compare = (step, equal) =>
  until(
    async () => ((await text(step)) === kept.get(step.as)) === equal,
    `${say(step)}: ${kept.get(step.as)}`,
  )
const picture = async (name) =>
  fs.writeFileSync(path.join(out, `${name}.png`), await browser.picture())

const run = async (step) => {
  for (const on of step.unless?.split('|') ?? []) if (await browser.run(look, { on })) return
  const ms = (step.s ?? 0) * 1000
  switch (step.do) {
    case 'wait':
      return sleep(ms)
    case 'tap': {
      const box = await settled(step)
      return browser.click({ x: box.x + box.width / 2, y: box.y + box.height / 2 })
    }
    case 'touch':
      return browser.click(await place(step, step.at))
    case 'double':
      if (browser.double) return browser.double(await place(step, step.at))
      return run({ do: 'tap', on: 'Go to the latest bar' })
    case 'drag':
      // A mouse shows the crosshair without a press
      if (step.held) {
        await browser.move(await place(step, step.to))
        await sleep(300)
        return picture(step.held)
      }
      return browser.drag(await place(step, step.from), await place(step, step.to), 400, 300)
    case 'flick':
      return browser.drag(await place(step, step.from), await place(step, step.to), 100, 0)
    case 'pinch':
      return browser.zoom(await place(step, step.at), step.scale)
    case 'replace': {
      const box = await settled(step)
      await browser.click({ x: box.x + box.width / 2, y: box.y + box.height / 2 })
      return browser.write(step.text)
    }
    case 'look':
      return browser.look(step.to)
    case 'rotate':
      return browser.size(step.to === 'portrait' ? WIDE : TALL)
    case 'background':
      return browser.away(Math.max(ms, 1000))
    case 'reopen':
      return browser.reopen()
    case 'see':
      return find(step)
    case 'gone':
      return until(async () => !(await browser.run(look, step)), `still there: ${say(step)}`)
    case 'keep':
      return kept.set(step.as, await text(step))
    case 'same':
      return compare(step, true)
    case 'other':
      return compare(step, false)
    case 'picture':
      return picture(step.name)
    default:
      throw new Error(`unknown step ${say(step)}`)
  }
}

let at = 0
try {
  for (const step of steps) {
    at += 1
    await run(step)
  }
  const wrong = await browser.errors()
  if (wrong.length > 0) throw new Error(`the page reported: ${wrong.join('\n')}`)
  console.log(`passed  ${await browser.name()}  ${what}`)
} catch (error) {
  await picture('failed').catch(() => {})
  console.error(
    `FAILED  ${await browser.name()}  ${what}, step ${at} of ${steps.length}: ${error.message}`,
  )
  process.exitCode = 1
} finally {
  await browser.close()
  process.exit()
}
