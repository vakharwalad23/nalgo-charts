// Mouse, touch, pen, wheel, trackpad pinch and keyboard on a chart's element.

/** What an input does to the chart. */
export interface InputTarget {
  pointer(kind: number, id: number, device: number, x: number, y: number, at: number): void
  wheel(dx: number, dy: number, x: number, y: number, at: number): void
  pinch(factor: number, x: number, y: number): void
  /** Whether the chart used the key. */
  key(code: string, modifiers: number, repeat: boolean): boolean
  /** Whether the press in progress holds something to move or place. */
  holding(): boolean
  resetView(): void
}

const DOWN = 0
const MOVE = 1
const UP = 2
const CANCEL = 3
const LEAVE = 4
const MOUSE = 0
const TOUCH = 1
const PEN = 2

// How long a finger rests before it moves the crosshair instead of the chart
const LONG_PRESS_MS = 450
// The longest gap between two taps that reset the view
const DOUBLE_TAP_MS = 300
// How far a finger may drift and still count as resting or tapping, in pixels
const SLOP = 8
// Browsers send 100 of wheel for each e-fold of a pinch
const PINCH_WHEEL = 100
// The most one event zooms: a notch of a real wheel with Ctrl held sends as much as a wide pinch
const PINCH_MOST = 0.5
const LINE = 16

// Safari's own events for a trackpad pinch
interface GestureEvent extends UIEvent {
  readonly scale: number
  readonly clientX: number
  readonly clientY: number
}

const device = (event: PointerEvent): number =>
  event.pointerType === 'touch' ? TOUCH : event.pointerType === 'pen' ? PEN : MOUSE

