// The real Safari through `safaridriver`, which needs `safaridriver --enable` once. It opens a window
import { spawn } from 'node:child_process'

const PORT = 4198

export const openSafari = async (_kind, url, { width, height }) => {
  const driver = spawn('safaridriver', ['-p', String(PORT)], { stdio: 'inherit' })
  const ask = async (method, path, body) => {
    const response = await fetch(`http://127.0.0.1:${PORT}${path}`, {
      method,
      ...(body && { body: JSON.stringify(body), headers: { 'content-type': 'application/json' } }),
    })
    const { value } = await response.json()
    if (!response.ok) throw new Error(`${value.error}: ${value.message}`)
    return value
  }
  let session = null
  for (let left = 50; !session; left--) {
    await new Promise((done) => setTimeout(done, 100))
    const capabilities = { alwaysMatch: { browserName: 'safari' } }
    session = await ask('POST', '/session', { capabilities }).catch((error) => {
      if (left > 0 && error.message.includes('fetch failed')) return null
      driver.kill()
      throw error
    })
  }
  const at = `/session/${session.sessionId}`
  const post = (path, body = {}) => ask('POST', `${at}${path}`, body)
  const run = (what, ...args) =>
    post('/execute/sync', { script: `return (${what}).apply(null, arguments)`, args })
  // The window is larger than the page by the bars of the browser
  const size = async (to) => {
    await post('/window/rect', to)
    const [w, h] = await run(() => [innerWidth, innerHeight])
    await post('/window/rect', { width: 2 * to.width - w, height: 2 * to.height - h })
  }
  const act = (...actions) =>
    post('/actions', {
      actions: [{ type: 'pointer', id: 'mouse', parameters: { pointerType: 'mouse' }, actions }],
    })
  const move = ({ x, y }, duration = 0) => ({
    type: 'pointerMove',
    duration,
    x: Math.round(x),
    y: Math.round(y),
  })
  const [down, up] = ['pointerDown', 'pointerUp'].map((type) => ({ type, button: 0 }))
  const pause = (duration) => ({ type: 'pause', duration })
  const keys = (actions) => post('/actions', { actions: [{ type: 'key', id: 'keys', actions }] })

  await size({ width, height })
  await post('/url', { url })
  return {
    run,
    picture: async () => Buffer.from(await ask('GET', `${at}/screenshot`), 'base64'),
    move: (to) => act(move(to)),
    click: (to) => act(move(to), down, pause(30), up),
    drag: (from, to, ms, rest) => act(move(from), down, move(to, ms), pause(rest), up),
    // WebDriver has no two fingers, so the page gets the wheel events a pinch on a trackpad makes
    zoom: ({ x, y }, scale) =>
      run(
        (x, y, scale) => {
          let target = document.elementFromPoint(x, y)
          while (target.shadowRoot?.elementFromPoint(x, y)) {
            const next = target.shadowRoot.elementFromPoint(x, y)
            if (next === target) break
            target = next
          }
          const given = { clientX: x, clientY: y, ctrlKey: true, bubbles: true, composed: true }
          for (let i = 0; i < 8; i++) {
            const deltaY = (-100 * Math.log(scale)) / 8
            target.dispatchEvent(new WheelEvent('wheel', { ...given, deltaY, cancelable: true }))
          }
        },
        x,
        y,
        scale,
      ),
    write: async (text) => {
      const press = (value) => [
        { type: 'keyDown', value },
        { type: 'keyUp', value },
      ]
      const meta = '\uE03D'
      await keys([
        { type: 'keyDown', value: meta },
        ...press('a'),
        { type: 'keyUp', value: meta },
        ...[...text.replaceAll('\n', '\uE007')].flatMap(press),
      ])
    },
    // Safari follows the setting of the Mac, which is not ours to change; the controls take a theme too
    look: (to) =>
      run((to) => {
        for (const deck of document.querySelectorAll('nalgo-chart-deck')) deck.theme = to
      }, to),
    size,
    away: async (ms) => {
      const before = await ask('GET', `${at}/window`)
      const { handle } = await post('/window/new', { type: 'tab' })
      await post('/window', { handle })
      await new Promise((done) => setTimeout(done, ms))
      await ask('DELETE', `${at}/window`)
      await post('/window', { handle: before })
    },
    reopen: () => post('/refresh'),
    errors: async () => [],
    name: async () => `safari ${session.capabilities.browserVersion}`,
    close: async () => {
      await ask('DELETE', at).catch(() => {})
      driver.kill()
    },
  }
}
