// Runs the suite in the visitor's own browser, each run on a page of its own in a frame
import { ENGINES } from '../engines.js'
import { quantile } from '../measure.js'
import { SCENARIOS } from '../scenarios.js'

const WARM = 500
const MS = Number(new URLSearchParams(location.search).get('ms') ?? 1500)
const at = (selector) => document.querySelector(selector)
const [form, status, stage, results] = ['form', '#status', '#stage', '#results'].map(at)
let figures = {}

for (const [id, { title }] of Object.entries(ENGINES)) {
  const label = document.createElement('label')
  const box = Object.assign(document.createElement('input'), { type: 'checkbox', name: 'engine' })
  box.value = id
  box.checked = true
  label.append(box, title)
  at('#engines').append(label)
}

const shuffled = (list) =>
  list
    .map((one) => [Math.random(), one])
    .sort(([a], [b]) => a - b)
    .map(([, one]) => one)

// A page of the suite with nothing of the run before it
const open = async (address) => {
  const frame = document.createElement('iframe')
  const loaded = new Promise((done) => frame.addEventListener('load', done, { once: true }))
  frame.src = address
  frame.style.transform = `scale(${Math.min(1, innerWidth / 1200, innerHeight / 720)})`
  stage.replaceChildren(frame)
  await loaded
  return frame.contentWindow
}

const one = async (engine, name) => {
  if (name === 'first') return { ms: await (await open(`first-${engine}.html`)).first }
  const { bench } = await open('run.html')
  if (name === 'loads') return (await bench.loads(engine))[50_000]
  await bench.prepare(engine, name, WARM)
  return bench.go(MS)
}

const ROWS = {
  first: { title: 'First chart on this connection', text: ({ ms }) => ms.toFixed(0) },
  loads: { title: 'Load 50,000 bars', text: ({ busy }) => busy.toFixed(1) },
  ...Object.fromEntries(
    Object.entries(SCENARIOS).map(([name, { title }]) => [
      name,
      {
        title,
        text: ({ work_mean, work_p99, dropped, trades_per_s }) =>
          trades_per_s
            ? `${Math.round(trades_per_s).toLocaleString('en')} a second`
            : `${work_mean.toFixed(2)} / ${work_p99.toFixed(2)}, ${(dropped * 100).toFixed(1)}% lost`,
      },
    ]),
  ),
}

// The middle of the rounds for each figure
const middle = (rounds) =>
  Object.fromEntries(
    Object.keys(rounds[0]).map((key) => [
      key,
      quantile(
        rounds.map((round) => round[key]),
        0.5,
      ),
    ]),
  )

const show = (engines) => {
  const table = document.createElement('table')
  const row = (cells, kind = 'td') => {
    const line = table.insertRow()
    cells.forEach((text, i) => {
      const cell = document.createElement(i === 0 ? 'th' : kind)
      cell.scope = i === 0 && kind === 'td' ? 'row' : 'col'
      cell.textContent = text
      line.append(cell)
    })
  }
  row(['', ...engines.map((id) => ENGINES[id].title)], 'th')
  for (const [name, { title, text }] of Object.entries(ROWS)) {
    const found = engines.map((id) => figures[id][name])
    if (found.some(Boolean)) row([title, ...found.map((all) => (all ? text(middle(all)) : 'none'))])
  }
  results.querySelector('table').replaceWith(table)
  results.hidden = false
}

form.addEventListener('submit', async (event) => {
  event.preventDefault()
  const data = new FormData(form)
  const engines = data.getAll('engine')
  if (engines.length === 0) {
    status.textContent = 'Choose at least one library.'
    return
  }
  figures = Object.fromEntries(engines.map((id) => [id, {}]))
  const jobs = []
  for (let round = 0; round < Number(data.get('rounds')); round++) {
    for (const engine of shuffled(engines)) {
      for (const name of shuffled(Object.keys(ROWS))) {
        const needs = SCENARIOS[name]?.plugins && ENGINES[engine].plugins === false
        if (!needs) jobs.push([engine, name])
      }
    }
  }
  stage.hidden = false
  try {
    for (const [done, [engine, name]] of jobs.entries()) {
      document.title = `${done + 1} of ${jobs.length} - Chart benchmark`
      const figure = await one(engine, name)
      if (document.hidden) throw new Error('This tab was hidden, and a hidden tab draws nothing.')
      ;(figures[engine][name] ??= []).push(figure)
    }
    status.textContent = 'Done.'
    show(engines)
  } catch (error) {
    status.textContent = `Stopped. ${error.message}`
  } finally {
    stage.replaceChildren()
    stage.hidden = true
    document.title = 'Chart benchmark'
  }
})

at('#copy').addEventListener('click', async () => {
  const about = { browser: navigator.userAgent, scale: devicePixelRatio, ms: MS }
  await navigator.clipboard.writeText(JSON.stringify({ ...about, figures }, null, 2))
  status.textContent = 'Copied.'
})