/** Passes every input on `element` to a chart; returns what takes the listeners off again. */
export const listen = (element: HTMLElement, chart: InputTarget): (() => void) => {
  const stop = new AbortController()
  const { signal } = stop

  // One finger on the chart: where it went down, whether it moved, and whether it drives the
  // crosshair now. A second finger makes the gesture a pinch and ends both
  let finger: number | null = null
  let fingerX = 0
  let fingerY = 0
  let moved = false
  let crosshair = false
  const fingers = new Set<number>()
  let press: ReturnType<typeof setTimeout> | undefined
  let tap: { at: number; x: number; y: number } | null = null
  let pinched = 1
  // Reading the rectangle on each move would ask the browser for a layout
  let box: DOMRect | null = null

  const place = (event: { clientX: number; clientY: number }): [number, number] => {
    box ??= element.getBoundingClientRect()
    return [event.clientX - box.left, event.clientY - box.top]
  }
  const send = (kind: number, event: PointerEvent): void => {
    const [x, y] = place(event)
    chart.pointer(kind, event.pointerId, device(event), x, y, event.timeStamp)
  }

  // A resting finger hands the gesture to the crosshair: the touch is cancelled and the finger
  // moves on as a hovering mouse. One that rests on a line or a handle keeps hold of it
  const rest = (): void => {
    if (finger === null || moved || fingers.size !== 1 || chart.holding()) return
    chart.pointer(CANCEL, finger, TOUCH, fingerX, fingerY, NaN)
    crosshair = true
    chart.pointer(MOVE, finger, MOUSE, fingerX, fingerY, NaN)
  }

  const down = (event: PointerEvent): void => {
    if (event.pointerType !== 'touch' && event.button !== 0) return
    box = null
    element.focus({ preventScroll: true })
    // An event a script made has no pointer to capture
    if (event.isTrusted) element.setPointerCapture(event.pointerId)
    if (event.pointerType === 'touch') {
      clearTimeout(press)
      fingers.add(event.pointerId)
      if (fingers.size > 1) {
        finger = null
        crosshair = false
      } else {
        finger = event.pointerId
        ;[fingerX, fingerY] = place(event)
        moved = false
        crosshair = false
        press = setTimeout(rest, LONG_PRESS_MS)
      }
    }
    send(DOWN, event)
  }

  const move = (event: PointerEvent): void => {
    if (event.pointerId === finger) {
      const [x, y] = place(event)
      if (Math.hypot(x - fingerX, y - fingerY) > SLOP) {
        moved = true
        if (!crosshair) clearTimeout(press)
      }
      if (crosshair) {
        chart.pointer(MOVE, finger, MOUSE, x, y, NaN)
        return
      }
    }
    send(MOVE, event)
  }

  const up = (kind: number, event: PointerEvent): void => {
    if (event.pointerType !== 'touch') {
      if (event.button === 0 || kind === CANCEL) send(kind, event)
      return
    }
    // The capture ends with the press, so a cancel can come twice
    if (!fingers.delete(event.pointerId)) return
    clearTimeout(press)
    const own = event.pointerId === finger
    finger = null
    if (own && crosshair) {
      crosshair = false
      const [x, y] = place(event)
      chart.pointer(LEAVE, event.pointerId, MOUSE, x, y, NaN)
      return
    }
    send(kind, event)
    if (!own || moved || kind !== UP) return
    const [x, y] = place(event)
    const at = event.timeStamp
    if (tap && at - tap.at <= DOUBLE_TAP_MS && Math.hypot(x - tap.x, y - tap.y) <= SLOP * 2) {
      tap = null
      chart.resetView()
    } else {
      tap = { at, x, y }
    }
  }

  const wheel = (event: WheelEvent): void => {
    event.preventDefault()
    box = null
    const [x, y] = place(event)
    if (event.ctrlKey) {
      const by = Math.max(-PINCH_MOST, Math.min(PINCH_MOST, -event.deltaY / PINCH_WHEEL))
      chart.pinch(Math.exp(by), x, y)
      return
    }
    const page = event.deltaMode === WheelEvent.DOM_DELTA_PAGE
    const unit = page
      ? element.clientHeight
      : event.deltaMode === WheelEvent.DOM_DELTA_LINE
        ? LINE
        : 1
    chart.wheel(event.deltaX * unit, event.deltaY * unit, x, y, event.timeStamp)
  }

  // On a touch screen the fingers arrive as pointers too, which then do the zooming
  const gesture = (event: Event): void => {
    event.preventDefault()
    const { scale } = event as GestureEvent
    if (event.type === 'gesturestart') pinched = 1
    if (fingers.size > 0 || !(scale > 0)) return
    box = null
    const [x, y] = place(event as GestureEvent)
    if (scale !== pinched) chart.pinch(scale / pinched, x, y)
    pinched = scale
  }

  const key = (event: KeyboardEvent): void => {
    if (event.isComposing) return
    const modifiers =
      (event.altKey ? 1 : 0) |
      (event.ctrlKey ? 2 : 0) |
      (event.metaKey ? 4 : 0) |
      (event.shiftKey ? 8 : 0)
    if (chart.key(event.code, modifiers, event.repeat)) event.preventDefault()
  }

  element.addEventListener('pointerdown', down, { signal })
  element.addEventListener('pointermove', move, { signal })
  element.addEventListener('pointerup', (event) => up(UP, event), { signal })
  element.addEventListener('pointercancel', (event) => up(CANCEL, event), { signal })
  element.addEventListener('pointerenter', () => (box = null), { signal })
  element.addEventListener(
    'pointerleave',
    (event) => {
      if (event.pointerType !== 'touch') send(LEAVE, event)
    },
    { signal },
  )
  element.addEventListener('wheel', wheel, { signal, passive: false })
  for (const type of ['gesturestart', 'gesturechange', 'gestureend']) {
    element.addEventListener(type, gesture, { signal, passive: false })
  }
  element.addEventListener('keydown', key, { signal })
  // A long press would open the browser's menu over the crosshair
  element.addEventListener(
    'contextmenu',
    (event) => {
      if (fingers.size > 0) event.preventDefault()
    },
    { signal },
  )
  // The page may scroll under the pointer
  window.addEventListener('scroll', () => (box = null), { signal, capture: true, passive: true })

  return () => {
    clearTimeout(press)
    stop.abort()
  }
}
