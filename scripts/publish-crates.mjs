// Publishes the crates in order and at the pace crates.io allows. What is already there is left out, so it goes on after a failure.
// It shows the plan first and starts only when the version is typed. Run through `make publish-crates`
import { execFileSync, spawnSync } from 'node:child_process'
import readline from 'node:readline'

const UNPUBLISHED = 'nalgo-charts-lang-wasm'
// https://github.com/rust-lang/crates.io/blob/main/src/rate_limiter.rs: new names, then new versions
const NEW = { atOnce: 5, minutes: 10 }
const KNOWN = { atOnce: 30, minutes: 1 }

/** The crates of `cargo metadata`, each after the ones it needs, tests included. */
export function inOrder(packages) {
  const waiting = new Map(
    packages
      .filter(({ name }) => name !== UNPUBLISHED)
      .map(({ name, dependencies }) => [
        name,
        // One without a version is left out of what is published
        dependencies.filter((one) => one.path && one.req !== '*').map((one) => one.name),
      ]),
  )
  const order = []
  while (waiting.size > 0) {
    const next = [...waiting].filter(([, needs]) => !needs.some((name) => waiting.has(name)))
    if (next.length === 0) throw new Error(`in a circle: ${[...waiting.keys()].join(', ')}`)
    for (const [name] of next) {
      order.push(name)
      waiting.delete(name)
    }
  }
  return order
}

/** What is left to do: `on` says which versions of a crate the registry has, null for an unknown name. */
export async function planOf(order, version, on) {
  const versions = await Promise.all(order.map(on))
  const sent = { fresh: 0, known: 0 }
  return order.map((name, i) => {
    if (versions[i]?.includes(version)) return { name, done: true }
    const fresh = versions[i] === null
    const { atOnce, minutes } = fresh ? NEW : KNOWN
    sent[fresh ? 'fresh' : 'known'] += 1
    return { name, fresh, wait: sent[fresh ? 'fresh' : 'known'] > atOnce ? minutes : 0 }
  })
}

/** Publishes what is left. `send` answers with what cargo said when it failed; one sent too early is tried again. */
export async function publish(plan, { send, pause, say }) {
  for (const { name, wait } of plan.filter(({ done }) => !done)) {
    if (wait > 0) {
      say(`waiting ${wait} minutes before ${name}`)
      await pause(wait)
    }
    say(`publishing ${name}`)
    let wrong = send(name)
    for (let again = 0; again < 3 && /\b429\b|too many/i.test(wrong ?? ''); again += 1) {
      say(`crates.io asks to wait: ${NEW.minutes} minutes, then ${name} again`)
      await pause(NEW.minutes)
      wrong = send(name)
    }
    if (wrong != null)
      throw new Error(`${name} was not published. Run this again to go on with it.`)
  }
}

// https://doc.rust-lang.org/cargo/reference/registry-index.html#index-files, for names of 4 letters and more
const onCratesIo = async (name) => {
  const address = `https://index.crates.io/${name.slice(0, 2)}/${name.slice(2, 4)}/${name}`
  const answer = await fetch(address, { signal: AbortSignal.timeout(20_000) })
  if (answer.status === 404) return null
  if (!answer.ok) throw new Error(`${address} answered ${answer.status}`)
  const lines = (await answer.text()).trim().split('\n')
  return lines.map((line) => JSON.parse(line).vers)
}

const withCargo = (name) => {
  const { status, stderr } = spawnSync('cargo', ['publish', '--locked', '-p', name], {
    encoding: 'utf8',
    stdio: ['inherit', 'inherit', 'pipe'],
  })
  process.stderr.write(stderr)
  return status === 0 ? null : stderr
}

if (import.meta.main) {
  const read = ['metadata', '--no-deps', '--format-version', '1', '--locked']
  const { packages } = JSON.parse(
    execFileSync('cargo', read, { encoding: 'utf8', maxBuffer: 1 << 28 }),
  )
  const { version } = packages.find(({ name }) => name === 'nalgo-charts')
  const plan = await planOf(inOrder(packages), version, onCratesIo)
  for (const { name, done, fresh, wait } of plan) {
    const what = done ? 'is there already' : `${fresh ? 'a new name' : 'a new version'}`
    console.log(`${name} ${version}: ${what}${wait ? `, after ${wait} minutes` : ''}`)
  }
  const left = plan.filter(({ done }) => !done)
  const minutes = left.reduce((sum, { wait }) => sum + wait, 0)
  console.log(`${left.length} to publish, with ${minutes} minutes of waiting and the builds on top`)
  if (left.length > 0) {
    console.log('A published version cannot be taken back.')
    process.stdout.write(`Type ${version} to publish: `)
    const lines = readline.createInterface({ input: process.stdin })
    const typed = await new Promise((done) => {
      lines.once('line', done)
      lines.once('close', () => done(''))
    })
    lines.close()
    if (typed.trim() === version) {
      const pause = (time) => new Promise((done) => setTimeout(done, time * 60_000))
      await publish(plan, { send: withCargo, pause, say: console.log })
      console.log('Every crate is there. Look at https://crates.io/crates/nalgo-charts')
    } else {
      console.log('Nothing was published.')
    }
  }
}
