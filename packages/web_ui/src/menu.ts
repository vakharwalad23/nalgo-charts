import { html, nothing, render, type TemplateResult } from 'lit'

import { icon } from './glyph.js'

/** An entry of a menu; null draws a line between two groups. */
export type Entry = {
  text: string
  run: () => void
  /** Whether it is on; left out for a plain action. */
  checked?: boolean
  /** What stands before its text. */
  picture?: TemplateResult
  disabled?: boolean
} | null

const GAP = 4

const item = (entry: Entry, run: (entry: NonNullable<Entry>) => void): TemplateResult =>
  entry === null
    ? html`<hr role="separator" />`
    : html`<button
        type="button"
        tabindex="-1"
        role=${entry.checked === undefined ? 'menuitem' : 'menuitemcheckbox'}
        aria-checked=${entry.checked ?? nothing}
        ?disabled=${entry.disabled === true}
        @click=${() => run(entry)}
      >
        ${
          entry.checked === undefined
            ? nothing
            : html`<span class="mark">${entry.checked ? icon('check') : nothing}</span>`
        }
        ${entry.picture ?? nothing}<span class="grow">${entry.text}</span>
      </button>`

const openMenu = (event: Event, entries: readonly Entry[]): void => {
  const button = event.currentTarget as HTMLButtonElement
  // The button closes its own open menu, as the browser does for a popover's button
  if (button.popoverTargetElement) return
  // Or it would close the menu this click opens
  event.preventDefault()
  const root = button.getRootNode() as ShadowRoot
  const menu = document.createElement('div')
  menu.className = 'menu'
  menu.popover = 'auto'
  menu.setAttribute('role', 'menu')
  menu.setAttribute('aria-label', button.getAttribute('aria-label') ?? '')
  const run = (entry: NonNullable<Entry>): void => {
    menu.hidePopover()
    entry.run()
  }
  render(
    entries.map((entry) => item(entry, run)),
    menu,
  )
  root.append(menu)

  const items = [...menu.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')]
  menu.addEventListener('keydown', (event) => {
    const at = items.indexOf(root.activeElement as HTMLButtonElement)
    const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: -1 }[event.key]
    if (event.key === 'Tab') menu.hidePopover()
    if (to === undefined) return
    event.preventDefault()
    items.at(to % items.length)?.focus()
  })
  menu.addEventListener('beforetoggle', (event) => {
    if ((event as ToggleEvent).newState !== 'closed') return
    button.setAttribute('aria-expanded', 'false')
    // Unless a press elsewhere has taken it already
    if (menu.contains(root.activeElement)) button.focus({ preventScroll: true })
    // Not before the click that may have closed it is over, or it would open the menu again
    setTimeout(() => {
      button.popoverTargetElement = null
      menu.remove()
    })
  })

  button.popoverTargetElement = menu
  button.setAttribute('aria-expanded', 'true')
  menu.showPopover()
  const [from, size] = [button.getBoundingClientRect(), menu.getBoundingClientRect()]
  const right = window.innerWidth - size.width - GAP
  const below = from.bottom + size.height + GAP <= window.innerHeight
  const top = below ? from.bottom : Math.max(GAP, from.top - size.height)
  menu.style.left = `${Math.max(GAP, Math.min(from.left, right))}px`
  menu.style.top = `${top + size.height + GAP > window.innerHeight ? GAP : top}px`
  const first = items.find((one) => one.getAttribute('aria-checked') === 'true') ?? items[0]
  first?.focus()
}

/** A button that opens a menu; the entries are made when it opens. */
export const menuButton = (
  label: string,
  entries: () => readonly Entry[],
  content: unknown,
  { square = true, disabled = false, face = '' } = {},
): TemplateResult =>
  html`<button
    type="button"
    class="${square ? 'square' : ''} ${face}"
    title=${label}
    aria-label=${label}
    aria-haspopup="menu"
    aria-expanded="false"
    ?disabled=${disabled}
    @click=${(event: Event) => openMenu(event, entries())}
  >
    ${content}
  </button>`
