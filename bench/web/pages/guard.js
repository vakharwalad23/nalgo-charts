// The mouse of whoever sits at the machine may rest over the window. A chart under it would show its
// crosshair and do more work, so from here on only the events the suite makes get through
const KINDS = ['over', 'enter', 'move', 'down', 'up', 'out', 'leave']
const NAMES = [
  ...KINDS.flatMap((kind) => [`pointer${kind}`, `mouse${kind}`]),
  ...['pointerrawupdate', 'wheel', 'click', 'touchstart', 'touchmove', 'touchend'],
]
let on = false

/** Keeps real input away from what is in `box`. */
export const guard = (box) => {
  if (on) return
  on = true
  for (const name of NAMES) {
    addEventListener(
      name,
      (event) => {
        const { isTrusted, target } = event
        if (isTrusted && target instanceof Node && box.contains(target)) {
          event.stopImmediatePropagation()
        }
      },
      { capture: true, passive: true },
    )
  }
}
